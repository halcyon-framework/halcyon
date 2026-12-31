//! One stock prepared row presenter at the substrate's actual allocation.

use super::*;
use crate::{
    core::{
        text_engine::{TextEngine, UiText},
        theme::Theme,
    },
    platform::font_manager::DesktopFont,
};

const LEADING_GAP: f32 = 6.0;
const TRAILING_GAP: f32 = 8.0;

/// One prepared List row, without a source, selection reducer or input projection.
#[derive(Clone, Debug, PartialEq)]
pub struct ListRowPreview {
    /// Ordinary prepared content; its identity confers no interaction rights.
    pub item:       ListItem,
    /// The same explicit row height supplied to the ordinary List.
    pub row_height: f32,
    /// Accepted visual selection, independent of the illustrated pointer/focus aspect.
    pub selected:   bool,
    /// Optional alternating-row material.
    pub alternate:  bool,
}

impl ListRowPreview {
    /// Declare one row at an authored positive logical height.
    pub fn new(item: ListItem, row_height: f32) -> Self {
        Self {
            item,
            row_height,
            selected: false,
            alternate: false,
        }
    }
}

pub(crate) struct RowVisual {
    pub(crate) selected:  bool,
    pub(crate) active:    bool,
    pub(crate) hovered:   bool,
    pub(crate) pressed:   bool,
    pub(crate) focused:   bool,
    pub(crate) disabled:  bool,
    pub(crate) alternate: bool,
    pub(crate) prepared:  bool,
}

pub(crate) fn row_rect(allocation: RectF, offset: f32, height: f32) -> RectF {
    RectF::new(allocation.x, allocation.y + offset, allocation.width, height)
}

pub(crate) fn paint_background(theme: &Theme, cx: &mut PaintContext, rect: RectF) {
    cx.scene.push_rect(rect, theme.colors.surfaces.content, 0, None);
}

pub(crate) fn paint_row(theme: &Theme, cx: &mut PaintContext, rect: RectF, state: RowVisual) -> Color {
    // Preserve the List's ordinary row-state precedence and press multiplier.
    let colors = &theme.colors.list;
    let base = if state.selected {
        if state.active { colors.row_selected } else { colors.row_selected_inactive }
    } else if state.hovered {
        colors.row_hover
    } else if state.alternate {
        colors.row_background_alt
    } else {
        theme.navigation_row_background()
    };
    let background = if state.pressed {
        Color::from_linear(base.r * 0.70, base.g * 0.70, base.b * 0.70, base.a)
    } else {
        base
    };
    cx.scene.push_rect(rect, background, 0, None);
    if state.focused {
        cx.scene.push_border_rect(rect, theme.colors.borders.focus, 1.0, 1, None);
    }
    if state.selected && (state.active || state.prepared) {
        let width = if theme.desktop_row_selection() { 3.0_f32 } else { 2.0_f32 };
        cx.scene
            .push_rect(RectF::new(rect.x, rect.y, width.min(rect.width), rect.height), colors.selection_indicator, 1, None);
    }

    if state.disabled {
        theme.disabled_control_ink()
    } else if state.selected {
        colors.text_selected
    } else {
        colors.text
    }
}

fn decoration_extent(decoration: ListDecoration) -> f32 {
    match decoration {
        ListDecoration::Icon(_) => 14.0,
        ListDecoration::Status(marker) => marker.extent(),
    }
}

fn item_fonts(theme: &Theme, item: &ListItem) -> (UiText, UiText) {
    let size = theme.typography.font_size;
    (UiText::new(size, Some(if item.secondary.is_some() { DesktopFont::SemiBold } else { DesktopFont::Regular })), theme.ui_body((size - 1.0).max(10.0)))
}

pub(crate) fn same_row_metrics(a: &ListRowPreview, b: &ListRowPreview) -> bool {
    a.row_height == b.row_height
        && a.item.primary == b.item.primary
        && a.item.secondary == b.item.secondary
        && a.item.trailing == b.item.trailing
        && a.item.leading.map(decoration_extent) == b.item.leading.map(decoration_extent)
}

pub(crate) fn measure_row(theme: &Theme, text: &mut dyn TextEngine, value: &ListRowPreview, constraints: Constraints) -> LayoutResult {
    let item = &value.item;
    let (primary_font, secondary_font) = item_fonts(theme, item);
    let primary = primary_font.shape(text, &item.primary).width;
    let trailing = item
        .trailing
        .as_ref()
        .filter(|s| !s.is_empty())
        .map_or(0.0, |s| primary_font.shape(text, s).width + TRAILING_GAP);
    let secondary = item.secondary.as_ref().map_or(0.0, |s| secondary_font.shape(text, s).width);
    let leading = item.leading.map_or(0.0, |decoration| decoration_extent(decoration) + LEADING_GAP);
    let natural = primary.max(secondary) + trailing + leading + theme.list_geom.padding_x * 2.0;
    let width = if constraints.max_width.is_finite() { constraints.max_width } else { natural };
    let size = constraints.constrain(Size::new(width, value.row_height));

    LayoutResult::new(size, Size::new(natural.max(size.width), value.row_height.max(size.height)))
}

pub(crate) fn paint_item(theme: &Theme, cx: &mut PaintContext, rect: RectF, item: &ListItem, ink: Color, disabled: bool) {
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return;
    }
    let padding = theme.list_geom.padding_x.min(rect.width / 2.0);
    let mut left = rect.x + padding;
    let right = (rect.right() - padding).max(left);
    let (primary_font, secondary_font) = item_fonts(theme, item);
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
    let baseline = rect.y + compute_control_text_baseline_y(line_height, ascent, descent, theme.typography.baseline_offset);
    cx.scene.begin_clip(rect, None);
    if let Some(decoration) = item.leading {
        let natural = decoration_extent(decoration);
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
        left = (left + extent + LEADING_GAP).min(right);
    }
    let trailing_width = trailing.width.min((right - left).max(0.0));
    let trailing_x = right - trailing_width;
    let primary_end = if item.trailing.as_ref().is_some_and(|text| !text.is_empty()) {
        (trailing_x - TRAILING_GAP).max(left)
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
        let baseline = y + compute_control_text_baseline_y(rect.height - line_height, metrics.ascent, metrics.descent, theme.typography.baseline_offset);
        cx.scene
            .begin_clip(RectF::new(left, y, (right - left).max(0.0), (rect.height - line_height).max(0.0)), None);
        let ink = if disabled { theme.disabled_control_ink() } else { theme.colors.typography.secondary };
        cx.scene.push_text_with_backgrounds(&run, left, baseline - run.ascent, ink, vec![], 2, None);
        cx.scene.end_clip();
    }
    cx.scene.end_clip();
}
