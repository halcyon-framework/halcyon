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
use std::collections::HashMap;
use std::rc::Rc;

use crate::model::menu_item::{MenuItem, MenuItemId};
use crate::runtime::actions::{
    ActionActivationToken, ActionAvailability, ActionExposure, ActionMark, ActionProjection,
    ActionRefusal,
};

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
    activation_revision: u64,
    item_projection_revision: u64,
    authored_actions: Option<Vec<MenuItem>>,
    action_bindings: Vec<(MenuItemId, ActionExposure)>,
    action_projections: HashMap<MenuItemId, Option<ActionProjection>>,
    marks: HashMap<MenuItemId, ActionMark>,
    action_activation: Option<ActionActivationToken>,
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
            activation_revision: 0,
            item_projection_revision: 0,
            authored_actions: None,
            action_bindings: Vec::new(),
            action_projections: HashMap::new(),
            marks: HashMap::new(),
            action_activation: None,
        }
    }

    /// Open with the given items. Previous state fully replaced.
    /// Selection sink cleared — no stale intent from prior lifetime.
    pub fn show(&mut self, items: Vec<MenuItem>) {
        self.session = self.session.checked_add(1).expect("menu session exhausted");
        self.selection_sink.set(None);
        self.clear_actions();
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
        self.clear_actions();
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
        if let Some(projection) = self.action_projections.get(&id) {
            let Some(token) = projection.as_ref().map(|p| p.activation) else { return };
            self.dismiss();
            self.action_activation = Some(token);
        } else {
            self.dismiss();
            self.selection_sink.set(Some(id));
        }
    }

    fn clear_actions(&mut self) {
        self.authored_actions = None;
        self.action_bindings.clear();
        self.action_projections.clear();
        self.marks.clear();
        self.action_activation = None;
    }

    pub(crate) fn validate_action_bindings(
        items: &[MenuItem],
        bindings: &[(MenuItemId, ActionExposure)],
    ) -> Result<(), ActionRefusal> {
        let mut ids = std::collections::HashSet::with_capacity(bindings.len());
        for (id, exposure) in bindings {
            if !ids.insert(*id) || exposure.request.id().is_engine_action()
                || !matches!(crate::model::menu_model::find_row(items, *id),
                    Some(MenuItem::ActionRow { submenu: None, .. }))
            {
                return Err(ActionRefusal::InvalidRequest);
            }
        }
        Ok(())
    }

    pub(crate) fn show_actions(
        &mut self,
        items: Vec<MenuItem>,
        bindings: Vec<(MenuItemId, ActionExposure)>,
    ) {
        self.show_projected_actions(items, bindings.iter().map(|(id, _)| *id));
        self.action_bindings = bindings;
    }

    pub(crate) fn show_projected_actions(
        &mut self,
        items: Vec<MenuItem>,
        slots: impl ExactSizeIterator<Item = MenuItemId>,
    ) {
        if slots.len() == 0 {
            self.show(items);
            return;
        }
        self.show(Vec::new());
        self.action_projections.extend(slots.map(|id| (id, None)));
        self.authored_actions = Some(items);
        self.reproject_actions();
    }

    pub(crate) fn action_bindings(&self) -> &[(MenuItemId, ActionExposure)] {
        &self.action_bindings
    }

    pub(crate) fn publish_actions(
        &mut self,
        projections: Vec<(MenuItemId, Option<ActionProjection>)>,
    ) -> bool {
        let mut changed = false;
        let mut retire = false;
        let activation = |projection: &Option<ActionProjection>| projection.as_ref().map(|p| {
            (p.activation, p.facts.availability == ActionAvailability::Enabled)
        });
        for (id, next) in projections {
            if let Some(current) = self.action_projections.get_mut(&id)
                && *current != next
            {
                retire |= activation(current) != activation(&next)
                    || hidden_action(current.as_ref()) != hidden_action(next.as_ref());
                *current = next;
                changed = true;
            }
        }
        if changed {
            self.reproject_actions();
            self.projection_changed(retire);
        }
        changed
    }

    fn reproject_actions(&mut self) {
        let Some(items) = &self.authored_actions else { return };
        let mut marks = HashMap::new();
        for (&id, action) in &self.action_projections {
            if let Some(action) = action && action.facts.mark != ActionMark::None {
                marks.insert(id, action.facts.mark);
            }
        }
        let projected = project_action_items(items, &self.action_projections);
        self.replace_items(projected, marks);
    }

    fn replace_items(&mut self, items: Vec<MenuItem>, marks: HashMap<MenuItemId, ActionMark>) {
        let old_path = (0..self.level_count()).map(|level| {
            (
                self.parent_index(level).and_then(|index| row_id(self.items_at_level(level - 1).get(index))),
                self.highlighted_at_level(level).and_then(|index| row_id(self.items_at_level(level).get(index))),
            )
        }).collect::<Vec<_>>();
        self.items = items;
        self.marks = marks;
        self.item_projection_revision = self.item_projection_revision.checked_add(1)
            .expect("menu item projection revision exhausted");
        self.chain.clear();
        self.highlighted_index = old_path.first().and_then(|(_, highlighted)| {
            enabled_index(&self.items, *highlighted)
        });
        for (level, (branch, highlighted)) in old_path.into_iter().skip(1).enumerate() {
            let Some(parent_index) = enabled_index(self.items_at_level(level), branch) else { break };
            let Some(MenuItem::ActionRow { submenu: Some(children), .. }) =
                self.items_at_level(level).get(parent_index) else { break };
            self.chain.push(MenuLevel { parent_index, highlighted: enabled_index(children, highlighted) });
        }
    }

    pub(crate) fn show_host_projection(&mut self, items: Vec<MenuItem>, marks: HashMap<MenuItemId, ActionMark>) {
        self.show(items);
        self.marks = marks;
    }

    pub(crate) fn refresh_host_projection(
        &mut self, items: Vec<MenuItem>, marks: HashMap<MenuItemId, ActionMark>, retire: bool,
    ) {
        self.replace_items(items, marks);
        self.projection_changed(retire);
    }

    pub(crate) fn action_mark(&self, id: MenuItemId) -> ActionMark {
        self.marks.get(&id).copied().unwrap_or_default()
    }

    pub(crate) fn take_action_activation(&mut self) -> Option<ActionActivationToken> {
        self.action_activation.take()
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
        self.projection_changed(true);
    }
    fn projection_changed(&mut self, retire: bool) {
        self.revision = self
            .revision
            .checked_add(1)
            .expect("menu session revision exhausted");
        if retire {
            self.activation_revision = self.activation_revision.checked_add(1)
                .expect("menu activation revision exhausted");
        }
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
    pub(crate) fn activation_revision(&self) -> u64 {
        self.activation_revision
    }
    pub(crate) fn item_projection_revision(&self) -> u64 {
        self.item_projection_revision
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

fn row_id(row: Option<&MenuItem>) -> Option<MenuItemId> {
    match row {
        Some(MenuItem::ActionRow { id, .. }) => Some(*id),
        _ => None,
    }
}

fn enabled_index(items: &[MenuItem], id: Option<MenuItemId>) -> Option<usize> {
    let id = id?;
    items.iter().position(|item| row_id(Some(item)) == Some(id) && MenuSurface::enabled(item))
}

fn hidden_action(action: Option<&ActionProjection>) -> bool {
    action.is_some_and(|p| p.facts.availability == ActionAvailability::Hidden)
}

fn project_action_items(
    items: &[MenuItem],
    projections: &HashMap<MenuItemId, Option<ActionProjection>>,
) -> Vec<MenuItem> {
    items.iter().filter_map(|item| {
        let MenuItem::ActionRow { id, label, icon, shortcut, disabled, submenu } = item else {
            return Some(MenuItem::Separator);
        };
        let binding = projections.get(id);
        let action = binding.and_then(Option::as_ref);
        if binding.is_some() && (action.is_none() || hidden_action(action)) {
            return None;
        }
        Some(MenuItem::ActionRow {
            id: *id,
            label: if label.is_empty() {
                action.map_or_else(String::new, |p| p.label.clone())
            } else {
                label.clone()
            },
            icon: icon.or_else(|| action.and_then(|p| p.icon)),
            shortcut: if binding.is_some() {
                action.and_then(|p| p.shortcut).map(|key| key.to_display_string())
            } else {
                shortcut.clone()
            },
            disabled: *disabled || (binding.is_some() && !action.is_some_and(|p| {
                p.facts.availability == ActionAvailability::Enabled
            })),
            submenu: submenu.as_ref().map(|nested| project_action_items(nested, projections)),
        })
    }).collect()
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
