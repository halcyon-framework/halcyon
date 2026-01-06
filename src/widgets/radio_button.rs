// RFC-HAL-131 Stage 1: RadioButton Projection Widget
// Pure stateless view over RadioGroupState. No behavior, no input, no reducer logic.

use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::widgets::radio_group::{RadioGroupState, RadioId};

// ============================================================================
// Projected State (RFC-HAL-131 Stage 1)
// ============================================================================

/// Projected state for a single RadioButton member.
///
/// This is a pure derivation from RadioGroupState — no persistent storage.
#[derive(Clone, Debug, PartialEq)]
pub struct RadioButtonState {
    pub checked: bool,
    pub focused: bool,
    pub active: bool,
    pub disabled: bool,
}

// ============================================================================
// RadioButton Widget (RFC-HAL-131 Stage 1)
// ============================================================================

/// RadioButton projection widget.
///
/// Stores ONLY the member ID. All semantic state is projected from RadioGroupState.
/// This widget is a pure, stateless view — it never owns checked/focused/active/disabled.
pub struct RadioButton {
    internal_id: WidgetInternalId,
    id: RadioId,
}

impl RadioButton {
    /// Create a new RadioButton with the given member ID.
    pub fn new(id: RadioId) -> Self {
        Self {
            internal_id: WidgetInternalId::new(),
            id,
        }
    }

    /// Get the RadioId of this button.
    pub fn radio_id(&self) -> RadioId {
        self.id
    }

    /// Project state from the group.
    ///
    /// This is the sole source of semantic state for this widget.
    /// Projection rules (exact):
    /// - checked  = group.selected == Some(id)
    /// - focused  = group.focused  == Some(id)
    /// - active   = group.active   == Some(id)
    /// - disabled = group.disabled
    pub fn project(&self, group: &RadioGroupState) -> RadioButtonState {
        RadioButtonState {
            checked: group.selected == Some(self.id),
            focused: group.focused == Some(self.id),
            active: group.active == Some(self.id),
            disabled: group.disabled,
        }
    }

    /// Paint using projected state from group.
    ///
    /// This is the primary paint entry point when group state is available.
    pub fn paint_with_group(&self, cx: &mut PaintContext, rect: RectF, group: &RadioGroupState) {
        let state = self.project(group);
        self.paint_projected(cx, rect, &state);
    }

    /// Paint using pre-projected state.
    ///
    /// Internal helper — uses only the projected state, never mutates anything.
    fn paint_projected(&self, cx: &mut PaintContext, rect: RectF, state: &RadioButtonState) {
        let theme = cx.theme;
        let geom = &theme.geometry.checkbox; // Reuse checkbox geometry for radio

        // Radio circle is square-bounded, centered vertically in rect
        let circle_size = geom.size;
        let circle_y = rect.y + (rect.height - circle_size) * geom.checkmark_leg_ratio;
        let circle_rect = RectF::new(rect.x, circle_y, circle_size, circle_size);

        // Colors based on projected state
        let (bg_color, border_color) = if state.disabled {
            (theme.colors.surfaces.content, theme.colors.borders.default)
        } else if state.active {
            (theme.colors.surfaces.level3, theme.colors.borders.focus)
        } else {
            (theme.colors.surfaces.content, theme.colors.borders.default)
        };

        // Draw focus ring if focused (and not disabled)
        if state.focused && !state.disabled {
            let padding = geom.focus_ring_padding;
            let focus_rect = RectF::new(
                circle_rect.x - padding,
                circle_rect.y - padding,
                circle_rect.width + padding + padding,
                circle_rect.height + padding + padding,
            );
            // Use full radius for circular focus ring
            let focus_radius = (focus_rect.width) * geom.checkmark_leg_ratio;
            cx.scene
                .push_rounded_rect(focus_rect, theme.colors.borders.focus, focus_radius, 1);
        }

        // Draw outer circle (border)
        let outer_radius = circle_size * geom.checkmark_leg_ratio;
        cx.scene
            .push_rounded_rect(circle_rect, border_color, outer_radius, 2);

        // Draw inner circle (background)
        let bt = geom.border_thickness;
        let inner_rect = RectF::new(
            circle_rect.x + bt,
            circle_rect.y + bt,
            circle_rect.width - bt - bt,
            circle_rect.height - bt - bt,
        );
        let inner_radius = (circle_size - bt - bt) * geom.checkmark_leg_ratio;
        cx.scene
            .push_rounded_rect(inner_rect, bg_color, inner_radius, 3);

        // Draw selection dot if checked
        if state.checked {
            let dot_color = if state.disabled {
                theme.colors.typography.muted
            } else {
                theme.colors.accents.primary
            };

            let inset = geom.checkmark_inset;
            let dot_size = circle_size - inset - inset;
            let dot_rect = RectF::new(
                circle_rect.x + inset,
                circle_rect.y + inset,
                dot_size,
                dot_size,
            );
            let dot_radius = dot_size * geom.checkmark_leg_ratio;
            cx.scene
                .push_rounded_rect(dot_rect, dot_color, dot_radius, 4);
        }
    }
}

impl Default for RadioButton {
    fn default() -> Self {
        Self::new(RadioId(0))
    }
}

impl WidgetDowncast for RadioButton {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for RadioButton {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // Height = theme checkbox size (reused for radio), Width = max_width
        let size = cx.theme.geometry.checkbox.size;
        let width = constraints.max_width;
        let height = size.clamp(constraints.min_height, constraints.max_height);
        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Default paint without group state — paint as unchecked, unfocused, inactive, enabled
        let default_state = RadioButtonState {
            checked: false,
            focused: false,
            active: false,
            disabled: false,
        };
        self.paint_projected(cx, rect, &default_state);
    }

    fn id(&self) -> WidgetInternalId {
        self.internal_id
    }

    fn hit_testable(&self) -> bool {
        true
    }
}
