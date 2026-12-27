//! Authored application menus and qualified host projections under HAL-333.
//!
//! [`MenuModel`] owns structure and local presentation gates. Managed action
//! availability, marks and targets arrive from their existing provider through
//! AppRoot. Hosts mirror effective rows and return [`MenuActivation`] snapshots;
//! neither this model nor the host executes an action.

use std::{
    collections::{HashMap, HashSet},
    sync::atomic::{AtomicU64, Ordering},
};

#[cfg(target_os = "macos")]
use crate::runtime::actions::Shortcut;
use crate::{
    model::menu_item::{MenuItem, MenuItemId},
    runtime::actions::{ActionActivationToken, ActionAvailability, ActionExposure, ActionId, ActionMark, ActionProjection, ActionRefusal, ActionRegistry},
};

/// Effective enabled/checkable state mirrored to a menu host.
///
/// For managed rows, enabledness includes provider availability and checked state
/// is a compatibility projection of the provider's mark, not a second value owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuItemState {
    /// Effective enabled gate after applicable action admission.
    pub enabled: bool,

    /// None for no check slot; Some carries the projected boolean check state.
    pub checked: Option<bool>,
}

/// One authored top-level title and its ordered inert item tree.
pub struct MenuTitle {
    /// Visible top-level caption supplied by the application.
    pub title: String,

    /// Ordered declarations, including inert submenu trees and separators.
    pub items: Vec<MenuItem>,
}

/// Snapshot qualifying an installed menu leaf at activation time.
///
/// Built-in hosts carry the actual model lifetime and item revision, plus an
/// optional managed action token. AppRoot revalidates the snapshot before dispatch;
/// reading its ID or token does not execute or approve an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuActivation {
    /// Original authored row ID, never a sentinel for a standard lifecycle role.
    item: MenuItemId,

    /// Optional installed model lifetime and item revision.
    installed: Option<(u64, u64)>,

    /// Managed exposure token frozen with the installed activation.
    action: Option<ActionActivationToken>,
}

impl MenuActivation {
    /// Returns the authored item ID carried by this snapshot.
    pub fn id(self) -> MenuItemId {
        self.item
    }

    /// Returns the managed action token, or None for a legacy activation.
    pub fn action_token(self) -> Option<ActionActivationToken> {
        self.action
    }

    /// Wraps an ID-only custom-host event without inventing installed qualification.
    pub(crate) fn legacy_transport(item: MenuItemId) -> Self {
        Self {
            item,
            installed: None,
            action: None,
        }
    }
}

/// An enrolled exposure and its latest optional owner-published facts.
struct ManagedItem {
    /// Explicit request/provider/subject exposure enrolled for this leaf.
    exposure: ActionExposure,

    /// Last optional projection published by the existing action owner.
    projection: Option<ActionProjection>,
}

/// Application menu structure, local gates and host synchronization state.
///
/// Build titles and bindings, mutate presentation through the explicit setters,
/// then let AppRoot drain dirty IDs and refresh the host. Dirty IDs are deduplicated
/// in first-change order; there is no polling or reactive model binding.
///
/// Managed exposures retain provider-owned availability and marks. Local enabled
/// state can restrict them, never grant an unavailable operation. Hosts receive
/// current effective presentation and installed activation qualifications only.
pub struct MenuModel {
    /// Fresh process-wide model identity used to reject replacement-model activations.
    lifetime: u64,

    /// Enrollment/local-gate revision observed by action publication.
    managed_revision: u64,

    /// Authored top-level titles in insertion order.
    titles: Vec<MenuTitle>,

    /// Legacy leaf-to-application-action bindings; no shortcut dispatch table.
    bindings: HashMap<MenuItemId, ActionId>,

    /// Legacy bindings currently admitted by the registered app-handler owner.
    legacy_admitted: HashSet<MenuItemId>,

    /// Managed leaf exposures and their latest provider facts.
    managed: HashMap<MenuItemId, ManagedItem>,

    /// IDs with explicit caller caption overrides, including equal first overrides.
    caption_overrides: HashSet<MenuItemId>,

    /// Per-item qualification revisions for installed host activations.
    activation_revisions: HashMap<MenuItemId, u64>,

    /// Last binding-registry and action-definition revisions used for legacy hints.
    binding_revision: Option<(u64, usize)>,

    /// Local enabled/checkable presentation state, refined by managed facts.
    state: HashMap<MenuItemId, MenuItemState>,

    /// Deduplicated first-change FIFO, consumed only by explicit drain.
    dirty: Vec<MenuItemId>,
}

impl MenuModel {
    /// Creates an empty model with a fresh process-lifetime identity.
    ///
    /// No title, binding or dirty update is installed. Exhaustion of the checked
    /// process-wide identity counter panics.
    pub fn new() -> Self {
        static NEXT_LIFETIME: AtomicU64 = AtomicU64::new(1);
        Self {
            lifetime:             NEXT_LIFETIME
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |next| next.checked_add(1))
                .expect("menu model lifetime exhausted"),
            managed_revision:     0,
            titles:               Vec::new(),
            bindings:             HashMap::new(),
            legacy_admitted:      HashSet::new(),
            managed:              HashMap::new(),
            caption_overrides:    HashSet::new(),
            activation_revisions: HashMap::new(),
            binding_revision:     None,
            state:                HashMap::new(),
            dirty:                Vec::new(),
        }
    }

    // Author structure and enrollment before ordinary host publication.

    /// Appends a top-level title and its authored tree.
    ///
    /// Recursively seeds enabled state from each row's disabled flag and leaves check
    /// slots absent. This does not validate ID uniqueness or enqueue item dirtiness;
    /// structural installation/replacement remains with the application owner.
    pub fn add_title(&mut self, title: &str, items: Vec<MenuItem>) {
        seed_states(&items, &mut self.state);
        self.titles.push(MenuTitle {
            title: title.to_string(),
            items,
        });
        self.managed_revision += 1;
    }

    /// Binds an authored leaf to a legacy application action.
    ///
    /// Unknown/branch IDs and engine action IDs are ignored without mutation. A valid
    /// binding replaces managed enrollment, refreshes the current structured shortcut
    /// hint and gates execution on a registered app handler. Changed qualification or
    /// presentation is queued for host synchronization; this does not execute an action.
    pub fn bind(&mut self, id: MenuItemId, action: ActionId, registry: &ActionRegistry) {
        // SPEC-HAL-333 INV-A4 admits legacy application bindings only for menu leaves.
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

    /// Enrolls an authored leaf in the checked Action System.
    ///
    /// Unknown/branch IDs or engine-action requests return
    /// `ActionRefusal::InvalidRequest` before mutation. Repeating the same exposure is
    /// a no-op. A new enrollment replaces the legacy binding, clears its local check
    /// slot and retires activation qualification; provider facts must be published
    /// before the managed row becomes available.
    pub fn bind_action(&mut self, id: MenuItemId, exposure: ActionExposure) -> Result<(), ActionRefusal> {
        // Reject invalid enrollment before replacing any existing binding or state.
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

    /// Enumerates explicitly enrolled exposures for the existing action publisher.
    pub(crate) fn managed_bindings(&self) -> impl Iterator<Item = (MenuItemId, &ActionExposure)> {
        self.managed.iter().map(|(&id, item)| (id, &item.exposure))
    }

    /// Returns model lifetime and enrollment/local-gate revision for owner publication.
    pub(crate) fn action_revision(&self) -> (u64, u64) {
        (self.lifetime, self.managed_revision)
    }

    /// Publishes changed managed facts and retires activation qualification when needed.
    pub(crate) fn publish_action(&mut self, id: MenuItemId, projection: Option<ActionProjection>) {
        let Some(item) = self.managed.get_mut(&id) else { return };

        if item.projection == projection {
            return;
        }

        let key = |projection: &Option<ActionProjection>| projection.as_ref().map(|p| (p.activation, p.facts.availability == ActionAvailability::Enabled));
        let retire = key(&item.projection) != key(&projection);
        item.projection = projection;

        if retire {
            self.retire_activation(id);
        }

        self.mark_dirty(id);
    }

    /// Refreshes legacy hints only when current binding/definition revisions change.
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

    /// Refreshes legacy executable admission and the authoritative preferred hint.
    fn publish_legacy_binding(&mut self, id: MenuItemId, action: ActionId, registry: &ActionRegistry) {
        let executable = registry.app_handler(action).is_some();
        let changed = if executable { self.legacy_admitted.insert(id) } else { self.legacy_admitted.remove(&id) };
        if changed {
            self.retire_activation(id);
            self.mark_dirty(id);
        }

        let hint = executable
            .then(|| registry.binding_registry.preferred_binding(action))
            .flatten()
            .map(|binding| binding.shortcut().to_display_string());

        self.update_hint(id, hint);
    }

    /// Changes the authored hint only when different and queues host synchronization.
    fn update_hint(&mut self, id: MenuItemId, hint: Option<String>) {
        if let Some(MenuItem::ActionRow { shortcut, .. }) = self.find_item_mut(id)
            && *shortcut != hint
        {
            *shortcut = hint;
            self.mark_dirty(id);
        }
    }

    /// Checks whether the first matching declaration in a title is a leaf.
    fn is_leaf(&self, id: MenuItemId) -> bool {
        self.titles
            .iter()
            .any(|title| matches!(find_row(&title.items, id), Some(MenuItem::ActionRow { submenu: None, .. })))
    }

    /// Advances an item's checked activation revision after an eligibility change.
    fn retire_activation(&mut self, id: MenuItemId) {
        let revision = self.activation_revisions.entry(id).or_default();
        *revision = revision.checked_add(1).expect("menu item activation revision exhausted");
    }

    /// Declares an existing legacy row checkable with initial false state.
    ///
    /// Unknown IDs, managed rows and already-checkable rows are unchanged. This
    /// build-time operation does not queue a dirty ID.
    pub fn set_checkable(&mut self, id: MenuItemId) {
        // Managed marks remain provider-owned; legacy build-time checkability is local.
        if self.managed.contains_key(&id) {
            return;
        }

        if let Some(st) = self.state.get_mut(&id) {
            if st.checked.is_none() {
                st.checked = Some(false);
            }
        }
    }

    // Explicit runtime presentation changes; operation facts retain their owner.

    /// Changes the local enabled gate and queues a dirty ID only when different.
    ///
    /// Unknown IDs are ignored. Managed rows still require enabled provider facts;
    /// setting this gate true cannot grant an unavailable command. A changed gate
    /// retires the row's activation qualification.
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

    /// Changes an already-checkable legacy row, queuing dirtiness only on change.
    ///
    /// Unknown, noncheckable and managed rows are ignored. Use
    /// [`Self::set_checkable`] during construction; this method never creates a check
    /// slot or changes a managed provider's mark.
    pub fn set_checked(&mut self, id: MenuItemId, checked: bool) {
        // A runtime boolean write cannot create a check slot or override managed facts.
        if self.managed.contains_key(&id) {
            return;
        }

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

    /// Sets an authored caption and queues its projection update.
    ///
    /// For a managed row the first call also records an explicit caption override,
    /// even when the supplied text equals its original caption. Later equal overrides
    /// are quiescent. No API here automatically clears that override. Unknown IDs do
    /// nothing; no command or provider state is changed.
    pub fn set_label(&mut self, id: MenuItemId, label: String) {
        // The first managed caption write is meaningful even when the text is equal.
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

    // Owner drains and effective read-only projection.

    /// Consumes the deduplicated FIFO of changed item IDs.
    ///
    /// This explicit drain does not synchronize a host or execute activations itself.
    pub fn drain_dirty(&mut self) -> Vec<MenuItemId> {
        std::mem::take(&mut self.dirty)
    }

    /// Borrows the authored top-level titles in insertion order.
    pub fn titles(&self) -> &[MenuTitle] {
        &self.titles
    }

    /// Returns effective state for an authored row, or None for an unknown ID.
    ///
    /// Enabledness combines the local gate with admitted legacy or managed action
    /// availability. For managed rows, None means no mark, On becomes Some(true), and
    /// Off or Mixed becomes Some(false); the full mark remains provider-owned.
    pub fn item_state(&self, id: MenuItemId) -> Option<MenuItemState> {
        let mut state = self.state.get(&id).copied()?;
        if self.bindings.contains_key(&id) {
            state.enabled &= self.legacy_admitted.contains(&id);
        }

        if let Some(item) = self.managed.get(&id) {
            state.enabled &= item.projection.as_ref().is_some_and(|p| p.facts.availability == ActionAvailability::Enabled);
            state.checked = match self.item_mark(id) {
                ActionMark::None => None,
                ActionMark::On => Some(true),
                ActionMark::Off | ActionMark::Mixed => Some(false),
            };
        }

        Some(state)
    }

    /// Borrows the effective caption for a known row.
    ///
    /// A managed provider label is used unless an explicit caption override exists;
    /// otherwise the authored row text is returned. Unknown IDs return None.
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

    /// Returns the enrolled managed request ID or legacy action ID, if any.
    ///
    /// The returned ID is not a dispatch or availability guarantee.
    pub fn bound_action(&self, id: MenuItemId) -> Option<ActionId> {
        self.managed
            .get(&id)
            .map(|item| item.exposure.request.id())
            .or_else(|| self.bindings.get(&id).copied())
    }

    /// Borrows current managed projection facts without resolving them locally.
    pub(crate) fn managed_projection(&self, id: MenuItemId) -> Option<&ActionProjection> {
        self.managed.get(&id)?.projection.as_ref()
    }

    /// Reports whether a leaf is explicitly managed.
    pub(crate) fn is_managed(&self, id: MenuItemId) -> bool {
        self.managed.contains_key(&id)
    }

    /// Treats unpublished or explicitly Hidden managed rows as absent from projection.
    pub(crate) fn item_hidden(&self, id: MenuItemId) -> bool {
        self.is_managed(id) && self.managed_projection(id).is_none_or(|p| p.facts.availability == ActionAvailability::Hidden)
    }

    /// Returns the provider mark or legacy local check state without mutating either.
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

    /// Returns the current representable shortcut source for native projection.
    #[cfg(target_os = "macos")]
    pub(crate) fn item_shortcut(&self, id: MenuItemId, registry: &ActionRegistry) -> Option<Shortcut> {
        if self.is_managed(id) {
            return self.managed_projection(id)?.shortcut;
        }

        registry
            .binding_registry
            .preferred_binding(self.bound_action(id)?)
            .map(|binding| binding.shortcut())
    }

    /// Formats the current managed shortcut or returns the authored legacy hint.
    pub(crate) fn item_hint(&self, id: MenuItemId) -> Option<String> {
        if self.is_managed(id) {
            return self.managed_projection(id)?.shortcut.map(|key| key.to_display_string());
        }

        self.titles.iter().find_map(|title| match find_row(&title.items, id) {
            Some(MenuItem::ActionRow { shortcut, .. }) => shortcut.clone(),
            _ => None,
        })
    }

    /// Returns the managed provider icon, if published.
    pub(crate) fn item_icon(&self, id: MenuItemId) -> Option<crate::core::icon::IconId> {
        self.managed_projection(id)?.icon
    }

    /// Captures the current qualification of an enabled authored leaf.
    ///
    /// Closed-over lifetime/item revision and any managed token travel with the host's
    /// actual activation. Unknown, branch or currently unavailable rows return None.
    /// The downstream execution owner must still validate binding, target and lifetime.
    pub fn activation_for(&self, id: MenuItemId) -> Option<MenuActivation> {
        // Qualify only a current enabled leaf; later dispatch performs its own checks.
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

    /// Revalidates an installed snapshot; ID-only fallback admits legacy rows only.
    pub(crate) fn admits_activation(&self, activation: MenuActivation) -> bool {
        let Some(current) = self.activation_for(activation.id()) else { return false };
        if activation.installed.is_none() {
            // Existing custom hosts returning only an item ID cannot activate
            // a managed exposure, which requires an installed qualification.
            return !self.is_managed(activation.id());
        }

        activation == current
    }

    // Local bookkeeping; hosts receive projection rather than mutable authority.

    /// Queues an item once, retaining first-change order until drain.
    fn mark_dirty(&mut self, id: MenuItemId) {
        if !self.dirty.contains(&id) {
            self.dirty.push(id);
        }
    }

    /// Finds the first mutable authored row matching an ID across titles.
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
    /// Creates an empty model with the same fresh-identity behavior as [`MenuModel::new`].
    fn default() -> Self {
        Self::new()
    }
}

/// Seeds raw enabled/checkable state for authored rows, recursively.
fn seed_states(items: &[MenuItem], state: &mut HashMap<MenuItemId, MenuItemState>) {
    for item in items {
        if let MenuItem::ActionRow { id, disabled, submenu, .. } = item {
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

/// Finds the first matching row by depth-first declaration order.
pub(crate) fn find_row_mut(items: &mut [MenuItem], id: MenuItemId) -> Option<&mut MenuItem> {
    for item in items.iter_mut() {
        let hit = match &*item {
            MenuItem::ActionRow { id: row_id, .. } => *row_id == id,
            MenuItem::Separator => false,
        };

        if hit {
            return Some(item);
        }

        if let MenuItem::ActionRow { submenu: Some(children), .. } = item {
            if let Some(found) = find_row_mut(children.as_mut_slice(), id) {
                return Some(found);
            }
        }
    }

    None
}

/// Borrows the first matching row by depth-first declaration order.
pub(crate) fn find_row(items: &[MenuItem], id: MenuItemId) -> Option<&MenuItem> {
    for item in items {
        let hit = match item {
            MenuItem::ActionRow { id: row_id, .. } => *row_id == id,
            MenuItem::Separator => false,
        };

        if hit {
            return Some(item);
        }

        if let MenuItem::ActionRow { submenu: Some(children), .. } = item {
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
    use crate::{
        core::event::KeyCode,
        runtime::actions::{Action, ActionScope, Shortcut},
    };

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

        assert_eq!(model.item_state(1), Some(MenuItemState { enabled: true, checked: None }));
        assert_eq!(model.item_state(2), Some(MenuItemState { enabled: false, checked: None }));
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
                checked: Some(false),
            })
        );
        assert!(model.drain_dirty().is_empty());
    }

    #[test]
    fn set_checked_requires_checkable() {
        let mut model = MenuModel::new();
        model.add_title("View", vec![row(1, "Show Toolbar", false)]);

        model.set_checked(1, true);

        assert_eq!(model.item_state(1), Some(MenuItemState { enabled: true, checked: None }));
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
                checked: Some(true),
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
            id:       1,
            label:    "Save".to_string(),
            icon:     None,
            shortcut: Some("Authored".to_string()),
            disabled: false,
            submenu:  None,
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
        model.add_title("File", vec![row_with_submenu(1, "Export", vec![row(10, "As PDF", false), row(11, "As PNG", true)])]);

        assert_eq!(model.item_state(11), Some(MenuItemState { enabled: false, checked: None }));

        model.set_label(10, "As PDF…".to_string());
        assert_eq!(model.item_label(10), Some("As PDF…"));
        assert_eq!(model.drain_dirty(), vec![10]);

        let shortcut = Shortcut::new(KeyCode::Character('e'), true, false, true, false);
        let registry = registry_with(2001, Some(shortcut));
        model.bind(10, ActionId(2001), &registry);
        assert_eq!(model.bound_action(10), Some(ActionId(2001)));
    }
}
