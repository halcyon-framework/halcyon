//! One stock prepared row presenter at the substrate's actual allocation.

use super::*;
use crate::{core::text_engine::UiText, platform::font_manager::DesktopFont};

pub(super) fn paint_item(cx: &mut PaintContext, rect: RectF, item: &ListItem, ink: Color, disabled: bool) {
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return;
    }
    let padding = cx.theme.list_geom.padding_x.min(rect.width / 2.0);
    let mut left = rect.x + padding;
    let right = (rect.right() - padding).max(left);
    let size = cx.theme.typography.font_size;
    let primary_font = UiText::new(size, Some(if item.secondary.is_some() { DesktopFont::SemiBold } else { DesktopFont::Regular }));
    let secondary_font = cx.theme.ui_body((size - 1.0).max(10.0));
    let primary = primary_font.shape(cx.text_engine, &item.primary);
    let trailing = primary_font.shape(cx.text_engine, item.trailing.as_deref().unwrap_or(""));
    let primary_metrics = primary_font.run_metrics(cx.text_engine, &primary, None).unwrap_or_else(|_| primary.metrics());
    let trailing_metrics = primary_font.run_metrics(cx.text_engine, &trailing, None).unwrap_or_else(|_| trailing.metrics());
    let (ascent, descent) = if item.trailing.as_ref().is_some_and(|text| !text.is_empty()) {
        (primary_metrics.ascent.max(trailing_metrics.ascent), primary_metrics.descent.max(trailing_metrics.descent))
    } else {
        (primary_metrics.ascent, primary_metrics.descent)
    };
    let line_height = if item.secondary.is_some() { rect.height / 2.0 } else { rect.height };
    let baseline = rect.y + compute_control_text_baseline_y(line_height, ascent, descent, cx.theme.typography.baseline_offset);
    cx.scene.begin_clip(rect, None);
    if let Some(decoration) = item.leading {
        let natural = match decoration {
            ListDecoration::Icon(_) => 14.0,
            ListDecoration::Status(marker) => marker.extent(),
        };
        let extent = natural.min((right - left).max(0.0));
        let mark = RectF::new(left, rect.y, extent, line_height);
        match decoration {
            ListDecoration::Icon(id) => {
                let extent = extent.min(line_height);
                if let Some(icon) = cx.icon_registry.get_for_size(id, extent) {
                    cx.scene.push_icon(icon, mark.x, mark.center().y - extent / 2.0, extent, ink, 2);
                }
            }
            ListDecoration::Status(marker) => marker.paint(cx, mark, 2),
        }
        left = (left + extent + 6.0).min(right);
    }
    let trailing_width = trailing.width.min((right - left).max(0.0));
    let trailing_x = right - trailing_width;
    let primary_end = if item.trailing.as_ref().is_some_and(|text| !text.is_empty()) {
        (trailing_x - 8.0).max(left)
    } else {
        right
    };
    cx.scene.begin_clip(RectF::new(left, rect.y, (primary_end - left).max(0.0), line_height), None);
    cx.scene
        .push_text_with_backgrounds(&primary, left, baseline - primary.ascent, ink, vec![], 2, None);
    cx.scene.end_clip();
    cx.scene.begin_clip(RectF::new(trailing_x, rect.y, trailing_width, line_height), None);
    cx.scene
        .push_text_with_backgrounds(&trailing, trailing_x, baseline - trailing.ascent, ink, vec![], 2, None);
    cx.scene.end_clip();
    if let Some(secondary) = &item.secondary {
        let run = secondary_font.shape(cx.text_engine, secondary);
        let metrics = secondary_font.run_metrics(cx.text_engine, &run, None).unwrap_or_else(|_| run.metrics());
        let y = rect.y + line_height;
        let baseline = y + compute_control_text_baseline_y(rect.height - line_height, metrics.ascent, metrics.descent, cx.theme.typography.baseline_offset);
        cx.scene
            .begin_clip(RectF::new(left, y, (right - left).max(0.0), (rect.height - line_height).max(0.0)), None);
        let ink = if disabled { cx.theme.disabled_control_ink() } else { cx.theme.colors.typography.secondary };
        cx.scene.push_text_with_backgrounds(&run, left, baseline - run.ascent, ink, vec![], 2, None);
        cx.scene.end_clip();
    }
    cx.scene.end_clip();
}
