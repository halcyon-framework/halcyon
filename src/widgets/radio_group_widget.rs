// RFC-HAL-130/131 Stage 2: RadioGroup Widget Shell + Member Wiring
// Owns RadioGroupState, wires RadioButton members to the reducer.

use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::widgets::radio_button::RadioButton;
use crate::widgets::radio_group::{RadioGroupEvent, RadioGroupState, RadioId, reduce_radio_group};

// ============================================================================
// RadioGroup Widget (RFC-HAL-130/131 Stage 2)
// ============================================================================

/// RadioGroup widget shell.
///
/// Owns the RadioGroupState and a list of member IDs.
/// RadioButtons are pure projections — they never own state.
/// All semantic events are dispatched to `reduce_radio_group`.
pub struct RadioGroup {
    internal_id: WidgetInternalId,
    state: RadioGroupState,
    members: Vec<RadioId>,
    buttons: Vec<RadioButton>,
}

impl RadioGroup {
    /// Create a new RadioGroup with the given member IDs.
    pub fn new(members: &[RadioId]) -> Self {
        let buttons = members.iter().map(|&id| RadioButton::new(id)).collect();
        Self {
            internal_id: WidgetInternalId::new(),
            state: RadioGroupState::default(),
            members: members.to_vec(),
            buttons,
        }
    }

    /// Get immutable reference to the group state.
    pub fn state(&self) -> &RadioGroupState {
        &self.state
    }

    /// Get the list of member IDs.
    pub fn members(&self) -> &[RadioId] {
        &self.members
    }

    /// Process a semantic event through the reducer.
    ///
    /// Returns `Some(new_selected)` only when `selected` actually changes.
    /// Returns `None` otherwise.
    pub fn on_semantic_event(&mut self, event: RadioGroupEvent) -> Option<Option<RadioId>> {
        reduce_radio_group(&mut self.state, event)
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
}

impl Default for RadioGroup {
    fn default() -> Self {
        Self::new(&[])
    }
}

impl WidgetDowncast for RadioGroup {
    fn as_any(&self) -> &dyn std::any::Any {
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
        // Vertical stack: height = sum of member heights
        let member_height = cx.theme.geometry.checkbox.size;
        let total_height = member_height * (self.members.len() as f32);
        let height = total_height.clamp(constraints.min_height, constraints.max_height);
        let width = constraints.max_width;
        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Paint each RadioButton using shared group state
        let member_height = cx.theme.geometry.checkbox.size;

        for (i, button) in self.buttons.iter().enumerate() {
            let y = rect.y + (i as f32) * member_height;
            let button_rect = RectF::new(rect.x, y, rect.width, member_height);
            button.paint_with_group(cx, button_rect, &self.state);
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.internal_id
    }

    fn hit_testable(&self) -> bool {
        true
    }
}
