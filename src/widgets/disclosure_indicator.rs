//! Passive disclosure painting from explicit caller-provided geometry and state.
//!
//! [`paint_disclosure_indicator`] appends a one- or two-bar visual to the current
//! scene. It owns no input, topology, layout, retained expansion or animation state;
//! the caller supplies the rectangle, expanded projection and layer. Theme icon
//! color and the scene's scale factor participate in the current paint output.
//!
//! SPEC-HAL-224 is binding for this passive primitive. The installed recipe uses
//! fixed logical bar metrics, rather than the theme-provided geometry required by
//! its INV-C2. This existing difference does not change that requirement or imply
//! full conformance. The separate retained interactive toggle has its own owner.

use crate::core::{
    math::{RectF, snap_to_physical},
    paint::RoundedCorners,
    widget::PaintContext,
};

// Maximum logical length of each vertical bar before available-extent capping.
const BAR_LENGTH: f32 = 7.0;

// Maximum logical bar width before the same per-bar capping.
const BAR_THICKNESS: f32 = 1.5;

// Fixed logical gap between the collapsed pair, independent of available extent.
const BAR_GAP: f32 = 3.0;

// Logical corner radius passed to the existing rounded-rectangle primitive.
const BAR_RADIUS: f32 = 0.5;

/// Paints a passive disclosure visual around the snapped center of `rect`.
///
/// `expanded = false` emits two vertical bars; `expanded = true` emits one.
/// Each bar uses `cx.theme.colors.icons.primary` and the caller's `layer`.
/// Rectangle coordinates and fixed metrics are logical; the current scene scale
/// projects the center and each bar onto the physical grid.
///
/// A nonpositive available extent emits nothing. Each bar's length is capped at
/// 7 logical units and width at 1.5, additionally capped by the smaller rectangle
/// extent. The collapsed gap remains 3 and the corner radius 0.5. Per-bar capping
/// does not guarantee that the whole two-bar cluster fits every positive rect.
///
/// This function only appends paint primitives. It performs no hit testing,
/// callback, expansion mutation, animation sampling or layout negotiation.
pub fn paint_disclosure_indicator(cx: &mut PaintContext, rect: RectF, expanded: bool, layer: u32) {
    let color = cx.theme.colors.icons.primary;
    let available = rect.width.min(rect.height).max(0.0);

    if available <= 0.0 {
        return;
    }

    let sf = cx.scene.scale_factor();
    let bar_width = BAR_THICKNESS.min(available);
    let bar_height = BAR_LENGTH.min(available);
    let cx0 = snap_to_physical(rect.x + rect.width * 0.5, sf);
    let cy0 = snap_to_physical(rect.y + rect.height * 0.5, sf);
    let radius = RoundedCorners::uniform(BAR_RADIUS);

    // Both states share the same per-bar projection and caller-owned layer.
    let paint_bar = |cx: &mut PaintContext, x: f32, y: f32| {
        let bar_rect = RectF::new(x, y, bar_width, bar_height).snap_to_physical_pixels(sf);
        cx.scene.push_rounded_rect(bar_rect, color, radius, layer, None);
    };

    // SPEC-HAL-224 INV-C1 uses the supplied expansion state only to select the bar arrangement.
    if expanded {
        paint_bar(cx, cx0 - bar_width * 0.5, cy0 - bar_height * 0.5);
    } else {
        let total_width = bar_width * 2.0 + BAR_GAP;
        let start_x = cx0 - total_width * 0.5;
        let y = cy0 - bar_height * 0.5;
        paint_bar(cx, start_x, y);
        paint_bar(cx, start_x + bar_width + BAR_GAP, y);
    }
}

/// Paints the passive filled-triangle treatment admitted by HAL-351.
///
/// Uses registered structural icon geometry and the theme's small icon extent.
/// The caller supplies the complete allocation and expansion projection; this
/// primitive adds no input, focus or expansion owner.
pub fn paint_disclosure_triangle(cx: &mut PaintContext, rect: RectF, expanded: bool, layer: u32) {
    paint_disclosure_triangle_with_size(cx, rect, expanded, cx.theme.geometry.icon.size_small, layer);
}

pub(crate) fn paint_disclosure_triangle_with_size(cx: &mut PaintContext, rect: RectF, expanded: bool, extent: f32, layer: u32) {
    use crate::core::icon::IconId;

    let size = extent.min(rect.width).min(rect.height).max(0.0);
    if size <= 0.0 {
        return;
    }

    let id = if expanded { IconId::DISCLOSURE_EXPANDED } else { IconId::DISCLOSURE_COLLAPSED };
    if let Some(definition) = cx.icon_registry.get_for_size(id, size) {
        cx.scene
            .push_icon(definition, rect.x + (rect.width - size) * 0.5, rect.y + (rect.height - size) * 0.5, size, cx.theme.colors.icons.primary, layer);
    }
}
