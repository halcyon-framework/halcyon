//! Retained hosting qualifications for the shared row activation machinery.

use super::*;

impl MenuSurfaceOverlay {
    pub(crate) fn owns_pointer(&self, pointer: PointerId) -> bool {
        self.active_press.get().is_some_and(|press| press.pointer == pointer)
    }

    pub(crate) fn permits_pointer(&self, pointer: PointerId) -> bool {
        self.active_press.get().is_none_or(|press| press.pointer == pointer)
    }

    pub(crate) fn clear_retained_hover(&self) {
        self.retained_hover.set(None);
    }

    fn retained_index_rect(&self, surface: &MenuSurface, index: usize) -> Option<RectF> {
        let projection = self.projection.borrow();
        let p = projection
            .as_ref()
            .filter(|p| surface.is_retained() && p.key.revision == surface.projection_revision())?;
        let row = *p.levels.first()?.rows.get(index)?;
        (row.width > 0.0 && row.height > 0.0 && row.y >= p.key.viewport.y && row.bottom() <= p.key.viewport.bottom()).then_some(row)
    }

    pub(crate) fn retained_item_at(&self, surface: &MenuSurface, local: Point) -> Option<(MenuItemId, RectF)> {
        let (level, index) = self.hit(surface, local)?;
        if level != 0 {
            return None;
        }

        let MenuItem::ActionRow {
            id,
            disabled: false,
            submenu: None,
            ..
        } = surface.items().get(index)?
        else {
            return None;
        };

        Some((*id, self.retained_index_rect(surface, index)?))
    }

    pub(crate) fn retained_candidate(&self, surface: &MenuSurface) -> Option<MenuItemId> {
        match surface.items().get(self.retained_hover.get().or(surface.highlighted_index())?)? {
            MenuItem::ActionRow {
                id,
                disabled: false,
                submenu: None,
                ..
            } => Some(*id),
            _ => None,
        }
    }

    fn row_visible(row: RectF, visible: Option<RectF>) -> bool {
        visible.is_some_and(|clip| row.intersection(&clip).is_some() && row.y >= clip.y && row.bottom() <= clip.bottom())
    }

    pub(crate) fn activate_retained(&self, surface: &mut MenuSurface, id: MenuItemId, visible: Option<RectF>) -> bool {
        let Some(index) = surface
            .items()
            .iter()
            .position(|row| matches!(row, MenuItem::ActionRow { id: candidate, disabled: false, submenu: None, .. } if *candidate == id))
        else {
            return false;
        };

        // The original leaf must still occupy a fully presented row.
        if !self.retained_index_rect(surface, index).is_some_and(|row| Self::row_visible(row, visible)) {
            return false;
        }

        surface.activate_at_level(0, index);
        true
    }

    pub(crate) fn handle_retained_event_observed(
        &self,
        cx: &mut EventContext,
        surface: &mut MenuSurface,
        event: &Event,
        navigation: bool,
    ) -> (Option<bool>, bool) {
        let before = (surface.visual_revision(), self.active_press.get(), self.retained_hover.get());
        let visible = cx.owner_visible_region();

        let reply = match event {
            Event::Pointer(pe) => {
                // An armed press admits updates from its original pointer only.
                if !self.permits_pointer(pe.id) {
                    return (None, false);
                }

                // Qualify both the point and the complete row against presentation.
                let hit = visible
                    .filter(|clip| pe.local_pos.0 >= clip.x && pe.local_pos.0 < clip.right() && pe.local_pos.1 >= clip.y && pe.local_pos.1 < clip.bottom())
                    .and_then(|_| self.hit(surface, Point::new(pe.local_pos.0, pe.local_pos.1)))
                    .filter(|&(_, index)| self.retained_index_rect(surface, index).is_some_and(|row| Self::row_visible(row, visible)));

                match pe.kind {
                    PointerEventKind::Down => Some(self.down_hit(surface, hit, pe.button == Some(PointerButton::Primary), pe.id)),
                    PointerEventKind::Up => Some(self.up_hit(surface, hit, pe.button == Some(PointerButton::Primary), pe.id)),
                    PointerEventKind::Move => Some(self.motion_hit(surface, hit)),
                    _ => None,
                }
            }
            Event::Key(key) if key.is_down && navigation => {
                // Modified combinations stay outside ordinary list navigation.
                if key.modifiers.ctrl || key.modifiers.alt || key.modifiers.shift || key.modifiers.meta {
                    return (None, false);
                }

                match key.key_code {
                    KeyCode::Up | KeyCode::Down => {
                        self.reset_press();
                        self.clear_retained_hover();

                        // Navigate only through currently fully presented rows.
                        let eligible: Vec<_> = (0..surface.items().len())
                            .map(|index| self.retained_index_rect(surface, index).is_some_and(|row| Self::row_visible(row, visible)))
                            .collect();

                        surface.navigate_highlight_where(key.key_code == KeyCode::Down, |index| eligible[index]);
                        Some(true)
                    }
                    KeyCode::Enter | KeyCode::Space => {
                        if !key.is_repeat {
                            self.reset_press();
                            self.clear_retained_hover();

                            let id = surface
                                .highlighted_index()
                                .and_then(|index| surface.items().get(index))
                                .and_then(|row| match row {
                                    MenuItem::ActionRow { id, .. } => Some(*id),
                                    _ => None,
                                });

                            if let Some(id) = id {
                                self.activate_retained(surface, id, visible);
                            }
                        }

                        Some(true)
                    }
                    _ => None,
                }
            }
            _ => None,
        };

        self.settle_pointer_press(cx, event, before.1);

        (reply, before != (surface.visual_revision(), self.active_press.get(), self.retained_hover.get()))
    }
}
