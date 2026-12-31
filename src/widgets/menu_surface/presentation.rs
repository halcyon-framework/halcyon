//! Row presentation shared by transient and retained command hosts.

use super::*;
use crate::core::math::Size;

impl MenuSurfaceOverlay {
    pub(super) fn row_rects(items: &[MenuItem], rect: RectF, row_height: f32, padding: f32) -> Vec<RectF> {
        let mut cursor = rect.y + padding;
        items
            .iter()
            .map(|item| {
                let height = if matches!(item, MenuItem::Separator) { SEPARATOR_HEIGHT } else { row_height };
                let row = RectF::new(rect.x, cursor, rect.width, height);
                cursor += height;
                row
            })
            .collect()
    }

    pub(super) fn paint_level(
        &self,
        cx: &mut PaintContext,
        surface: &MenuSurface,
        key: &ProjectionKey,
        level: usize,
        geometry: &LevelProjection,
        offset: (f32, f32),
    ) {
        let z = geometry.z;
        let bounds = geometry.rect.translate(offset.0, offset.1);
        cx.scene.push_rect(bounds, cx.theme.menu_surface(), z + 1, None);
        let outline = if cx.theme.desktop_menu() && (surface.is_retained() || (key.dropdown_root && level == 0)) {
            DESKTOP_MENU_OUTLINE_WIDTH
        } else {
            cx.one_px()
        };
        cx.scene.push_border_rect(bounds, cx.theme.menu_edge(), outline, z + 3, None);

        cx.scene.begin_clip(bounds, None);
        for (index, (item, local_row)) in surface.items_at_level(level).iter().zip(&geometry.rows).enumerate() {
            let translated_row = local_row.translate(offset.0, offset.1);
            let row = &translated_row;

            // Retained rows need their complete height inside the prepared panel.
            if surface.is_retained() && (row.y < bounds.y || row.bottom() > bounds.bottom()) {
                continue;
            }

            match item {
                MenuItem::Separator => cx.scene.push_rect(
                    RectF::new(row.x + 4.0, row.y + (row.height * 0.5).floor(), (row.width - 8.0).max(0.0), cx.one_px()),
                    if cx.theme.desktop_menu() { cx.theme.desktop_separator() } else { cx.theme.colors.borders.default },
                    z + 2,
                    None,
                ),
                MenuItem::ActionRow {
                    id,
                    label,
                    icon,
                    shortcut,
                    disabled,
                    submenu,
                } => {
                    let disabled = *disabled || submenu.as_ref().is_some_and(|items| items.is_empty());
                    let highlighted = if surface.is_retained() {
                        self.retained_hover.get().or(surface.highlighted_at_level(level))
                    } else {
                        surface.highlighted_at_level(level)
                    };
                    let selected = !disabled && highlighted == Some(index);
                    let pressed = !disabled
                        && self.active_press.get().is_some_and(|p| {
                            p.session == surface.session() && p.revision == surface.activation_revision() && p.level == level && p.index == index && p.id == *id
                        });

                    if selected || pressed {
                        cx.scene.push_rect(*row, cx.theme.colors.list.row_selected, z + 2, None);
                        if cx.theme.desktop_menu() {
                            let edge = cx.one_px();
                            let marker = RectF::new(row.x + edge, row.y, 3.0_f32.min((row.width - edge).max(0.0)), row.height);
                            cx.scene.push_rect(marker, cx.theme.desktop_selection_ink(), z + 3, None);
                        }
                    }

                    let color = if disabled {
                        cx.theme.disabled_control_ink()
                    } else if selected || pressed {
                        cx.theme.colors.list.text_selected
                    } else {
                        cx.theme.colors.list.text
                    };

                    let gutter = if geometry.has_branches { IconSize::S.logical_px() + 8.0 } else { 0.0 };
                    let mark_icon = match surface.action_mark(*id) {
                        ActionMark::On => Some(IconId::CHECK),
                        ActionMark::Mixed => Some(IconId::MINUS),
                        ActionMark::None | ActionMark::Off => None,
                    };

                    let mark_x = row.x + key.padding_x + gutter;
                    if let Some(def) = mark_icon.and_then(|id| cx.icon_registry.get_for_size(id, key.font.size)) {
                        cx.scene
                            .push_icon(def, mark_x, row.y + (row.height - key.font.size) * 0.5, key.font.size, color, z + 5);
                    }

                    let icon_x = mark_x + geometry.leading_mark_width;
                    if let Some(def) = icon.and_then(|icon| cx.icon_registry.get_for_size(icon, key.font.size)) {
                        cx.scene
                            .push_icon(def, icon_x, row.y + (row.height - key.font.size) * 0.5, key.font.size, color, z + 5);
                    }

                    let x = icon_x + geometry.leading_icon_width;
                    let font = key.font;
                    let hint = shortcut.as_ref().map(|hint| font.shape(cx.text_engine, hint));
                    let hint_width = hint.as_ref().map_or(0.0, |run| run.width + 16.0);
                    let right = row.right() - key.padding_x - gutter;

                    cx.scene.begin_clip(RectF::new(x, row.y, (right - hint_width - x).max(0.0), row.height), None);
                    let run = font.shape(cx.text_engine, label);
                    cx.scene
                        .push_text_with_backgrounds(&run, x, row.y + (row.height - run.height) * 0.5, color, vec![], z + 4, None);
                    cx.scene.end_clip();

                    if let Some(run) = hint {
                        cx.scene
                            .push_text_with_backgrounds(&run, right - run.width, row.y + (row.height - run.height) * 0.5, color, vec![], z + 6, None);
                    }

                    let left = geometry.children.get(index).and_then(|c| *c).is_some_and(|c| c.left);
                    if submenu.is_some()
                        && let Some(def) = cx.icon_registry.get(if left { IconId::CHEVRON_LEFT } else { IconId::CHEVRON_RIGHT })
                    {
                        let size = IconSize::S.logical_px();
                        let def = cx.icon_registry.presentation(def, size);
                        cx.scene.push_icon(
                            def,
                            if left { row.x + key.padding_x + 4.0 } else { row.right() - key.padding_x - gutter + 4.0 },
                            row.y + (row.height - size) * 0.5,
                            size,
                            color,
                            z + 5,
                        );
                    }
                }
            }
        }
        cx.scene.end_clip();
    }

    pub(crate) fn prepare_retained(&self, text: &mut dyn TextEngine, theme: &Theme, surface: &MenuSurface, size: Size) {
        debug_assert!(surface.is_retained());

        let (padding_x, padding_y) = theme.menu_padding();
        let bounds = RectF::new(0.0, 0.0, size.width, size.height);
        let key = ProjectionKey {
            revision: surface.projection_revision(),
            session: surface.session(),
            item_projection_revision: surface.item_projection_revision(),
            anchor: (0.0, 0.0),
            min_width: size.width,
            owner: bounds,
            viewport: bounds,
            font: theme.ui_body(theme.typography.font_size),
            row_height: theme.list_geom.row_height_min.max(MENU_ROW_HEIGHT_MIN),
            padding_x: padding_x.max(MENU_PADDING_X_MIN),
            padding_y,
            dropdown_root: false,
        };

        let mut current = self.projection.borrow_mut();

        // Exact preparation keys keep repeated layout quiescent.
        if current.as_ref().is_some_and(|p| p.key == key) {
            return;
        }

        // Only geometry changes retire the pending press here.
        if current.as_ref().is_none_or(|p| !p.key.same_geometry(key)) {
            self.reset_press();
        }

        let (_, _, icons, marks) = Self::measure_items(text, theme, surface.items(), 0.0, |id| surface.action_mark(id));
        let rows = Self::row_rects(surface.items(), bounds, key.row_height, key.padding_y);

        // Publish the prepared rows and shared content gutters together.
        *current = Some(MenuProjection {
            key,
            levels: vec![LevelProjection {
                rect: bounds,
                rows,
                z: 0,
                parent_index: None,
                has_branches: false,
                leading_icon_width: icons,
                leading_mark_width: marks,
                children: Vec::new(),
            }],
        });
    }

    pub(crate) fn paint_retained(&self, cx: &mut PaintContext, surface: &MenuSurface, rect: RectF) {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }

        let projection = self.projection.borrow();

        // Layout's projection must still describe the current menu offer.
        let Some(p) = projection.as_ref().filter(|p| p.key.revision == surface.projection_revision()) else {
            return;
        };

        cx.scene.begin_clip(rect, None);
        if let Some(level) = p.levels.first() {
            self.paint_level(cx, surface, &p.key, 0, level, (rect.x, rect.y));
        }
        cx.scene.end_clip();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::font_manager_text_engine::FontManagerTextEngine;
    use std::rc::Rc;

    #[test]
    fn menu_list_and_popup_use_identical_prepared_rows_and_paint_inputs() {
        let rows = vec![
            MenuItem::ActionRow {
                id:       8,
                label:    "Inspect".into(),
                icon:     Some(IconId::CHECK),
                shortcut: Some("Enter".into()),
                disabled: false,
                submenu:  None,
            },
            MenuItem::Separator,
            MenuItem::ActionRow {
                id:       19,
                label:    "Unavailable".into(),
                icon:     None,
                shortcut: None,
                disabled: true,
                submenu:  None,
            },
        ];
        for theme in [Theme::dark(), Theme::light()] {
            let mut text = FontManagerTextEngine::new();
            let retained = MenuSurface::retained(rows.clone(), Rc::new(Cell::new(None)));
            let mut popup = MenuSurface::new(Rc::new(Cell::new(None)));
            popup.show(rows.clone());
            let natural = MenuSurfaceOverlay::compute_popup_rect(&mut text, &theme, &retained, (0.0, 0.0), 230.0);
            let inline_rows = MenuSurfaceOverlay::new();
            inline_rows.prepare_retained(&mut text, &theme, &retained, Size::new(natural.width, natural.height));
            let popup_rows = MenuSurfaceOverlay::new();
            popup_rows.prepare(&mut text, &theme, &popup, (0.0, 0.0), 230.0, natural, RectF::new(0.0, 0.0, 800.0, 600.0));
            let inline = inline_rows.projection.borrow();
            let popup = popup_rows.projection.borrow();
            let inline = inline.as_ref().unwrap();
            let popup = popup.as_ref().unwrap();
            assert_eq!(inline.levels[0].rows, popup.levels[0].rows);
            assert_eq!(inline.levels[0].rect, popup.levels[0].rect);
            assert_eq!(inline.levels[0].leading_icon_width, popup.levels[0].leading_icon_width);
            assert_eq!(inline.levels[0].leading_mark_width, popup.levels[0].leading_mark_width);
            assert_eq!(inline.key.font, popup.key.font);
            assert_eq!(inline.key.padding_x, popup.key.padding_x);
            assert!(!retained.is_open());
        }
    }
}
