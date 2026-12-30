//! Standalone choice-menu allocation, publication and paint on one row basis.

use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct PopupRowWindow {
    pub first: usize,
    pub count: usize,
}

impl ComboBox {
    pub(super) fn permits_desktop_menu(&self) -> bool {
        !self.text_input_enabled
            && self.snapshot.groups.is_none()
            && self.snapshot.presentations.is_none()
            && self.input_surface_appearance.is_none()
            && self.frosted_glass.is_none()
    }

    pub(super) fn prepare_menu_layout(&mut self, cx: &mut LayoutContext) {
        let desktop = self.permits_desktop_menu()
            && cx.theme.desktop_menu()
            && cx.cell_editor_presentation() == crate::core::appearance::CellEditorPresentation::Standalone;
        if self.desktop_menu_layout != desktop {
            self.popup_rows.set(None);
        }
        self.desktop_menu_layout = desktop;
        if !self.menu_active() {
            return;
        }
        let label_font = cx.theme.ui_text(cx.theme.typography.font_size, DesktopFont::Medium);
        let detail_font = cx.theme.ui_body(cx.theme.typography.font_size);
        let mut widest = 0.0_f32;
        for row in 0..self.snapshot.display_len() {
            let (label, detail) = self.menu_label(row);
            let label = label_font.measure(cx.text_engine, label).0;
            let detail = detail.map_or(0.0, |text| detail_font.measure(cx.text_engine, text).0 + 8.0);
            widest = widest.max(35.0 + label + detail + 7.0);
        }
        self.menu_content_width.set(widest);
    }

    fn menu_label(&self, row: usize) -> (&str, Option<&str>) {
        if let Some(menu) = &self.snapshot.menu {
            let slot = &menu.slots[row];
            let label = slot
                .item
                .map_or_else(|| slot.unavailable.as_deref().unwrap_or(""), |item| self.snapshot.items[item].1.as_str());
            (label, slot.trailing.as_deref())
        } else {
            (self.snapshot.items[row].1.as_str(), None)
        }
    }

    pub(super) fn menu_available(trigger: RectF, viewport_height: f32) -> f32 {
        if trigger.bottom() <= 0.0 || trigger.y >= viewport_height {
            return 0.0;
        }
        trigger.y.max(viewport_height - trigger.bottom()).max(0.0)
    }

    pub(super) fn menu_event_available(&self, cx: &EventContext) -> f32 {
        cx.widget_viewport_rect()
            .map_or(0.0, |trigger| Self::menu_available(trigger, cx.viewport_size().1))
    }

    fn menu_fit_at(&self, first: usize, available: f32) -> PopupRowWindow {
        let mut low = 0;
        let mut high = self.visible_rows().min(self.snapshot.display_len().saturating_sub(first));
        while low < high {
            let count = low + (high - low).div_ceil(2);
            // Admission reserves complete rows. The preferred gap uses only
            // remaining space during placement, so it cannot exclude a row.
            if self.menu_height(first, count) <= available {
                low = count;
            } else {
                high = count - 1;
            }
        }
        PopupRowWindow { first, count: low }
    }

    fn menu_first_ending_at(&self, last: usize, available: f32) -> usize {
        let mut low = (last + 1).saturating_sub(self.visible_rows());
        let mut high = last;
        while low < high {
            let first = low + (high - low) / 2;
            if self.menu_height(first, last + 1 - first) <= available {
                high = first;
            } else {
                low = first + 1;
            }
        }
        low
    }

    pub(super) fn menu_window(&self, requested: usize, available: f32, reveal: Option<usize>) -> PopupRowWindow {
        let last = self.snapshot.display_len().saturating_sub(1);
        let mut window = self.menu_fit_at(requested.min(last), available);
        if window.count > 0 && window.first + window.count == last + 1 {
            window = self.menu_fit_at(self.menu_first_ending_at(last, available), available);
        }
        if let Some(target) = reveal.filter(|target| *target <= last) {
            if target < window.first {
                window = self.menu_fit_at(target, available);
            } else if target >= window.first + window.count {
                window = self.menu_fit_at(self.menu_first_ending_at(target, available), available);
            }
        }
        window
    }

    pub(super) fn publish_menu_window(&self, available: f32) -> usize {
        // Keyboard/hover revelation follows the existing highlighted identity.
        // A manual scroll selects the row anchor instead; no second ID is stored.
        let reveal = self
            .menu_reveal_highlight
            .then(|| {
                self.highlighted_id
                    .and_then(|id| self.snapshot.items.iter().position(|(candidate, _)| *candidate == id))
                    .map(|item| self.snapshot.display_row_for_item(item))
            })
            .flatten();
        let window = self.menu_window(self.popup_scroll_row, available, reveal);
        self.popup_rows.set(Some(window));
        window.count
    }

    pub(super) fn menu_geometry(&self, cx: &PaintContext, rect: RectF, rows: usize) -> PopupGeometry {
        let scroll = cx.cumulative_scroll_offset_for_paint();
        let viewport = cx.viewport_size();
        let trigger = rect.translate(-scroll.0, -scroll.1);
        let width = self
            .interaction_policy
            .resolve_width(rect.width, self.menu_content_width.get().max(150.0))
            .min(viewport.0)
            .max(0.0);
        let first = self.first_popup_row(rows);
        let full = self.menu_height(first, rows);
        let below = (viewport.1 - trigger.bottom()).max(0.0);
        let above = trigger.y.max(0.0);
        let preferred_gap = if self.desktop_menu_layout { 3.0 } else { 0.0 };
        let down = below >= full + preferred_gap || (above < full + preferred_gap && below >= above);
        let available = if down { below } else { above };
        let gap = preferred_gap.min((available - full).max(0.0));
        let height = full.min((available - gap).max(0.0)) * self.popup_presentation.reveal;
        let y = if down { trigger.bottom() + gap } else { trigger.y - gap - height };
        let geometry = PopupGeometry {
            control:     trigger,
            popup:       RectF::new(trigger.x.clamp(0.0, (viewport.0 - width).max(0.0)), y, width, height),
            full_height: full,
        };
        let snapped = geometry.snapped(cx.scale_factor);
        PopupGeometry {
            control: snapped.control.translate(scroll.0, scroll.1),
            popup: snapped.popup.translate(scroll.0, scroll.1),
            ..snapped
        }
    }

    pub(super) fn paint_choice_menu_overlay(&self, cx: &mut PaintContext, rect: RectF, owner: TreeWidgetId) {
        let scroll = cx.cumulative_scroll_offset_for_paint();
        let visual = cx.visual_rect_for_paint(owner, rect);
        let count = self.paint_visible_rows(cx, visual);
        let first = self.first_popup_row(count);
        let hit = self.popup_geometry(cx, rect, count);
        let geometry = if visual == rect { hit } else { self.popup_geometry(cx, visual, count) };
        let popup = geometry.popup;
        let layout = self.popup_scrollbar_layout(popup);
        let auto_hide = self.scrollbar_interaction.display_mode == PopupScrollbarPolicy::AutoHide;
        let (track, thumb) = self.popup_scrollbar_colors(cx.theme, if auto_hide { self.scrollbar_fade_alpha } else { 1.0 });
        let drawn = track.a > 0.0 || thumb.a > 0.0;
        if let Some(revision) = self.popup_input_revision() {
            cx.register_combo_popup_hit(
                OverlayHitRegion {
                    abs_rect:       hit.popup.translate(-scroll.0, -scroll.1),
                    owner_abs_rect: rect.translate(-scroll.0, -scroll.1),
                    widget_id:      owner,
                },
                revision,
                ComboPopupInputGeometry {
                    rows:          hit.popup.translate(-rect.x, -rect.y),
                    footer:        None,
                    visible_rows:  count,
                    first_row:     first,
                    scrollbar:     layout.map(|layout| ComboPopupScrollbar { layout, drawn }),
                    scroll_offset: scroll,
                },
            );
        }
        if popup.width <= 0.0 || popup.height <= 0.0 {
            return;
        }
        let theme = cx.theme;
        let selected = self.input_surface_appearance.as_ref();
        let surface = selected.map_or_else(|| theme.menu_surface(), InputSurfaceAppearance::popup_surface);
        // Match the stock inline selected face used by ordinary menu choices.
        // Authored input appearances retain their own popup highlight.
        let neutral = theme.desktop_button().then(|| theme.desktop_button_chrome(ControlChromeState::Selected));
        let candidate_fill =
            selected.map_or_else(|| neutral.and_then(|chrome| chrome.fill).unwrap_or(theme.colors.list.row_selected), InputSurfaceAppearance::popup_highlight);
        let candidate_edge = selected.map_or_else(|| neutral.map_or(theme.colors.borders.strong, |chrome| chrome.border_color), InputSurfaceAppearance::border);
        let edge = selected.map_or(theme.colors.borders.strong, InputSurfaceAppearance::border);
        let radius = selected.map_or(0.0, InputSurfaceAppearance::radius);
        let shadows = &theme.shadows;
        if self.desktop_menu_layout && shadows.popup_alpha > 0.0 {
            // The detached menu may cast beside and below its face, but cannot
            // shade its retained trigger or the trigger's focus/Capture cue.
            let viewport = cx.viewport_size();
            let top = if popup.y >= geometry.control.bottom() {
                geometry.control.bottom().max(scroll.1)
            } else {
                scroll.1
            };
            let bottom = if popup.bottom() <= geometry.control.y {
                geometry.control.y.min(scroll.1 + viewport.1)
            } else {
                scroll.1 + viewport.1
            };
            cx.scene.begin_clip(RectF::new(scroll.0, top, viewport.0, (bottom - top).max(0.0)), None);
            cx.scene.push_shadow(
                popup,
                radius,
                crate::core::paint::ShadowMode::Drop,
                (0.0, shadows.popup_offset_y),
                0.0,
                shadows.popup_blur,
                Color::BLACK.with_alpha(shadows.popup_alpha),
                LAYER_OVERLAY,
                None,
            );
            cx.scene.end_clip();
        }
        if let Some(glass) = &self.frosted_glass {
            if let Some((joined, corners)) = geometry.joined_surface_clip(radius, cx.one_px()) {
                cx.scene
                    .push_frosted_glass(joined, corners, glass, POPUP_SURFACE_LAYER, None)
                    .expect("admitted menu glass");
                self.paint_control(cx, visual, LAYER_OVERLAY);
            }
        }
        cx.scene.begin_clip(popup, Some(RoundedCorners::uniform(radius)));
        cx.scene
            .push_rounded_rect(popup, surface, RoundedCorners::uniform(radius), POPUP_SURFACE_LAYER, None);
        let accepted = self.selected_option();
        let candidate = self
            .highlighted_id
            .filter(|id| self.snapshot.items.iter().any(|(item, _)| item == id))
            .or(accepted);
        let right = layout.map_or(popup.right() - 4.0, |rail| rail.track.x - 4.0);
        // The layout-owned widest row includes seven pixels of trailing reserve.
        // Use one gutter decision for the entire offer, including offscreen rows.
        let gutter = self.menu_content_width.get() - 7.0 <= right - popup.x;
        let left = popup.x + if gutter { 35.0 } else { self.control_text_padding.max(6.0) };
        for row in first..first + count {
            let top = popup.y + self.menu_row_offset(first, row);
            if top >= popup.bottom() {
                break;
            }
            if row > first && self.snapshot.menu.as_ref().is_some_and(|menu| menu.slots[row].separator) {
                cx.scene.push_rect(
                    RectF::new(popup.x + 8.0, top - 3.0, (popup.width - 16.0).max(0.0), cx.one_px()),
                    theme.desktop_separator(),
                    POPUP_ROW_LAYER,
                    None,
                );
            }
            let item = match self.snapshot.display_row(row) {
                Some(ChoiceDisplayRow::Item(item)) => Some(item),
                _ => None,
            };
            let id = item.map(|item| self.snapshot.items[item].0);
            let (label, detail) = self.menu_label(row);
            let font = theme.ui_text(theme.typography.font_size, DesktopFont::Medium);
            let run = font.shape(cx.text_engine, label);
            let detail_run = detail.map(|detail| theme.ui_body(theme.typography.font_size).shape(cx.text_engine, detail));
            let detail_width = detail_run.as_ref().map_or(0.0, |run| run.width + 8.0);
            let show_detail = left + run.width + detail_width <= right;
            let label_right = right - if show_detail { detail_width } else { 0.0 };
            let row_rect = RectF::new(popup.x + if gutter { 23.0 } else { 1.0 }, top, (right - popup.x - if gutter { 23.0 } else { 1.0 }).max(0.0), ROW_HEIGHT);
            if id.is_some() && id == candidate {
                let radius = theme.geometry.button.radius.min(row_rect.width * 0.5).min(ROW_HEIGHT * 0.5);
                cx.scene
                    .push_rounded_rect(row_rect, candidate_edge, RoundedCorners::uniform(radius), POPUP_ROW_LAYER, None);
                let inset = RectF::new(row_rect.x + 1.0, row_rect.y + 1.0, (row_rect.width - 2.0).max(0.0), ROW_HEIGHT - 2.0);
                cx.scene
                    .push_rounded_rect(inset, candidate_fill, RoundedCorners::uniform((radius - 1.0).max(0.0)), POPUP_MATCH_LAYER, None);
            }
            if id.is_some() && id == accepted {
                if gutter {
                    if let Some(check) = cx.icon_registry.get_for_size(IconId::CHECK, 14.0) {
                        cx.scene
                            .push_icon(check, popup.x + 5.0, top + 5.0, 14.0, theme.colors.typography.primary, POPUP_MATCH_LAYER);
                    }
                } else {
                    cx.scene.push_rect(
                        RectF::new(popup.x + 2.0, top + 4.0, 3.0_f32.min((self.control_text_padding - 2.0).max(0.0)), ROW_HEIGHT - 8.0),
                        theme.colors.typography.secondary,
                        POPUP_MATCH_LAYER,
                        None,
                    );
                }
            }
            let ink = if item.is_none() {
                theme.disabled_control_ink()
            } else if id == candidate {
                theme.colors.typography.primary
            } else {
                theme.colors.typography.secondary
            };
            let y = top + compute_control_text_baseline_y(ROW_HEIGHT, run.ascent, run.descent, theme.typography.baseline_offset) - run.ascent;
            cx.scene.begin_clip(RectF::new(left, top, (label_right - left).max(0.0), ROW_HEIGHT), None);
            cx.scene.push_text_with_backgrounds(&run, left, y, ink, vec![], POPUP_TEXT_LAYER, None);
            cx.scene.end_clip();
            if show_detail && let Some(run) = detail_run {
                let y = top + compute_control_text_baseline_y(ROW_HEIGHT, run.ascent, run.descent, theme.typography.baseline_offset) - run.ascent;
                cx.scene
                    .push_text_with_backgrounds(&run, right - run.width - 3.0, y, theme.colors.typography.primary, vec![], POPUP_TEXT_LAYER, None);
            }
        }
        if let Some(layout) = layout.filter(|_| drawn) {
            cx.scene.push_rect(layout.track, track, POPUP_CHROME_LAYER, None);
            cx.scene.push_rect(layout.thumb, thumb, POPUP_CHROME_LAYER, None);
        }
        cx.scene.end_clip();
        cx.scene.push_border_rect(popup, edge, 1.0, POPUP_BORDER_LAYER, None);
    }
}
