//! Ordinary radio group input, selection emission and owned row presentation.
//!
//! SPEC-HAL-130 owns semantic state and reduction; SPEC-HAL-208 owns integrated
//! labels. Members are values painted by this group, not embedded child widgets.

use crate::{
    core::{
        event::{Event, EventPhase, KeyCode, KeyEvent, PointerButton, PointerEvent, PointerEventKind, PointerType},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    model::form_binder::{BindingKey, ChangeWriter},
    utils::id::WidgetInternalId,
    widgets::{
        radio_button::{paint_radio_button, project_radio_button},
        radio_group::{RadioGroupEvent, RadioGroupState, RadioId, reduce_radio_group},
    },
};

const OPTION_GAP: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct RadioRowLayout {
    /// Member origin from the group's leading edge.
    left: f32,

    /// Row origin below the group's top edge, in logical units.
    top: f32,

    /// Measured row height, in logical units.
    height: f32,

    /// Indicator, gap and optional label width used by paint and member hit testing.
    content_width: f32,
}

/// Caller-supplied group value included in selection callbacks.
///
/// This value is not generated or validated and is distinct from widget identity.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct RadioGroupId(
    /// Application-chosen group value used to identify callback output.
    pub u32,
);

// ============================================================================
// RadioGroup Widget (SPEC-HAL-130 + SPEC-HAL-208)
// ============================================================================

/// Single selection owner for ordered radio member values and owned row labels.
///
/// Rows are painted and hit-tested by this widget; there are no embedded
/// `RadioButton` children. Semantic events pass through [`reduce_radio_group`],
/// with synchronous callback and optional FormBinder output only for a selected
/// value delta. Member IDs are copied as supplied, without uniqueness validation.
///
/// The default is an empty enabled group with group value zero and fresh widget
/// identity. Group-local member focus is separate from framework domain focus and
/// capture; disabling clears only the local transient presentation.
pub struct RadioGroup {
    /// Per-widget identity, separate from the caller-supplied group value.
    internal_id: WidgetInternalId,

    /// Stored group value included in selection callbacks.
    group_id: RadioGroupId,

    /// Group-owned persistent selection and local transient member state.
    state: RadioGroupState,

    /// Copied member values in display and internal navigation order.
    members: Vec<RadioId>,

    /// Per-row owned labels; `None` is absent, while `Some("")` is present and empty.
    labels: Vec<Option<String>>,

    /// Layout-owned member geometry, read by paint and pointer input.
    rows: Vec<RadioRowLayout>,

    /// Horizontal member runs; the existing vertical arrangement is the default.
    horizontal: bool,

    /// Pointer presentation only; never a reducer or keyboard-focus target.
    hovered: Option<RadioId>,

    /// Hover or enabled-state presentation change awaiting ordinary Update paint invalidation.
    paint_dirty: bool,

    /// SPEC-HAL-141: Layout-computed bounds for hit-testing.
    /// NOT authoritative geometry - WidgetNode owns that.
    /// Written: layout phase only. Read: event handlers.
    layout_bounds: Size,

    /// Selection-delta callback invoked synchronously before optional binding output.
    on_selection_changed: Option<Box<dyn FnMut(RadioGroupId, Option<RadioId>)>>,

    /// Interned binding key and existing ChangeWriter for selected-value output.
    binding: Option<(BindingKey, ChangeWriter)>,
}

impl RadioGroup {
    /// Copy the ordered member IDs into an unlabeled group with group value zero.
    ///
    /// Uses fresh widget identity and [`RadioGroupState::default`], without
    /// validating uniqueness or membership relationships.
    pub fn new(members: &[RadioId]) -> Self {
        Self::with_id(RadioGroupId(0), members)
    }

    /// Copy ordered member IDs into an unlabeled group with the supplied group value.
    ///
    /// Each row has an absent label. Widget identity is fresh, semantic state uses
    /// [`RadioGroupState::default`], and IDs are stored without validation.
    pub fn with_id(group_id: RadioGroupId, members: &[RadioId]) -> Self {
        Self {
            internal_id: WidgetInternalId::new(),
            group_id,
            state: RadioGroupState::default(),
            members: members.to_vec(),
            labels: vec![None; members.len()],
            rows: Vec::new(),
            horizontal: false,
            hovered: None,
            paint_dirty: false,
            layout_bounds: Size::zero(),
            on_selection_changed: None,
            binding: None,
        }
    }

    /// Copy ordered member values and own each supplied label under SPEC-HAL-208.
    ///
    /// Even empty text is a present label, unlike an unlabeled constructor's
    /// absent label. Uses the supplied group value, fresh widget identity and
    /// [`RadioGroupState::default`]; no uniqueness or membership lookup is added.
    pub fn with_labeled_options(group_id: RadioGroupId, options: &[(RadioId, &str)]) -> Self {
        let members: Vec<RadioId> = options.iter().map(|(id, _)| *id).collect();
        let labels = options.iter().map(|(_, label)| Some((*label).to_owned())).collect();

        Self {
            internal_id: WidgetInternalId::new(),
            group_id,
            state: RadioGroupState::default(),
            members,
            labels,
            rows: Vec::new(),
            horizontal: false,
            hovered: None,
            paint_dirty: false,
            layout_bounds: Size::zero(),
            on_selection_changed: None,
            binding: None,
        }
    }

    /// Arrange this one group's members horizontally in declaration order.
    ///
    /// HAL-130's horizontal extension preserves selection, membership and input
    /// ownership. Left/Right move member focus; explicit activation selects.
    /// Options keep their natural widths and density spacing without stretching.
    ///
    /// ```
    /// use halcyon::widgets::{radio_group::RadioId, radio_group_widget::{RadioGroup, RadioGroupId}};
    /// let mut direction = RadioGroup::with_labeled_options(
    ///     RadioGroupId(17), &[(RadioId(10), "Inbound"), (RadioId(30), "Outbound")],
    /// ).with_horizontal_layout();
    /// direction.set_selected(Some(RadioId(30)));
    /// assert_eq!(direction.members(), &[RadioId(10), RadioId(30)]);
    /// ```
    pub fn with_horizontal_layout(mut self) -> Self {
        self.horizontal = true;
        self
    }

    /// Return the stored caller-supplied group value used in callbacks.
    pub fn group_id(&self) -> RadioGroupId {
        self.group_id
    }

    /// Replace the selection callback and return this group for builder chaining.
    ///
    /// A selected-value delta from [`Self::on_semantic_event`] invokes it
    /// synchronously with the stored group value and new selection, before binding
    /// output. Focus, pressed state and equal selections do not invoke it.
    pub fn on_selection_changed<F>(mut self, callback: F) -> Self
    where
        F: FnMut(RadioGroupId, Option<RadioId>) + 'static,
    {
        self.on_selection_changed = Some(Box::new(callback));
        self
    }

    /// Replace the callback used for synchronous semantic selected-value deltas.
    ///
    /// Uses the same callback timing and payload as [`Self::on_selection_changed`].
    pub fn set_on_selection_changed<F>(&mut self, callback: F)
    where
        F: FnMut(RadioGroupId, Option<RadioId>) + 'static,
    {
        self.on_selection_changed = Some(Box::new(callback));
    }

    /// Borrow the current group-owned semantic state, including local member transients.
    pub fn state(&self) -> &RadioGroupState {
        &self.state
    }

    /// Borrow copied member values in their stored display and navigation order.
    pub fn members(&self) -> &[RadioId] {
        &self.members
    }

    /// Replace the optional selected-value binding using the existing change writer.
    ///
    /// Interns `key` with `writer`. Semantic selection deltas write `Option<u32>`
    /// after the callback; setting up the binding does not emit the current value.
    pub fn set_binding(&mut self, key: &str, writer: ChangeWriter) {
        let binding_key = writer.intern(key);
        self.binding = Some((binding_key, writer));
    }

    /// Reduce one semantic event, then publish an actual selected-value delta.
    ///
    /// Returns `Some(new_selected)` only when selection changes. Outer `None`
    /// can still accompany transient state changes. The reducer performs no
    /// membership validation and ignores every event when disabled.
    ///
    /// On a delta, the configured callback runs synchronously before the optional
    /// binding write. This method does not itself invalidate retained paint.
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

    /// Change the group's enabled state without changing selection or emitting output.
    ///
    /// Disabling clears local focused, active and hovered members (INV-G5/G6).
    /// Enabling does not restore them. An actual change queues ordinary Update
    /// paint invalidation even without hover; an equal request is a no-op.
    /// Framework domain focus and pointer capture remain with their existing owners.
    pub fn set_disabled(&mut self, disabled: bool) {
        if self.state.disabled == disabled {
            return;
        }

        self.state.disabled = disabled;

        // SPEC-HAL-130 INV-G5/G6: retire only local transients, preserving selection.
        if disabled {
            self.state.focused = None;
            self.state.active = None;
            self.set_hovered(None);
        }

        self.paint_dirty = true;
    }

    /// Return the current group-owned disabled flag.
    pub fn is_disabled(&self) -> bool {
        self.state.disabled
    }

    /// Return the persistent selected member value, or `None` for no selection.
    pub fn selected(&self) -> Option<RadioId> {
        self.state.selected
    }

    /// Assign selection silently for initialization, bypassing reducer and validation.
    ///
    /// Does not invoke the callback, write the binding or queue retained paint
    /// invalidation. It is not a runtime checked-projection operation.
    pub fn set_selected(&mut self, selected: Option<RadioId>) {
        self.state.selected = selected;
    }

    // ========================================================================
    // Stage 3: Input Mapping
    // ========================================================================

    /// Map a raw pointer or key event directly into semantic events using `rect`.
    ///
    /// Disabled groups return `false`. Mouse/pen primary Down focuses, selects and
    /// arms the hit member; Up cancels the active member. Key Down maps Up/Down to
    /// member focus, Space/Enter to activation and Escape to local cancellation.
    /// The return value reports whether this adapter handled the event.
    ///
    /// This inherent helper has no [`EventContext`]. Hover changes queue ordinary
    /// Update paint invalidation; managed routing, capture and framework keyboard
    /// qualification remain with the separate [`Widget`] input implementation.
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

    /// Use the same layout-owned row bounds for both pointer entry points.
    fn hit_test_member(&self, position: (f32, f32), rect: RectF) -> Option<RadioId> {
        let x = position.0 - rect.x;
        let y = position.1 - rect.y;
        let width = self.layout_bounds.width.min(rect.width);
        let height = self.layout_bounds.height.min(rect.height);

        if !(x >= 0.0 && y >= 0.0 && y < height) {
            return None;
        }

        self.rows.iter().enumerate().find_map(|(index, row)| {
            if self.horizontal {
                return (x >= row.left && x < (row.left + row.content_width).min(width) && y >= row.top && y < (row.top + row.height).min(height))
                    .then(|| self.members[index]);
            }

            // Preserve the preceding row's ownership of the inter-row gap.
            let bottom = self.rows.get(index + 1).map_or(row.top + row.height, |next| next.top);

            if x < row.content_width.min(width) && y >= row.top && y < bottom {
                self.members.get(index).copied()
            } else {
                None
            }
        })
    }

    fn set_hovered(&mut self, hovered: Option<RadioId>) -> bool {
        let hovered = if self.state.disabled { None } else { hovered };

        if self.hovered == hovered {
            return false;
        }

        self.hovered = hovered;

        true
    }

    /// Handle pointer events.
    fn handle_pointer(&mut self, event: &PointerEvent, rect: RectF) -> bool {
        if event.pointer_type == PointerType::Mouse && event.kind == PointerEventKind::Move {
            if self.set_hovered(self.hit_test_member(event.local_pos, rect)) {
                self.paint_dirty = true;
            }

            return false;
        }

        if !matches!(event.pointer_type, PointerType::Mouse | PointerType::Pen) || event.button != Some(PointerButton::Primary) {
            return false;
        }

        if event.kind == PointerEventKind::Up {
            if let Some(active) = self.state.active {
                self.on_semantic_event(RadioGroupEvent::Cancel(active));
            }

            return true;
        }

        let id = match self.hit_test_member(event.local_pos, rect) {
            Some(id) => id,
            None => return false,
        };

        match event.kind {
            PointerEventKind::Down | PointerEventKind::DoubleClick | PointerEventKind::TripleClick => {
                if self.state.active.is_some() {
                    return true;
                }

                self.on_semantic_event(RadioGroupEvent::FocusGain(id));
                self.on_semantic_event(RadioGroupEvent::Select(id));
                self.on_semantic_event(RadioGroupEvent::Press(id));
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
            KeyCode::Up if !self.horizontal => {
                if let Some(next) = self.prev_member() {
                    self.on_semantic_event(RadioGroupEvent::FocusGain(next));
                    true
                } else {
                    false
                }
            }
            KeyCode::Down if !self.horizontal => {
                if let Some(next) = self.next_member() {
                    self.on_semantic_event(RadioGroupEvent::FocusGain(next));
                    true
                } else {
                    false
                }
            }
            KeyCode::Left if self.horizontal => self.move_member_focus(false),
            KeyCode::Right if self.horizontal => self.move_member_focus(true),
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

    fn move_member_focus(&mut self, forward: bool) -> bool {
        let next = if forward { self.next_member() } else { self.prev_member() };
        if let Some(next) = next {
            self.on_semantic_event(RadioGroupEvent::FocusGain(next));
            true
        } else {
            false
        }
    }

    /// Get the previous member in the list. Returns None at the boundary
    /// so the framework can navigate away from the group.
    fn prev_member(&self) -> Option<RadioId> {
        if self.members.is_empty() {
            return None;
        }

        let current_index = self.state.focused.and_then(|f| self.members.iter().position(|&m| m == f)).unwrap_or(0);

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
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let indicator_size = cx.theme.geometry.checkbox.size;
        let label_gap = cx.theme.geometry.checkbox.label_gap;
        let font_size = cx.theme.typography.font_size;
        let font = cx.theme.ui_body(font_size);

        self.rows.clear();
        let mut max_content_w: f32 = 0.0;
        let mut total_height = 0.0;
        let mut total_width = 0.0;
        let mut max_height: f32 = 0.0;

        for label in &self.labels {
            let (content_width, row_height) = if let Some(label) = label.as_ref().filter(|label| !self.horizontal || !label.is_empty()) {
                let run = font.shape(cx.text_engine, label);
                let line_height = font.run_metrics(cx.text_engine, &run, None).expect("radio group caption metrics").line_height;
                (indicator_size + label_gap + run.width, indicator_size.max(run.height).max(line_height))
            } else {
                (indicator_size, indicator_size)
            };

            if !self.rows.is_empty() {
                total_height += OPTION_GAP;
                total_width += cx.theme.spacing.m;
            }

            self.rows.push(RadioRowLayout {
                left: if self.horizontal { total_width } else { 0.0 },
                top: total_height,
                height: row_height,
                content_width,
            });
            total_height += row_height;
            max_content_w = max_content_w.max(content_width);
            total_width += content_width;
            max_height = max_height.max(row_height);
        }

        let height = (if self.horizontal { max_height } else { total_height }).clamp(constraints.min_height, constraints.max_height);

        // Flex measures non-growing row children with an unbounded main axis.
        // Returning that unbounded width leaves a painted label with a zero-sized
        // hit-test rect after Flex normalizes the measurement. The labeled group
        // has a finite natural width; each row retains its own content target.
        let width = (if self.horizontal { total_width } else { max_content_w }).clamp(constraints.min_width, constraints.max_width);
        if self.horizontal {
            for row in &mut self.rows {
                row.top = ((height - row.height) * 0.5).max(0.0);
            }
        }

        // Cache bounds for hit-testing
        self.layout_bounds = Size::new(width, height);

        LayoutResult::fit(self.layout_bounds)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Project member values without allocating widget identity or lifecycle.
        for ((&id, label), row) in self.members.iter().zip(&self.labels).zip(&self.rows) {
            let button_rect = RectF::new(rect.x + row.left, rect.y + row.top, row.content_width, row.height);
            if self.horizontal {
                let Some(clip) = button_rect.intersection(&rect).filter(|clip| clip.width > 0.0 && clip.height > 0.0) else {
                    continue;
                };
                cx.scene.begin_clip(clip, None);
            }
            paint_radio_button(
                cx,
                button_rect,
                label.as_deref(),
                &project_radio_button(id, &self.state),
                if self.hovered == Some(id) && !self.state.disabled { 1.0 } else { 0.0 },
                0.0,
            );
            if self.horizontal {
                cx.scene.end_clip();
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
                if pe.pointer_type == PointerType::Mouse && pe.kind == PointerEventKind::Move {
                    let hovered = self.hit_test_member(pe.local_pos, RectF::new(0.0, 0.0, self.layout_bounds.width, self.layout_bounds.height));

                    if self.set_hovered(hovered) {
                        cx.invalidate_paint();
                    }

                    return false;
                }

                if !matches!(pe.pointer_type, PointerType::Mouse | PointerType::Pen) || pe.button != Some(PointerButton::Primary) {
                    return false;
                }

                if pe.kind == PointerEventKind::Up {
                    if let Some(active) = self.state.active {
                        self.on_semantic_event(RadioGroupEvent::Cancel(active));
                    }

                    return true;
                }

                let id = match self.hit_test_member(pe.local_pos, RectF::new(0.0, 0.0, self.layout_bounds.width, self.layout_bounds.height)) {
                    Some(id) => id,
                    None => return false,
                };

                match pe.kind {
                    PointerEventKind::Down | PointerEventKind::DoubleClick | PointerEventKind::TripleClick => {
                        if self.state.active.is_some() || cx.has_pointer_capture() {
                            return true;
                        }

                        self.on_semantic_event(RadioGroupEvent::FocusGain(id));
                        self.on_semantic_event(RadioGroupEvent::Select(id));
                        self.on_semantic_event(RadioGroupEvent::Press(id));
                        cx.capture_pointer(PointerButton::Primary);
                        true
                    }
                    _ => false,
                }
            }
            Event::Key(ke) if ke.is_down => match ke.key_code {
                KeyCode::Up if !self.horizontal => {
                    if let Some(next) = self.prev_member() {
                        self.on_semantic_event(RadioGroupEvent::FocusGain(next));
                        cx.request_continuous_frames();
                        true
                    } else {
                        false
                    }
                }
                KeyCode::Down if !self.horizontal => {
                    if let Some(next) = self.next_member() {
                        self.on_semantic_event(RadioGroupEvent::FocusGain(next));
                        cx.request_continuous_frames();
                        true
                    } else {
                        false
                    }
                }
                KeyCode::Left | KeyCode::Right if self.horizontal => {
                    let moved = self.move_member_focus(ke.key_code == KeyCode::Right);
                    if moved {
                        cx.invalidate_paint();
                    }
                    moved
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
        _pointer_id: crate::core::event::PointerId,
        _reason: crate::core::event::CancellationReason,
    ) {
        if let Some(active) = self.state.active {
            self.on_semantic_event(RadioGroupEvent::Cancel(active));
        }
    }

    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        if self.set_hovered(None) {
            cx.invalidate_paint();
        }
    }

    fn focusable(&self) -> bool {
        !self.state.disabled && !self.members.is_empty()
    }

    fn on_focus(&mut self, cx: &mut EventContext) {
        // Directional entry follows declaration order on the group's axis.
        // Orthogonal and nondirectional entry retain selected-or-first.
        use crate::core::event::Direction;
        let target = match (self.horizontal, cx.focus_entry_direction()) {
            (false, Some(Direction::Up)) | (true, Some(Direction::Left)) => self.members.last().copied(),
            (false, Some(Direction::Down)) | (true, Some(Direction::Right)) => self.members.first().copied(),
            _ => self.state.selected.or_else(|| self.members.first().copied()),
        };

        if let Some(id) = target {
            self.on_semantic_event(RadioGroupEvent::FocusGain(id));
        }
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        // When group loses focus, clear internal focus
        if let Some(focused) = self.state.focused {
            self.on_semantic_event(RadioGroupEvent::FocusLoss(focused));
        }
    }

    fn update(&mut self, _dt: f32, cx: &mut UpdateContext) {
        if std::mem::take(&mut self.paint_dirty) {
            cx.invalidate_paint();
        }
    }

    fn needs_update(&self) -> bool {
        self.paint_dirty
    }

    fn on_mount(&mut self) {
        self.hovered = None;
        self.paint_dirty = false;
    }

    fn on_unmount(&mut self) {
        self.hovered = None;
        self.paint_dirty = false;
    }

    fn accepts_keyboard_activation(&self) -> bool {
        !self.state.disabled && !self.members.is_empty()
    }

    fn touch_target(&self, hit: crate::core::event::TouchHit) -> Option<crate::core::event::TouchTarget> {
        if self.state.disabled {
            return None;
        }
        self.hit_test_member((hit.local_position.x, hit.local_position.y), RectF::new(0.0, 0.0, self.layout_bounds.width, self.layout_bounds.height))
            .map(|id| crate::core::event::TouchTarget::Item(u64::from(id.0)))
    }

    fn on_touch_tap(&mut self, cx: &mut EventContext, tap: crate::core::event::TouchTap) -> bool {
        let crate::core::event::TouchTarget::Item(member) = tap.target else {
            return false;
        };

        let id = RadioId(member as u32);
        self.on_semantic_event(RadioGroupEvent::FocusGain(id));
        self.on_semantic_event(RadioGroupEvent::Activate(id));
        cx.invalidate_paint();
        true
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
    use crate::{
        core::{
            animation::Timeline,
            text_engine::{TextEngine, compute_control_text_baseline_y},
            theme::Theme,
            widget_tree::WidgetTree,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::radio_button::tests::{radio_event, radio_paint},
    };

    #[test]
    fn radio_group_owns_labels_and_preserves_measurement_stride_and_emission() {
        use crate::{
            core::app::{AppContext, ModalStack, ScreenContext, ScreenStack},
            model::form_binder::FormBinder,
        };
        use std::{cell::Cell, rc::Rc};

        let ids = [RadioId(3), RadioId(1)];
        let mut owned = String::from("Owned choice");
        let mut group = RadioGroup::with_labeled_options(RadioGroupId(4), &[(ids[0], &owned), (ids[1], "")]);
        owned.clear();
        assert_eq!(group.members(), &ids);
        assert_eq!(group.labels, [Some("Owned choice".to_owned()), Some(String::new())]);
        let mut unlabeled = RadioGroup::new(&ids);
        assert_eq!(unlabeled.labels, [None, None]);
        let mut empty_label = RadioGroup::with_labeled_options(RadioGroupId(4), &[(ids[0], "")]);
        let theme = Theme::default();
        let mut tree = WidgetTree::new();
        let mut text = FontManagerTextEngine::new();
        let font_size = theme.typography.font_size;
        let font = theme.ui_body(font_size);
        let first_run = font.shape(&mut text, "Owned choice");
        let empty_run = font.shape(&mut text, "");
        let first_metrics = font.run_metrics(&mut text, &first_run, None).unwrap();
        let empty_metrics = font.run_metrics(&mut text, &empty_run, None).unwrap();
        let first_height = theme.geometry.checkbox.size.max(first_run.height).max(first_metrics.line_height);
        let empty_height = theme.geometry.checkbox.size.max(empty_run.height).max(empty_metrics.line_height);
        let mut cx = LayoutContext::new(&mut tree, &mut text, &theme);
        let size = group.layout(&mut cx, Constraints::unbounded(), &[]).size;
        let no_label = unlabeled.layout(&mut cx, Constraints::unbounded(), &[]).size;
        let empty = empty_label.layout(&mut cx, Constraints::unbounded(), &[]).size;
        let indicator = theme.geometry.checkbox.size;
        assert!(size.width.is_finite() && size.width > no_label.width);
        assert_eq!(size.height, first_height + OPTION_GAP + empty_height);
        assert_eq!(group.rows[0].top, 0.0);
        assert_eq!(group.rows[0].height, first_height);
        assert_eq!(group.rows[1].top, first_height + OPTION_GAP);
        assert_eq!(group.rows[1].height, empty_height);
        assert_eq!(no_label.width, indicator);
        assert_eq!(no_label.height, indicator * 2.0 + OPTION_GAP);
        assert_eq!(empty.width, indicator + theme.geometry.checkbox.label_gap);
        assert_eq!(empty.height, empty_height);
        assert_eq!(group.hit_test_member((0.0, first_height + OPTION_GAP), RectF::new(0.0, 0.0, size.width, size.height)), Some(ids[1]));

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
        let screen = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
        binder.bind(&screen, |binding| assert_eq!(binding.selection("choice").take(), Some(Some(ids[1].0))));
        let snapshot = group.state().clone();
        let nodes = radio_paint(&Timeline::new(), &theme, |cx| group.paint(cx, RectF::new(0.0, 0.0, size.width, size.height), &[]));
        assert_eq!(group.state(), &snapshot);
        assert_eq!(changes.get(), 1);
        binder.bind(&screen, |binding| assert_eq!(binding.selection("choice").take(), None));
        let labels: Vec<_> = nodes
            .iter()
            .filter_map(|node| match node {
                crate::core::scene::SceneNode::Text(text) => Some(text.text.as_str()),
                _ => None,
            })
            .collect();
        assert!(labels.contains(&"Owned choice"));
        assert!(
            !nodes.iter().any(|node| matches!(
                node,
                crate::core::scene::SceneNode::BorderRect(border)
                    if border.z_index == crate::core::paint::LAYER_FOCUS
            )),
            "projected member focus requires a current framework owner"
        );
    }

    #[test]
    fn radio_group_horizontal_keeps_natural_runs_gaps_and_routed_selection() {
        use crate::{
            core::{
                app::RetainedSceneTestHarness,
                event::{FusedInputEvent, InteractionDomains, Modifiers, PhysicalKeyCode, WindowId},
                event_router::EventRouter,
            },
            runtime::binding_registry::BindingRegistry,
            widgets::flex::Flex,
        };
        use std::{cell::Cell, rc::Rc};

        for theme in [Theme::dark(), Theme::light()] {
            let changed = Rc::new(Cell::new(0));
            let observed = changed.clone();
            let mut group = RadioGroup::with_labeled_options(RadioGroupId(17), &[(RadioId(40), ""), (RadioId(7), "Local"), (RadioId(91), "Remote")])
                .with_horizontal_layout()
                .on_selection_changed(move |group, _| {
                    assert_eq!(group, RadioGroupId(17));
                    observed.set(observed.get() + 1);
                });
            group.set_selected(Some(RadioId(7)));
            let mut text = FontManagerTextEngine::new();
            let mut tree = WidgetTree::new();
            let natural = group
                .layout(&mut LayoutContext::new(&mut tree, &mut text, &theme), Constraints::unbounded(), &[])
                .size;
            assert_eq!(group.rows[0].content_width, theme.geometry.checkbox.size);
            assert!(natural.width.is_finite() && natural.height < 30.0);
            let first_end = group.rows[0].content_width;
            let second_start = group.rows[1].left;
            assert_eq!(second_start - first_end, theme.spacing.m);
            assert_eq!(
                group.hit_test_member(
                    (31.0 + first_end + theme.spacing.m / 2.0, 47.0 + natural.height / 2.0),
                    RectF::new(31.0, 47.0, natural.width, natural.height)
                ),
                None
            );
            assert_eq!(
                group.hit_test_member((31.0 + second_start + 1.0, 47.0 + natural.height / 2.0), RectF::new(31.0, 47.0, natural.width, natural.height)),
                Some(RadioId(7))
            );

            let narrow = group
                .layout(&mut LayoutContext::new(&mut tree, &mut text, &theme), Constraints::tight(Size::new(first_end + 1.0, 26.0)), &[])
                .size;
            assert_eq!(narrow.width, first_end + 1.0);
            assert_eq!(group.hit_test_member((second_start, 13.0), RectF::new(0.0, 0.0, narrow.width, narrow.height)), None);
            let root = tree.create_root(Box::new(Flex::column()), None, 0);
            let node = tree.add_child(root, Box::new(group), None, 0);
            let identity = tree.widget_id_for_node(node).unwrap();
            let mut domains = InteractionDomains::new();
            let mut router = EventRouter::new();
            let mut bindings = BindingRegistry::new();
            let icons = crate::core::icons::builtin_registry();
            let mut harness = RetainedSceneTestHarness::new();
            harness.frame_with_appearance(&mut tree, root, Constraints::tight(Size::new(360.0, 100.0)), &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
            router.request_focus_for_widget(&mut tree, identity, domains.primary_state_mut());
            for key_code in [KeyCode::Right, KeyCode::Enter] {
                for is_down in [true, false] {
                    let event = if is_down {
                        FusedInputEvent::KeyDown {
                            window_id: WindowId::PRIMARY,
                            time: web_time::Instant::now(),
                            key_code,
                            physical_key: PhysicalKeyCode::Unknown,
                            reservation: None,
                            modifiers: Modifiers::default(),
                            repeat: false,
                        }
                    } else {
                        FusedInputEvent::KeyUp {
                            window_id: WindowId::PRIMARY,
                            time: web_time::Instant::now(),
                            key_code,
                            physical_key: PhysicalKeyCode::Unknown,
                            reservation: None,
                            modifiers: Modifiers::default(),
                        }
                    };
                    router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
                }

                let radio = tree.node(node).unwrap().widget().as_any().downcast_ref::<RadioGroup>().unwrap();
                assert_eq!(radio.state().focused, Some(RadioId(91)));
                assert_eq!(radio.selected(), Some(if key_code == KeyCode::Right { RadioId(7) } else { RadioId(91) }));
                assert_eq!(changed.get(), usize::from(key_code == KeyCode::Enter));
            }

            let rect = tree.get_absolute_paint_rect(node).unwrap();
            let first = crate::core::math::Point::new(rect.x + 2.0, rect.center().y);
            for event in [
                FusedInputEvent::PointerDown {
                    window_id:   WindowId::PRIMARY,
                    time:        web_time::Instant::now(),
                    pos:         first,
                    device:      crate::core::event::PointerDevice::Mouse,
                    button:      PointerButton::Primary,
                    click_count: 1,
                },
                FusedInputEvent::PointerUp {
                    window_id: WindowId::PRIMARY,
                    time:      web_time::Instant::now(),
                    pos:       first,
                    device:    crate::core::event::PointerDevice::Mouse,
                    button:    PointerButton::Primary,
                },
            ] {
                router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
            }
            assert_eq!(changed.get(), 2);
            let second = crate::core::math::Point::new(rect.x + second_start + 2.0, rect.center().y);
            let mut fusion = crate::core::input_fusion::InputFusion::new();
            let mut now = web_time::Instant::now();
            crate::core::app::test_begin_frame_layout_tracking();
            harness.frame_with_gesture_sessions(
                &mut tree,
                root,
                Constraints::tight(Size::new(360.0, 100.0)),
                &theme,
                &mut text,
                &icons,
                &crate::core::app::FrameTime {
                    now,
                    dt: std::time::Duration::from_millis(16),
                    frame_index: 2,
                    reason: crate::core::app::FrameReason::Input,
                },
                None,
                &mut domains,
                WindowId::PRIMARY,
                &mut router,
                &mut fusion,
            );
            for phase in [crate::core::event::TouchPhase::Started, crate::core::event::TouchPhase::Ended] {
                now += std::time::Duration::from_millis(30);
                let state = domains.primary_state_mut();
                let mut events = Vec::new();
                fusion.process_raw_with_gesture_sessions(
                    crate::core::event::RawInputEvent::Touch {
                        window_id: WindowId::PRIMARY,
                        time: now,
                        contact_id: 31,
                        phase,
                        pos: second,
                    },
                    state.focus_manager.interaction_domain_id(),
                    &mut state.gesture_registry,
                    &tree,
                    None,
                    &mut events,
                );
                fusion.flush_with_gesture_sessions(&mut events);
                for event in events {
                    router.route_session_input_event(&mut tree, event, Some(root), &mut text, Some(harness.animation_context()), state, &mut bindings);
                }
            }
            let radio = tree.node(node).unwrap().widget().as_any().downcast_ref::<RadioGroup>().unwrap();
            assert_eq!(radio.selected(), Some(RadioId(7)));
            assert_eq!(changed.get(), 3);
        }
    }

    #[test]
    fn radio_group_rows_measure_and_paint_mixed_owned_labels() {
        use crate::core::{math::snap_to_physical, paint::LAYER_CONTENT, scene::SceneNode};

        let mut theme = Theme::default();
        theme.typography.font_size = 32.0;
        assert!(theme.ordinary_radio());

        let indicator = theme.geometry.checkbox.size;
        let label_gap = theme.geometry.checkbox.label_gap;
        let font_size = theme.typography.font_size;
        let long_label = "A longer owned radio label";
        let mut group = RadioGroup::new(&[RadioId(1), RadioId(2), RadioId(3)]);
        group.labels = vec![None, Some(String::new()), Some(long_label.to_owned())];
        let mut text = FontManagerTextEngine::new();
        let font = theme.ui_body(font_size);
        let empty_run = font.shape(&mut text, "");
        let long_run = font.shape(&mut text, long_label);
        let empty_metrics = font.run_metrics(&mut text, &empty_run, None).unwrap();
        let metrics = font.run_metrics(&mut text, &long_run, None).unwrap();
        let empty_width = empty_run.width;
        let long_width = long_run.width;
        let empty_height = indicator.max(empty_run.height).max(empty_metrics.line_height);
        let long_height = indicator.max(long_run.height).max(metrics.line_height);
        assert!(empty_height > indicator);
        let expected = vec![
            RadioRowLayout {
                left:          0.0,
                top:           0.0,
                height:        indicator,
                content_width: indicator,
            },
            RadioRowLayout {
                left:          0.0,
                top:           indicator + OPTION_GAP,
                height:        empty_height,
                content_width: indicator + label_gap + empty_width,
            },
            RadioRowLayout {
                left:          0.0,
                top:           indicator + OPTION_GAP + empty_height + OPTION_GAP,
                height:        long_height,
                content_width: indicator + label_gap + long_width,
            },
        ];
        let mut tree = WidgetTree::new();
        let size = group
            .layout(&mut LayoutContext::new(&mut tree, &mut text, &theme), Constraints::unbounded(), &[])
            .size;
        assert_eq!(group.rows, expected);
        assert_eq!(size, Size::new(expected[2].content_width, expected[2].top + long_height));
        group.set_selected(Some(RadioId(3)));
        group.on_focus(&mut radio_event(None));
        let semantic = group.state().clone();
        let identity = group.id();
        let origin = RectF::new(17.0, 29.0, size.width + 100.0, size.height);
        let nodes = radio_paint(&Timeline::new(), &theme, |cx| group.paint(cx, origin, &[]));
        assert_eq!(group.rows, expected);
        assert_eq!(group.state(), &semantic);
        assert_eq!(group.id(), identity);
        let circles: Vec<_> = nodes
            .iter()
            .filter_map(|node| match node {
                SceneNode::RoundedRect(circle) if circle.z_index == LAYER_CONTENT + 1 && circle.rect.width == indicator => Some(circle.rect),
                _ => None,
            })
            .collect();
        assert_eq!(circles.len(), 3);
        for (circle, row) in circles.iter().zip(&expected) {
            assert_eq!(*circle, RectF::new(origin.x, snap_to_physical(origin.y + row.top + (row.height - indicator) / 2.0, 1.0), indicator, indicator));
        }
        let label = nodes
            .iter()
            .find_map(|node| match node {
                SceneNode::Text(text) if text.text == long_label => Some(text),
                _ => None,
            })
            .unwrap();
        let baseline =
            origin.y + expected[2].top + compute_control_text_baseline_y(expected[2].height, metrics.ascent, metrics.descent, theme.typography.baseline_offset);
        assert_eq!(label.position.x, origin.x + indicator + label_gap);
        assert_eq!(label.position.y, baseline - metrics.ascent);
        let focus: Vec<_> = nodes
            .iter()
            .filter_map(|node| match node {
                SceneNode::BorderRect(border) if border.z_index == crate::core::paint::LAYER_FOCUS => Some(border.rect),
                _ => None,
            })
            .collect();
        assert!(focus.is_empty(), "projected member focus requires a current framework owner");

        let mut empty = RadioGroup::default();
        assert_eq!(
            empty
                .layout(&mut LayoutContext::new(&mut tree, &mut text, &theme), Constraints::unbounded(), &[],)
                .size,
            Size::zero()
        );
        assert!(empty.rows.is_empty());
    }

    #[test]
    fn radio_group_hover_coexists_with_routed_keyboard_and_pointer_driven_policy() {
        use crate::{
            core::{
                app::RetainedSceneTestHarness,
                event::{
                    FusedInputEvent, InteractionDomains, KeyboardAuthorityMode, Modifiers, PhysicalKeyCode, PointerButtonsState, PointerDevice, PointerId,
                    UiInteractionPolicy, WindowId,
                },
                event_router::EventRouter,
                layout::Alignment,
                math::Point,
                scene::SceneNode,
            },
            runtime::binding_registry::BindingRegistry,
            widgets::flex::Flex,
        };
        use std::{cell::Cell, rc::Rc, sync::Arc, time::Instant};

        for theme in [Theme::light(), Theme::dark()] {
            for policy in [UiInteractionPolicy::NavigationAndCapture, UiInteractionPolicy::PointerDriven] {
                let navigation = policy == UiInteractionPolicy::NavigationAndCapture;
                let changes = Rc::new(Cell::new(0));
                let observed = changes.clone();
                let mut group = RadioGroup::with_labeled_options(RadioGroupId(1), &[(RadioId(1), "Mouse"), (RadioId(2), "Keyboard"), (RadioId(3), "Selected")])
                    .on_selection_changed(move |_, _| observed.set(observed.get() + 1));
                group.set_selected(Some(RadioId(3)));
                let mut tree = WidgetTree::new();
                let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
                let group_node = tree.add_child(root, Box::new(group), None, 0);
                let group_id = tree.node(group_node).unwrap().id;
                let mut domains = InteractionDomains::with_ui_interaction_policy(policy);
                let mut router = EventRouter::new();
                let mut bindings = BindingRegistry::new();
                let mut text = FontManagerTextEngine::new();
                let icons = crate::core::icons::builtin_registry();
                let constraints = Constraints::tight(Size::new(400.0, 200.0));
                let mut harness = RetainedSceneTestHarness::new();
                harness.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
                let rect = tree.get_absolute_paint_rect(group_node).unwrap();
                let node = tree.node(group_node).unwrap();
                let group = node.widget.as_any().downcast_ref::<RadioGroup>().unwrap();
                let rows = group.rows.clone();
                let identity = (node.id, group.id(), node.layout_epoch);
                if navigation {
                    router.request_focus_for_widget(&mut tree, group_id, domains.primary_state_mut());
                }
                let time = Instant::now();
                for event in [
                    FusedInputEvent::PointerMove {
                        window_id: WindowId::PRIMARY,
                        time,
                        pos: Point::new(rect.x + 1.0, rect.y + rows[0].height / 2.0),
                        delta: (0.0, 0.0),
                        device: PointerDevice::Mouse,
                        buttons: PointerButtonsState {
                            primary:   false,
                            secondary: false,
                            auxiliary: false,
                        },
                    },
                    FusedInputEvent::KeyDown {
                        window_id: WindowId::PRIMARY,
                        time,
                        key_code: KeyCode::Up,
                        physical_key: PhysicalKeyCode::ArrowUp,
                        reservation: None,
                        modifiers: Modifiers::default(),
                        repeat: false,
                    },
                ] {
                    router.route_input_event(
                        &mut tree,
                        event,
                        Some(root),
                        &mut text,
                        Some(harness.animation_context()),
                        domains.primary_state_mut(),
                        &mut bindings,
                    );
                }
                let node = tree.node(group_node).unwrap();
                let group = node.widget.as_any().downcast_ref::<RadioGroup>().unwrap();
                assert_eq!(group.hovered, Some(RadioId(1)));
                assert_eq!(group.state().focused, navigation.then_some(RadioId(2)));
                assert_eq!(group.selected(), Some(RadioId(3)));
                assert_eq!(group.state().active, None);
                assert_eq!(changes.get(), 0);
                assert_eq!(domains.primary_state().focus_manager.focused(), navigation.then_some(group_id));
                assert_eq!(domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
                assert!(domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE).is_none());
                assert!(!node.dirty_layout);
                let frame = harness.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
                assert!(frame.scene_built);
                let fragment = harness.local_fragment(group_id).unwrap();
                let borders: Vec<_> = fragment
                    .iter()
                    .filter_map(|node| match node {
                        SceneNode::RoundedRect(circle)
                            if circle.z_index == crate::core::paint::LAYER_CONTENT + 1 && circle.rect.width == theme.geometry.checkbox.size =>
                        {
                            Some(circle.color)
                        }
                        _ => None,
                    })
                    .collect();
                let highlight = crate::core::scene::Color::from_hex(if theme.is_dark() { 0xc0c4c8 } else { 0x424242 });
                let resting = crate::core::scene::Color::from_hex(if theme.is_dark() { 0x7a7e82 } else { 0x777777 });
                assert_eq!(borders.len(), 3);
                for (actual, expected) in borders.iter().zip([highlight, resting, resting]) {
                    for (actual, expected) in [actual.r, actual.g, actual.b, actual.a]
                        .into_iter()
                        .zip([expected.r, expected.g, expected.b, expected.a])
                    {
                        assert!((actual - expected).abs() <= f32::EPSILON, "hover and keyboard border highlights differ: {actual} versus {expected}");
                    }
                }
                let cues: Vec<_> = fragment
                    .iter()
                    .filter_map(|node| match node {
                        SceneNode::BorderRect(border) if border.z_index == crate::core::paint::LAYER_FOCUS => Some(border.rect),
                        _ => None,
                    })
                    .collect();
                assert!(cues.is_empty(), "default radio options emit no enclosing rectangle");
                let focus = fragment
                    .iter()
                    .filter_map(|node| match node {
                        SceneNode::Clip(clip) => clip.children.iter().find_map(|node| match node {
                            SceneNode::BorderRect(outline) if outline.border_color == theme.control_focus_color(false).into() => Some(clip.rect),
                            _ => None,
                        }),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                assert_eq!(focus.len(), usize::from(navigation));
                if let Some(mark) = focus.first() {
                    assert!((mark.center().y - (rect.y + rows[1].top + rows[1].height * 0.5)).abs() <= 0.5);
                }
                let dots = fragment
                    .iter()
                    .filter_map(|node| match node {
                        SceneNode::GradientRect(dot) if dot.z_index == crate::core::paint::LAYER_CONTENT + 4 => Some(dot),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                assert_eq!(dots.len(), 1);
                let inset = theme.geometry.checkbox.checkmark_inset;
                let size = theme.geometry.checkbox.size;
                assert_eq!(
                    dots[0].rect,
                    RectF::new(rect.x + inset, rect.y + rows[2].top + (rows[2].height - size) * 0.5 + inset, size - 2.0 * inset, size - 2.0 * inset,)
                );
                assert_eq!(dots[0].gradient, theme.radio_dot(false));
                let node = tree.node(group_node).unwrap();
                assert_eq!((node.id, node.widget.id(), node.layout_epoch), identity);
                assert_eq!(tree.get_absolute_paint_rect(group_node).unwrap(), rect);
                let settled = harness.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
                assert!(!settled.scene_built);
                assert!(!settled.needs_next_frame);
                assert!(Arc::ptr_eq(&harness.local_fragment(group_id).unwrap(), &fragment));
            }
        }
    }

    #[test]
    fn radio_group_hover_routes_rows_and_invalidates_only_changed_retained_paint() {
        use crate::{
            core::{
                app::{AppContext, ModalStack, RetainedSceneTestHarness, ScreenContext, ScreenStack},
                event::{FusedInputEvent, InteractionDomains, KeyboardAuthorityMode, PointerButtonsState, PointerDevice, WindowId},
                event_router::EventRouter,
                layout::Alignment,
                math::Point,
                scene::SceneNode,
            },
            model::form_binder::FormBinder,
            runtime::binding_registry::BindingRegistry,
            widgets::{flex::Flex, label::Label},
        };
        use std::{cell::Cell, rc::Rc, sync::Arc, time::Instant};

        let mut theme = Theme::dark();
        theme.colors.controls.background = theme.colors.controls.background.lighten(0.1);
        let mut text = FontManagerTextEngine::new();
        let mut group = RadioGroup::with_labeled_options(RadioGroupId(1), &[(RadioId(1), "Short"), (RadioId(2), "A longer keyboard target")]);
        group.set_selected(Some(RadioId(2)));
        group.on_semantic_event(RadioGroupEvent::FocusGain(RadioId(2)));
        let semantic = group.state().clone();
        let changes = Rc::new(Cell::new(0));
        let observed = changes.clone();
        group.set_on_selection_changed(move |_, _| observed.set(observed.get() + 1));
        let mut binder = FormBinder::new();
        group.set_binding("choice", binder.writer());
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
        let group_node = tree.add_child(root, Box::new(group), None, 0);
        let sibling = tree.add_child(root, Box::new(Label::new("Unchanged sibling")), None, 0);
        let group_id = tree.node(group_node).unwrap().id;
        let root_id = tree.node(root).unwrap().id;
        let sibling_id = tree.node(sibling).unwrap().id;
        let mut domains = InteractionDomains::new();
        domains.primary_state_mut().focus_manager.set_focus(Some(group_id));
        let mut router = EventRouter::new();
        let mut bindings = BindingRegistry::new();
        let icons = crate::core::icons::builtin_registry();
        let constraints = Constraints::tight(Size::new(400.0, 200.0));
        let mut harness = RetainedSceneTestHarness::new();
        let initial = harness.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
        assert!(initial.scene_built);
        let node = tree.node(group_node).unwrap();
        let group = node.widget.as_any().downcast_ref::<RadioGroup>().unwrap();
        let rows = group.rows.clone();
        let geometry = (node.id, group.id(), tree.get_rect(group_node).unwrap(), node.layout_epoch);
        let origin = tree.get_absolute_paint_rect(group_node).unwrap();
        assert!(origin.width > rows[1].content_width);
        let baseline = harness.local_fragment(group_id).unwrap();
        let sibling_fragment = harness.local_fragment(sibling_id).unwrap();
        let root_fragment = harness.local_fragment(root_id).unwrap();
        let focus_count = baseline
            .iter()
            .filter(|node| matches!(node, SceneNode::BorderRect(border) if border.z_index == crate::core::paint::LAYER_FOCUS))
            .count();
        assert_eq!(focus_count, 0, "default radio options emit no enclosing rectangle");
        let mut previous = baseline.clone();
        let time = Instant::now();
        for (x, y, expected, changed) in [
            (1.0, rows[0].height / 2.0, Some(RadioId(1)), true),
            (rows[0].content_width - 1.0, rows[0].height / 2.0, Some(RadioId(1)), false),
            (1.0, rows[0].height + OPTION_GAP / 2.0, Some(RadioId(1)), false),
            (1.0, rows[1].top + rows[1].height / 2.0, Some(RadioId(2)), true),
            (rows[0].content_width + 1.0, rows[0].height / 2.0, None, true),
            (1.0, rows[0].height / 2.0, Some(RadioId(1)), true),
            (-1.0, -1.0, None, true),
            (1.0, rows[0].height / 2.0, Some(RadioId(1)), true),
        ] {
            router.route_input_event(
                &mut tree,
                FusedInputEvent::PointerMove {
                    window_id: WindowId::PRIMARY,
                    time,
                    pos: Point::new(origin.x + x, origin.y + y),
                    delta: (0.0, 0.0),
                    device: PointerDevice::Mouse,
                    buttons: PointerButtonsState {
                        primary:   false,
                        secondary: false,
                        auxiliary: false,
                    },
                },
                Some(root),
                &mut text,
                None,
                domains.primary_state_mut(),
                &mut bindings,
            );
            let node = tree.node(group_node).unwrap();
            let group = node.widget.as_any().downcast_ref::<RadioGroup>().unwrap();
            assert_eq!(group.hovered, expected);
            assert_eq!(group.state(), &semantic);
            assert_eq!(node.dirty_paint, changed);
            assert!(!node.dirty_layout);
            assert_eq!(tree.node(root).unwrap().dirty_composition, changed);
            assert_eq!(domains.primary_state().focus_manager.focused(), Some(group_id));
            assert_eq!(domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
            let frame = harness.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
            assert_eq!(frame.scene_built, changed);
            assert!(!frame.needs_next_frame);
            let fragment = harness.local_fragment(group_id).unwrap();
            if !changed {
                assert!(Arc::ptr_eq(&fragment, &previous));
                assert!(!frame.visual_changed);
            }
            let borders: Vec<_> = fragment
                .iter()
                .filter_map(|node| match node {
                    SceneNode::RoundedRect(circle) if circle.z_index == 2 && circle.rect.width == theme.geometry.checkbox.size => Some(circle.color),
                    _ => None,
                })
                .collect();
            assert_eq!(borders.len(), 2);
            assert_eq!(
                borders[0],
                crate::core::scene::Color::from(
                    theme
                        .colors
                        .borders
                        .default
                        .lerp(theme.colors.borders.focus, if expected == Some(RadioId(1)) { 1.0 } else { 0.0 })
                )
            );
            assert_eq!(borders[1], crate::core::scene::Color::from(theme.colors.borders.focus));
            assert_eq!(
                fragment
                    .iter()
                    .filter(|node| matches!(node, SceneNode::BorderRect(border) if border.z_index == crate::core::paint::LAYER_FOCUS))
                    .count(),
                focus_count,
                "hover must not add a keyboard-focus cue"
            );
            assert_eq!(
                fragment
                    .iter()
                    .filter(|node| matches!(node, SceneNode::RoundedRect(dot) if dot.z_index == 4))
                    .count(),
                1
            );
            assert!(Arc::ptr_eq(&harness.local_fragment(sibling_id).unwrap(), &sibling_fragment));
            assert!(Arc::ptr_eq(&harness.local_fragment(root_id).unwrap(), &root_fragment));
            let node = tree.node(group_node).unwrap();
            assert_eq!((node.id, node.widget.id(), tree.get_rect(group_node).unwrap(), node.layout_epoch), geometry);
            assert_eq!(node.widget.as_any().downcast_ref::<RadioGroup>().unwrap().state(), &semantic);
            previous = fragment;
        }

        // Disable clears local transients immediately; ordinary Update republishes retained paint.
        let group = tree.node_mut(group_node).unwrap().widget.as_any_mut().downcast_mut::<RadioGroup>().unwrap();
        group.set_disabled(true);
        assert_eq!(group.hovered, None);
        assert!(group.needs_update());
        let disabled = harness.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
        assert!(disabled.scene_built);
        assert!(!disabled.needs_next_frame);
        assert!(!tree.node(group_node).unwrap().widget.needs_update());
        let disabled_fragment = harness.local_fragment(group_id).unwrap();
        let borders: Vec<_> = disabled_fragment
            .iter()
            .filter_map(|node| match node {
                SceneNode::RoundedRect(circle) if circle.z_index == 2 && circle.rect.width == theme.geometry.checkbox.size => Some(circle.color),
                _ => None,
            })
            .collect();
        assert_eq!(borders, vec![crate::core::scene::Color::from(theme.colors.borders.default); 2]);
        let disabled_labels: Vec<_> = disabled_fragment
            .iter()
            .filter_map(|node| match node {
                SceneNode::Text(label) => Some(label.color),
                _ => None,
            })
            .collect();
        assert_eq!(disabled_labels, vec![crate::core::scene::Color::from(theme.disabled_control_ink()); 2]);

        router.route_input_event(
            &mut tree,
            FusedInputEvent::PointerMove {
                window_id: WindowId::PRIMARY,
                time,
                pos: Point::new(origin.x + 1.0, origin.y + rows[1].top + 1.0),
                delta: (0.0, 0.0),
                device: PointerDevice::Mouse,
                buttons: PointerButtonsState {
                    primary:   false,
                    secondary: false,
                    auxiliary: false,
                },
            },
            Some(root),
            &mut text,
            None,
            domains.primary_state_mut(),
            &mut bindings,
        );
        let stable = harness.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
        assert!(!stable.scene_built);
        assert!(Arc::ptr_eq(&harness.local_fragment(group_id).unwrap(), &disabled_fragment));
        let group = tree.node(group_node).unwrap().widget.as_any().downcast_ref::<RadioGroup>().unwrap();
        assert_eq!(group.hovered, None);
        let mut disabled_semantic = semantic;
        disabled_semantic.disabled = true;
        disabled_semantic.focused = None;
        disabled_semantic.active = None;
        assert_eq!(group.state(), &disabled_semantic);
        assert_eq!(domains.primary_state().focus_manager.focused(), Some(group_id));
        assert_eq!(changes.get(), 0);

        // Enabling without hover must replace the disabled label presentation once.
        let group = tree.node_mut(group_node).unwrap().widget.as_any_mut().downcast_mut::<RadioGroup>().unwrap();
        group.set_disabled(false);
        assert!(group.needs_update());
        assert_eq!(group.hovered, None);
        let mut enabled_semantic = disabled_semantic.clone();
        enabled_semantic.disabled = false;
        assert_eq!(group.state(), &enabled_semantic);

        let enabled = harness.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
        assert!(enabled.scene_built);
        assert!(enabled.visual_changed);
        assert!(!enabled.needs_next_frame);
        assert!(!tree.node(group_node).unwrap().widget.needs_update());
        let enabled_fragment = harness.local_fragment(group_id).unwrap();
        assert!(!Arc::ptr_eq(&enabled_fragment, &disabled_fragment));
        let enabled_labels: Vec<_> = enabled_fragment
            .iter()
            .filter_map(|node| match node {
                SceneNode::Text(label) => Some(label.color),
                _ => None,
            })
            .collect();
        assert_eq!(enabled_labels, vec![crate::core::scene::Color::from(theme.field_caption_color(false)); 2]);
        assert!(Arc::ptr_eq(&harness.local_fragment(sibling_id).unwrap(), &sibling_fragment));
        assert!(Arc::ptr_eq(&harness.local_fragment(root_id).unwrap(), &root_fragment));
        let node = tree.node(group_node).unwrap();
        assert!(!node.dirty_layout);
        assert_eq!((node.id, node.widget.id(), tree.get_rect(group_node).unwrap(), node.layout_epoch), geometry);
        assert_eq!(tree.get_absolute_paint_rect(group_node).unwrap(), origin);
        assert_eq!(node.widget.as_any().downcast_ref::<RadioGroup>().unwrap().state(), &enabled_semantic);
        assert_eq!(domains.primary_state().focus_manager.focused(), Some(group_id));
        assert_eq!(changes.get(), 0);

        // An equal enabled request leaves the settled retained fragments reusable.
        let group = tree.node_mut(group_node).unwrap().widget.as_any_mut().downcast_mut::<RadioGroup>().unwrap();
        group.set_disabled(false);
        assert!(!group.needs_update());
        assert_eq!(group.state(), &enabled_semantic);
        let quiet = harness.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
        assert!(!quiet.scene_built);
        assert!(!quiet.visual_changed);
        assert!(!quiet.needs_next_frame);
        assert!(Arc::ptr_eq(&harness.local_fragment(group_id).unwrap(), &enabled_fragment));
        assert!(Arc::ptr_eq(&harness.local_fragment(sibling_id).unwrap(), &sibling_fragment));
        assert!(Arc::ptr_eq(&harness.local_fragment(root_id).unwrap(), &root_fragment));
        assert_eq!(changes.get(), 0);

        let mut app = AppContext::new(theme);
        let mut screens = ScreenStack::new();
        let mut modals = ModalStack::new();
        binder.bind(&ScreenContext::new(&mut app, &mut screens, &mut modals, None), |binding| assert_eq!(binding.selection("choice").take(), None));
    }
}
