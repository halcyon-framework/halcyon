// SPEC-HAL-130/131 Stage 2 + Stage 3 + Stage 4: RadioGroup Widget Shell + Member Wiring + Input Mapping + Action Emission
// SPEC-HAL-208: Integrated label support — labels are owned per row, not external siblings.
// Owns RadioGroupState and projects member values through the reducer.

use crate::core::animation::{Animation, AnimationSample, Easing, TransitionHandle};
use crate::core::event::{
    Event, EventPhase, KeyCode, KeyEvent, PointerButton, PointerEvent, PointerEventKind,
    PointerType,
};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::widget::{
    EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast,
};
use crate::core::widget_tree::NodeId;
use crate::model::form_binder::{BindingKey, ChangeWriter};
use crate::utils::id::WidgetInternalId;
use crate::widgets::radio_button::{paint_radio_button, project_radio_button};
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
/// Members are ordinary values, not embedded Widget instances.
/// All semantic events are dispatched to `reduce_radio_group`.
///
/// SPEC-HAL-208: Each row is a single labeled control. Labels are owned
/// by this group, not by external sibling widgets.
///
/// Stage 4: Emits action via callback on selection delta only.
pub struct RadioGroup {
    internal_id: WidgetInternalId,
    group_id: RadioGroupId,
    state: RadioGroupState,
    members: Vec<RadioId>,
    labels: Vec<Option<String>>,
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
    focus_t: f32,
    focus_target: f32,
    focus_anim: Option<TransitionHandle>,
}

impl RadioGroup {
    /// Create a new RadioGroup with the given member IDs (no labels).
    pub fn new(members: &[RadioId]) -> Self {
        Self::with_id(RadioGroupId(0), members)
    }

    /// Create a new RadioGroup with explicit group ID (no labels).
    pub fn with_id(group_id: RadioGroupId, members: &[RadioId]) -> Self {
        Self {
            internal_id: WidgetInternalId::new(),
            group_id,
            state: RadioGroupState::default(),
            members: members.to_vec(),
            labels: vec![None; members.len()],
            member_height: 0.0,
            layout_bounds: Size::zero(),
            on_selection_changed: None,
            binding: None,
            focus_t: 0.0,
            focus_target: 0.0,
            focus_anim: None,
        }
    }

    /// SPEC-HAL-208: Create a RadioGroup with labeled options.
    ///
    /// Each option is a (RadioId, label) pair. Labels are owned by the
    /// group — not external widgets.
    pub fn with_labeled_options(group_id: RadioGroupId, options: &[(RadioId, &str)]) -> Self {
        let members: Vec<RadioId> = options.iter().map(|(id, _)| *id).collect();
        let labels = options
            .iter()
            .map(|(_, label)| Some((*label).to_owned()))
            .collect();
        Self {
            internal_id: WidgetInternalId::new(),
            group_id,
            state: RadioGroupState::default(),
            members,
            labels,
            member_height: 0.0,
            layout_bounds: Size::zero(),
            on_selection_changed: None,
            binding: None,
            focus_t: 0.0,
            focus_target: 0.0,
            focus_anim: None,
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
        if event.pointer_type == PointerType::Mouse && event.button != Some(PointerButton::Primary)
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

    fn animate_focus(&mut self, cx: &mut EventContext, target: f32, easing: Easing) {
        if let Some(previous) = self.focus_anim.take() {
            cx.cancel_animation(previous);
        }
        self.focus_target = target;
        self.focus_anim = cx.start_animation(Animation {
            from: self.focus_t,
            to: target,
            duration: 0.08,
            easing,
        });
        if self.focus_anim.is_none() && self.focus_t != target {
            self.focus_t = target;
            cx.invalidate_paint();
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
        for label in &self.labels {
            if let Some(label) = label {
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
        // Project member values without allocating widget identity or lifecycle.
        let option_height = cx.theme.geometry.checkbox.size;
        let member_height = option_height + OPTION_GAP;

        for (i, (&id, label)) in self.members.iter().zip(&self.labels).enumerate() {
            let y = rect.y + (i as f32) * member_height;
            let button_rect = RectF::new(rect.x, y, rect.width, option_height);
            paint_radio_button(
                cx,
                button_rect,
                label.as_deref(),
                &project_radio_button(id, &self.state),
                0.0,
                0.0,
            );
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
                cx.paint_focus_ring(circle_rect, self.focus_t, circle_size / 2.0);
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
        self.animate_focus(cx, 1.0, Easing::EaseOut);
    }

    fn on_blur(&mut self, cx: &mut EventContext) {
        // When group loses focus, clear internal focus
        if let Some(focused) = self.state.focused {
            self.on_semantic_event(RadioGroupEvent::FocusLoss(focused));
        }
        self.animate_focus(cx, 0.0, Easing::EaseIn);
    }

    fn update(&mut self, _dt: f32, cx: &mut UpdateContext) {
        let Some(handle) = self.focus_anim else {
            return;
        };
        let value = match cx.sample_animation::<f32>(handle) {
            Some(AnimationSample::Active(value)) => value,
            Some(AnimationSample::Completed(value)) => {
                self.focus_anim = None;
                value
            }
            Some(AnimationSample::Cancelled) => {
                self.focus_anim = None;
                self.focus_t
            }
            Some(AnimationSample::Missing) | None => {
                self.focus_anim = None;
                self.focus_target
            }
            Some(AnimationSample::TypeMismatch) => {
                panic!("RadioGroup presentation handle must contain f32");
            }
        };
        if self.focus_t != value {
            self.focus_t = value;
            cx.invalidate_paint();
        }
    }

    fn needs_update(&self) -> bool {
        self.focus_anim.is_some()
    }

    fn on_mount(&mut self) {
        self.focus_t = 0.0;
        self.focus_target = 0.0;
        self.focus_anim = None;
    }

    fn on_unmount(&mut self) {
        self.focus_t = 0.0;
        self.focus_target = 0.0;
        self.focus_anim = None;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::animation::{AnimationContext, Timeline};
    use crate::core::rect_authority::UpdateAuthorityGuard;
    use crate::core::theme::Theme;
    use crate::core::widget_tree::WidgetTree;
    use crate::platform::font_manager_text_engine::FontManagerTextEngine;
    use crate::widgets::radio_button::tests::{radio_event, radio_paint};

    fn update(group: &mut RadioGroup, timeline: Option<&mut Timeline>) -> (bool, bool, bool) {
        let _update = UpdateAuthorityGuard::enter();
        let mut cx = UpdateContext::new(timeline.map(AnimationContext::new));
        group.update(0.0, &mut cx);
        cx.take_widget_invalidations()
    }

    #[test]
    fn radio_focus_update_publishes_samples_and_paint_is_read_only() {
        let mut group =
            RadioGroup::with_labeled_options(RadioGroupId(1), &[(RadioId(1), "Choice")]);
        group.set_selected(Some(RadioId(1)));
        let mut timeline = Timeline::new();
        timeline.update(0.0).unwrap();
        group.on_focus(&mut radio_event(Some(&mut timeline)));
        let handle = group.focus_anim.unwrap();
        assert!(group.needs_update());
        assert_eq!(timeline.sample::<f32>(handle), AnimationSample::Active(0.0));
        assert_eq!(
            update(&mut group, Some(&mut timeline)),
            (false, false, false)
        );

        timeline.update(0.04).unwrap();
        let AnimationSample::Active(value) = timeline.sample::<f32>(handle) else {
            panic!()
        };
        assert!(value > 0.0 && value < 1.0);
        assert_eq!(
            update(&mut group, Some(&mut timeline)),
            (true, false, false)
        );
        assert_eq!(group.focus_t, value);
        assert_eq!(
            update(&mut group, Some(&mut timeline)),
            (false, false, false)
        );

        timeline.update(0.06).unwrap();
        let semantic = group.state().clone();
        let identity = group.id();
        for _ in 0..2 {
            radio_paint(&timeline, &Theme::default(), |cx| {
                group.paint(cx, RectF::new(0.0, 0.0, 100.0, 24.0), &[]);
            });
            assert_eq!(group.focus_t, value);
            assert_eq!(group.focus_anim, Some(handle));
            assert_eq!(group.state(), &semantic);
            assert_eq!(group.id(), identity);
        }

        group.on_blur(&mut radio_event(Some(&mut timeline)));
        let replacement = group.focus_anim.unwrap();
        assert_eq!(timeline.sample::<f32>(handle), AnimationSample::Cancelled);
        assert_ne!(replacement, handle);
        assert_eq!(
            timeline.sample::<f32>(replacement),
            AnimationSample::Active(value)
        );
        assert_eq!(
            update(&mut group, Some(&mut timeline)),
            (false, false, false)
        );
        timeline.update(0.15).unwrap();
        assert_eq!(
            timeline.sample::<f32>(replacement),
            AnimationSample::Completed(0.0)
        );
        assert_eq!(
            update(&mut group, Some(&mut timeline)),
            (true, false, false)
        );
        assert_eq!(group.focus_t, 0.0);
        assert!(!group.needs_update());
        assert_eq!(group.selected(), Some(RadioId(1)));
        assert_eq!(group.state().focused, None);
        assert_eq!(
            update(&mut group, Some(&mut timeline)),
            (false, false, false)
        );
    }

    #[test]
    fn radio_focus_cancel_missing_and_unavailable_capability_settle_explicitly() {
        let mut group = RadioGroup::new(&[RadioId(1)]);
        group.set_selected(Some(RadioId(1)));
        let mut timeline = Timeline::new();
        timeline.update(0.0).unwrap();
        group.on_focus(&mut radio_event(Some(&mut timeline)));
        timeline.update(0.04).unwrap();
        update(&mut group, Some(&mut timeline));
        let value = group.focus_t;
        timeline.cancel(group.focus_anim.unwrap());
        assert_eq!(
            update(&mut group, Some(&mut timeline)),
            (false, false, false)
        );
        assert_eq!(group.focus_t, value);
        assert!(!group.needs_update());

        group.on_focus(&mut radio_event(Some(&mut timeline)));
        let missed = group.focus_anim.unwrap();
        timeline.update(0.13).unwrap();
        timeline.update(0.14).unwrap();
        assert_eq!(timeline.sample::<f32>(missed), AnimationSample::Missing);
        assert_eq!(
            update(&mut group, Some(&mut timeline)),
            (true, false, false)
        );
        assert_eq!(group.focus_t, 1.0);
        assert!(!group.needs_update());

        group.on_blur(&mut radio_event(Some(&mut timeline)));
        assert_eq!(update(&mut group, None), (true, false, false));
        assert_eq!(group.focus_t, 0.0);
        assert!(!group.needs_update());
        group.on_focus(&mut radio_event(None));
        assert_eq!(group.focus_t, 1.0);
        assert!(!group.needs_update());
        let semantic = group.state().clone();
        group.on_unmount();
        assert_eq!(
            (group.focus_t, group.focus_target, group.focus_anim),
            (0.0, 0.0, None)
        );
        group.on_mount();
        assert_eq!(group.state(), &semantic);
        assert!(!group.needs_update());
    }

    #[test]
    fn radio_group_owns_labels_and_preserves_measurement_stride_and_emission() {
        use crate::core::app::{AppContext, ModalStack, ScreenContext, ScreenStack};
        use crate::model::form_binder::FormBinder;
        use std::cell::Cell;
        use std::rc::Rc;

        let ids = [RadioId(3), RadioId(1)];
        let mut owned = String::from("Owned choice");
        let mut group =
            RadioGroup::with_labeled_options(RadioGroupId(4), &[(ids[0], &owned), (ids[1], "")]);
        owned.clear();
        assert_eq!(group.members(), &ids);
        assert_eq!(
            group.labels,
            [Some("Owned choice".to_owned()), Some(String::new())]
        );
        let mut unlabeled = RadioGroup::new(&ids);
        assert_eq!(unlabeled.labels, [None, None]);
        let mut empty_label = RadioGroup::with_labeled_options(RadioGroupId(4), &[(ids[0], "")]);
        let theme = Theme::default();
        let mut tree = WidgetTree::new();
        let mut text = FontManagerTextEngine::new();
        let mut cx = LayoutContext::new(&mut tree, &mut text, &theme);
        let size = group.layout(&mut cx, Constraints::unbounded(), &[]).size;
        let no_label = unlabeled
            .layout(&mut cx, Constraints::unbounded(), &[])
            .size;
        let empty = empty_label
            .layout(&mut cx, Constraints::unbounded(), &[])
            .size;
        let indicator = theme.geometry.checkbox.size;
        assert!(size.width.is_finite() && size.width > no_label.width);
        assert_eq!(size.height, indicator * 2.0 + OPTION_GAP);
        assert_eq!(group.member_height, indicator + OPTION_GAP);
        assert_eq!(no_label.width, indicator);
        assert_eq!(empty.width, indicator + theme.geometry.checkbox.label_gap);
        assert_eq!(
            group.hit_test_member(
                indicator + OPTION_GAP,
                RectF::new(0.0, 0.0, size.width, size.height)
            ),
            Some(ids[1])
        );

        let changes = Rc::new(Cell::new(0));
        let observed = changes.clone();
        group.set_on_selection_changed(move |_, _| observed.set(observed.get() + 1));
        let mut binder = FormBinder::new();
        group.set_binding("choice", binder.writer());
        group.on_semantic_event(RadioGroupEvent::Select(ids[1]));
        group.on_semantic_event(RadioGroupEvent::FocusGain(ids[0]));
        let mut app = AppContext::new(theme.clone());
        let mut screens = ScreenStack::new();
        let mut modals = ModalStack::new();
        let screen = ScreenContext {
            app: &mut app,
            screens: &mut screens,
            modals: &mut modals,
            tree: None,
        };
        binder.bind(&screen, |binding| {
            assert_eq!(binding.selection("choice").take(), Some(Some(ids[1].0)))
        });
        let snapshot = group.state().clone();
        let nodes = radio_paint(&Timeline::new(), &theme, |cx| {
            group.paint(cx, RectF::new(0.0, 0.0, size.width, size.height), &[])
        });
        assert_eq!(group.state(), &snapshot);
        assert_eq!(changes.get(), 1);
        binder.bind(&screen, |binding| {
            assert_eq!(binding.selection("choice").take(), None)
        });
        let labels: Vec<_> = nodes
            .iter()
            .filter_map(|node| match node {
                crate::core::scene::SceneNode::Text(text) => Some(text.text.as_str()),
                _ => None,
            })
            .collect();
        assert!(labels.contains(&"Owned choice"));
        let focus = nodes
            .iter()
            .find_map(|node| match node {
                crate::core::scene::SceneNode::BorderRect(border)
                    if border.z_index == crate::core::paint::LAYER_FOCUS =>
                {
                    Some(border)
                }
                _ => None,
            })
            .unwrap();
        assert_eq!(
            focus.border_color.a, 1.0,
            "member fallback remains fully opaque independently of group progress"
        );
    }
}
