// RFC-HAL-009: Event Routing Implementation
// RFC-HAL-024: Computes absolute bounds on-demand during event dispatch
// RFC-HAL-033: Input Fusion integration

use crate::core::event::{
    ClickTracker, Event, EventPhase, FocusEvent, FocusManager, FusedInputEvent, KeyEvent,
    Modifiers, PointerCapture, PointerEvent, PointerEventKind,
};
use crate::core::widget_tree::WidgetTree;
use crate::utils::id::WidgetId;

/// Event router - coordinates event dispatch through the widget tree
pub struct EventRouter {
    pub focus_manager: FocusManager,
    pub pointer_capture: PointerCapture,
    pub click_tracker: ClickTracker,
    hovered_widget: Option<WidgetId>,
}

impl EventRouter {
    pub fn new() -> Self {
        Self {
            focus_manager: FocusManager::new(),
            pointer_capture: PointerCapture::new(),
            click_tracker: ClickTracker::new(),
            hovered_widget: None,
        }
    }

    /// Route a pointer event through the widget tree
    /// RFC-HAL-009 Section 6.1: Pointer Event Routing
    /// RFC-HAL-024: Uses absolute bounds from hit-test, not stored node fields
    pub fn route_pointer_event(&mut self, tree: &mut WidgetTree, event: PointerEvent) {
        // If pointer is captured, route directly to captured widget
        if let Some(captured_id) = self.pointer_capture.captured_widget {
            tracing::info!("Pointer captured by widget {:?}", captured_id);
            // RFC-HAL-024: Compute absolute bounds for captured widget to get correct local_pos
            let mut local_event = event.clone();
            if let Some(abs_rect) = tree.compute_absolute_bounds(captured_id) {
                local_event.local_pos = (
                    event.global_pos.0 - abs_rect.x,
                    event.global_pos.1 - abs_rect.y,
                );
            }
            self.route_to_widget(tree, captured_id, &Event::Pointer(local_event));
            return;
        }

        // Otherwise, hit-test to find target
        let (global_x, global_y) = event.global_pos;
        if let Some(hit_result) = tree.hit_test(global_x, global_y) {
            let target_id = hit_result.widget_id;

            // Track hover state changes for Move events
            if matches!(event.kind, PointerEventKind::Move) {
                if self.hovered_widget != Some(target_id) {
                    // Log exit from old widget
                    if let Some(old_id) = self.hovered_widget {
                        tracing::info!("MOUSE EXIT:  WidgetId({:?})", old_id.0);
                    }

                    // Log enter to new widget with absolute bounds
                    let (abs_x, abs_y, width, height) = hit_result.absolute_bounds;
                    tracing::info!(
                        "MOUSE ENTER: WidgetId({:?}) at absolute rect ({:.1}, {:.1}, {:.1}x{:.1})",
                        target_id.0,
                        abs_x,
                        abs_y,
                        width,
                        height
                    );

                    // Update tracked hover
                    self.hovered_widget = Some(target_id);
                }
            }

            // Build event path from root to target
            let event_path = self.build_event_path(tree, target_id);

            // RFC-HAL-024: Dispatch through phases using abs_rect
            self.dispatch_pointer_event(tree, &event_path, event);
        }
    }

    /// Route a key event to the focused widget
    /// RFC-HAL-009 Section 6.2: Keyboard Event Routing
    pub fn route_key_event(&mut self, tree: &mut WidgetTree, event: KeyEvent) {
        if let Some(focused_id) = self.focus_manager.focused() {
            self.route_to_widget(tree, focused_id, &Event::Key(event));
        }
        // If no widget is focused, key events are dropped
        // TODO: Could add global key handler here
    }

    /// Build path from root to target widget
    fn build_event_path(&self, tree: &WidgetTree, target_id: WidgetId) -> Vec<WidgetId> {
        let mut path = Vec::new();

        // Find the NodeId for this WidgetId
        if let Some(target_node_id) = tree.find_node_by_widget_id(target_id) {
            let mut current = Some(target_node_id);

            // Walk up to root, collecting widget IDs
            while let Some(node_id) = current {
                if let Some(node) = tree.node(node_id) {
                    path.push(node.id);
                    current = node.parent;
                } else {
                    break;
                }
            }
        }

        // Reverse to get root-to-target order
        path.reverse();
        path
    }

    /// Dispatch pointer event through capture/target/bubble phases
    /// RFC-HAL-024: Uses abs_rect from layout for local_pos computation
    fn dispatch_pointer_event(
        &mut self,
        tree: &mut WidgetTree,
        event_path: &[WidgetId],
        event: PointerEvent,
    ) {
        if event_path.is_empty() {
            return;
        }

        // Special handling for scroll events: bubble to first widget that wants_scroll()
        if matches!(event.kind, PointerEventKind::Scroll { .. }) {
            // Search from target (end) to root (start) for a widget that wants scroll
            for i in (0..event_path.len()).rev() {
                let widget_id = event_path[i];
                if let Some(node_id) = tree.find_node_by_widget_id(widget_id) {
                    let wants_scroll = if let Some(node) = tree.node(node_id) {
                        node.widget.wants_scroll()
                    } else {
                        false
                    };

                    if wants_scroll {
                        // RFC-HAL-024: For scroll events, hit-test is already done at event start
                        // We can just dispatch with global pos - widget doesn't need local for scroll
                        let local_event = event.clone();
                        self.dispatch_to_widget(
                            tree,
                            widget_id,
                            &Event::Pointer(local_event),
                            EventPhase::Target,
                        );
                        return;
                    }
                }
            }
            // No widget wants scroll, drop event
            return;
        }

        let target_idx = event_path.len() - 1;

        // ===== CAPTURE PHASE =====
        // Root → parent of target
        for i in 0..target_idx {
            let widget_id = event_path[i];
            // RFC-HAL-024: Compute absolute bounds on-demand
            let mut local_event = event.clone();
            if let Some(abs_rect) = tree.compute_absolute_bounds(widget_id) {
                local_event.local_pos = (
                    event.global_pos.0 - abs_rect.x,
                    event.global_pos.1 - abs_rect.y,
                );
            }
            if self.dispatch_to_widget(
                tree,
                widget_id,
                &Event::Pointer(local_event),
                EventPhase::Capture,
            ) {
                return; // Event consumed
            }
        }

        // ===== TARGET PHASE =====
        let target_id = event_path[target_idx];
        // RFC-HAL-024: Compute absolute bounds on-demand
        let mut local_event = event.clone();
        if let Some(abs_rect) = tree.compute_absolute_bounds(target_id) {
            local_event.local_pos = (
                event.global_pos.0 - abs_rect.x,
                event.global_pos.1 - abs_rect.y,
            );
        }
        if self.dispatch_to_widget(
            tree,
            target_id,
            &Event::Pointer(local_event),
            EventPhase::Target,
        ) {
            return; // Event consumed
        }

        // ===== BUBBLE PHASE =====
        // Parent of target → root
        if target_idx > 0 {
            for i in (0..target_idx).rev() {
                let widget_id = event_path[i];
                // RFC-HAL-024: Compute absolute bounds on-demand
                let mut local_event = event.clone();
                if let Some(abs_rect) = tree.compute_absolute_bounds(widget_id) {
                    local_event.local_pos = (
                        event.global_pos.0 - abs_rect.x,
                        event.global_pos.1 - abs_rect.y,
                    );
                }
                if self.dispatch_to_widget(
                    tree,
                    widget_id,
                    &Event::Pointer(local_event),
                    EventPhase::Bubble,
                ) {
                    return; // Event consumed
                }
            }
        }
    }

    /// Dispatch event to a single widget
    /// Returns true if event was handled (stops propagation)
    fn dispatch_to_widget(
        &mut self,
        tree: &mut WidgetTree,
        widget_id: WidgetId,
        event: &Event,
        phase: EventPhase,
    ) -> bool {
        use crate::core::widget::EventCtx;

        // RFC-HAL-026: Get tree pointer before mutable borrow of node
        let tree_ptr = tree as *mut WidgetTree;

        if let Some(node_id) = tree.find_node_by_widget_id(widget_id) {
            if let Some(node) = tree.node_mut(node_id) {
                if matches!(event, Event::Pointer(_)) {
                    tracing::info!(
                        "DISPATCH: WidgetId({:?}) receiving event in {:?} phase",
                        widget_id.0,
                        phase
                    );
                }
                let mut ctx = EventCtx::new(widget_id, tree_ptr);
                let handled = node.widget.handle_event(&mut ctx, event, phase);

                // Process capture/focus requests from widget
                if let Some(button) = ctx.is_capture_requested() {
                    self.pointer_capture.capture(widget_id, button);
                }
                if ctx.is_release_requested() {
                    self.pointer_capture.release();
                }
                if ctx.is_focus_requested() {
                    self.focus_manager.set_focus(Some(widget_id));
                }

                return handled;
            }
        }
        false
    }

    /// Route event directly to a specific widget (for captured pointer or focused keys)
    fn route_to_widget(&mut self, tree: &mut WidgetTree, widget_id: WidgetId, event: &Event) {
        self.dispatch_to_widget(tree, widget_id, event, EventPhase::Target);
    }
}

impl Default for EventRouter {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// RFC-HAL-033: Fused Input Event Routing
// ============================================================================

impl EventRouter {
    /// Route a fused input event through the widget tree
    /// RFC-HAL-033: Converts FusedInputEvent to existing Event types for widget dispatch
    pub fn route_input_event(&mut self, tree: &mut WidgetTree, event: FusedInputEvent) {
        match event {
            FusedInputEvent::PointerMove { pos, .. } => {
                let pointer_event = PointerEvent {
                    global_pos: (pos.x, pos.y),
                    local_pos: (pos.x, pos.y),
                    kind: PointerEventKind::Move,
                    button: None,
                    modifiers: Modifiers::default(),
                };
                self.route_pointer_event(tree, pointer_event);
            }

            FusedInputEvent::PointerDown {
                pos,
                button,
                click_count,
                ..
            } => {
                // Use click_count to determine if we should emit DoubleClick
                let kind = if click_count >= 2 {
                    PointerEventKind::DoubleClick
                } else {
                    PointerEventKind::Down
                };

                let pointer_event = PointerEvent {
                    global_pos: (pos.x, pos.y),
                    local_pos: (pos.x, pos.y),
                    kind,
                    button: Some(button),
                    modifiers: Modifiers::default(),
                };
                self.route_pointer_event(tree, pointer_event);
            }

            FusedInputEvent::PointerUp { pos, button, .. } => {
                let pointer_event = PointerEvent {
                    global_pos: (pos.x, pos.y),
                    local_pos: (pos.x, pos.y),
                    kind: PointerEventKind::Up,
                    button: Some(button),
                    modifiers: Modifiers::default(),
                };
                self.route_pointer_event(tree, pointer_event);
            }

            FusedInputEvent::DragStart { .. } => {
                // DragStart is handled implicitly via pointer capture in widgets
                // Widgets request capture on PointerDown and receive Move events while captured
            }

            FusedInputEvent::DragUpdate { current, .. } => {
                // Route as a move event - widget with capture will receive it
                let pointer_event = PointerEvent {
                    global_pos: (current.x, current.y),
                    local_pos: (current.x, current.y),
                    kind: PointerEventKind::Move,
                    button: None,
                    modifiers: Modifiers::default(),
                };
                self.route_pointer_event(tree, pointer_event);
            }

            FusedInputEvent::DragEnd {
                current,
                button,
                cancelled,
                ..
            } => {
                // If cancelled, we may want to notify the captured widget
                // For now, just route as pointer up
                if !cancelled {
                    let pointer_event = PointerEvent {
                        global_pos: (current.x, current.y),
                        local_pos: (current.x, current.y),
                        kind: PointerEventKind::Up,
                        button: Some(button),
                        modifiers: Modifiers::default(),
                    };
                    self.route_pointer_event(tree, pointer_event);
                } else {
                    // On cancelled drag, release capture without generating up event
                    self.pointer_capture.release();
                }
            }

            FusedInputEvent::Scroll { pos, delta, .. } => {
                let pointer_event = PointerEvent {
                    global_pos: (pos.x, pos.y),
                    local_pos: (pos.x, pos.y),
                    kind: PointerEventKind::Scroll {
                        delta_x: delta.0,
                        delta_y: delta.1,
                    },
                    button: None,
                    modifiers: Modifiers::default(),
                };
                self.route_pointer_event(tree, pointer_event);
            }

            FusedInputEvent::KeyDown {
                key_code,
                modifiers,
                repeat,
                ..
            } => {
                let key_event = KeyEvent {
                    key_code,
                    is_down: true,
                    is_repeat: repeat,
                    modifiers,
                    text: None,
                };
                self.route_key_event(tree, key_event);
            }

            FusedInputEvent::KeyUp {
                key_code,
                modifiers,
                ..
            } => {
                let key_event = KeyEvent {
                    key_code,
                    is_down: false,
                    is_repeat: false,
                    modifiers,
                    text: None,
                };
                self.route_key_event(tree, key_event);
            }

            FusedInputEvent::TextInput { text, .. } => {
                // Route text input to focused widget
                // For now, we synthesize a key event with text
                if let Some(focused_id) = self.focus_manager.focused() {
                    // Create a synthetic key event with text
                    // Widgets that handle text will look at the text field
                    let key_event = KeyEvent {
                        key_code: crate::core::event::KeyCode::Character(' '), // placeholder
                        is_down: true,
                        is_repeat: false,
                        modifiers: Modifiers::default(),
                        text: Some(text),
                    };
                    self.route_to_widget(tree, focused_id, &Event::Key(key_event));
                }
            }

            FusedInputEvent::Shortcut { .. } => {
                // Shortcut events are handled at fusion level
                // For now, log and ignore - can be extended later
                tracing::debug!("Shortcut event received (not routed to widgets yet)");
            }

            FusedInputEvent::FocusChanged { focused, .. } => {
                let focus_event = if focused {
                    FocusEvent::FocusGained
                } else {
                    FocusEvent::FocusLost
                };

                // Route focus event to currently focused widget
                if let Some(focused_id) = self.focus_manager.focused() {
                    self.route_to_widget(tree, focused_id, &Event::Focus(focus_event));
                }

                // If focus lost, clear focused widget
                if !focused {
                    self.focus_manager.set_focus(None);
                }
            }

            FusedInputEvent::Tick { .. } => {
                // Tick events are not routed to widgets currently
                // Can be used for animations in the future
            }
        }
    }
}
