// HAL-333: authored menu structure and local gates. Managed operation facts
// arrive from AppRoot and are projected to the existing native/in-window hosts.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::model::menu_item::{MenuItem, MenuItemId};
use crate::runtime::actions::{
    ActionActivationToken, ActionAvailability, ActionExposure, ActionId, ActionMark,
    ActionProjection, ActionRefusal, ActionRegistry,
};
#[cfg(target_os = "macos")]
use crate::runtime::actions::Shortcut;

/// Live, host-mirrored state of one item (SPEC-HAL-333 §1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuItemState {
    pub enabled: bool,
    /// None = not checkable (no check slot). Some(b) = checkable with value b.
    pub checked: Option<bool>,
}

/// One top-level menu title and its item tree.
pub struct MenuTitle {
    pub title: String,
    pub items: Vec<MenuItem>,
}

/// Identity of one installed menu command item. Hosts carry this value with
/// the actual activation; AppRoot is still the execution authority.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuActivation {
    item: MenuItemId,
    installed: Option<(u64, u64)>,
    action: Option<ActionActivationToken>,
}

impl MenuActivation {
    pub fn id(self) -> MenuItemId { self.item }
    pub fn action_token(self) -> Option<ActionActivationToken> { self.action }

    pub(crate) fn legacy_transport(item: MenuItemId) -> Self {
        Self { item, installed: None, action: None }
    }
}

struct ManagedItem {
    exposure: ActionExposure,
    projection: Option<ActionProjection>,
}

/// Single source of truth for the application menu (SPEC-HAL-333 Class A).
pub struct MenuModel {
    lifetime: u64,
    managed_revision: u64,
    titles: Vec<MenuTitle>,
    /// Per-item command binding (INV-A4): MenuItemId -> ActionId.
    bindings: HashMap<MenuItemId, ActionId>,
    legacy_admitted: HashSet<MenuItemId>,
    managed: HashMap<MenuItemId, ManagedItem>,
    caption_overrides: HashSet<MenuItemId>,
    activation_revisions: HashMap<MenuItemId, u64>,
    binding_revision: Option<(u64, usize)>,
    state: HashMap<MenuItemId, MenuItemState>,
    /// Item ids mutated since the last drain (INV-A5). Deduplicated, FIFO.
    dirty: Vec<MenuItemId>,
}

impl MenuModel {
    pub fn new() -> Self {
        static NEXT_LIFETIME: AtomicU64 = AtomicU64::new(1);
        Self {
            lifetime: NEXT_LIFETIME.try_update(Ordering::Relaxed, Ordering::Relaxed, |next| {
                next.checked_add(1)
            }).expect("menu model lifetime exhausted"),
            managed_revision: 0,
            titles: Vec::new(),
            bindings: HashMap::new(),
            legacy_admitted: HashSet::new(),
            managed: HashMap::new(),
            caption_overrides: HashSet::new(),
            activation_revisions: HashMap::new(),
            binding_revision: None,
            state: HashMap::new(),
            dirty: Vec::new(),
        }
    }

    // ------------------------------------------------------------------
    // Build API (application setup)
    // ------------------------------------------------------------------

    /// Append a top-level title with its item tree. Seeds live state for
    /// every ActionRow, recursively: enabled = !disabled, checked = None.
    pub fn add_title(&mut self, title: &str, items: Vec<MenuItem>) {
        seed_states(&items, &mut self.state);
        self.titles.push(MenuTitle {
            title: title.to_string(),
            items,
        });
        self.managed_revision += 1;
    }

    /// Bind a legacy application action to an authored menu leaf.
    pub fn bind(&mut self, id: MenuItemId, action: ActionId, registry: &ActionRegistry) {
        if !self.is_leaf(id) || action.is_engine_action() {
            return;
        }
        let changed = self.bindings.insert(id, action) != Some(action);
        if self.managed.remove(&id).is_some() || changed {
            self.managed_revision += 1;
            self.retire_activation(id);
            self.mark_dirty(id);
        }
        self.publish_legacy_binding(id, action, registry);
    }

    /// Enroll one authored command leaf in the checked Action System.
    pub fn bind_action(&mut self, id: MenuItemId, exposure: ActionExposure) -> Result<(), ActionRefusal> {
        if !self.is_leaf(id) || exposure.request.id().is_engine_action() {
            return Err(ActionRefusal::InvalidRequest);
        }
        if self.managed.get(&id).is_some_and(|item| item.exposure == exposure) {
            return Ok(());
        }
        self.bindings.remove(&id);
        self.legacy_admitted.remove(&id);
        if let Some(state) = self.state.get_mut(&id) {
            state.checked = None;
        }
        self.managed.insert(id, ManagedItem { exposure, projection: None });
        self.managed_revision += 1;
        self.retire_activation(id);
        self.mark_dirty(id);
        Ok(())
    }

    pub(crate) fn managed_bindings(&self) -> impl Iterator<Item = (MenuItemId, &ActionExposure)> {
        self.managed.iter().map(|(&id, item)| (id, &item.exposure))
    }

    pub(crate) fn action_revision(&self) -> (u64, u64) {
        (self.lifetime, self.managed_revision)
    }

    pub(crate) fn publish_action(&mut self, id: MenuItemId, projection: Option<ActionProjection>) {
        let Some(item) = self.managed.get_mut(&id) else { return };
        if item.projection == projection {
            return;
        }
        let key = |projection: &Option<ActionProjection>| projection.as_ref().map(|p| {
            (p.activation, p.facts.availability == ActionAvailability::Enabled)
        });
        let retire = key(&item.projection) != key(&projection);
        item.projection = projection;
        if retire {
            self.retire_activation(id);
        }
        self.mark_dirty(id);
    }

    pub(crate) fn refresh_legacy_hints(&mut self, registry: &ActionRegistry) {
        let revision = (registry.binding_registry.effective_revision(), registry.definition_revision());
        if self.binding_revision.replace(revision) == Some(revision) {
            return;
        }
        let bindings: Vec<_> = self.bindings.iter().map(|(&id, &action)| (id, action)).collect();
        for (id, action) in bindings {
            self.publish_legacy_binding(id, action, registry);
        }
    }

    fn publish_legacy_binding(&mut self, id: MenuItemId, action: ActionId, registry: &ActionRegistry) {
        let executable = registry.app_handler(action).is_some();
        let changed = if executable { self.legacy_admitted.insert(id) }
            else { self.legacy_admitted.remove(&id) };
        if changed {
            self.retire_activation(id);
            self.mark_dirty(id);
        }
        let hint = executable.then(|| registry.binding_registry.preferred_binding(action)).flatten()
            .map(|binding| binding.shortcut().to_display_string());
        self.update_hint(id, hint);
    }

    fn update_hint(&mut self, id: MenuItemId, hint: Option<String>) {
        if let Some(MenuItem::ActionRow { shortcut, .. }) = self.find_item_mut(id)
            && *shortcut != hint
        {
            *shortcut = hint;
            self.mark_dirty(id);
        }
    }

    fn is_leaf(&self, id: MenuItemId) -> bool {
        self.titles.iter().any(|title| matches!(
            find_row(&title.items, id), Some(MenuItem::ActionRow { submenu: None, .. })
        ))
    }

    fn retire_activation(&mut self, id: MenuItemId) {
        let revision = self.activation_revisions.entry(id).or_default();
        *revision = revision.checked_add(1).expect("menu item activation revision exhausted");
    }

    /// Declare an item checkable; initial value false. Build-time API:
    /// does not mark dirty. No effect on items already checkable.
    pub fn set_checkable(&mut self, id: MenuItemId) {
        if self.managed.contains_key(&id) { return; }
        if let Some(st) = self.state.get_mut(&id) {
            if st.checked.is_none() {
                st.checked = Some(false);
            }
        }
    }

    // ------------------------------------------------------------------
    // Mutation API (application runtime — INV-A5)
    // ------------------------------------------------------------------

    /// Set enabled state. Marks dirty only when the value changes.
    pub fn set_enabled(&mut self, id: MenuItemId, enabled: bool) {
        let Some(st) = self.state.get_mut(&id) else {
            return;
        };
        if st.enabled != enabled {
            st.enabled = enabled;
            self.managed_revision += 1;
            self.retire_activation(id);
            self.mark_dirty(id);
        }
    }

    /// Set checked value. Applies only to items declared checkable via
    /// set_checkable — no silent upgrade of non-checkable items. Marks
    /// dirty only when the value changes.
    pub fn set_checked(&mut self, id: MenuItemId, checked: bool) {
        if self.managed.contains_key(&id) { return; }
        let Some(st) = self.state.get_mut(&id) else {
            return;
        };
        let Some(current) = st.checked else {
            return;
        };
        if current != checked {
            st.checked = Some(checked);
            self.mark_dirty(id);
        }
    }

    /// Set the item's label in the structure tree. Marks dirty only when
    /// the value changes.
    pub fn set_label(&mut self, id: MenuItemId, label: String) {
        let mut changed = self.managed.contains_key(&id) && self.caption_overrides.insert(id);
        if let Some(MenuItem::ActionRow { label: slot, .. }) = self.find_item_mut(id) {
            if slot.as_str() != label.as_str() {
                *slot = label;
                changed = true;
            }
        }
        if changed {
            self.mark_dirty(id);
        }
    }

    // ------------------------------------------------------------------
    // Drain & queries (AppRoot / hosts)
    // ------------------------------------------------------------------

    /// Take all item ids mutated since the last drain (INV-A5).
    pub fn drain_dirty(&mut self) -> Vec<MenuItemId> {
        std::mem::take(&mut self.dirty)
    }

    pub fn titles(&self) -> &[MenuTitle] {
        &self.titles
    }

    pub fn item_state(&self, id: MenuItemId) -> Option<MenuItemState> {
        let mut state = self.state.get(&id).copied()?;
        if self.bindings.contains_key(&id) {
            state.enabled &= self.legacy_admitted.contains(&id);
        }
        if let Some(item) = self.managed.get(&id) {
            state.enabled &= item.projection.as_ref().is_some_and(|p| {
                p.facts.availability == ActionAvailability::Enabled
            });
            state.checked = match self.item_mark(id) {
                ActionMark::None => None,
                ActionMark::On => Some(true),
                ActionMark::Off | ActionMark::Mixed => Some(false),
            };
        }
        Some(state)
    }

    pub fn item_label(&self, id: MenuItemId) -> Option<&str> {
        if !self.caption_overrides.contains(&id)
            && let Some(label) = self.managed_projection(id).and_then(|p| p.facts.label.as_deref())
        {
            return Some(label);
        }
        for title in &self.titles {
            if let Some(MenuItem::ActionRow { label, .. }) = find_row(&title.items, id) {
                return Some(label.as_str());
            }
        }
        None
    }

    pub fn bound_action(&self, id: MenuItemId) -> Option<ActionId> {
        self.managed.get(&id).map(|item| item.exposure.request.id())
            .or_else(|| self.bindings.get(&id).copied())
    }

    pub(crate) fn managed_projection(&self, id: MenuItemId) -> Option<&ActionProjection> {
        self.managed.get(&id)?.projection.as_ref()
    }

    pub(crate) fn is_managed(&self, id: MenuItemId) -> bool {
        self.managed.contains_key(&id)
    }

    pub(crate) fn item_hidden(&self, id: MenuItemId) -> bool {
        self.is_managed(id) && self.managed_projection(id)
            .is_none_or(|p| p.facts.availability == ActionAvailability::Hidden)
    }

    pub(crate) fn item_mark(&self, id: MenuItemId) -> ActionMark {
        if self.is_managed(id) {
            return self.managed_projection(id).map_or(ActionMark::None, |p| p.facts.mark);
        }
        match self.state.get(&id).and_then(|s| s.checked) {
            None => ActionMark::None,
            Some(false) => ActionMark::Off,
            Some(true) => ActionMark::On,
        }
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn item_shortcut(&self, id: MenuItemId, registry: &ActionRegistry) -> Option<Shortcut> {
        if self.is_managed(id) {
            return self.managed_projection(id)?.shortcut;
        }
        registry.binding_registry.preferred_binding(self.bound_action(id)?)
            .map(|binding| binding.shortcut())
    }

    pub(crate) fn item_hint(&self, id: MenuItemId) -> Option<String> {
        if self.is_managed(id) {
            return self.managed_projection(id)?.shortcut.map(|key| key.to_display_string());
        }
        self.titles.iter().find_map(|title| match find_row(&title.items, id) {
            Some(MenuItem::ActionRow { shortcut, .. }) => shortcut.clone(),
            _ => None,
        })
    }

    pub(crate) fn item_icon(&self, id: MenuItemId) -> Option<crate::core::icon::IconId> {
        self.managed_projection(id)?.icon
    }

    pub fn activation_for(&self, id: MenuItemId) -> Option<MenuActivation> {
        if !self.is_leaf(id) || !self.item_state(id)?.enabled {
            return None;
        }
        let action = self.managed_projection(id).map(|p| p.activation);
        Some(MenuActivation {
            item: id,
            installed: Some((self.lifetime, *self.activation_revisions.get(&id).unwrap_or(&0))),
            action,
        })
    }

    pub(crate) fn admits_activation(&self, activation: MenuActivation) -> bool {
        let Some(current) = self.activation_for(activation.id()) else { return false };
        if activation.installed.is_none() {
            // Existing custom hosts returning only an item ID cannot activate
            // a managed exposure, which requires an installed qualification.
            return !self.is_managed(activation.id());
        }
        activation == current
    }

    // ------------------------------------------------------------------
    // Internal
    // ------------------------------------------------------------------

    fn mark_dirty(&mut self, id: MenuItemId) {
        if !self.dirty.contains(&id) {
            self.dirty.push(id);
        }
    }

    fn find_item_mut(&mut self, id: MenuItemId) -> Option<&mut MenuItem> {
        for title in &mut self.titles {
            if let Some(item) = find_row_mut(&mut title.items, id) {
                return Some(item);
            }
        }
        None
    }
}

impl Default for MenuModel {
    fn default() -> Self {
        Self::new()
    }
}

/// Seed live state for every ActionRow in the tree, recursively.
fn seed_states(items: &[MenuItem], state: &mut HashMap<MenuItemId, MenuItemState>) {
    for item in items {
        if let MenuItem::ActionRow {
            id,
            disabled,
            submenu,
            ..
        } = item
        {
            state.insert(
                *id,
                MenuItemState {
                    enabled: !*disabled,
                    checked: None,
                },
            );
            if let Some(children) = submenu {
                seed_states(children, state);
            }
        }
    }
}

/// Find the ActionRow with the given id, recursing into submenus.
pub(crate) fn find_row_mut(items: &mut [MenuItem], id: MenuItemId) -> Option<&mut MenuItem> {
    for item in items.iter_mut() {
        let hit = match &*item {
            MenuItem::ActionRow { id: row_id, .. } => *row_id == id,
            MenuItem::Separator => false,
        };
        if hit {
            return Some(item);
        }
        if let MenuItem::ActionRow {
            submenu: Some(children),
            ..
        } = item
        {
            if let Some(found) = find_row_mut(children.as_mut_slice(), id) {
                return Some(found);
            }
        }
    }
    None
}

/// Read-only twin of find_row_mut.
pub(crate) fn find_row(items: &[MenuItem], id: MenuItemId) -> Option<&MenuItem> {
    for item in items {
        let hit = match item {
            MenuItem::ActionRow { id: row_id, .. } => *row_id == id,
            MenuItem::Separator => false,
        };
        if hit {
            return Some(item);
        }
        if let MenuItem::ActionRow {
            submenu: Some(children),
            ..
        } = item
        {
            if let Some(found) = find_row(children, id) {
                return Some(found);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::event::KeyCode;
    use crate::runtime::actions::{Action, ActionScope, Shortcut};

    fn noop_handler(_cx: &mut crate::core::app::AppContext) {}

    fn row(id: MenuItemId, label: &str, disabled: bool) -> MenuItem {
        MenuItem::ActionRow {
            id,
            label: label.to_string(),
            icon: None,
            shortcut: None,
            disabled,
            submenu: None,
        }
    }

    fn row_with_submenu(id: MenuItemId, label: &str, children: Vec<MenuItem>) -> MenuItem {
        MenuItem::ActionRow {
            id,
            label: label.to_string(),
            icon: None,
            shortcut: None,
            disabled: false,
            submenu: Some(children),
        }
    }

    fn registry_with(action_id: u64, shortcut: Option<Shortcut>) -> ActionRegistry {
        let mut registry = ActionRegistry::new();
        registry.add(Action {
            id: ActionId(action_id),
            name: "Test Action",
            description: "",
            category: "Test",
            shortcut,
            scope: ActionScope::Global,
            handler: noop_handler,
        });
        registry
    }

    #[test]
    fn seeding_sets_enabled_from_disabled_and_no_check() {
        let mut model = MenuModel::new();
        model.add_title("File", vec![row(1, "Open", false), row(2, "Revert", true)]);

        assert_eq!(
            model.item_state(1),
            Some(MenuItemState {
                enabled: true,
                checked: None
            })
        );
        assert_eq!(
            model.item_state(2),
            Some(MenuItemState {
                enabled: false,
                checked: None
            })
        );
    }

    #[test]
    fn set_checkable_initializes_unchecked_without_dirty() {
        let mut model = MenuModel::new();
        model.add_title("View", vec![row(1, "Show Toolbar", false)]);

        model.set_checkable(1);

        assert_eq!(
            model.item_state(1),
            Some(MenuItemState {
                enabled: true,
                checked: Some(false)
            })
        );
        assert!(model.drain_dirty().is_empty());
    }

    #[test]
    fn set_checked_requires_checkable() {
        let mut model = MenuModel::new();
        model.add_title("View", vec![row(1, "Show Toolbar", false)]);

        model.set_checked(1, true);

        assert_eq!(
            model.item_state(1),
            Some(MenuItemState {
                enabled: true,
                checked: None
            })
        );
        assert!(model.drain_dirty().is_empty());
    }

    #[test]
    fn set_checked_changes_and_marks_dirty_once() {
        let mut model = MenuModel::new();
        model.add_title("View", vec![row(1, "Show Toolbar", false)]);
        model.set_checkable(1);

        model.set_checked(1, true);
        assert_eq!(
            model.item_state(1),
            Some(MenuItemState {
                enabled: true,
                checked: Some(true)
            })
        );
        assert_eq!(model.drain_dirty(), vec![1]);

        // Same value again: no new dirty entry.
        model.set_checked(1, true);
        assert!(model.drain_dirty().is_empty());
    }

    #[test]
    fn set_enabled_marks_dirty_on_change_only_and_dedups() {
        let mut model = MenuModel::new();
        model.add_title("File", vec![row(1, "Save", false)]);

        // No-op write: value already true.
        model.set_enabled(1, true);
        assert!(model.drain_dirty().is_empty());

        // Two real mutations before drain: one dirty entry.
        model.set_enabled(1, false);
        model.set_enabled(1, true);
        assert_eq!(model.drain_dirty(), vec![1]);
        assert!(model.drain_dirty().is_empty());
    }

    #[test]
    fn set_label_updates_tree_and_marks_dirty_on_change_only() {
        let mut model = MenuModel::new();
        model.add_title("Edit", vec![row(1, "Undo", false)]);

        model.set_label(1, "Undo Typing".to_string());
        assert_eq!(model.item_label(1), Some("Undo Typing"));
        assert_eq!(model.drain_dirty(), vec![1]);

        // Same value again: no dirty.
        model.set_label(1, "Undo Typing".to_string());
        assert!(model.drain_dirty().is_empty());
    }

    #[test]
    fn bind_derives_display_hint() {
        let mut model = MenuModel::new();
        model.add_title("File", vec![row(1, "Save", false)]);
        let shortcut = Shortcut::new(KeyCode::Character('d'), true, false, false, false);
        let registry = registry_with(2000, Some(shortcut));

        model.bind(1, ActionId(2000), &registry);

        assert_eq!(model.bound_action(1), Some(ActionId(2000)));
        match find_row(&model.titles()[0].items, 1) {
            Some(MenuItem::ActionRow { shortcut: slot, .. }) => {
                assert_eq!(slot.as_deref(), Some("Ctrl+D"));
            }
            other => panic!("expected ActionRow, got {:?}", other.is_some()),
        }
    }

    #[test]
    fn bind_unregistered_action_stores_binding_and_clears_authored_hint() {
        let mut model = MenuModel::new();
        let authored = MenuItem::ActionRow {
            id: 1,
            label: "Save".to_string(),
            icon: None,
            shortcut: Some("Authored".to_string()),
            disabled: false,
            submenu: None,
        };
        model.add_title("File", vec![authored]);
        let registry = ActionRegistry::new();

        model.bind(1, ActionId(9999), &registry);

        assert_eq!(model.bound_action(1), Some(ActionId(9999)));
        match find_row(&model.titles()[0].items, 1) {
            Some(MenuItem::ActionRow { shortcut: slot, .. }) => {
                assert_eq!(slot.as_deref(), None);
            }
            other => panic!("expected ActionRow, got {:?}", other.is_some()),
        }
    }

    #[test]
    fn submenu_items_are_seeded_and_reachable() {
        let mut model = MenuModel::new();
        model.add_title(
            "File",
            vec![row_with_submenu(
                1,
                "Export",
                vec![row(10, "As PDF", false), row(11, "As PNG", true)],
            )],
        );

        assert_eq!(
            model.item_state(11),
            Some(MenuItemState {
                enabled: false,
                checked: None
            })
        );

        model.set_label(10, "As PDF…".to_string());
        assert_eq!(model.item_label(10), Some("As PDF…"));
        assert_eq!(model.drain_dirty(), vec![10]);

        let shortcut = Shortcut::new(KeyCode::Character('e'), true, false, true, false);
        let registry = registry_with(2001, Some(shortcut));
        model.bind(10, ActionId(2001), &registry);
        assert_eq!(model.bound_action(10), Some(ActionId(2001)));
    }
}
