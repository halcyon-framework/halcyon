// SPEC-HAL-130/131 Stage 2 + Stage 3 + Stage 4: RadioGroup Widget Shell + Member Wiring + Input Mapping + Action Emission
// SPEC-HAL-208: Integrated label support — labels are owned per row, not external siblings.
// Owns RadioGroupState, wires RadioButton members to the reducer.

use std::cell::Cell;

use crate::core::animation::{Animation, Easing, TransitionHandle};
use crate::core::event::{
    Event, EventPhase, KeyCode, KeyEvent, PointerButton, PointerEvent, PointerEventKind, PointerType,
};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::model::form_binder::{BindingKey, ChangeWriter};
use crate::utils::id::WidgetInternalId;
use crate::widgets::radio_button::RadioButton;
use crate::widgets::radio_group::{RadioGroupEvent, RadioGroupState, RadioId, reduce_radio_group};

const OPTION_GAP: f32 = 1.0;

/// Group identifier for action emission.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct RadioGroupId(pub u32);

// ============================================================================
// RadioGroup Widget (SPEC-HAL-130/131 Stage 2 + SPEC-HAL-208)
// ============================================================================

/// RadioGroup widget shell.
///
/// Owns the RadioGroupState and a list of member IDs.
/// RadioButtons are pure projections — they never own state.
/// All semantic events are dispatched to `reduce_radio_group`.
///
/// SPEC-HAL-208: Each row is a single labeled control. Labels are owned
/// by the RadioButton projections, not by external sibling widgets.
///
/// Stage 4: Emits action via callback on selection delta only.
pub struct RadioGroup {
    internal_id: WidgetInternalId,
    group_id: RadioGroupId,
    state: RadioGroupState,
    members: Vec<RadioId>,
    buttons: Vec<RadioButton>,
    /// Cached member row stride from layout (for hit testing).
    member_height: f32,
    /// SPEC-HAL-141: Layout-computed bounds for hit-testing.
    /// NOT authoritative geometry - WidgetNode owns that.
    /// Written: layout phase only. Read: event handlers.
    layout_bounds: Size,
    /// Stage 4: Callback invoked when selection changes.
    /// Called only when reducer returns Some(new_selected).
    on_selection_changed: Option<Box<dyn FnMut(RadioGroupId, Option<RadioId>)>>,
    /// SPEC-HAL-207: Binding key + writer for change store emission.
    binding: Option<(BindingKey, ChangeWriter)>,
    focus_t: Cell<f32>,
    focus_anim: Cell<Option<TransitionHandle>>,
}

impl RadioGroup {
    /// Create a new RadioGroup with the given member IDs (no labels).
    pub fn new(members: &[RadioId]) -> Self {
        Self::with_id(RadioGroupId(0), members)
    }

    /// Create a new RadioGroup with explicit group ID (no labels).
    pub fn with_id(group_id: RadioGroupId, members: &[RadioId]) -> Self {
        let buttons = members.iter().map(|&id| RadioButton::new(id)).collect();
        Self {
            internal_id: WidgetInternalId::new(),
            group_id,
            state: RadioGroupState::default(),
            members: members.to_vec(),
            buttons,
            member_height: 0.0,
            layout_bounds: Size::zero(),
            on_selection_changed: None,
            binding: None,
            focus_t: Cell::new(0.0),
            focus_anim: Cell::new(None),
        }
    }

    /// SPEC-HAL-208: Create a RadioGroup with labeled options.
    ///
    /// Each option is a (RadioId, label) pair. Labels are owned by the
    /// individual RadioButton projections — not external widgets.
    pub fn with_labeled_options(group_id: RadioGroupId, options: &[(RadioId, &str)]) -> Self {
        let members: Vec<RadioId> = options.iter().map(|(id, _)| *id).collect();
        let buttons: Vec<RadioButton> = options
            .iter()
            .map(|(id, label)| RadioButton::with_label(*id, *label))
            .collect();
        Self {
            internal_id: WidgetInternalId::new(),
            group_id,
            state: RadioGroupState::default(),
            members,
            buttons,
            member_height: 0.0,
            layout_bounds: Size::zero(),
            on_selection_changed: None,
            binding: None,
            focus_t: Cell::new(0.0),
            focus_anim: Cell::new(None),
        }
    }

    /// Get the group ID.
    pub fn group_id(&self) -> RadioGroupId {
        self.group_id
    }

    /// Stage 4: Set the selection changed callback.
    ///
    /// Called only when selection actually changes (reducer returns Some).
    /// Payload: (group_id, new_selected).
    pub fn on_selection_changed<F>(mut self, callback: F) -> Self
    where
        F: FnMut(RadioGroupId, Option<RadioId>) + 'static,
    {
        self.on_selection_changed = Some(Box::new(callback));
        self
    }

    /// Stage 4: Set callback via mutable reference (for testing).
    pub fn set_on_selection_changed<F>(&mut self, callback: F)
    where
        F: FnMut(RadioGroupId, Option<RadioId>) + 'static,
    {
        self.on_selection_changed = Some(Box::new(callback));
    }

    /// Get immutable reference to the group state.
    pub fn state(&self) -> &RadioGroupState {
        &self.state
    }

    /// Get the list of member IDs.
    pub fn members(&self) -> &[RadioId] {
        &self.members
    }

    /// SPEC-HAL-207: Configure binding for change store emission.
    ///
    /// On selection change, emits the new selected RadioId (as Option<u32>) into the change store.
    pub fn set_binding(&mut self, key: &str, writer: ChangeWriter) {
        let binding_key = writer.intern(key);
        self.binding = Some((binding_key, writer));
    }

    /// Process a semantic event through the reducer.
    ///
    /// Returns `Some(new_selected)` only when `selected` actually changes.
    /// Returns `None` otherwise.
    ///
    /// Stage 4: Invokes `on_selection_changed` callback when selection changes.
    /// SPEC-HAL-207: Emits into change store when binding is configured.
    pub fn on_semantic_event(&mut self, event: RadioGroupEvent) -> Option<Option<RadioId>> {
        let result = reduce_radio_group(&mut self.state, event);

        // Stage 4: Emit action only when selection actually changed
        if let Some(new_selected) = result {
            if let Some(callback) = &mut self.on_selection_changed {
                callback(self.group_id, new_selected);
            }
            // SPEC-HAL-207: Emit into change store
            if let Some((key, writer)) = &self.binding {
                writer.set_selection(*key, new_selected.map(|id| id.0));
            }
        }

        result
    }

    /// Set the disabled state for the entire group.
    pub fn set_disabled(&mut self, disabled: bool) {
        self.state.disabled = disabled;
    }

    /// Check if the group is disabled.
    pub fn is_disabled(&self) -> bool {
        self.state.disabled
    }

    /// Get the currently selected member, if any.
    pub fn selected(&self) -> Option<RadioId> {
        self.state.selected
    }

    /// Set the initial selection (bypasses reducer, for initialization only).
    pub fn set_selected(&mut self, selected: Option<RadioId>) {
        self.state.selected = selected;
    }

    // ========================================================================
    // Stage 3: Input Mapping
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

    /// Hit test pointer Y position to member index.
    fn hit_test_member(&self, y: f32, rect: RectF) -> Option<RadioId> {
        if self.member_height <= 0.0 || y < rect.y || y >= rect.y + rect.height {
            return None;
        }
        let index = ((y - rect.y) / self.member_height) as usize;
        self.members.get(index).copied()
    }

    /// Handle pointer events.
    fn handle_pointer(&mut self, event: &PointerEvent, rect: RectF) -> bool {
        if event.pointer_type == PointerType::Mouse
            && event.button != Some(PointerButton::Primary)
        {
            return false;
        }

        if event.pointer_type == PointerType::Mouse && event.kind == PointerEventKind::Up {
            if let Some(active) = self.state.active {
                self.on_semantic_event(RadioGroupEvent::Cancel(active));
            }
            return true;
        }

        let id = match self.hit_test_member(event.local_pos.1, rect) {
            Some(id) => id,
            None => return false,
        };

        match event.kind {
            PointerEventKind::Down => {
                self.on_semantic_event(RadioGroupEvent::FocusGain(id));
                if event.pointer_type == PointerType::Mouse {
                    self.on_semantic_event(RadioGroupEvent::Select(id));
                }
                self.on_semantic_event(RadioGroupEvent::Press(id));
                true
            }
            PointerEventKind::Up => {
                if self.state.active == Some(id) {
                    self.on_semantic_event(RadioGroupEvent::Activate(id));
                }
                true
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
            KeyCode::Up => {
                if let Some(next) = self.prev_member() {
                    self.on_semantic_event(RadioGroupEvent::FocusGain(next));
                    true
                } else {
                    false
                }
            }
            KeyCode::Down => {
                if let Some(next) = self.next_member() {
                    self.on_semantic_event(RadioGroupEvent::FocusGain(next));
                    true
                } else {
                    false
                }
            }
            KeyCode::Space | KeyCode::Enter => {
                if let Some(focused) = self.state.focused {
                    self.on_semantic_event(RadioGroupEvent::Activate(focused));
                    true
                } else {
                    false
                }
            }
            KeyCode::Escape => {
                if let Some(focused) = self.state.focused {
                    self.on_semantic_event(RadioGroupEvent::Cancel(focused));
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    /// Get the previous member in the list. Returns None at the boundary
    /// so the framework can navigate away from the group.
    fn prev_member(&self) -> Option<RadioId> {
        if self.members.is_empty() {
            return None;
        }
        let current_index = self
            .state
            .focused
            .and_then(|f| self.members.iter().position(|&m| m == f))
            .unwrap_or(0);

        if current_index == 0 {
            None // At boundary — let framework navigate away
        } else {
            Some(self.members[current_index - 1])
        }
    }

    /// Get the next member in the list. Returns None at the boundary
    /// so the framework can navigate away from the group.
    fn next_member(&self) -> Option<RadioId> {
        if self.members.is_empty() {
            return None;
        }
        let current_index = self
            .state
            .focused
            .and_then(|f| self.members.iter().position(|&m| m == f))
            .unwrap_or(self.members.len() - 1);

        let next_index = current_index + 1;
        if next_index >= self.members.len() {
            None // At boundary — let framework navigate away
        } else {
            Some(self.members[next_index])
        }
    }
}

impl Default for RadioGroup {
    fn default() -> Self {
        Self::with_id(RadioGroupId(0), &[])
    }
}

impl WidgetDowncast for RadioGroup {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for RadioGroup {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // Vertical stack: height = sum of member heights plus a hairline row gap.
        let option_height = cx.theme.geometry.checkbox.size;
        let member_height = option_height + OPTION_GAP;
        // Cache for hit testing in handle_event
        self.member_height = member_height;
        let indicator_size = cx.theme.geometry.checkbox.size;
        let label_gap = cx.theme.geometry.checkbox.label_gap;
        let font_size = cx.theme.typography.font_size;
        let mut max_content_w = indicator_size; // minimum: just the indicator
        for button in &self.buttons {
            if let Some(label) = button.label() {
                let (text_w, _) = cx.text_engine.measure(label, font_size);
                let content_w = indicator_size + label_gap + text_w;
                if content_w > max_content_w {
                    max_content_w = content_w;
                }
            }
        }
        let total_height = if self.members.is_empty() {
            0.0
        } else {
            option_height * (self.members.len() as f32)
                + OPTION_GAP * (self.members.len().saturating_sub(1) as f32)
        };
        let height = total_height.clamp(constraints.min_height, constraints.max_height);
        // Flex measures non-growing row children with an unbounded main axis.
        // Returning that unbounded width leaves a painted label with a zero-sized
        // hit-test rect after Flex normalizes the measurement. The labeled group
        // has a finite natural width, which is also its complete pointer target.
        let width = max_content_w.clamp(constraints.min_width, constraints.max_width);

        // Cache bounds for hit-testing
        self.layout_bounds = Size::new(width, height);
        LayoutResult::fit(self.layout_bounds)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        {
            let _allow = crate::core::rect_authority::AllowPaintMutationGuard::enter();
            if let Some(handle) = self.focus_anim.get() {
                if let Some(value) = cx.get_animation::<f32>(handle) {
                    self.focus_t.set(value);
                } else {
                    self.focus_anim.set(None);
                }
            }
        }

        // Paint each RadioButton using shared group state
        let option_height = cx.theme.geometry.checkbox.size;
        let member_height = option_height + OPTION_GAP;

        for (i, button) in self.buttons.iter().enumerate() {
            let y = rect.y + (i as f32) * member_height;
            let button_rect = RectF::new(rect.x, y, rect.width, option_height);
            button.paint_with_group(cx, button_rect, &self.state);
        }

        // Focus ring on the radio circle, not the full row.
        if let Some(focused_id) = self.state.focused {
            if let Some(idx) = self.members.iter().position(|&m| m == focused_id) {
                let option_x = rect.x;
                let option_y = rect.y + (idx as f32) * member_height;
                let row_h = option_height;
                let circle_size = cx.theme.geometry.checkbox.size;
                let circle_rect = RectF::new(
                    option_x,
                    option_y + (row_h - circle_size) / 2.0,
                    circle_size,
                    circle_size,
                );
                cx.paint_focus_ring(circle_rect, self.focus_t.get(), circle_size / 2.0);
            }
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.internal_id
    }

    fn hit_testable(&self) -> bool {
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
                if pe.pointer_type == PointerType::Mouse
                    && pe.kind == PointerEventKind::Up
                    && pe.button == Some(PointerButton::Primary)
                {
                    if let Some(active) = self.state.active {
                        self.on_semantic_event(RadioGroupEvent::Cancel(active));
                    }
                    return true;
                }

                // SPEC-HAL-208 INV-D1: Hit test uses full layout bounds (indicator + label per row).
                let (local_x, local_y) = pe.local_pos;
                let inside = local_x >= 0.0
                    && local_x <= self.layout_bounds.width
                    && local_y >= 0.0
                    && local_y <= self.layout_bounds.height;

                if !inside {
                    return false;
                }

                // Determine which member was hit
                let member_id = if self.member_height > 0.0 {
                    let index = (local_y / self.member_height) as usize;
                    self.members.get(index).copied()
                } else {
                    None
                };

                let id = match member_id {
                    Some(id) => id,
                    None => return false,
                };

                match pe.kind {
                    PointerEventKind::Down
                    | PointerEventKind::DoubleClick
                    | PointerEventKind::TripleClick => {
                        // Only react to primary (left) button
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        self.on_semantic_event(RadioGroupEvent::FocusGain(id));
                        if pe.pointer_type == PointerType::Mouse {
                            self.on_semantic_event(RadioGroupEvent::Select(id));
                        }
                        self.on_semantic_event(RadioGroupEvent::Press(id));
                        cx.capture_pointer(PointerButton::Primary);
                        true
                    }
                    PointerEventKind::Up => {
                        // Only react to primary (left) button
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        if self.state.active == Some(id) {
                            self.on_semantic_event(RadioGroupEvent::Activate(id));
                        }
                        true
                    }
                    _ => false,
                }
            }
            Event::Key(ke) if ke.is_down => match ke.key_code {
                KeyCode::Up => {
                    if let Some(next) = self.prev_member() {
                        self.on_semantic_event(RadioGroupEvent::FocusGain(next));
                        cx.request_continuous_frames();
                        true
                    } else {
                        false
                    }
                }
                KeyCode::Down => {
                    if let Some(next) = self.next_member() {
                        self.on_semantic_event(RadioGroupEvent::FocusGain(next));
                        cx.request_continuous_frames();
                        true
                    } else {
                        false
                    }
                }
                KeyCode::Escape => {
                    // Category B: never consume Escape.
                    // Framework handles defocus (SPEC-HAL-328 INV-FC-5).
                    false
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn on_pointer_capture_cancel(
        &mut self,
        _cx: &mut EventContext,
        pointer_id: crate::core::event::PointerId,
        _reason: crate::core::event::CancellationReason,
    ) {
        if pointer_id != crate::core::event::PointerId::MOUSE {
            return;
        }

        if let Some(active) = self.state.active {
            self.on_semantic_event(RadioGroupEvent::Cancel(active));
        }
    }

    fn focusable(&self) -> bool {
        !self.state.disabled && !self.members.is_empty()
    }

    fn on_focus(&mut self, cx: &mut EventContext) {
        // SPEC-HAL-326 §12.x INV-F9: Directional focus entry.
        // When the framework hands us focus via directional keyboard
        // navigation, pick the internal member by entry direction:
        //   - Up   (entering from below) → bottommost member.
        //   - Down (entering from above) → topmost member.
        //   - Left/Right or non-directional (Tab/click/programmatic)
        //     → selected member if any, else first.
        //
        // Members are stored in display order (top-to-bottom for the
        // current single-column RadioGroup layout). Left/Right falls
        // back to the default because multi-column layout does not
        // yet exist; when it does, this match expands.
        use crate::core::event::Direction;
        let target = match cx.focus_entry_direction() {
            Some(Direction::Up) => self.members.last().copied(),
            Some(Direction::Down) => self.members.first().copied(),
            Some(Direction::Left) | Some(Direction::Right) | None => self
                .state
                .selected
                .or_else(|| self.members.first().copied()),
        };
        if let Some(id) = target {
            self.on_semantic_event(RadioGroupEvent::FocusGain(id));
        }
        let anim = Animation {
            from: self.focus_t.get(),
            to: 1.0,
            duration: 0.08,
            easing: Easing::EaseOut,
        };
        if let Some(handle) = cx.start_animation(anim) {
            self.focus_anim.set(Some(handle));
        } else {
            self.focus_t.set(1.0);
            self.focus_anim.set(None);
        }
    }

    fn on_blur(&mut self, cx: &mut EventContext) {
        // When group loses focus, clear internal focus
        if let Some(focused) = self.state.focused {
            self.on_semantic_event(RadioGroupEvent::FocusLoss(focused));
        }
        let anim = Animation {
            from: self.focus_t.get(),
            to: 0.0,
            duration: 0.08,
            easing: Easing::EaseIn,
        };
        if let Some(handle) = cx.start_animation(anim) {
            self.focus_anim.set(Some(handle));
        } else {
            self.focus_t.set(0.0);
            self.focus_anim.set(None);
        }
    }

    fn accepts_keyboard_activation(&self) -> bool {
        !self.state.disabled && !self.members.is_empty()
    }

    fn on_keyboard_activate(&mut self, cx: &mut EventContext) {
        // Activate the focused member
        if let Some(focused) = self.state.focused {
            let result = self.on_semantic_event(RadioGroupEvent::Activate(focused));
            if result.is_some() {
                cx.invalidate_paint();
            }
        }
    }

    fn debug_type_name(&self) -> &'static str {
        "RadioGroup"
    }
}
