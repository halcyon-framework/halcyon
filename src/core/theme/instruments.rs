//! Stock spatial chrome over the existing geometry and domain-color owners.

use super::Theme;
use crate::model::spatial::SpatialVisualPolicy;

impl Theme {
    pub(crate) fn desktop_warning_ink(&self) -> crate::core::paint::Color {
        let warning = self.colors.semantic.warning;
        if warning == self.stock_material_colors().semantic.warning {
            self.desktop_color(0xeab648)
        } else {
            warning
        }
    }

    pub(crate) fn spatial_visual_policy(&self) -> SpatialVisualPolicy {
        // The existing policy owns stroke widths and HUD allocation. Resolve
        // only its unconfigured ink here; node, frame and port data stays authored.
        let mut policy = SpatialVisualPolicy::default();
        let colors = &self.colors;
        policy.canvas_background = colors.surfaces.content;
        policy.grid_minor.stroke = colors.borders.subtle.with_alpha(0.42);
        policy.grid_major.stroke = colors.borders.default.with_alpha(0.55);
        policy.active_guide.stroke = colors.typography.secondary;
        policy.structural_guide.stroke = colors.typography.muted.with_alpha(0.55);
        policy.selection_outline.stroke = colors.list.selection_indicator;
        policy.drag_preview.fill = colors.list.row_selected.with_alpha(0.3);
        policy.drag_preview.stroke = policy.selection_outline.stroke;
        policy.handle_anchor.fill = policy.canvas_background;
        policy.handle_anchor.stroke = policy.selection_outline.stroke;
        policy.route_default.stroke = colors.typography.secondary;
        policy.route_selected.stroke = colors.typography.primary;
        policy.route_hovered.stroke = colors.typography.primary;
        policy.route_blocked.stroke = colors.semantic.error;
        policy.route_preview.stroke = colors.typography.muted;
        policy.hud_background = colors.surfaces.level1.with_alpha(0.96);
        policy.hud_border = colors.borders.default;
        policy.hud_text = colors.typography.primary;
        policy.hud_secondary_text = colors.typography.secondary;
        policy
    }
}
