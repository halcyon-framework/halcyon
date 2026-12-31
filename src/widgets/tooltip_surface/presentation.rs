//! One measured stock hint presentation at an ordinary or overlay layer basis.

use super::*;
use crate::core::{text_engine::TextEngine, theme::Theme};

pub(crate) fn measure_text(engine: &mut dyn TextEngine, theme: &Theme, text: &str) -> Size {
    let font = theme.ui_body(theme.typography.font_size);
    let run = font.shape(engine, text);
    let metrics = font.run_metrics(engine, &run, None).expect("ordinary hint run metrics");
    Size::new(run.width + 2.0 * TOOLTIP_PADDING_X, metrics.line_height + 2.0 * TOOLTIP_PADDING_Y)
}

pub(super) fn paint(cx: &mut PaintContext, rect: RectF, text: Option<&str>, base: u32) {
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return;
    }
    let font = cx.theme.ui_body(cx.theme.typography.font_size);
    let run = text.map(|text| font.shape(cx.text_engine, text));
    let desktop = cx.theme.desktop_tooltip_surface();
    let recipe = cx.theme.tooltip_surface_recipe();
    let (offset_y, blur, alpha) = cx.theme.tooltip_shadow(recipe.is_some());
    let bounds = if desktop.is_some() || recipe.is_some() {
        let scale = cx.scale_factor;
        let x = snap_to_physical(rect.x, scale);
        let y = snap_to_physical(rect.y, scale);
        RectF::new(x, y, snap_to_physical(rect.right(), scale) - x, snap_to_physical(rect.bottom(), scale) - y)
    } else {
        rect
    };
    let text_y = run.as_ref().map_or(rect.y, |run| {
        let metrics = font.run_metrics(cx.text_engine, run, None).expect("ordinary hint run metrics");
        bounds.y + compute_control_text_baseline_y(bounds.height, metrics.ascent, metrics.descent, cx.theme.typography.baseline_offset) - metrics.ascent
    });
    let extent = bounds.width.min(bounds.height);
    let radius = if recipe.is_some() { 4.0_f32.min(extent * 0.5) } else { 0.0 };
    if alpha > 0.0 {
        cx.scene
            .push_shadow(bounds, radius, ShadowMode::Drop, (0.0, offset_y), 0.0, blur, Color::from_srgb(0.0, 0.0, 0.0, alpha), base, None);
    }
    let (text_layer, backgrounds) = if let Some((fill, edge)) = desktop {
        cx.scene.push_rect(bounds, fill, base + 1, None);
        cx.scene.push_border_rect(bounds, edge, cx.one_px(), base + 2, None);
        (base + 3, Vec::new())
    } else if let Some(recipe) = recipe {
        cx.scene.push_rounded_rect(bounds, recipe.edge, RoundedCorners::uniform(radius), base + 1, None);
        for (index, gradient) in [&recipe.inner_edge, &recipe.face].into_iter().enumerate() {
            let inset = cx.one_px() * (index as f32 + 1.0);
            if extent > 2.0 * inset {
                cx.scene
                    .push_gradient_rect(bounds.expand(-inset), (radius - inset).max(0.0), gradient, base + 2 + index as u32, None);
            }
        }
        (base + 4, Vec::new())
    } else if run.is_some() {
        cx.scene
            .push_border_rect(rect, cx.theme.colors.borders.default, TOOLTIP_BORDER_WIDTH, base, None);
        (
            base + 1,
            vec![TextBackgroundSpan {
                x_offset: -TOOLTIP_PADDING_X,
                y_offset: rect.y - text_y,
                width:    rect.width,
                height:   rect.height,
                color:    cx.theme.colors.surfaces.level3,
            }],
        )
    } else {
        cx.scene.push_rect(rect, cx.theme.colors.surfaces.level3, base + 1, None);
        cx.scene
            .push_border_rect(rect, cx.theme.colors.borders.default, TOOLTIP_BORDER_WIDTH, base + 2, None);
        (base + 3, Vec::new())
    };
    if let Some(run) = run {
        cx.scene
            .push_text_with_backgrounds(&run, rect.x + TOOLTIP_PADDING_X, text_y, cx.theme.colors.typography.primary, backgrounds, text_layer, None);
    }
}
