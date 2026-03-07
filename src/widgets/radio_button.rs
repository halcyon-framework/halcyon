// RFC-HAL-131 Stage 1: RadioButton Projection Widget
// RFC-HAL-208: Integrated label support — label is owned, not a child widget.
// Pure stateless view over RadioGroupState. No behavior, no input, no reducer logic.

use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::RoundedCorners;
use crate::core::style::{BorderStyle, DecorationStack, DecorationState, FocusStyle};
use crate::core::text_engine::compute_control_text_baseline_y;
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
// RadioButton Widget (RFC-HAL-131 Stage 1 + RFC-HAL-208)
// ============================================================================

/// RadioButton projection widget.
///
/// Stores the member ID and optional label. All semantic state is projected
/// from RadioGroupState. This widget is a pure, stateless view — it never
/// owns checked/focused/active/disabled.
///
/// RFC-HAL-208: Label is owned directly by this widget (INV-A1).
pub struct RadioButton {
    internal_id: WidgetInternalId,
    id: RadioId,
    /// RFC-HAL-208 INV-A1: Owned label text. None = indicator-only.
    label: Option<String>,
}

impl RadioButton {
    /// Create a new RadioButton with the given member ID.
    pub fn new(id: RadioId) -> Self {
        Self {
            internal_id: WidgetInternalId::new(),
            id,
            label: None,
        }
    }

    /// RFC-HAL-208: Create a RadioButton with an integrated label.
    pub fn with_label(id: RadioId, label: impl Into<String>) -> Self {
        Self {
            internal_id: WidgetInternalId::new(),
            id,
            label: Some(label.into()),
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

        // Colors based on projected state — focus changes border color instead of adding ring
        let (bg_color, border_color) = if state.disabled {
            (theme.colors.surfaces.content, theme.colors.borders.default)
        } else if state.active || (state.focused && !state.disabled) {
            (theme.colors.surfaces.content, theme.colors.borders.focus)
        } else {
            (theme.colors.surfaces.content, theme.colors.borders.default)
        };

        // Circular radius = half the size
        let outer_radius = circle_size * geom.checkmark_leg_ratio;
        let border_thickness = geom.border_thickness;

        // Build decoration stack with border and focus ring
        let stack = DecorationStack::background(bg_color, outer_radius)
            .with_border(BorderStyle::new(
                border_thickness,
                border_color,
                outer_radius,
            ))
            .with_focus(FocusStyle::shadow_ring(
                theme.focus_ring.spread,
                theme.focus_ring.softness,
                theme
                    .colors
                    .borders
                    .focus
                    .with_alpha(theme.focus_ring.alpha),
                outer_radius,
            ));

        let deco_state = DecorationState {
            focused: state.focused && !state.disabled,
            hover_t: 0.0,
            draw_hover: false,
        };

        // Paint decorations: base_z=2 → border at z=2, background at z=3
        stack.paint(cx.scene, circle_rect, deco_state, 2);

        // Draw selection dot if checked (widget-specific glyph)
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
            cx.scene.push_rounded_rect(
                dot_rect,
                dot_color,
                RoundedCorners::uniform(dot_radius),
                4,
                None,
            );
        }

        // RFC-HAL-208 INV-C1: Paint label text after indicator
        if let Some(label_text) = &self.label {
            let font_size = theme.typography.font_size;
            let run = cx.text_engine.shape(label_text, font_size);

            let label_x = rect.x + circle_size + geom.label_gap;

            // RFC-HAL-092/208 INV-B3: Baseline-aligned label text
            let metrics = cx.text_engine.font_metrics(font_size);
            let baseline_y = rect.y
                + compute_control_text_baseline_y(
                    rect.height,
                    metrics.ascent,
                    metrics.descent,
                    theme.typography.baseline_offset,
                );
            let label_y = baseline_y - metrics.ascent;

            let text_color = if state.disabled {
                theme.colors.typography.muted
            } else {
                theme.colors.typography.primary
            };
            cx.text_engine
                .draw(&run, label_x, label_y, text_color, cx.scene);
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
