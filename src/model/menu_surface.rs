// RFC-HAL-223: MenuSurface Contract
// Centralized menu interaction authority.
// Owns items, highlighted index, open/closed state.
// Emits MenuItemId on activation to external sink.
// No knowledge of which widget hosts it. No persistent state after dismissal.

use std::cell::Cell;
use std::rc::Rc;

use crate::model::menu_item::{MenuItem, MenuItemId};

/// Height of a separator item in the menu surface.
pub const SEPARATOR_HEIGHT: f32 = 7.0;

/// Centralized menu interaction state per RFC-HAL-223.
/// All menu interaction logic lives here. Widget layer delegates to this.
pub struct MenuSurface {
    open: bool,
    items: Vec<MenuItem>,
    highlighted_index: Option<usize>,
    selection_sink: Rc<Cell<Option<MenuItemId>>>,
}

impl MenuSurface {
    pub fn new(selection_sink: Rc<Cell<Option<MenuItemId>>>) -> Self {
        Self {
            open: false,
            items: Vec::new(),
            highlighted_index: None,
            selection_sink,
        }
    }

    /// Open with the given items. Previous state fully replaced.
    pub fn show(&mut self, items: Vec<MenuItem>) {
        self.items = items;
        self.highlighted_index = None;
        self.open = true;
    }

    /// Close and fully reset. Items cleared, no state survives.
    pub fn dismiss(&mut self) {
        self.open = false;
        self.items.clear();
        self.highlighted_index = None;
    }

    /// Emit specific id to external sink, then dismiss. Zero retention.
    pub fn select_id(&mut self, id: MenuItemId) {
        self.selection_sink.set(Some(id));
        self.dismiss();
    }

    /// Select the currently highlighted item (if any). Used by keyboard Enter/Space.
    pub fn select_highlighted(&mut self) {
        if let Some(idx) = self.highlighted_index {
            if let Some(MenuItem::ActionRow { id, .. }) = self.items.get(idx) {
                let id = *id;
                self.select_id(id);
            }
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn items(&self) -> &[MenuItem] {
        &self.items
    }

    pub fn highlighted_index(&self) -> Option<usize> {
        self.highlighted_index
    }

    /// Navigate highlight forward (Down) or backward (Up), wrapping, skipping separators.
    pub fn navigate(&mut self, forward: bool) {
        let len = self.items.len();
        if len == 0 {
            return;
        }
        let start = match self.highlighted_index {
            Some(i) => {
                if forward {
                    (i + 1) % len
                } else {
                    (i + len - 1) % len
                }
            }
            None => {
                if forward {
                    0
                } else {
                    len - 1
                }
            }
        };
        for step in 0..len {
            let idx = if forward {
                (start + step) % len
            } else {
                (start + len - step) % len
            };
            if matches!(self.items[idx], MenuItem::ActionRow { .. }) {
                self.highlighted_index = Some(idx);
                return;
            }
        }
    }

    /// Compute total popup height from items.
    pub fn compute_popup_height(&self, row_height: f32) -> f32 {
        self.items
            .iter()
            .map(|item| match item {
                MenuItem::ActionRow { .. } => row_height,
                MenuItem::Separator => SEPARATOR_HEIGHT,
            })
            .sum()
    }

    /// Hit-test: find item at given y position (popup-local coords).
    pub fn item_at_y(&self, y: f32, row_height: f32) -> Option<(usize, MenuItemId)> {
        let mut cursor = 0.0;
        for (i, item) in self.items.iter().enumerate() {
            let h = match item {
                MenuItem::ActionRow { .. } => row_height,
                MenuItem::Separator => SEPARATOR_HEIGHT,
            };
            if y >= cursor && y < cursor + h {
                return match item {
                    MenuItem::ActionRow { id, .. } => Some((i, *id)),
                    MenuItem::Separator => None,
                };
            }
            cursor += h;
        }
        None
    }

    /// Handle pointer down in popup-local coordinates. Returns true if consumed.
    pub fn handle_pointer_down(
        &mut self,
        popup_x: f32,
        popup_y: f32,
        popup_width: f32,
        popup_height: f32,
        row_height: f32,
        is_primary: bool,
    ) -> bool {
        let in_popup =
            popup_x >= 0.0 && popup_x < popup_width && popup_y >= 0.0 && popup_y < popup_height;

        if !in_popup {
            self.dismiss();
            return true;
        }

        if !is_primary {
            return true;
        }

        if let Some((_idx, id)) = self.item_at_y(popup_y, row_height) {
            self.select_id(id);
        }
        true
    }

    /// Handle pointer move in popup-local coordinates.
    pub fn handle_pointer_move(
        &mut self,
        popup_x: f32,
        popup_y: f32,
        popup_width: f32,
        popup_height: f32,
        row_height: f32,
    ) -> bool {
        let in_popup =
            popup_x >= 0.0 && popup_x < popup_width && popup_y >= 0.0 && popup_y < popup_height;

        if in_popup {
            self.highlighted_index = self.item_at_y(popup_y, row_height).map(|(idx, _)| idx);
        } else {
            self.highlighted_index = None;
        }
        true
    }
}
