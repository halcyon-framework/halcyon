// SPEC-HAL-223: MenuSurface Contract
// Centralized menu interaction authority.
// Owns items, highlighted index, open/closed state.
// Emits MenuItemId on activation to external sink.
// No knowledge of which widget hosts it. No persistent state after dismissal.
//
// INV-F1: MenuSurface is the sole interaction authority for all menu widgets.
// INV-C1: No geometry, hit-testing, or popup metrics. Index-and-intent only.
// INV-C2: Selection sink cleared on every dismissal — no stale intent survives.
// INV-C3: Highlighted index cleared on every dismissal path.
// INV-H1: All pointer/keyboard → index resolution happens in MenuSurfaceOverlay.

use std::cell::Cell;
use std::rc::Rc;

use crate::model::menu_item::{MenuItem, MenuItemId};

/// Centralized menu interaction state per SPEC-HAL-223.
/// All menu interaction logic lives here. Widget layer delegates to this.
/// Operates strictly on indices and intent — no geometry parameters allowed.
pub struct MenuSurface {
    open: bool,
    items: Vec<MenuItem>,
    highlighted_index: Option<usize>,
    selection_sink: Rc<Cell<Option<MenuItemId>>>,
    chain: Vec<MenuLevel>,
    revision: u64,
    session: u64,
    visual_revision: u64,
}

struct MenuLevel {
    parent_index: usize,
    highlighted: Option<usize>,
}

impl MenuSurface {
    pub fn new(selection_sink: Rc<Cell<Option<MenuItemId>>>) -> Self {
        Self {
            open: false,
            items: Vec::new(),
            highlighted_index: None,
            selection_sink,
            chain: Vec::new(),
            revision: 0,
            session: 0,
            visual_revision: 0,
        }
    }

    /// Open with the given items. Previous state fully replaced.
    /// Selection sink cleared — no stale intent from prior lifetime.
    pub fn show(&mut self, items: Vec<MenuItem>) {
        self.session = self.session.checked_add(1).expect("menu session exhausted");
        self.selection_sink.set(None);
        self.items = items;
        self.highlighted_index = None;
        self.open = true;
        self.chain.clear();
        self.bump_revision();
    }

    /// Close and fully reset. Items cleared, no state survives.
    /// Selection sink cleared — no stale intent survives dismissal.
    pub fn dismiss(&mut self) {
        self.open = false;
        self.items.clear();
        self.highlighted_index = None;
        self.selection_sink.set(None);
        self.chain.clear();
        self.bump_revision();
    }

    /// Emit specific id to external sink, then dismiss. Zero retention.
    /// Dismiss runs first (clears sink), then sink is written — emitted value survives
    /// for consumer to read. Next show() clears stale intent (INV-C2).
    pub fn select_id(&mut self, id: MenuItemId) {
        if !self.open || !(0..self.level_count()).any(|level| self.items_at_level(level).iter().any(|item|
            matches!(item, MenuItem::ActionRow { id: actual, disabled: false, submenu: None, .. } if *actual == id))) {
            return;
        }
        self.dismiss();
        self.selection_sink.set(Some(id));
    }

    /// Select the currently highlighted item (if any). Used by keyboard Enter/Space.
    pub fn select_highlighted(&mut self) {
        let level = self.chain.len();
        if let Some(index) = self.highlighted_at_level(level) {
            self.activate_at_level(level, index);
        }
    }

    /// Activate item at the given index. Used by overlay after hit-testing.
    pub fn activate_index(&mut self, index: usize) {
        self.activate_at_level(0, index);
    }

    /// Set highlighted index directly. Used by overlay after pointer hit-testing.
    pub fn set_highlighted(&mut self, index: Option<usize>) {
        self.set_level_highlight(0, index);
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
    pub fn navigate_highlight(&mut self, forward: bool) {
        let level = self.chain.len();
        let items = self.items_at_level(level);
        let len = items.len();
        if len == 0 {
            return;
        }
        let start = match self.highlighted_at_level(level) {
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
            if Self::enabled(&items[idx]) {
                self.set_level_highlight(level, Some(idx));
                return;
            }
        }
    }

    fn enabled(item: &MenuItem) -> bool {
        matches!(item, MenuItem::ActionRow { disabled: false, submenu, .. }
            if submenu.as_ref().is_none_or(|items| !items.is_empty()))
    }
    fn bump_revision(&mut self) {
        self.revision = self
            .revision
            .checked_add(1)
            .expect("menu session revision exhausted");
        self.bump_visual();
    }
    fn bump_visual(&mut self) {
        self.visual_revision = self
            .visual_revision
            .checked_add(1)
            .expect("menu visual revision exhausted");
    }
    pub(crate) fn visual_revision(&self) -> u64 {
        self.visual_revision
    }
    pub(crate) fn projection_revision(&self) -> u64 {
        self.revision
    }
    pub(crate) fn session(&self) -> u64 {
        self.session
    }
    pub(crate) fn clear_hover(&mut self) {
        self.set_level_highlight(self.chain.len(), None);
    }
    pub(crate) fn level_count(&self) -> usize {
        if self.open { self.chain.len() + 1 } else { 0 }
    }
    pub(crate) fn parent_index(&self, level: usize) -> Option<usize> {
        self.chain
            .get(level.checked_sub(1)?)
            .map(|level| level.parent_index)
    }
    pub(crate) fn items_at_level(&self, level: usize) -> &[MenuItem] {
        let mut items = self.items.as_slice();
        for child in self.chain.iter().take(level) {
            let Some(MenuItem::ActionRow {
                submenu: Some(next),
                disabled: false,
                ..
            }) = items.get(child.parent_index)
            else {
                return &[];
            };
            items = next;
        }
        if level > self.chain.len() { &[] } else { items }
    }
    pub(crate) fn highlighted_at_level(&self, level: usize) -> Option<usize> {
        if level == 0 {
            self.highlighted_index
        } else {
            self.chain
                .get(level - 1)
                .and_then(|child| child.highlighted)
        }
    }
    fn set_level_highlight(&mut self, level: usize, index: Option<usize>) {
        if self.highlighted_at_level(level) == index {
            return;
        }
        if level == 0 {
            self.highlighted_index = index;
        } else if let Some(child) = self.chain.get_mut(level - 1) {
            child.highlighted = index;
        }
        self.bump_visual();
    }
    fn truncate_after(&mut self, level: usize) {
        if self.chain.len() > level {
            self.chain.truncate(level);
            self.bump_revision();
        }
    }
    fn open_branch(&mut self, level: usize, index: usize, focus: bool) {
        let Some(MenuItem::ActionRow {
            disabled: false,
            submenu: Some(items),
            ..
        }) = self.items_at_level(level).get(index)
        else {
            return;
        };
        if items.is_empty() {
            return;
        }
        let first = focus
            .then(|| items.iter().position(Self::enabled))
            .flatten();
        if self
            .chain
            .get(level)
            .is_some_and(|child| child.parent_index == index)
        {
            if focus {
                self.truncate_after(level + 1);
                self.set_level_highlight(level + 1, first);
            }
            return;
        }
        self.chain.truncate(level);
        self.chain.push(MenuLevel {
            parent_index: index,
            highlighted: first,
        });
        self.bump_revision();
    }
    pub(crate) fn hover_at_level(&mut self, level: usize, index: Option<usize>) {
        if level >= self.level_count() {
            return;
        }
        let enabled = index.filter(|index| {
            self.items_at_level(level)
                .get(*index)
                .is_some_and(Self::enabled)
        });
        self.set_level_highlight(level, enabled);
        if let Some(index) = enabled {
            if matches!(self.items_at_level(level).get(index), Some(MenuItem::ActionRow { submenu: Some(items), .. }) if !items.is_empty())
            {
                self.open_branch(level, index, false);
                return;
            }
        }
        self.truncate_after(level);
    }
    pub(crate) fn activate_at_level(&mut self, level: usize, index: usize) {
        if !self.open {
            return;
        }
        let Some(item) = self.items_at_level(level).get(index) else {
            return;
        };
        if !Self::enabled(item) {
            return;
        }
        match item {
            MenuItem::ActionRow {
                id, submenu: None, ..
            } => {
                let id = *id;
                self.select_id(id);
            }
            MenuItem::ActionRow {
                submenu: Some(_), ..
            } => {
                self.set_level_highlight(level, Some(index));
                self.open_branch(level, index, true);
            }
            MenuItem::Separator => {}
        }
    }
    pub(crate) fn navigate_right(&mut self) {
        let level = self.chain.len();
        if let Some(index) = self.highlighted_at_level(level) {
            self.open_branch(level, index, true);
        }
    }
    pub(crate) fn navigate_left(&mut self) {
        if self.chain.pop().is_some() {
            self.bump_revision();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    fn action(id: MenuItemId, disabled: bool) -> MenuItem {
        MenuItem::ActionRow {
            id,
            label: format!("Item {id}"),
            icon: None,
            shortcut: None,
            disabled,
            submenu: None,
        }
    }

    #[test]
    fn disabled_index_activation_emits_no_intent() {
        let sink = Rc::new(Cell::new(None));
        let mut surface = MenuSurface::new(Rc::clone(&sink));
        surface.show(vec![action(1, true)]);

        surface.activate_index(0);

        assert!(surface.is_open());
        assert_eq!(sink.get(), None);
    }

    #[test]
    fn disabled_highlight_activation_emits_no_intent() {
        let sink = Rc::new(Cell::new(None));
        let mut surface = MenuSurface::new(Rc::clone(&sink));
        surface.show(vec![action(1, true)]);
        surface.set_highlighted(Some(0));

        surface.select_highlighted();

        assert!(surface.is_open());
        assert_eq!(sink.get(), None);
    }

    #[test]
    fn keyboard_navigation_skips_disabled_rows_and_separators() {
        let sink = Rc::new(Cell::new(None));
        let mut surface = MenuSurface::new(sink);
        surface.show(vec![
            action(1, true),
            MenuItem::Separator,
            action(2, false),
            action(3, true),
        ]);

        surface.navigate_highlight(true);
        assert_eq!(surface.highlighted_index(), Some(2));

        surface.navigate_highlight(true);
        assert_eq!(surface.highlighted_index(), Some(2));
    }
}
