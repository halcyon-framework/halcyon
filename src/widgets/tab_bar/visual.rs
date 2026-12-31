//! TabBar's common measurement, faces, content and rail. Input and reorder stay in TabBar.

use super::*;
use crate::core::{text_engine::TextEngine, theme::Theme};

/// Checked standalone tab-strip content without a sink, Close roles or a reorder session.
#[derive(Clone, Debug, PartialEq)]
pub struct TabsPreview {
    /// Complete checked declaration, retaining full tab identities.
    pub tabs:          TabEntries,
    /// Accepted visual current identity.
    pub current:       Option<TabId>,
    /// Independent part under illustration.
    pub active_part:   Option<TabId>,
    /// Ordinary horizontal or vertical axis.
    pub axis:          Axis,
    /// Explicit nonnegative content offset, constrained by the real measured strip.
    pub scroll_offset: f32,
}

impl TabsPreview {
    /// Declare a horizontal strip with no active part or scrolling.
    pub fn new(tabs: TabEntries, current: Option<TabId>) -> Self {
        Self {
            tabs,
            current,
            active_part: None,
            axis: Axis::Horizontal,
            scroll_offset: 0.0,
        }
    }
}

pub(crate) fn same_metrics(a: &TabsPreview, b: &TabsPreview) -> bool {
    a.axis == b.axis
        && a.tabs.entries().len() == b.tabs.entries().len()
        && a.tabs
            .entries()
            .iter()
            .zip(b.tabs.entries())
            .all(|(a, b)| a.label == b.label && a.display == b.display && a.dirty == b.dirty)
}

pub(crate) struct TabsLayout {
    pub(crate) tabs:     Vec<RectF>,
    pub(crate) primary:  Vec<RectF>,
    pub(crate) size:     Size,
    pub(crate) natural:  Size,
    pub(crate) cursor:   f32,
    pub(crate) viewport: f32,
}

pub(crate) fn clamp_scroll(offset: f32, cursor: f32, viewport: f32) -> f32 {
    offset.clamp(0.0, (cursor - viewport).max(0.0))
}

pub(crate) fn measure(
    theme: &Theme,
    text: &mut dyn TextEngine,
    tabs: &[TabEntry],
    axis: Axis,
    composed: bool,
    close_sizes: impl ExactSizeIterator<Item = Option<Size>>,
    constraints: Constraints,
) -> TabsLayout {
    debug_assert_eq!(tabs.len(), close_sizes.len());
    let font_size = theme.typography.font_size;
    let padding_x = theme.tab_padding_x();
    let mut height = theme.tab_height();
    let body = theme.ui_body(font_size);
    let active = theme.ui_text(font_size, crate::platform::font_manager::DesktopFont::SemiBold);
    let mut cells = Vec::with_capacity(tabs.len());
    let mut primary = Vec::with_capacity(tabs.len());
    let mut cursor = 0.0_f32;
    let mut cross_width = 0.0_f32;
    for (entry, close) in tabs.iter().zip(close_sizes) {
        let run = body.shape(text, &entry.label);
        let (width, text_height) = if active.font.is_some() {
            active
                .shape_styled(text, &entry.label, None)
                .map_or((run.width, run.height), |selected| (run.width.max(selected.width), run.height.max(selected.height)))
        } else {
            (run.width, run.height)
        };
        let text_width = if entry.display == TabDisplay::Icon { 0.0 } else { width };
        let icon_width = if entry.display == TabDisplay::Text {
            0.0
        } else {
            font_size + if text_width > 0.0 { padding_x * 0.5 } else { 0.0 }
        };
        let dirty_width = if entry.dirty { font_size * 0.5 + padding_x * 0.5 } else { 0.0 };
        let primary_width = text_width + icon_width + dirty_width + padding_x * 2.0;
        let caption_height = match entry.display {
            TabDisplay::Text => text_height,
            TabDisplay::Icon => font_size,
            TabDisplay::TextAndIcon => text_height.max(font_size),
        };
        let minimum = if theme.measured_desktop() { height.max(caption_height + 2.0) } else { height };
        let cell_height = minimum.max(close.map_or(0.0, |size| size.height));
        height = height.max(cell_height);
        let width = primary_width + close.map_or(0.0, |size| size.width + theme.spacing.xxs);
        let (x, y) = if axis == Axis::Horizontal { (cursor, 0.0) } else { (0.0, cursor) };
        cells.push(RectF::new(x, y, width, cell_height));
        primary.push(RectF::new(x, y, primary_width, cell_height));
        cross_width = cross_width.max(width);
        cursor += if axis == Axis::Horizontal { width } else { cell_height };
    }
    let natural = if axis == Axis::Horizontal { Size::new(cursor, height) } else { Size::new(cross_width, cursor) };
    let size = if composed || axis == Axis::Vertical {
        constraints.constrain(natural)
    } else {
        Size::new(natural.width.min(constraints.max_width), natural.height.min(constraints.max_height))
    };
    let allocated_cross = cross_width.max(size.width);
    for (cell, primary) in cells.iter_mut().zip(&mut primary) {
        if axis == Axis::Horizontal {
            cell.height = height;
            primary.height = height;
        } else {
            primary.width += allocated_cross - cell.width;
            cell.width = allocated_cross;
        }
    }

    TabsLayout {
        tabs: cells,
        primary,
        size,
        natural,
        cursor,
        viewport: if axis == Axis::Horizontal { size.width } else { size.height },
    }
}

pub(crate) struct TabsVisual<'a> {
    pub(crate) tabs:          &'a [TabEntry],
    pub(crate) tab_rects:     &'a [RectF],
    pub(crate) primary_rects: &'a [RectF],
    pub(crate) axis:          Axis,
    pub(crate) scroll_x:      f32,
    pub(crate) scroll_y:      f32,
    pub(crate) active_tab:    Option<TabId>,
    pub(crate) disabled:      bool,
    pub(crate) focus_index:   usize,
    pub(crate) hovered_index: Option<usize>,
    pub(crate) composed:      bool,
    pub(crate) reordering:    bool,
    pub(crate) focus_cue:     bool,
    pub(crate) captured:      bool,
}

impl TabsVisual<'_> {
    pub(crate) fn mechanical_face(&self, index: usize, rect: RectF, scale: f32) -> RectF {
        let tab = self.tab_rects[index];
        let abs = RectF::new(rect.x + tab.x - self.scroll_x, rect.y + tab.y - self.scroll_y, tab.width, tab.height);
        if self.axis == Axis::Vertical {
            let left = snap_to_physical(abs.x, scale);
            let right = snap_to_physical(abs.right(), scale) - 1.0 / scale;
            let top = snap_to_physical(abs.y, scale);
            let bottom = snap_to_physical(abs.bottom(), scale);
            return RectF::new(left, top, (right - left).max(0.0), bottom - top);
        }

        let inset = if abs.width.min(abs.height) > 2.0 { 1.0 } else { 0.0 };
        let left = snap_to_physical(abs.x, scale);
        let boundary = self.tab_rects.get(index + 1).map_or(abs.right(), |next| rect.x + next.x - self.scroll_x);
        let right = snap_to_physical(boundary, scale);
        let top = snap_to_physical(abs.y + inset, scale);

        RectF::new(left, top, right - left, snap_to_physical(rect.bottom(), scale) - 1.0 / scale - top)
    }
    pub(crate) fn displayed_face(&self, index: usize, rect: RectF, scale: f32, mechanical: bool) -> RectF {
        if mechanical {
            self.mechanical_face(index, rect, scale)
        } else {
            let tab = self.tab_rects[index];
            RectF::new(rect.x + tab.x - self.scroll_x, rect.y + tab.y - self.scroll_y, tab.width, tab.height)
        }
    }
    pub(crate) fn paint_entry(
        &self,
        theme: &Theme,
        cx: &mut PaintContext,
        rect: RectF,
        i: usize,
        layer: u32,
        recipe: Option<&TabBarRecipe>,
        contact: Option<&TabsContact>,
    ) {
        let font_size = theme.typography.font_size;
        let controls = &theme.colors.controls;
        let mechanical = recipe.is_some();
        let stroke = theme.focus_ring.focused_width;
        let scroll = contact.map_or((0.0, 0.0), |contact| contact.scroll);
        let entry = &self.tabs[i];
        let TabEntry { id, label, enabled, .. } = entry;
        let abs_rect = self.displayed_face(i, rect, cx.scale_factor, false);
        let primary = self.primary_rects[i].translate(rect.x - self.scroll_x, rect.y - self.scroll_y);

        // Current keyboard ownership is distinct from selected content.
        let focused = !self.disabled
            && *enabled
            && i == self.focus_index
            && self.focus_cue
            && stroke > 0.0
            && stroke.is_finite()
            && abs_rect.x.is_finite()
            && abs_rect.y.is_finite()
            && abs_rect.width > 0.0
            && abs_rect.width.is_finite()
            && abs_rect.height > 0.0
            && abs_rect.height.is_finite();

        // Background
        let is_active = self.active_tab == Some(*id);
        let is_hovered = self.hovered_index == Some(i) && *enabled && ((!mechanical && self.axis == Axis::Horizontal) || !self.disabled);
        let surface = recipe.map(|recipe| {
            let ordinary = if is_active {
                &recipe.selected
            } else if is_hovered {
                &recipe.hovered
            } else {
                &recipe.inactive
            };
            if self.disabled || !*enabled { recipe.disabled.as_ref().unwrap_or(ordinary) } else { ordinary }
        });
        let face = if self.axis == Axis::Vertical {
            let face = self.displayed_face(i, rect, cx.scale_factor, true);
            if let Some((recipe, surface)) = recipe.zip(surface) {
                paint_vertical_tab_face(cx, face, recipe, is_active, surface, i == 0, i + 1 == self.tabs.len());
            } else {
                let bg = if is_active {
                    controls.background_pressed
                } else if is_hovered {
                    controls.background_hover
                } else {
                    controls.background
                };
                let edge = snap_to_physical(theme.borders.b1.max(0.0), cx.scale_factor)
                    .min(face.width * 0.5)
                    .min(face.height * 0.5);
                cx.scene.push_rect(face, theme.colors.borders.default, layer, None);
                let inner = RectF::new(face.x + edge, face.y + edge, face.width - edge, face.height - edge - if i + 1 == self.tabs.len() { edge } else { 0.0 });
                cx.scene.push_rect(inner, bg, layer + 1, None);
                cx.scene
                    .push_rect(RectF::new(face.right(), face.y, cx.one_px(), face.height), theme.colors.borders.default, layer, None);
            }
            Some(face)
        } else if let Some((recipe, surface)) = recipe.zip(surface) {
            let face = self
                .displayed_face(i, rect.translate(-scroll.0, -scroll.1), cx.scale_factor, true)
                .translate(scroll.0, scroll.1);
            let active_neighbor_on_right = self.active_tab.filter(|_| !is_active && !self.reordering).and_then(|active| {
                if self.tabs.get(i + 1).is_some_and(|tab| tab.id == active) {
                    Some(true)
                } else if i > 0 && self.tabs[i - 1].id == active {
                    Some(false)
                } else {
                    None
                }
            });
            paint_tab_face(cx, face, recipe, is_active, surface, active_neighbor_on_right, contact, layer);
            Some(face)
        } else {
            let attached = contact.filter(|c| is_active && c.joined.iter().next().is_some());
            let bg = if let Some(attached) = attached {
                attached.fill
            } else if is_active {
                controls.background_pressed
            } else if is_hovered {
                controls.background_hover
            } else {
                controls.background
            };
            cx.scene.push_rect(abs_rect, bg, layer, None);
            if is_active {
                let indicator_height = 2.0;
                let indicator_rect = RectF::new(abs_rect.x, abs_rect.bottom() - indicator_height, abs_rect.width, indicator_height);
                let mut indicator = Rects::default();
                indicator.add(indicator_rect);
                if let Some(attached) = attached {
                    for run in attached.joined.iter() {
                        indicator.subtract(RectF::new(run.x, indicator_rect.y, run.width, indicator_rect.height));
                    }
                }
                for run in indicator.iter() {
                    cx.scene.push_rect(run, theme.colors.borders.focus, layer + 1, None);
                }
            }
            None
        };

        // Text label
        let text_color = if !*enabled || ((mechanical || self.axis == Axis::Vertical) && self.disabled) {
            theme.colors.typography.muted
        } else if mechanical {
            theme.colors.typography.primary
        } else {
            controls.text
        };
        let font = if is_active && *enabled {
            theme.ui_text(font_size, crate::platform::font_manager::DesktopFont::SemiBold)
        } else {
            theme.ui_body(font_size)
        };
        let run = font.shape(cx.text_engine, label);
        let gap = theme.tab_padding_x() * 0.5;
        let text_width = if entry.display == TabDisplay::Icon { 0.0 } else { run.width };
        let icon_width = if entry.display == TabDisplay::Text {
            0.0
        } else {
            font_size + if text_width > 0.0 { gap } else { 0.0 }
        };
        let dirty_width = if entry.dirty { font_size * 0.5 + gap } else { 0.0 };
        let content_width = text_width + icon_width + dirty_width;
        let start = if self.axis == Axis::Vertical && entry.display != TabDisplay::Icon {
            primary.x + theme.tab_padding_x()
        } else {
            primary.x + (primary.width - content_width) * 0.5
        };
        let text_y = primary.y + (primary.height - run.height) * 0.5;
        let text_x = start + icon_width;
        let content_layer = layer + if mechanical { 6 } else { 1 };

        // Display controls icon/text emission; dirty is a separate passive mark.
        if entry.display != TabDisplay::Text {
            if let Some(glyph) = entry.icon.and_then(|icon| cx.icon_registry.get_for_size(icon, font_size)) {
                cx.scene
                    .push_icon(glyph, start, primary.center().y - font_size * 0.5, font_size, text_color, content_layer);
            }
        }

        if entry.display != TabDisplay::Icon {
            cx.scene
                .push_text_with_backgrounds(&run, text_x, text_y, text_color, vec![], content_layer, None);
        }

        if entry.dirty {
            let diameter = (font_size * 0.3).max(cx.one_px());
            cx.scene.push_rounded_rect(
                RectF::new(start + content_width - font_size * 0.5, primary.center().y - diameter * 0.5, diameter, diameter),
                text_color,
                RoundedCorners::uniform(diameter * 0.5),
                content_layer,
                None,
            );
        }

        if focused {
            if let Some(face) = face {
                let caption = RectF::new(start, text_y, content_width, run.height);
                let mut focus_face = if self.composed { face.intersection(&primary).unwrap_or_default() } else { face };
                let pixel = cx.one_px();
                let selected_rule = snap_to_physical(2.0, cx.scale_factor).max(pixel);
                if mechanical && is_active && self.axis == Axis::Vertical {
                    // Keep the focus perimeter and its fallback mark off the leading rule.
                    let inset = selected_rule.min(focus_face.width);
                    focus_face.x += inset;
                    focus_face.width -= inset;
                }
                let desktop_cue = (mechanical && theme.ordinary_control_focus()).then(|| {
                    // SPEC-HAL-012 INV-012-DESKTOP-STATE. Reserve the shared
                    // rail, selection stripe and actual shaped caption.
                    let top = if is_active && self.axis == Axis::Horizontal { selected_rule } else { pixel };
                    let cue = RectF::new(focus_face.x + pixel, focus_face.y + top, focus_face.width - 2.0 * pixel, focus_face.height - top - pixel);
                    let clearance = (caption.x - cue.x)
                        .min(cue.right() - caption.right())
                        .min(caption.y - cue.y)
                        .min(cue.bottom() - caption.bottom());
                    (cue, clearance)
                });
                if let Some((cue, clearance)) = desktop_cue.filter(|(_, clearance)| *clearance >= cx.one_px()) {
                    cx.paint_control_focus(cue, 1.0, clearance, self.captured, layer + 7);
                } else if let Some((mark, corners)) = tab_focus_mark(focus_face, rect, caption, abs_rect.center().y, stroke, cx.scale_factor) {
                    // The small mark keeps the original active perimeter distinct.
                    let ink = if mechanical { theme.tab_focus_color() } else { theme.colors.borders.focus };
                    cx.scene.push_rounded_rect(mark, ink, corners, layer + 7, None);
                }
            } else {
                cx.scene
                    .push_border_rect(abs_rect, theme.colors.borders.focus, stroke, if layer == LAYER_CONTENT { LAYER_FOCUS } else { layer + 7 }, None);
            }
        }
    }
}

pub(crate) fn paint_base(theme: &Theme, cx: &mut PaintContext, rect: RectF, axis: Axis, contact: Option<&TabsContact>) -> Option<TabBarRecipe> {
    let mut recipe = theme.tab_bar_recipe();
    if let (Some(recipe), Some(contact)) = (&mut recipe, contact) {
        if contact.joined.iter().next().is_some() {
            // A joined stock face uses the contact fill at every stop.
            for stop in &mut recipe.selected.face.stops {
                stop.color = contact.fill;
            }
        }
    }

    let scroll = contact.map_or((0.0, 0.0), |c| c.scroll);
    let rail_y = snap_to_physical(rect.bottom() - scroll.1, cx.scale_factor) + scroll.1 - cx.one_px();
    if let Some(recipe) = &recipe {
        cx.scene.push_gradient_rect(rect, 0.0, &recipe.rail, LAYER_CONTENT, None);
        if axis == Axis::Horizontal {
            let mut rail = Rects::default();
            rail.add(RectF::new(rect.x, rail_y, rect.width, cx.one_px()));
            if let Some(contact) = contact {
                for cut in contact.rail_cuts.iter() {
                    rail.subtract(cut)
                }
            }
            for run in rail.iter() {
                cx.scene.push_rect(run, recipe.boundary, LAYER_CONTENT + 1, None);
            }
        } else {
            let x = snap_to_physical(rect.right(), cx.scale_factor) - cx.one_px();
            cx.scene
                .push_rect(RectF::new(x, rect.y, cx.one_px(), rect.height), recipe.boundary, LAYER_CONTENT + 1, None);
        }
    }

    recipe
}

pub(crate) fn paint_static(theme: &Theme, cx: &mut PaintContext, rect: RectF, visual: &TabsVisual<'_>) {
    if visual.tabs.is_empty() {
        return;
    }
    cx.scene.begin_clip(rect, None);
    let recipe = paint_base(theme, cx, rect, visual.axis, None);
    for index in 0..visual.tabs.len() {
        visual.paint_entry(theme, cx, rect, index, LAYER_CONTENT, recipe.as_ref(), None);
    }
    cx.scene.end_clip();
}
