// RFC-HAL-111 Checkbox Widget
// Core reducer + widget shell + input mapping + action emission.

use crate::core::event::{
    Event, EventPhase, KeyCode, KeyEvent, PointerButton, PointerEvent, PointerEventKind,
};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::style::{BorderStyle, DecorationStack, DecorationState, FocusStyle};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::model::form_binder::{BindingKey, ChangeWriter};
use crate::utils::id::WidgetInternalId;

// ============================================================================
// Core Reducer (RFC-HAL-111 Stage 7 + Stage 8)
// ============================================================================

/// Checkbox state vector (RFC-HAL-111 Stage 1)
#[derive(Clone, Debug, PartialEq)]
pub struct CheckboxState {
    pub checked: bool,
    pub disabled: bool,
    pub focused: bool,
    pub active: bool,
}

/// Semantic events (RFC-HAL-111 Stage 2) — CLOSED
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CheckboxEvent {
    Activate,
    Cancel,
    FocusGain,
    FocusLoss,
}

/// Pure reducer implementing RFC-HAL-111 Stage 7 + Stage 8.
///
/// Mutates `state` synchronously.
/// Returns `Some(new_checked)` only when `Activate` toggles `checked`.
/// Returns `None` otherwise.
pub fn reduce_checkbox(state: &mut CheckboxState, event: CheckboxEvent) -> Option<bool> {
    // INV-D1: Disabled means inert — all events are no-ops
    if state.disabled {
        return None;
    }

    match event {
        CheckboxEvent::Activate => {
            // Stage 7: Activate toggles checked, clears active
            state.checked = !state.checked;
            state.active = false;
            // Stage 8: Emit ToggleChanged only when checked changes (it always does here)
            Some(state.checked)
        }
        CheckboxEvent::Cancel => {
            // Stage 7: Cancel clears active, never toggles
            state.active = false;
            None
        }
        CheckboxEvent::FocusGain => {
            // Stage 7: FocusGain sets focused = true
            state.focused = true;
            None
        }
        CheckboxEvent::FocusLoss => {
            // Stage 7: FocusLoss sets focused = false, clears active
            state.focused = false;
            state.active = false;
            None
        }
    }
}

// ============================================================================
// Widget Shell (RFC-HAL-111)
// ============================================================================

impl Default for CheckboxState {
    fn default() -> Self {
        Self {
            checked: false,
            disabled: false,
            focused: false,
            active: false,
        }
    }
}

/// Checkbox widget wrapping the pure reducer.
/// Includes input mapping (pointer/keyboard) and action emission.
pub struct Checkbox {
    id: WidgetInternalId,
    state: CheckboxState,
    /// Callback invoked when checked state changes.
    /// Called only when reducer returns Some(new_checked).
    on_toggle_changed: Option<Box<dyn FnMut(bool)>>,
    /// RFC-HAL-207: Binding key + writer for change store emission.
    binding: Option<(BindingKey, ChangeWriter)>,
    /// RFC-HAL-141: Layout-computed bounds for hit-testing.
    /// NOT authoritative geometry - WidgetNode owns that.
    /// Written: layout phase only. Read: event handlers.
    layout_bounds: Size,
}

impl Checkbox {
    /// Create a new unchecked, enabled checkbox.
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            state: CheckboxState::default(),
            on_toggle_changed: None,
            binding: None,
            layout_bounds: Size::zero(),
        }
    }

    /// Create a checkbox with initial checked state.
    pub fn checked(checked: bool) -> Self {
        Self {
            id: WidgetInternalId::new(),
            state: CheckboxState {
                checked,
                ..Default::default()
            },
            on_toggle_changed: None,
            binding: None,
            layout_bounds: Size::zero(),
        }
    }

    /// Set disabled state.
    pub fn set_disabled(&mut self, disabled: bool) {
        self.state.disabled = disabled;
    }

    /// Get current checked state.
    pub fn is_checked(&self) -> bool {
        self.state.checked
    }

    /// Get current disabled state.
    pub fn is_disabled(&self) -> bool {
        self.state.disabled
    }

    /// Get current focused state.
    pub fn is_focused(&self) -> bool {
        self.state.focused
    }

    /// Set the toggle changed callback (builder pattern).
    pub fn on_toggle_changed<F>(mut self, callback: F) -> Self
    where
        F: FnMut(bool) + 'static,
    {
        self.on_toggle_changed = Some(Box::new(callback));
        self
    }

    /// Set callback via mutable reference (for testing).
    pub fn set_on_toggle_changed<F>(&mut self, callback: F)
    where
        F: FnMut(bool) + 'static,
    {
        self.on_toggle_changed = Some(Box::new(callback));
    }

    /// RFC-HAL-207: Configure binding for change store emission.
    ///
    /// On state change, emits the new checked value into the change store.
    pub fn set_binding(&mut self, key: &str, writer: ChangeWriter) {
        let binding_key = writer.intern(key);
        self.binding = Some((binding_key, writer));
    }

    /// Process a semantic event through the reducer.
    ///
    /// Returns `Some(new_checked)` only when `Activate` toggles `checked`.
    /// Invokes `on_toggle_changed` callback when checked changes.
    /// RFC-HAL-207: Emits into change store when binding is configured.
    pub fn on_semantic_event(&mut self, event: CheckboxEvent) -> Option<bool> {
        let result = reduce_checkbox(&mut self.state, event);

        // Emit action only when checked actually changed
        if let Some(new_checked) = result {
            if let Some(callback) = &mut self.on_toggle_changed {
                callback(new_checked);
            }
            // RFC-HAL-207: Emit into change store
            if let Some((key, writer)) = &self.binding {
                writer.set_bool(*key, new_checked);
            }
        }

        result
    }

    /// Get immutable reference to state (for testing).
    pub fn state(&self) -> &CheckboxState {
        &self.state
    }

    // ========================================================================
    // Input Mapping
    // ========================================================================

    /// Handle an input event and translate to semantic events.
    ///
    /// Returns true if the event was handled.
    pub fn handle_event(&mut self, event: &Event, rect: RectF) -> bool {
        if self.state.disabled {
            return false;
        }

        match event {
            Event::Pointer(ptr) => self.handle_pointer(ptr, rect),
            Event::Key(key) => self.handle_keyboard(key),
            _ => false,
        }
    }

    /// Handle pointer events.
    fn handle_pointer(&mut self, event: &PointerEvent, rect: RectF) -> bool {
        // Hit test: check if pointer is within bounds
        let x = event.local_pos.0;
        let y = event.local_pos.1;
        let in_bounds =
            x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height;

        match event.kind {
            PointerEventKind::Down => {
                if in_bounds {
                    self.on_semantic_event(CheckboxEvent::FocusGain);
                    self.state.active = true; // Set active for visual feedback
                    true
                } else {
                    false
                }
            }
            PointerEventKind::Up => {
                if self.state.active && in_bounds {
                    self.on_semantic_event(CheckboxEvent::Activate);
                    true
                } else if self.state.active {
                    // Pointer up outside bounds = cancel
                    self.on_semantic_event(CheckboxEvent::Cancel);
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    /// Handle keyboard events.
    fn handle_keyboard(&mut self, event: &KeyEvent) -> bool {
        if !event.is_down {
            return false;
        }

        match event.key_code {
            KeyCode::Space | KeyCode::Enter => {
                if self.state.focused {
                    self.on_semantic_event(CheckboxEvent::Activate);
                    true
                } else {
                    false
                }
            }
            KeyCode::Escape => {
                if self.state.active {
                    self.on_semantic_event(CheckboxEvent::Cancel);
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }
}

impl Default for Checkbox {
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetDowncast for Checkbox {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Checkbox {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // Height = theme checkbox size, Width = max_width (fills available space)
        let size = cx.theme.geometry.checkbox.size;
        let width = constraints.max_width;
        let height = size.clamp(constraints.min_height, constraints.max_height);
        // Cache bounds for hit-testing in handle_event
        self.layout_bounds = Size::new(width, height);
        LayoutResult::fit(self.layout_bounds)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let theme = cx.theme;
        let geom = &theme.geometry.checkbox;

        // Checkbox box is square, centered vertically in rect
        let box_size = geom.size;
        let box_y = rect.y + (rect.height - box_size) * geom.checkmark_leg_ratio;
        let box_rect = RectF::new(rect.x, box_y, box_size, box_size);

        // Colors based on state
        let (bg_color, border_color) = if self.state.disabled {
            (theme.colors.surfaces.content, theme.colors.borders.default)
        } else if self.state.active {
            (theme.colors.surfaces.level3, theme.colors.borders.focus)
        } else {
            (theme.colors.surfaces.content, theme.colors.borders.default)
        };

        // Build decoration stack with border and focus
        let stack = DecorationStack::background(bg_color, geom.radius)
            .with_border(BorderStyle::new(
                geom.border_thickness,
                border_color,
                geom.radius,
            ))
            .with_focus(FocusStyle::fill_expanded(
                theme.styles.focus_checkbox.expansion,
                theme.colors.borders.focus,
                geom.radius + geom.focus_ring_thickness,
                theme.styles.focus_checkbox.z,
            ));

        // Build runtime state
        let state = DecorationState {
            focused: self.state.focused && !self.state.disabled,
            hover_t: 0.0,
            draw_hover: false,
        };

        // Paint decorations: base_z=2 → border at z=2, background at z=3, focus at z=1
        stack.paint(cx.scene, box_rect, state, 2);

        // Draw checkmark if checked (widget-specific glyph)
        if self.state.checked {
            let check_color = if self.state.disabled {
                theme.colors.typography.muted
            } else {
                theme.colors.accents.primary
            };

            let inset = geom.checkmark_inset;
            let thickness = geom.checkmark_thickness;
            let leg_ratio = geom.checkmark_leg_ratio;
            let check_width = box_size - inset - inset;
            let check_height = check_width;

            // Vertical part of check (left side, shorter)
            let v_rect = RectF::new(
                box_rect.x + inset,
                box_rect.y + inset + check_height * leg_ratio,
                thickness,
                check_height * leg_ratio,
            );
            cx.scene.push_rect(v_rect, check_color, 4, cx.scene_key);

            // Horizontal part (longer, bottom)
            let h_rect = RectF::new(
                box_rect.x + inset,
                box_rect.y + inset + check_height - thickness,
                check_width,
                thickness,
            );
            cx.scene.push_rect(h_rect, check_color, 4, cx.scene_key);
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        // Checkbox is hit-testable for input mapping
        true
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Only handle events in Target phase
        if phase != EventPhase::Target {
            return false;
        }

        if self.state.disabled {
            return false;
        }

        match event {
            Event::Pointer(pe) => {
                // Hit test using local coordinates and cached bounds
                let (local_x, local_y) = pe.local_pos;
                let inside = local_x >= 0.0
                    && local_x <= self.layout_bounds.width
                    && local_y >= 0.0
                    && local_y <= self.layout_bounds.height;

                match pe.kind {
                    PointerEventKind::Down
                    | PointerEventKind::DoubleClick
                    | PointerEventKind::TripleClick => {
                        // Only react to primary (left) button
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        if inside {
                            self.on_semantic_event(CheckboxEvent::FocusGain);
                            self.state.active = true;
                            cx.capture_pointer(PointerButton::Primary);
                            true
                        } else {
                            false
                        }
                    }
                    PointerEventKind::Up => {
                        // Only react to primary (left) button
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        if self.state.active && inside {
                            self.on_semantic_event(CheckboxEvent::Activate);
                            true
                        } else if self.state.active {
                            self.on_semantic_event(CheckboxEvent::Cancel);
                            true
                        } else {
                            false
                        }
                    }
                    _ => false,
                }
            }
            Event::Key(ke) if ke.is_down => match ke.key_code {
                KeyCode::Space | KeyCode::Enter => {
                    if self.state.focused {
                        self.on_semantic_event(CheckboxEvent::Activate);
                        true
                    } else {
                        false
                    }
                }
                KeyCode::Escape => {
                    if self.state.active {
                        self.on_semantic_event(CheckboxEvent::Cancel);
                        true
                    } else {
                        false
                    }
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        !self.state.disabled
    }

    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.on_semantic_event(CheckboxEvent::FocusGain);
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.on_semantic_event(CheckboxEvent::FocusLoss);
    }

    fn accepts_keyboard_activation(&self) -> bool {
        !self.state.disabled
    }

    fn on_keyboard_activate(&mut self, _cx: &mut EventContext) {
        self.on_semantic_event(CheckboxEvent::Activate);
    }
}
