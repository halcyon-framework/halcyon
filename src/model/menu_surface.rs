//! Shared menu path, highlight and activation intent under HAL-223.
//!
//! [`MenuSurface`] operates on declared rows and level indices. The overlay's
//! admitted preparation/input owner supplies geometry and qualified hits; this
//! model does not measure, hit-test or execute application commands.
//!
//! Transient leaves dismiss the chain before publishing a legacy ID or opaque
//! managed token. Retained hosts keep their declarations mounted and publish a
//! legacy ID without transient dismissal. Show and explicit dismissal clear
//! previous results.

use std::{cell::Cell, collections::HashMap, rc::Rc};

use crate::{
    model::menu_item::{MenuItem, MenuItemId},
    runtime::actions::{ActionActivationToken, ActionAvailability, ActionExposure, ActionMark, ActionProjection, ActionRefusal},
};

/// Shared menu state for an explicitly transient or retained host.
///
/// The caller supplies declarations and a single-slot legacy result mailbox.
/// A transient root owns one active submenu path; an ordinary retained host uses
/// the admitted flat menu mechanics without opening a popup session.
/// Branches navigate without emitting their own ID; only enabled leaves select.
/// Managed provider facts are projected by their existing owner, not inferred here.
/// The hosting owner resolves qualified coordinates before using row indices.
pub struct MenuSurface {
    /// Ordinary retained hosting has no transient opening or dismissal rights.
    retained: bool,

    /// Transient-session open flag; retained hosting is active independently.
    open: bool,

    /// Current effective root declarations, including projected action facts.
    items: Vec<MenuItem>,

    /// Stored root highlight; descendants retain their own indices.
    highlighted_index: Option<usize>,

    /// Caller-shared legacy result slot, cleared before accepted publication.
    selection_sink: Rc<Cell<Option<MenuItemId>>>,

    /// The one active descendant path, indexed from the root.
    chain: Vec<MenuLevel>,

    /// Path/geometry qualification revision.
    revision: u64,

    /// Checked identity advanced on each show, independent of item IDs.
    session: u64,

    /// Visual revision observed by event-driven paint invalidation.
    visual_revision: u64,

    /// Revision qualifying a pointer press against activation-relevant changes.
    activation_revision: u64,

    /// Revision of effective row membership and presentation.
    item_projection_revision: u64,

    /// Original managed declarations retained separately from effective rows.
    authored_actions: Option<Vec<MenuItem>>,

    /// Explicit leaf exposures evaluated by the existing action owner.
    action_bindings: Vec<(MenuItemId, ActionExposure)>,

    /// Current optional facts for enrolled leaf IDs; missing facts grant no action.
    action_projections: HashMap<MenuItemId, Option<ActionProjection>>,

    /// Derived managed marks consumed by measurement and painting.
    marks: HashMap<MenuItemId, ActionMark>,

    /// One terminal managed activation awaiting its owner's drain.
    action_activation: Option<ActionActivationToken>,
}

/// One child level in the root-owned active path.
struct MenuLevel {
    /// Branch index in the preceding level.
    parent_index: usize,

    /// Current child-level highlight.
    highlighted: Option<usize>,
}

impl MenuSurface {
    /// Creates a closed empty surface using the supplied result mailbox.
    ///
    /// Construction does not clear a preexisting mailbox value or open a session.
    pub fn new(selection_sink: Rc<Cell<Option<MenuItemId>>>) -> Self {
        Self {
            retained: false,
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

    /// Replaces declarations and opens a fresh root session.
    ///
    /// Clears the prior result, managed bindings, highlight and submenu chain. Session
    /// and projection counters advance with checked arithmetic; exhaustion panics.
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

    /// Clears root rows, descendants and pending results, closing a transient session.
    ///
    /// This does not retire or unmount an ordinary retained host. Projection
    /// counters advance even if already closed; checked exhaustion panics.
    pub fn dismiss(&mut self) {
        self.open = false;
        self.items.clear();
        self.highlighted_index = None;
        self.selection_sink.set(None);
        self.clear_actions();
        self.chain.clear();
        self.bump_revision();
    }

    /// Selects an enabled leaf ID present in a currently active level.
    ///
    /// Inactive hosts, unknown IDs and branches do nothing. Transient managed
    /// slots also require a published projection. A transient leaf dismisses the
    /// chain before publishing its legacy ID or opaque managed activation token.
    /// A retained leaf replaces the legacy mailbox value without dismissing or
    /// clearing the current declarations. This method never executes the command.
    pub fn select_id(&mut self, id: MenuItemId) {
        if !self.is_active()
            || !(0..self.level_count()).any(|level| {
                self.items_at_level(level)
                    .iter()
                    .any(|item| matches!(item, MenuItem::ActionRow { id: actual, disabled: false, submenu: None, .. } if *actual == id))
            })
        {
            return;
        }

        if self.retained {
            self.selection_sink.set(Some(id));
        } else if let Some(projection) = self.action_projections.get(&id) {
            let Some(token) = projection.as_ref().map(|p| p.activation) else { return };
            self.dismiss();
            self.action_activation = Some(token);
        } else {
            self.dismiss();
            self.selection_sink.set(Some(id));
        }
    }

    /// Clears managed enrollment, derived marks/projections and pending activation.
    fn clear_actions(&mut self) {
        self.authored_actions = None;
        self.action_bindings.clear();
        self.action_projections.clear();
        self.marks.clear();
        self.action_activation = None;
    }

    /// Validates enrolled leaf IDs and non-engine requests before session mutation.
    pub(crate) fn validate_action_bindings(items: &[MenuItem], bindings: &[(MenuItemId, ActionExposure)]) -> Result<(), ActionRefusal> {
        let mut ids = std::collections::HashSet::with_capacity(bindings.len());

        for (id, exposure) in bindings {
            if !ids.insert(*id)
                || exposure.request.id().is_engine_action()
                || !matches!(crate::model::menu_model::find_row(items, *id), Some(MenuItem::ActionRow { submenu: None, .. }))
            {
                return Err(ActionRefusal::InvalidRequest);
            }
        }

        Ok(())
    }

    /// Opens a fresh session and retains its explicit managed exposures.
    pub(crate) fn show_actions(&mut self, items: Vec<MenuItem>, bindings: Vec<(MenuItemId, ActionExposure)>) {
        self.show_projected_actions(items, bindings.iter().map(|(id, _)| *id));
        self.action_bindings = bindings;
    }

    /// Opens authored managed slots without inventing unpublished action facts.
    pub(crate) fn show_projected_actions(&mut self, items: Vec<MenuItem>, slots: impl ExactSizeIterator<Item = MenuItemId>) {
        if slots.len() == 0 {
            self.show(items);
            return;
        }

        self.show(Vec::new());
        self.action_projections.extend(slots.map(|id| (id, None)));
        self.authored_actions = Some(items);
        self.reproject_actions();
    }

    /// Borrows the exposures that the existing action owner must evaluate.
    pub(crate) fn action_bindings(&self) -> &[(MenuItemId, ActionExposure)] {
        &self.action_bindings
    }

    /// Publishes changed owner facts and retires activation qualification when needed.
    pub(crate) fn publish_actions(&mut self, projections: Vec<(MenuItemId, Option<ActionProjection>)>) -> bool {
        let mut changed = false;
        let mut retire = false;
        let activation =
            |projection: &Option<ActionProjection>| projection.as_ref().map(|p| (p.activation, p.facts.availability == ActionAvailability::Enabled));

        for (id, next) in projections {
            if let Some(current) = self.action_projections.get_mut(&id)
                && *current != next
            {
                retire |= activation(current) != activation(&next) || hidden_action(current.as_ref()) != hidden_action(next.as_ref());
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

    /// Rebuilds effective declarations and marks from the current authored rows and facts.
    fn reproject_actions(&mut self) {
        let Some(items) = &self.authored_actions else { return };

        let mut marks = HashMap::new();
        for (&id, action) in &self.action_projections {
            if let Some(action) = action
                && action.facts.mark != ActionMark::None
            {
                marks.insert(id, action.facts.mark);
            }
        }

        let projected = project_action_items(items, &self.action_projections);

        self.replace_items(projected, marks);
    }

    /// Replaces effective rows while preserving only still-enabled path identities.
    fn replace_items(&mut self, items: Vec<MenuItem>, marks: HashMap<MenuItemId, ActionMark>) {
        let old_path = (0..self.level_count())
            .map(|level| {
                (
                    self.parent_index(level).and_then(|index| row_id(self.items_at_level(level - 1).get(index))),
                    self.highlighted_at_level(level).and_then(|index| row_id(self.items_at_level(level).get(index))),
                )
            })
            .collect::<Vec<_>>();

        self.items = items;
        self.marks = marks;
        self.item_projection_revision = self.item_projection_revision.checked_add(1).expect("menu item projection revision exhausted");
        self.chain.clear();
        self.highlighted_index = old_path.first().and_then(|(_, highlighted)| enabled_index(&self.items, *highlighted));

        for (level, (branch, highlighted)) in old_path.into_iter().skip(1).enumerate() {
            // Retain a descendant only while its original enabled branch still exists.
            let Some(parent_index) = enabled_index(self.items_at_level(level), branch) else {
                break;
            };

            let Some(MenuItem::ActionRow { submenu: Some(children), .. }) = self.items_at_level(level).get(parent_index) else {
                break;
            };

            self.chain.push(MenuLevel {
                parent_index,
                highlighted: enabled_index(children, highlighted),
            });
        }
    }

    /// Starts a host-projected session with its effective marks.
    pub(crate) fn show_host_projection(&mut self, items: Vec<MenuItem>, marks: HashMap<MenuItemId, ActionMark>) {
        self.show(items);
        self.marks = marks;
    }

    /// Refreshes host-projected rows and advances the appropriate qualification revisions.
    pub(crate) fn refresh_host_projection(&mut self, items: Vec<MenuItem>, marks: HashMap<MenuItemId, ActionMark>, retire: bool) {
        self.replace_items(items, marks);
        self.projection_changed(retire);
    }

    /// Returns a derived mark, defaulting to no mark for an unprojected row.
    pub(crate) fn action_mark(&self, id: MenuItemId) -> ActionMark {
        self.marks.get(&id).copied().unwrap_or_default()
    }

    /// Consumes the one pending managed token without executing it.
    pub(crate) fn take_action_activation(&mut self) -> Option<ActionActivationToken> {
        self.action_activation.take()
    }

    /// Activates the deepest level's highlighted row, if present.
    ///
    /// An enabled branch opens its child and highlights its first enabled row. An
    /// enabled leaf selects through [`Self::select_id`]; invalid highlights do nothing.
    pub fn select_highlighted(&mut self) {
        let level = self.chain.len();
        if let Some(index) = self.highlighted_at_level(level) {
            self.activate_at_level(level, index);
        }
    }

    /// Activates a root-level index after the caller has resolved its qualified hit.
    ///
    /// Out-of-range or disabled rows and inactive transient sessions do nothing.
    /// Nonempty branches navigate; enabled leaves follow the current hosting
    /// policy through [`Self::select_id`], including retained publication.
    pub fn activate_index(&mut self, index: usize) {
        self.activate_at_level(0, index);
    }

    /// Stores the root highlight index without validating row availability or bounds.
    ///
    /// This raw projection helper does not activate a row or truncate descendants.
    /// The input owner must provide a suitable index; selection rechecks eligibility.
    pub fn set_highlighted(&mut self, index: Option<usize>) {
        self.set_level_highlight(0, index);
    }

    /// Returns the transient-session open flag.
    /// A retained host can accept interaction while this flag is `false`.
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn retained(items: Vec<MenuItem>, sink: Rc<Cell<Option<MenuItemId>>>) -> Self {
        let mut surface = Self::new(sink);
        surface.retained = true;
        surface.items = items;
        surface
    }

    pub(crate) fn replace_retained(&mut self, items: Vec<MenuItem>) {
        debug_assert!(self.retained);
        self.replace_items(items, HashMap::new());
        self.highlighted_index = None;
        self.selection_sink.set(None);
        self.bump_revision();
    }

    pub(crate) fn is_retained(&self) -> bool {
        self.retained
    }

    pub(crate) fn is_active(&self) -> bool {
        self.open || self.retained
    }

    /// Borrows the current effective root rows, excluding managed rows filtered by projection.
    pub fn items(&self) -> &[MenuItem] {
        &self.items
    }

    /// Returns the stored root highlight, not the deepest child's highlight.
    pub fn highlighted_index(&self) -> Option<usize> {
        self.highlighted_index
    }

    /// Moves the deepest active highlight forward or backward with wraparound.
    ///
    /// Skips separators, disabled rows and empty branches. An empty level is unchanged.
    /// With no eligible row, transient hosting preserves the previous highlight;
    /// retained hosting clears it.
    pub fn navigate_highlight(&mut self, forward: bool) {
        self.navigate_highlight_where(forward, |_| true);
    }

    /// Retained hosts qualify the existing navigation against their visible rows.
    pub(crate) fn navigate_highlight_where(&mut self, forward: bool, visible: impl Fn(usize) -> bool) {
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
            let idx = if forward { (start + step) % len } else { (start + len - step) % len };
            if Self::enabled(&items[idx]) && visible(idx) {
                self.set_level_highlight(level, Some(idx));
                return;
            }
        }
        if self.retained {
            self.set_level_highlight(level, None);
        }
    }

    /// Classifies enabled leaves and nonempty branches for navigation or activation.
    fn enabled(item: &MenuItem) -> bool {
        matches!(item, MenuItem::ActionRow { disabled: false, submenu, .. }
            if submenu.as_ref().is_none_or(|items| !items.is_empty()))
    }

    /// Retires activation qualification as well as geometry and visual revisions.
    fn bump_revision(&mut self) {
        self.projection_changed(true);
    }

    /// Advances projection/visual identity and optionally retires armed activations.
    fn projection_changed(&mut self, retire: bool) {
        self.revision = self.revision.checked_add(1).expect("menu session revision exhausted");

        if retire {
            self.activation_revision = self.activation_revision.checked_add(1).expect("menu activation revision exhausted");
        }

        self.bump_visual();
    }

    /// Advances visual identity after a highlight or projection change.
    fn bump_visual(&mut self) {
        self.visual_revision = self.visual_revision.checked_add(1).expect("menu visual revision exhausted");
    }

    /// Returns the visual change revision observed by event invalidation.
    pub(crate) fn visual_revision(&self) -> u64 {
        self.visual_revision
    }

    /// Returns the current complete-path projection revision.
    pub(crate) fn projection_revision(&self) -> u64 {
        self.revision
    }

    /// Returns the identity used to reject armed input after activation-relevant changes.
    pub(crate) fn activation_revision(&self) -> u64 {
        self.activation_revision
    }

    /// Returns the effective row-projection revision used by cached hits.
    pub(crate) fn item_projection_revision(&self) -> u64 {
        self.item_projection_revision
    }

    /// Returns this surface's current show-session identity.
    pub(crate) fn session(&self) -> u64 {
        self.session
    }

    /// Clears only the deepest level's hover highlight.
    pub(crate) fn clear_hover(&mut self) {
        self.set_level_highlight(self.chain.len(), None);
    }

    /// Returns root-plus-child depth for an active transient or retained host.
    pub(crate) fn level_count(&self) -> usize {
        if self.is_active() { self.chain.len() + 1 } else { 0 }
    }

    /// Finds the owning branch index of a child level.
    pub(crate) fn parent_index(&self, level: usize) -> Option<usize> {
        self.chain.get(level.checked_sub(1)?).map(|level| level.parent_index)
    }

    /// Borrows declarations along the currently admitted path, or an empty invalid level.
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

    /// Returns the stored highlight for the requested root or child level.
    pub(crate) fn highlighted_at_level(&self, level: usize) -> Option<usize> {
        if level == 0 {
            self.highlighted_index
        } else {
            self.chain.get(level - 1).and_then(|child| child.highlighted)
        }
    }

    /// Changes one stored highlight and advances visual identity only when different.
    fn set_level_highlight(&mut self, level: usize, index: Option<usize>) {
        // Equal highlight is quiescent; a changed index affects visual projection only.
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

    /// Retires descendants beyond the retained level and advances path qualification.
    fn truncate_after(&mut self, level: usize) {
        if self.chain.len() > level {
            self.chain.truncate(level);
            self.bump_revision();
        }
    }

    /// Opens a live nonempty branch, optionally selecting its first enabled child.
    fn open_branch(&mut self, level: usize, index: usize, focus: bool) {
        // A branch must be current, enabled and nonempty before changing the path.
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

        let first = focus.then(|| items.iter().position(Self::enabled)).flatten();
        if self.chain.get(level).is_some_and(|child| child.parent_index == index) {
            if focus {
                self.truncate_after(level + 1);
                self.set_level_highlight(level + 1, first);
            }
            return;
        }

        self.chain.truncate(level);
        self.chain.push(MenuLevel {
            parent_index: index,
            highlighted:  first,
        });
        self.bump_revision();
    }

    /// Applies a qualified hover index, replacing descendants for a different branch.
    pub(crate) fn hover_at_level(&mut self, level: usize, index: Option<usize>) {
        if level >= self.level_count() {
            return;
        }

        let enabled = index.filter(|index| self.items_at_level(level).get(*index).is_some_and(Self::enabled));
        self.set_level_highlight(level, enabled);
        if let Some(index) = enabled {
            if matches!(self.items_at_level(level).get(index), Some(MenuItem::ActionRow { submenu: Some(items), .. }) if !items.is_empty()) {
                self.open_branch(level, index, false);
                return;
            }
        }
        self.truncate_after(level);
    }

    /// Rechecks a level/index and either navigates a branch or selects its leaf.
    pub(crate) fn activate_at_level(&mut self, level: usize, index: usize) {
        // Recheck the live level before interpreting an index as navigation or intent.
        if !self.is_active() {
            return;
        }

        let Some(item) = self.items_at_level(level).get(index) else {
            return;
        };

        if !Self::enabled(item) {
            return;
        }

        match item {
            MenuItem::ActionRow { id, submenu: None, .. } => {
                let id = *id;
                self.select_id(id);
            }
            MenuItem::ActionRow { submenu: Some(_), .. } => {
                self.set_level_highlight(level, Some(index));
                self.open_branch(level, index, true);
            }
            MenuItem::Separator => {}
        }
    }

    /// Enters the deepest highlighted branch using logical Right navigation.
    pub(crate) fn navigate_right(&mut self) {
        let level = self.chain.len();
        if let Some(index) = self.highlighted_at_level(level) {
            self.open_branch(level, index, true);
        }
    }

    /// Retires one deepest child using logical Left navigation.
    pub(crate) fn navigate_left(&mut self) {
        if self.chain.pop().is_some() {
            self.bump_revision();
        }
    }
}

/// Extracts the inert ID of an action row.
fn row_id(row: Option<&MenuItem>) -> Option<MenuItemId> {
    match row {
        Some(MenuItem::ActionRow { id, .. }) => Some(*id),
        _ => None,
    }
}

/// Finds a still-enabled row with the retained identity.
fn enabled_index(items: &[MenuItem], id: Option<MenuItemId>) -> Option<usize> {
    let id = id?;
    items.iter().position(|item| row_id(Some(item)) == Some(id) && MenuSurface::enabled(item))
}

/// Tests the provider's explicit Hidden availability.
fn hidden_action(action: Option<&ActionProjection>) -> bool {
    action.is_some_and(|p| p.facts.availability == ActionAvailability::Hidden)
}

/// Projects managed captions, icons, hints and gates without changing authored rows.
fn project_action_items(items: &[MenuItem], projections: &HashMap<MenuItemId, Option<ActionProjection>>) -> Vec<MenuItem> {
    items
        .iter()
        .filter_map(|item| {
            let MenuItem::ActionRow {
                id,
                label,
                icon,
                shortcut,
                disabled,
                submenu,
            } = item
            else {
                return Some(MenuItem::Separator);
            };
            // Missing/hidden managed facts remove the effective row without changing its authored ID.
            let binding = projections.get(id);
            let action = binding.and_then(Option::as_ref);

            if binding.is_some() && (action.is_none() || hidden_action(action)) {
                return None;
            }

            Some(MenuItem::ActionRow {
                id:       *id,
                label:    if label.is_empty() { action.map_or_else(String::new, |p| p.label.clone()) } else { label.clone() },
                icon:     icon.or_else(|| action.and_then(|p| p.icon)),
                shortcut: if binding.is_some() {
                    action.and_then(|p| p.shortcut).map(|key| key.to_display_string())
                } else {
                    shortcut.clone()
                },
                disabled: *disabled || (binding.is_some() && !action.is_some_and(|p| p.facts.availability == ActionAvailability::Enabled)),
                submenu:  submenu.as_ref().map(|nested| project_action_items(nested, projections)),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};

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
        surface.show(vec![action(1, true), MenuItem::Separator, action(2, false), action(3, true)]);

        surface.navigate_highlight(true);
        assert_eq!(surface.highlighted_index(), Some(2));

        surface.navigate_highlight(true);
        assert_eq!(surface.highlighted_index(), Some(2));
    }
}
