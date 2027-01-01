use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, VecDeque},
    fmt,
    rc::Rc,
};

use super::{AppContext, AppRoot, CompositeEditorScreenResources, ScreenContext, ScreenFrameContext};
use crate::{
    core::{
        event::{InteractionDomainState, KeyboardAuthorityMode, UiInteractionPolicy, WindowId},
        overlay_root::OverlayId,
        widget_tree::{NodeId, WidgetAccessError, WidgetHandle, WidgetMountToken, WidgetTree},
    },
    model::menu_item::{MenuItem, MenuItemId},
    runtime::actions::*,
    widgets::{button::Button, dropdown_menu::DropdownMenu},
};

#[cfg(test)]
mod tests;

/// Failure to bind an action surface through a concrete mounted widget handle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionBindingError {
    /// The handle failed the mutation access check.
    Access(WidgetAccessError),
    /// The existing action owner refused the binding after access succeeded.
    Refused(ActionRefusal),
}

impl fmt::Display for ActionBindingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Access(error) => write!(f, "cannot access the action binding's widget ({error})"),
            Self::Refused(reason) => write!(f, "action binding was refused ({reason:?})"),
        }
    }
}

impl std::error::Error for ActionBindingError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Access(error) => Some(error),
            Self::Refused(_) => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct ActionScopeSnapshot {
    screen:  Option<ActionLifetime>,
    overlay: Option<(OverlayId, ActionLifetime)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct RouteSnapshot {
    scope:              ActionScopeSnapshot,
    focus:              Option<WidgetMountToken>,
    binding_revision:   u64,
    component_revision: u64,
    tree_revision:      u64,
    keyboard_mode:      Option<KeyboardAuthorityMode>,
    interaction_policy: Option<UiInteractionPolicy>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct QualifiedAction {
    scope:         ActionScopeSnapshot,
    owner:         ActionProviderId,
    subject:       ActionSubject,
    request:       ActionRequest,
    participation: u64,
}

enum PendingAction {
    Activation(ActionActivationToken),
    Widget(WidgetMountToken, ActionActivationToken, Option<u64>, u64),
    Menu(crate::model::menu_model::MenuActivation),
    Shortcut(QualifiedAction),
}

#[derive(Clone)]
struct PublishedClaim {
    owner:         ActionProviderId,
    scope:         ActionScopeSnapshot,
    request:       ActionRequest,
    subject:       Option<ActionSubject>,
    result:        Result<Option<Candidate>, ActionRefusal>,
    revision:      u64,
    participation: u64,
    used:          Cell<u64>,
}

#[derive(Clone)]
struct Candidate {
    action: QualifiedAction,
    facts:  ActionFacts,
}

impl Candidate {
    fn admit(self) -> Result<QualifiedAction, ActionRefusal> {
        match self.facts.availability {
            ActionAvailability::Enabled => Ok(self.action),
            ActionAvailability::Disabled(reason) => Err(ActionRefusal::Disabled(reason)),
            ActionAvailability::Hidden => Err(ActionRefusal::Hidden),
        }
    }
}

#[derive(Clone, Default)]
struct LiveProjection {
    presentation:         Option<ActionProjection>,
    qualification:        Option<QualifiedAction>,
    source_participation: u64,
}

struct DiscreteExposure {
    mount:    WidgetMountToken,
    exposure: ActionExposure,
    gate:     bool,
    enabled:  Option<bool>,
    live:     LiveProjection,
}

struct DropdownExposure {
    mount:         WidgetMountToken,
    bindings:      Vec<(MenuItemId, ActionExposure)>,
    session:       Option<u64>,
    rows:          Vec<(MenuItemId, LiveProjection)>,
    gate_revision: u64,
}

struct ChooserRow {
    item:   Option<MenuItemId>,
    origin: QualifiedAction,
    live:   LiveProjection,
}

struct Confirmation {
    action: QualifiedAction,
    dialog: Option<OverlayId>,
}

pub(super) struct SemanticActions {
    app:                     ActionLifetime,
    route:                   RouteSnapshot,
    dirty:                   bool,
    publishing:              Cell<bool>,
    facts:                   Rc<RefCell<Vec<PublishedClaim>>>,
    facts_revision:          Rc<Cell<u64>>,
    observed_facts_revision: u64,
    observed_menu:           Option<(u64, u64)>,
    observed_registry:       usize,
    publication:             u64,
    next_activation:         Rc<Cell<u64>>,
    discrete_presentations:  Vec<DiscreteExposure>,
    dropdowns:               Vec<DropdownExposure>,
    menu:                    HashMap<crate::model::menu_item::MenuItemId, LiveProjection>,
    palette:                 HashMap<ActionActivationToken, QualifiedAction>,
    chooser_rows:            Vec<ChooserRow>,
    palette_overlay:         Option<OverlayId>,
    pending:                 VecDeque<PendingAction>,
    deferred_chooser:        Option<QualifiedAction>,
    confirmations:           HashMap<ActionContinuation, Confirmation>,
    completed_confirmations: VecDeque<(ActionContinuation, bool)>,
    issued_confirmation:     Option<ActionContinuation>,
    executing:               bool,
    opening_chooser:         bool,
    active_provider:         Option<ActionProviderId>,
    active_window:           Option<WindowId>,
    native_bindings:         Option<(u64, bool)>,
}

impl SemanticActions {
    pub(super) fn new() -> Self {
        Self {
            app:                     ActionLifetime::new(),
            route:                   RouteSnapshot::default(),
            dirty:                   true,
            publishing:              Cell::new(false),
            facts:                   Rc::new(RefCell::new(Vec::new())),
            facts_revision:          Rc::new(Cell::new(0)),
            observed_facts_revision: 0,
            observed_menu:           None,
            observed_registry:       0,
            publication:             0,
            next_activation:         Rc::new(Cell::new(0)),
            discrete_presentations:  Vec::new(),
            dropdowns:               Vec::new(),
            menu:                    HashMap::new(),
            palette:                 HashMap::new(),
            chooser_rows:            Vec::new(),
            palette_overlay:         None,
            pending:                 VecDeque::new(),
            deferred_chooser:        None,
            opening_chooser:         false,
            active_provider:         None,
            active_window:           None,
            native_bindings:         None,
            confirmations:           HashMap::new(),
            completed_confirmations: VecDeque::new(),
            issued_confirmation:     None,
            executing:               false,
        }
    }

    pub(super) fn activation(&mut self) -> ActionActivationToken {
        let next = self.next_activation.get().checked_add(1).expect("action identity exhausted");
        self.next_activation.set(next);
        ActionActivationToken(next)
    }

    pub(super) fn new_window_route(&self) -> Self {
        let mut route = Self::new();
        route.app = self.app.clone();
        route.facts = self.facts.clone();
        route.facts_revision = self.facts_revision.clone();
        route.next_activation = self.next_activation.clone();
        route
    }
}

impl AppContext {
    /// Publish once when the owner's command facts change at the normal mutation cutoff.
    pub fn invalidate_actions(&mut self) {
        if let Some(provider) = self.semantic_actions.active_provider.clone() {
            self.invalidate_action_provider(&provider);
            return;
        }

        self.semantic_actions.facts.borrow_mut().clear();
        self.semantic_actions.facts_revision.set(
            self.semantic_actions
                .facts_revision
                .get()
                .checked_add(1)
                .expect("action fact revision exhausted"),
        );
        self.semantic_actions.dirty = true;
    }

    /// Publish changed facts from one real owner, including off-focus subscriptions.
    pub fn invalidate_action_provider(&mut self, provider: &ActionProviderId) {
        self.semantic_actions.facts.borrow_mut().retain(|claim| &claim.owner != provider);
        self.semantic_actions.facts_revision.set(
            self.semantic_actions
                .facts_revision
                .get()
                .checked_add(1)
                .expect("action fact revision exhausted"),
        );
        self.semantic_actions.dirty = true;
    }

    /// Returns this App's original action-provider identity.
    ///
    /// The copied [`ActionProviderId`] identifies the App owner; it does not
    /// qualify a request or admit execution.
    pub fn app_action_provider(&self) -> ActionProviderId {
        ActionProviderId(ActionOwner::App(self.semantic_actions.app.clone()))
    }

    /// Invalidates cached action claims for this App's own provider.
    ///
    /// Uses [`Self::invalidate_action_provider`] with [`Self::app_action_provider`].
    /// The existing fact revision advances and action presentation becomes dirty.
    ///
    /// # Panics
    ///
    /// Panics if the existing action-fact revision is exhausted.
    pub fn invalidate_app_actions(&mut self) {
        self.invalidate_action_provider(&self.app_action_provider());
    }

    pub(crate) fn queue_action_activation(&mut self, token: ActionActivationToken) {
        self.semantic_actions.pending.push_back(PendingAction::Activation(token));
    }

    pub(super) fn queue_menu_action(&mut self, activation: crate::model::menu_model::MenuActivation) {
        self.semantic_actions.pending.push_back(PendingAction::Menu(activation));
    }

    /// Set a presentation-only gate. Operation availability is always checked separately.
    pub fn set_action_button_gate(&mut self, tree: &WidgetTree, node: NodeId, enabled: bool) -> bool {
        let Some(mount) = tree.widget_id_for_node(node).and_then(|owner| tree.concrete_mount(owner)) else {
            return false;
        };

        if !tree.node(node).is_some_and(|node| node.widget.as_any().is::<Button>()) {
            return false;
        }

        self.set_discrete_action_gate(&mount, enabled)
    }

    fn set_discrete_action_gate(&mut self, mount: &WidgetMountToken, enabled: bool) -> bool {
        let Some(binding) = self.semantic_actions.discrete_presentations.iter_mut().find(|entry| &entry.mount == mount) else {
            return false;
        };

        if binding.gate != enabled {
            binding.gate = enabled;
            binding.live = LiveProjection::default();
            self.semantic_actions.dirty = true;
        }

        true
    }

    pub(super) fn reset_menu_actions(&mut self) {
        self.semantic_actions.menu.clear();
        self.semantic_actions.native_bindings = None;
        self.semantic_actions.dirty = true;
    }

    /// Bind an action to an ordinary mounted Button through its HAL-407 handle.
    ///
    /// Call in a mutation-legal UI phase with the tree that owns the installed Button.
    /// Access is checked before binding validation. A retired handle never binds a replacement.
    pub fn bind_action_button_handle(
        &mut self,
        tree: &mut WidgetTree,
        handle: &WidgetHandle<Button>,
        exposure: ActionExposure,
    ) -> Result<(), ActionBindingError> {
        let node = tree.resolve_widget_for_mutation(handle).map_err(ActionBindingError::Access)?;
        self.bind_action_button(tree, node, exposure).map_err(ActionBindingError::Refused)
    }

    /// Bind an explicitly admitted ordinary discrete presentation to an existing
    /// typed operation. Checks HAL-407 access first, then managed role eligibility;
    /// the binding remains tied to this concrete mount until retirement.
    pub fn bind_action_widget_handle<W: crate::core::widget::Widget>(
        &mut self,
        tree: &mut WidgetTree,
        handle: &WidgetHandle<W>,
        exposure: ActionExposure,
    ) -> Result<(), ActionBindingError> {
        let node = tree.resolve_widget_for_mutation(handle).map_err(ActionBindingError::Access)?;
        self.bind_discrete_action(tree, node, exposure, false).map_err(ActionBindingError::Refused)
    }

    /// Set the authored gate of a current managed discrete presentation.
    /// Operation availability and effective widget availability retain their
    /// existing owners. A changed gate retires the previous live qualification.
    pub fn set_action_widget_gate_handle<W: crate::core::widget::Widget>(
        &mut self,
        tree: &WidgetTree,
        handle: &WidgetHandle<W>,
        enabled: bool,
    ) -> Result<(), ActionBindingError> {
        let node = tree.resolve_widget_for_mutation(handle).map_err(ActionBindingError::Access)?;
        let mount = tree
            .widget_id_for_node(node)
            .and_then(|owner| tree.concrete_mount(owner))
            .ok_or(ActionBindingError::Refused(ActionRefusal::ObsoleteLifetime))?;

        if discrete_presentation_enabled(tree, node).is_none()
            || !tree
                .node(node)
                .and_then(|node| node.widget.discrete_activation_state())
                .is_some_and(|state| state.is_managed())
            || !self.set_discrete_action_gate(&mount, enabled)
        {
            return Err(ActionBindingError::Refused(ActionRefusal::InvalidRequest));
        }

        Ok(())
    }

    /// Enroll an ordinary mounted DropdownMenu through its HAL-407 handle.
    ///
    /// Call in a mutation-legal UI phase with the tree that owns the installed menu.
    /// Access is checked before enrollment. A retired handle never enrolls a replacement.
    pub fn enroll_action_dropdown_handle(&mut self, tree: &WidgetTree, handle: &WidgetHandle<DropdownMenu>) -> Result<(), ActionBindingError> {
        let node = tree.resolve_widget_for_mutation(handle).map_err(ActionBindingError::Access)?;
        self.enroll_action_dropdown(tree, node).map_err(ActionBindingError::Refused)
    }

    /// Publish managed rows on an ordinary mounted DropdownMenu through its HAL-407 handle.
    ///
    /// Call in a mutation-legal UI phase with the tree that owns the installed menu.
    /// Access is checked before row and binding validation. A retired handle never publishes to a replacement.
    pub fn set_action_dropdown_bindings_handle(
        &mut self,
        tree: &mut WidgetTree,
        handle: &WidgetHandle<DropdownMenu>,
        items: Vec<MenuItem>,
        bindings: Vec<(MenuItemId, ActionExposure)>,
    ) -> Result<(), ActionBindingError> {
        let node = tree.resolve_widget_for_mutation(handle).map_err(ActionBindingError::Access)?;
        self.set_action_dropdown_bindings(tree, node, items, bindings)
            .map_err(ActionBindingError::Refused)
    }

    /// Subscribe an actual DropdownMenu mount to its authored managed rows.
    pub fn enroll_action_dropdown(&mut self, tree: &WidgetTree, node: NodeId) -> Result<(), ActionRefusal> {
        let mount = tree
            .widget_id_for_node(node)
            .and_then(|owner| tree.concrete_mount(owner))
            .ok_or(ActionRefusal::ObsoleteLifetime)?;

        if !tree.node(node).is_some_and(|node| node.widget.as_any().is::<DropdownMenu>()) {
            return Err(ActionRefusal::InvalidRequest);
        }

        if !self.semantic_actions.dropdowns.iter().any(|entry| entry.mount == mount) {
            self.semantic_actions.dropdowns.push(DropdownExposure {
                mount,
                bindings: Vec::new(),
                session: None,
                rows: Vec::new(),
                gate_revision: 0,
            });
        }

        self.semantic_actions.dirty = true;

        Ok(())
    }

    /// Author the ordinary menu items and enroll requests at the concrete dropdown mount.
    pub fn set_action_dropdown_bindings(
        &mut self,
        tree: &mut WidgetTree,
        node: NodeId,
        items: Vec<crate::model::menu_item::MenuItem>,
        bindings: Vec<(MenuItemId, ActionExposure)>,
    ) -> Result<(), ActionRefusal> {
        crate::model::menu_surface::MenuSurface::validate_action_bindings(&items, &bindings)?;
        self.enroll_action_dropdown(tree, node)?;

        let mount = tree
            .widget_id_for_node(node)
            .and_then(|owner| tree.concrete_mount(owner))
            .ok_or(ActionRefusal::ObsoleteLifetime)?;
        let entry = self.semantic_actions.dropdowns.iter_mut().find(|entry| entry.mount == mount).unwrap();
        let slots = bindings.iter().map(|(slot, _)| *slot).collect();

        let widget = tree
            .node_mut(node)
            .and_then(|node| node.widget.as_any_mut().downcast_mut::<DropdownMenu>())
            .ok_or(ActionRefusal::ObsoleteLifetime)?;

        widget.set_managed_action_slots(items, slots);
        entry.bindings = bindings;
        entry.rows.clear();
        entry.session = None;

        tree.mark_paint_dirty(node);
        self.semantic_actions.dirty = true;

        Ok(())
    }

    /// Enroll an actual mounted Button. The Button's own activation replaces authored callbacks.
    pub fn bind_action_button(&mut self, tree: &mut WidgetTree, node: NodeId, exposure: ActionExposure) -> Result<(), ActionRefusal> {
        self.bind_discrete_action(tree, node, exposure, true)
    }

    fn bind_discrete_action(&mut self, tree: &mut WidgetTree, node: NodeId, exposure: ActionExposure, button_only: bool) -> Result<(), ActionRefusal> {
        let mount = tree
            .widget_id_for_node(node)
            .and_then(|owner| tree.concrete_mount(owner))
            .ok_or(ActionRefusal::ObsoleteLifetime)?;

        if button_only && !tree.node(node).is_some_and(|node| node.widget.as_any().is::<Button>()) {
            return Err(ActionRefusal::InvalidRequest);
        }

        let gate = discrete_presentation_enabled(tree, node).ok_or(ActionRefusal::InvalidRequest)?;
        let managed = tree
            .node(node)
            .and_then(|node| node.widget.discrete_activation_state())
            .is_some_and(|state| state.is_managed());
        let bindings = &mut self.semantic_actions.discrete_presentations;

        if let Some(entry) = bindings.iter_mut().find(|entry| entry.mount == mount) {
            if !managed {
                return Err(ActionRefusal::InvalidRequest);
            }

            if entry.exposure != exposure {
                entry.exposure = exposure;
                entry.live = LiveProjection::default();
                self.semantic_actions.dirty = true;
            }

            return Ok(());
        }

        if managed {
            return Err(ActionRefusal::InvalidRequest);
        }

        tree.update_widget_with_effects(node, |widget, effects| {
            let state = widget.discrete_activation_state_mut().ok_or(ActionRefusal::InvalidRequest)?;
            let retired = state.enroll_managed();

            if retired.changed() {
                widget.on_discrete_activation_retired(retired);
                effects.invalidate_paint();
            }

            Ok(())
        })?;

        bindings.push(DiscreteExposure {
            mount,
            exposure,
            gate,
            enabled: Some(gate),
            live: LiveProjection::default(),
        });

        self.semantic_actions.dirty = true;

        Ok(())
    }
}

fn discrete_presentation_enabled(tree: &WidgetTree, node: NodeId) -> Option<bool> {
    let widget = &tree.node(node)?.widget;

    if !widget.supports_managed_action_presentation() || widget.discrete_activation_state().is_none() {
        return None;
    }

    tree.admitted_widget_enabled(node)
}

impl ScreenContext<'_> {
    /// Publish this operation owner's changed command facts at settlement.
    pub fn invalidate_actions(&mut self) {
        if let Some(provider) = self.action_provider() {
            self.app.invalidate_action_provider(&provider);
        }
    }

    /// The concrete provider currently handing off an action or settling its screen.
    pub fn action_provider(&self) -> Option<ActionProviderId> {
        self.app.semantic_actions.active_provider.clone()
    }

    /// Qualify a continuation for this command owner's existing confirmation.
    pub fn defer_current_action(&mut self) -> Option<ActionContinuation> {
        let state = &mut self.app.semantic_actions;

        if !state.executing || state.issued_confirmation.is_some() {
            return None;
        }

        let token = ActionContinuation(state.activation().0);
        state.issued_confirmation = Some(token);

        Some(token)
    }

    /// Settle its existing dialog result. A token survives no second settlement.
    pub fn settle_action_confirmation(&mut self, token: ActionContinuation, accepted: bool) -> bool {
        let state = &mut self.app.semantic_actions;

        if state
            .confirmations
            .get(&token)
            .is_none_or(|action| state.active_provider.as_ref() != Some(&action.action.owner))
        {
            return false;
        }

        state.completed_confirmations.push_back((token, accepted));

        true
    }
}

impl ScreenFrameContext<'_> {
    /// Binds an installed Button to an action exposure through this context's tree.
    ///
    /// Delegates to [`AppContext::bind_action_button`], using the Button's existing
    /// managed activation and concrete mount identity.
    ///
    /// # Errors
    ///
    /// Propagates the delegated [`ActionRefusal`] when the mount or widget role
    /// cannot be bound.
    pub fn bind_action_button(&mut self, node: NodeId, exposure: ActionExposure) -> Result<(), ActionRefusal> {
        self.app.bind_action_button(self.tree, node, exposure)
    }

    /// Index definitions from a real mounted provider at the mounting owner's cutoff.
    pub fn register_action_provider(&mut self, node: NodeId) -> Result<ActionProviderId, ActionRefusal> {
        let provider = self.tree.action_provider(node).ok_or(ActionRefusal::ObsoleteLifetime)?;

        for definition in self.tree.node(node).unwrap().widget.action_definitions() {
            self.app.registry.register(*definition)?;
        }

        self.app.invalidate_actions();

        Ok(provider)
    }
}

fn claim(
    claim: ActionClaim,
    owner: ActionProviderId,
    request: &ActionRequest,
    scope: &ActionScopeSnapshot,
    exact_subject: Option<&ActionSubject>,
    participation: u64,
) -> Result<Option<Candidate>, ActionRefusal> {
    match claim {
        ActionClaim::Absent => Ok(None),
        ActionClaim::Rejected(reason) => Err(reason),
        ActionClaim::Present { subject, facts } => {
            if exact_subject.is_some_and(|expected| *expected != subject) {
                return Err(ActionRefusal::ObsoleteLifetime);
            }

            Ok(Some(Candidate {
                action: QualifiedAction {
                    scope: scope.clone(),
                    owner,
                    subject,
                    request: request.clone(),
                    participation,
                },
                facts,
            }))
        }
    }
}

fn matches_provider_definition(definitions: &[ActionDefinition], expected: &ActionDefinition) -> Result<bool, ActionRefusal> {
    match definitions.iter().find(|definition| definition.id == expected.id) {
        None => Ok(false),
        Some(definition) if definition == expected => Ok(true),
        Some(_) => Err(ActionRefusal::InvalidRequest),
    }
}

impl AppRoot {
    pub(super) fn observe_action_window(&mut self, window: Option<WindowId>) {
        if self.context.semantic_actions.active_window != window {
            self.context.semantic_actions.active_window = window;
            self.context.semantic_actions.dirty = true;
        }
    }

    pub(super) fn action_window_is_admitted(&self) -> bool {
        if self.context.window_views.native && self.context.semantic_actions.publishing.get() {
            return self.context.window_views.lifecycle.borrow().is_window_alive(self.composition_window);
        }

        self.context
            .semantic_actions
            .active_window
            .is_none_or(|window| window == self.composition_window)
    }

    pub(super) fn native_action_bindings_view(&mut self) -> (bool, bool) {
        let allowed = self.action_window_is_admitted()
            && self.modals.is_empty()
            && self.shortcuts.is_empty()
            && self.context.semantic_actions.route.keyboard_mode != Some(KeyboardAuthorityMode::Capture)
            && self.context.semantic_actions.route.focus.is_none();
        let view = (self.context.registry.binding_registry.effective_revision(), allowed);
        let changed = self.context.semantic_actions.native_bindings.replace(view) != Some(view);
        (allowed, changed)
    }

    fn action_scope(&self) -> ActionScopeSnapshot {
        ActionScopeSnapshot {
            screen:  self.screens.stack.last().map(|entry| entry.action_lifetime.clone()),
            overlay: self
                .overlay_root
                .top_id()
                .zip(self.modals.top_entry().map(|entry| entry.action_lifetime.clone())),
        }
    }

    fn register_screen_action_definitions(registry: &mut ActionRegistry, definitions: &[ActionDefinition], provider: &'static str) {
        for definition in definitions {
            if let Err(reason) = registry.register(*definition) {
                tracing::warn!(id = definition.id.0, name = definition.name, provider, ?reason, "action definition rejected at Screen registration");
            }
        }
    }

    pub(super) fn index_screen_actions(&mut self) {
        // Register both current Screen providers before invalidating action publications.
        if let Some(entry) = self.screens.stack.last() {
            Self::register_screen_action_definitions(&mut self.context.registry, entry.screen.action_definitions(), "base");
        }

        if let Some(entry) = self.modals.top_entry() {
            Self::register_screen_action_definitions(&mut self.context.registry, entry.screen.action_definitions(), "modal");
        }

        self.context.invalidate_actions();
    }

    pub(super) fn index_revealed_modal_actions(&mut self) {
        let Some(entry) = self.modals.top_entry().filter(|entry| entry.mounted_node.is_some()) else {
            return;
        };

        Self::register_screen_action_definitions(&mut self.context.registry, entry.screen.action_definitions(), "modal");
        self.context.invalidate_actions();
    }

    pub(super) fn begin_action_settlement(&mut self, overlay: bool) {
        let provider = if overlay {
            self.overlay_root
                .top_id()
                .zip(self.modals.top_entry())
                .map(|(id, entry)| ActionOwner::Overlay(entry.action_lifetime.clone(), id))
        } else {
            self.screens.stack.last().map(|entry| ActionOwner::Screen(entry.action_lifetime.clone()))
        };

        self.context.semantic_actions.active_provider = provider.map(ActionProviderId);
    }

    pub(super) fn end_action_settlement(&mut self) {
        self.context.semantic_actions.active_provider = None;
    }

    pub(super) fn observe_action_route(&mut self, tree: &WidgetTree, domain: &InteractionDomainState) {
        let focus = domain
            .focus_manager
            .focused()
            .filter(|owner| tree.find_node_by_widget_id(*owner).is_some_and(|node| tree.participates_in_frame(node)))
            .and_then(|owner| tree.concrete_mount(owner));
        let component_revision = focus
            .as_ref()
            .and_then(|mount| tree.find_node_by_widget_id(mount.owner()))
            .and_then(|node| tree.node(node))
            .map_or(0, |node| node.widget.action_revision());
        let route = RouteSnapshot {
            scope: self.action_scope(),
            focus,
            binding_revision: self.context.registry.binding_registry.effective_revision(),
            component_revision,
            tree_revision: tree.action_revision(),
            keyboard_mode: Some(domain.keyboard_mode),
            interaction_policy: Some(domain.ui_interaction_policy()),
        };

        if route != self.context.semantic_actions.route {
            self.context.semantic_actions.route = route;
            self.context.semantic_actions.dirty = true;
        }
    }

    pub(super) fn index_component_actions(&mut self, tree: &mut WidgetTree) {
        for mount in tree.take_action_provider_mounts() {
            if tree.concrete_mount(mount.owner()).as_ref() != Some(&mount) {
                continue;
            }

            if let Some(node) = tree.find_node_by_widget_id(mount.owner()).and_then(|node| tree.node(node)) {
                for definition in node.widget.action_definitions() {
                    if let Err(reason) = self.context.registry.register(*definition) {
                        tracing::warn!(id = definition.id.0, ?reason, "action definition rejected at provider mount");
                    }
                }

                self.context.invalidate_action_provider(&ActionProviderId(ActionOwner::Widget(mount)));
            }
        }
    }

    fn evaluate_action_owner(
        &self,
        tree: &WidgetTree,
        owner: &ActionProviderId,
        scope: &ActionScopeSnapshot,
        request: &ActionRequest,
        subject: Option<&ActionSubject>,
    ) -> Result<Option<Candidate>, ActionRefusal> {
        if !self.context.semantic_actions.publishing.get() {
            return self.evaluate_action_owner_at(tree, owner, scope, request, subject, false);
        }

        let participation = match &owner.0 {
            ActionOwner::Widget(mount) => {
                let Some(node) = tree
                    .find_node_by_widget_id(mount.owner())
                    .filter(|_| tree.concrete_mount(mount.owner()).as_ref() == Some(mount))
                else {
                    return Err(ActionRefusal::ObsoleteLifetime);
                };

                tree.split_pane_participation_revision(node).ok_or(ActionRefusal::BlockedContext)?
            }
            _ => 0,
        };

        let cached = || {
            self.context
                .semantic_actions
                .facts
                .borrow()
                .iter()
                .find(|entry| {
                    entry.owner == *owner
                        && entry.participation == participation
                        && entry.scope == *scope
                        && entry.request == *request
                        && (entry.subject.as_ref() == subject
                            || subject.is_some_and(|subject| {
                                entry.subject.is_none()
                                    && entry
                                        .result
                                        .as_ref()
                                        .ok()
                                        .and_then(|v| v.as_ref())
                                        .is_some_and(|candidate| candidate.action.subject == *subject)
                            }))
                })
                .map(|entry| {
                    entry.used.set(self.context.semantic_actions.publication);
                    entry.result.clone()
                })
        };

        if let Some(result) = cached() {
            return result;
        }

        // Qualify the current subject once. An explicit, different snapshot is
        // evaluated separately and can never inherit the current target's facts.
        if subject.is_some() {
            let _ = self.evaluate_action_owner(tree, owner, scope, request, None);
            if let Some(result) = cached() {
                return result;
            }
        }

        let result = self.evaluate_action_owner_at(tree, owner, scope, request, subject, false);

        self.context.semantic_actions.facts.borrow_mut().push(PublishedClaim {
            owner: owner.clone(),
            scope: scope.clone(),
            request: request.clone(),
            subject: subject.cloned(),
            result: result.clone(),
            revision: self.provider_revision(tree, owner),
            participation,
            used: Cell::new(self.context.semantic_actions.publication),
        });

        result
    }

    fn evaluate_action_owner_at(
        &self,
        tree: &WidgetTree,
        owner: &ActionProviderId,
        scope: &ActionScopeSnapshot,
        request: &ActionRequest,
        subject: Option<&ActionSubject>,
        confirmation: bool,
    ) -> Result<Option<Candidate>, ActionRefusal> {
        let registry = &self.context.registry;

        if request.id().is_engine_action() {
            return Err(ActionRefusal::BlockedContext);
        }

        let definition = registry.definition(request.id()).ok_or(ActionRefusal::Absent)?;

        if !definition.accepts(request) {
            return Err(ActionRefusal::InvalidRequest);
        }

        let mut participation = 0;
        let found = match &owner.0 {
            ActionOwner::App(lifetime) => {
                // The App provider must retain its original lifetime and remain outside an overlay.
                if *lifetime != self.context.semantic_actions.app {
                    return Err(ActionRefusal::ObsoleteLifetime);
                }

                if scope.overlay.is_some() {
                    return Err(ActionRefusal::BlockedContext);
                }

                if let Some(operation) = registry.app_operation(request.id()) {
                    operation.evaluate(&self.context, request, subject)
                } else if registry.app_handler(request.id()).is_some() {
                    ActionClaim::present(ActionSubject::unit(), ActionFacts::enabled())
                } else {
                    ActionClaim::Absent
                }
            }
            ActionOwner::Screen(lifetime) => {
                if scope.overlay.is_some() {
                    return Err(ActionRefusal::BlockedContext);
                }

                let entry = self
                    .screens
                    .stack
                    .last()
                    .filter(|entry| entry.action_lifetime == *lifetime)
                    .ok_or(ActionRefusal::ObsoleteLifetime)?;

                if !matches_provider_definition(entry.screen.action_definitions(), definition)? {
                    return Ok(None);
                }

                if confirmation {
                    entry.screen.evaluate_action_confirmation(request, subject.expect("qualified confirmation"))
                } else {
                    entry.screen.evaluate_action(request, subject)
                }
            }
            ActionOwner::Overlay(lifetime, id) => {
                if scope.overlay.as_ref() != Some(&(*id, lifetime.clone())) {
                    return Err(ActionRefusal::BlockedContext);
                }

                let entry = self
                    .overlay_root
                    .iter()
                    .zip(self.modals.stack.iter())
                    .find_map(|(overlay, entry)| (overlay.id == *id && entry.action_lifetime == *lifetime).then_some(entry))
                    .ok_or(ActionRefusal::ObsoleteLifetime)?;

                if !matches_provider_definition(entry.screen.action_definitions(), definition)? {
                    return Ok(None);
                }

                if confirmation {
                    entry.screen.evaluate_action_confirmation(request, subject.expect("qualified confirmation"))
                } else {
                    entry.screen.evaluate_action(request, subject)
                }
            }
            ActionOwner::Widget(mount) => {
                let node = tree
                    .find_node_by_widget_id(mount.owner())
                    .filter(|_| tree.concrete_mount(mount.owner()).as_ref() == Some(mount))
                    .ok_or(ActionRefusal::ObsoleteLifetime)?;

                let root = if scope.overlay.is_some() {
                    let (id, _) = scope.overlay.as_ref().unwrap();
                    self.overlay_root
                        .iter()
                        .find(|overlay| overlay.id == *id)
                        .and_then(|overlay| overlay.mounted_node)
                        .ok_or(ActionRefusal::BlockedContext)?
                } else if let Some(entry) = self.screens.stack.last() {
                    entry.mounted_node.ok_or(ActionRefusal::BlockedContext)?
                } else {
                    self.active_root_node()
                };

                if !tree.is_descendant_or_same(node, root) {
                    return Err(ActionRefusal::BlockedContext);
                }

                participation = tree.split_pane_participation_revision(node).ok_or(ActionRefusal::BlockedContext)?;
                let widget = &tree.node(node).unwrap().widget;

                if !matches_provider_definition(widget.action_definitions(), definition)? {
                    return Ok(None);
                }

                widget.evaluate_action(request, subject)
            }
        };

        claim(found, owner.clone(), request, scope, subject, participation)
    }

    fn resolve_action(&self, tree: &WidgetTree, exposure: &ActionExposure, component_path: bool) -> Result<Candidate, ActionRefusal> {
        self.resolve_action_in_scope(tree, exposure, component_path, &self.action_scope())
    }

    fn resolve_action_in_scope(
        &self,
        tree: &WidgetTree,
        exposure: &ActionExposure,
        component_path: bool,
        scope: &ActionScopeSnapshot,
    ) -> Result<Candidate, ActionRefusal> {
        if !self.action_window_is_admitted() {
            return Err(ActionRefusal::BlockedContext);
        }

        let evaluate = |owner: ActionProviderId, subject| self.evaluate_action_owner(tree, &owner, scope, &exposure.request, subject);

        if let Some((owner, subject)) = &exposure.target.0 {
            return evaluate(owner.clone(), subject.as_ref())?.ok_or(ActionRefusal::Absent);
        }

        if let Some((id, lifetime)) = &scope.overlay {
            if let Some(candidate) = evaluate(ActionProviderId(ActionOwner::Overlay(lifetime.clone(), *id)), None)? {
                return Ok(candidate);
            }
        }

        // Resolve component providers only along the current focus ancestry within this root.
        if component_path {
            let root = self.active_modal_input_root_node().or(self.base_screen_node).unwrap_or(self.active_root_node());
            let mut cursor = self
                .context
                .semantic_actions
                .route
                .focus
                .as_ref()
                .filter(|mount| tree.concrete_mount(mount.owner()).as_ref() == Some(*mount))
                .and_then(|mount| tree.find_node_by_widget_id(mount.owner()))
                .filter(|node| tree.is_descendant_or_same(*node, root));

            while let Some(node) = cursor {
                if tree.node(node).is_some_and(|n| !n.widget.action_definitions().is_empty())
                    && let Some(provider) = tree.action_provider(node)
                    && let Some(candidate) = evaluate(provider, None)?
                {
                    return Ok(candidate);
                }

                if node == root {
                    break;
                }

                cursor = tree.parent(node);
            }
        }

        if scope.overlay.is_some() {
            return Err(ActionRefusal::Absent);
        }

        if let Some(lifetime) = &scope.screen {
            if let Some(candidate) = evaluate(ActionProviderId(ActionOwner::Screen(lifetime.clone())), None)? {
                return Ok(candidate);
            }
        }

        evaluate(ActionProviderId(ActionOwner::App(self.context.semantic_actions.app.clone())), None)?.ok_or(ActionRefusal::Absent)
    }

    fn projection(
        &mut self,
        tree: &WidgetTree,
        candidate: Option<Candidate>,
        previous: &LiveProjection,
        gate: bool,
        source_participation: u64,
    ) -> LiveProjection {
        let Some(mut candidate) = candidate else {
            return LiveProjection::default();
        };

        if candidate.facts.availability == ActionAvailability::Hidden {
            return LiveProjection::default();
        }

        if !gate && candidate.facts.availability == ActionAvailability::Enabled {
            candidate.facts.availability = ActionAvailability::Disabled(None);
        }

        let id = candidate.action.request.id();
        let definition = *self.context.registry.definition(id).unwrap();
        let is_enabled = candidate.facts.availability == ActionAvailability::Enabled;
        let activation = if previous.source_participation == source_participation
            && previous.qualification.as_ref() == Some(&candidate.action)
            && let Some(presentation) = &previous.presentation
            && (presentation.facts.availability == ActionAvailability::Enabled) == is_enabled
        {
            presentation.activation
        } else {
            self.context.semantic_actions.activation()
        };

        let route = &self.context.semantic_actions.route;
        let shortcut = match &candidate.action.owner.0 {
            ActionOwner::Widget(mount) if route.keyboard_mode == Some(KeyboardAuthorityMode::Capture) && route.focus.as_ref() == Some(mount) => tree
                .find_node_by_widget_id(mount.owner())
                .and_then(|node| tree.node(node))
                .and_then(|node| node.widget.action_binding(id)),
            ActionOwner::Widget(_) => None,
            _ if self.application_default_matches(tree, &candidate) => self
                .context
                .registry
                .binding_registry
                .preferred_binding_where(id, |binding| {
                    let shortcut = binding.shortcut();
                    !matches!(
                        shortcut.key,
                        crate::core::event::BindingKey::Logical(crate::core::event::KeyCode::Tab | crate::core::event::KeyCode::Escape)
                            | crate::core::event::BindingKey::Physical(crate::core::event::PhysicalKeyCode::Tab | crate::core::event::PhysicalKeyCode::Escape)
                    ) && self.action_shortcut_is_admitted(
                        id,
                        crate::core::event::Modifiers {
                            ctrl:  shortcut.ctrl,
                            alt:   shortcut.alt,
                            shift: shortcut.shift,
                            meta:  shortcut.meta,
                        },
                    )
                })
                .map(|binding| binding.shortcut()),
            _ => None,
        };

        let presentation = ActionProjection {
            action: id,
            activation,
            label: candidate.facts.label.clone().unwrap_or_else(|| definition.label.into()),
            description: candidate.facts.description.clone().unwrap_or_else(|| definition.description.into()),
            icon: candidate.facts.icon.or(definition.icon),
            shortcut,
            facts: candidate.facts,
        };

        LiveProjection {
            presentation: Some(presentation),
            qualification: Some(candidate.action),
            source_participation,
        }
    }

    pub(super) fn publish_action_exposures(&mut self, tree: &mut WidgetTree) {
        self.index_component_actions(tree);

        for owner in tree.take_action_invalidations() {
            match owner {
                Some(mount) => self.context.invalidate_action_provider(&ActionProviderId(ActionOwner::Widget(mount))),
                None => self.context.invalidate_actions(),
            }
        }

        let tree_revision = tree.action_revision();

        if self.context.semantic_actions.route.tree_revision != tree_revision {
            self.context.semantic_actions.route.tree_revision = tree_revision;
            self.context.semantic_actions.dirty = true;
        }

        let revision = self.context.registry.definition_revision();

        if self.context.semantic_actions.observed_registry != revision {
            self.context.semantic_actions.observed_registry = revision;
            self.context.invalidate_actions();
        }

        let menu_revision = self.context.menu_model.as_ref().map(|model| model.action_revision());

        if self.context.semantic_actions.observed_menu != menu_revision {
            self.context.semantic_actions.observed_menu = menu_revision;
            self.context.semantic_actions.dirty = true;
        }

        let binding_revision = self.context.registry.binding_registry.effective_revision();

        if self.context.semantic_actions.route.binding_revision != binding_revision {
            self.context.semantic_actions.route.binding_revision = binding_revision;
            self.context.semantic_actions.dirty = true;
        }

        let changed: Vec<_> = self
            .context
            .semantic_actions
            .facts
            .borrow()
            .iter()
            .filter(|claim| self.provider_revision(tree, &claim.owner) != claim.revision)
            .map(|claim| claim.owner.clone())
            .collect();

        for owner in changed {
            self.context.invalidate_action_provider(&owner);
        }

        if self.context.semantic_actions.dropdowns.iter().any(|entry| {
            tree.find_node_by_widget_id(entry.mount.owner())
                .and_then(|node| tree.node(node))
                .and_then(|node| node.widget.as_any().downcast_ref::<DropdownMenu>())
                .is_some_and(|widget| entry.session != Some(widget.action_session()) || entry.gate_revision != widget.action_gate_revision())
        }) {
            self.context.semantic_actions.dirty = true;
        }

        let facts_revision = self.context.semantic_actions.facts_revision.get();

        if self.context.semantic_actions.observed_facts_revision != facts_revision {
            self.context.semantic_actions.observed_facts_revision = facts_revision;
            self.context.semantic_actions.dirty = true;
        }

        if !std::mem::take(&mut self.context.semantic_actions.dirty) {
            return;
        }

        self.context.semantic_actions.publication += 1;
        self.context.semantic_actions.publishing.set(true);

        let mut presentations = std::mem::take(&mut self.context.semantic_actions.discrete_presentations);
        presentations.retain(|entry| entry.mount.is_live() && tree.owns_mount_tree(&entry.mount));
        for entry in &mut presentations {
            let Some(node) = tree
                .find_node_by_widget_id(entry.mount.owner())
                .filter(|_| tree.concrete_mount(entry.mount.owner()).as_ref() == Some(&entry.mount))
            else {
                continue;
            };

            let activation = tree.node(node).and_then(|node| node.widget.discrete_activation_state());
            let admitted = discrete_presentation_enabled(tree, node).is_some() && activation.is_some_and(|state| state.is_managed());
            let participation = if admitted { tree.split_pane_participation_revision(node) } else { None };
            let live = participation.map_or_else(LiveProjection::default, |participation| {
                let candidate = self.resolve_action(tree, &entry.exposure, true).ok();
                self.projection(tree, candidate, &entry.live, entry.gate, participation)
            });
            let enabled = live.presentation.as_ref().is_some_and(|p| p.facts.availability == ActionAvailability::Enabled);

            // Binding/gate changes retire the live qualification before publication.
            // The installed snapshot is still the actual presentation to compare.
            let projection_changed = activation.is_some_and(|state| state.action_projection() != live.presentation.as_ref());

            if participation.is_some() && entry.enabled != Some(enabled) && tree.request_widget_enabled(node, enabled).is_ok() {
                entry.enabled = Some(enabled);
            }

            if projection_changed {
                tree.update_widget_with_effects(node, |widget, effects| {
                    if let Some(previous) = widget
                        .discrete_activation_state_mut()
                        .and_then(|state| state.replace_action_projection(live.presentation.clone()))
                    {
                        widget.on_action_projection_changed(previous.as_ref(), effects);
                    }
                });
            }

            entry.live = live;
        }

        self.context.semantic_actions.discrete_presentations = presentations;

        let bindings: Vec<_> = self
            .context
            .menu_model
            .as_ref()
            .map(|model| model.managed_bindings().map(|(id, exposure)| (id, exposure.clone())).collect())
            .unwrap_or_default();
        let mut menu = std::mem::take(&mut self.context.semantic_actions.menu);

        for (id, exposure) in bindings {
            let candidate = self.resolve_action(tree, &exposure, true).ok();
            let previous = menu.remove(&id).unwrap_or_default();
            let live = self.projection(tree, candidate, &previous, true, 0);

            if self.context.menu_model.as_ref().unwrap().managed_projection(id) != live.presentation.as_ref() {
                self.context.menu_model.as_mut().unwrap().publish_action(id, live.presentation.clone());
            }

            self.context.semantic_actions.menu.insert(id, live);
        }

        let mut dropdowns = std::mem::take(&mut self.context.semantic_actions.dropdowns);
        dropdowns.retain(|entry| entry.mount.is_live() && tree.owns_mount_tree(&entry.mount));
        for entry in &mut dropdowns {
            let Some(node) = tree.find_node_by_widget_id(entry.mount.owner()) else {
                continue;
            };

            let Some(widget) = tree.node(node).and_then(|n| n.widget.as_any().downcast_ref::<DropdownMenu>()) else {
                continue;
            };

            let session = Some(widget.action_session());
            let open = widget.action_menu_open();
            let gate = !widget.is_disabled();
            let gate_revision = widget.action_gate_revision();
            let participation = tree.split_pane_participation_revision(node);
            let mut rows = Vec::with_capacity(entry.bindings.len());

            for (id, exposure) in &entry.bindings {
                let previous = entry.rows.iter().find(|row| row.0 == *id).map(|row| &row.1);

                // An open dropdown keeps its captured target; a new session resolves the exposure afresh.
                let candidate = if participation.is_none() {
                    None
                } else if open && session == entry.session {
                    previous.and_then(|live| live.qualification.as_ref()).and_then(|action| {
                        if action.scope != self.action_scope() {
                            return None;
                        }

                        self.evaluate_action_owner(tree, &action.owner, &action.scope, &action.request, Some(&action.subject))
                            .ok()
                            .flatten()
                    })
                } else {
                    self.resolve_action(tree, exposure, true).ok()
                };

                let previous = if session == entry.session {
                    previous.cloned().unwrap_or_default()
                } else {
                    LiveProjection::default()
                };

                rows.push((*id, self.projection(tree, candidate, &previous, gate, participation.unwrap_or_default())));
            }

            let projections = rows.iter().map(|(id, live)| (*id, live.presentation.clone())).collect();

            if tree
                .node_mut(node)
                .and_then(|n| n.widget.as_any_mut().downcast_mut::<DropdownMenu>())
                .is_some_and(|widget| widget.publish_actions(projections))
            {
                tree.mark_paint_dirty(node);
            }

            entry.rows = rows;
            entry.session = session;
            entry.gate_revision = gate_revision;
        }

        self.context.semantic_actions.dropdowns = dropdowns;
        self.refresh_action_chooser(tree);

        // Retain only facts used by this publication within its own scope.
        let publication = self.context.semantic_actions.publication;
        let scope = self.action_scope();

        self.context
            .semantic_actions
            .facts
            .borrow_mut()
            .retain(|claim| claim.scope != scope || claim.used.get() == publication);

        self.context.semantic_actions.publishing.set(false);
    }

    fn provider_revision(&self, tree: &WidgetTree, owner: &ActionProviderId) -> u64 {
        match &owner.0 {
            ActionOwner::Widget(mount) => tree
                .find_node_by_widget_id(mount.owner())
                .filter(|_| tree.concrete_mount(mount.owner()).as_ref() == Some(mount))
                .and_then(|node| tree.node(node))
                .map_or(u64::MAX, |node| node.widget.action_revision()),
            _ => 0,
        }
    }

    fn resolve_default_action(&self, tree: &WidgetTree, id: ActionId, component_path: bool, scope: &ActionScopeSnapshot) -> Result<Candidate, ActionRefusal> {
        if !self.action_window_is_admitted() {
            return Err(ActionRefusal::BlockedContext);
        }

        let declared = |definitions: &[ActionDefinition]| definitions.iter().any(|definition| definition.id == id);
        let evaluate = |owner, request: Option<ActionRequest>| {
            let request = request.ok_or(ActionRefusal::InvalidRequest)?;

            if request.id() != id {
                return Err(ActionRefusal::InvalidRequest);
            }

            self.evaluate_action_owner(tree, &owner, scope, &request, None)
        };

        if let Some((overlay_id, lifetime)) = &scope.overlay {
            let entry = self
                .overlay_root
                .iter()
                .zip(self.modals.stack.iter())
                .find_map(|(overlay, entry)| (overlay.id == *overlay_id && entry.action_lifetime == *lifetime).then_some(entry))
                .ok_or(ActionRefusal::ObsoleteLifetime)?;

            if declared(entry.screen.action_definitions()) {
                if let Some(candidate) =
                    evaluate(ActionProviderId(ActionOwner::Overlay(lifetime.clone(), *overlay_id)), entry.screen.default_action_request(id))?
                {
                    return Ok(candidate);
                }
            }
        }

        if component_path {
            let mut cursor = self
                .context
                .semantic_actions
                .route
                .focus
                .as_ref()
                .filter(|mount| tree.concrete_mount(mount.owner()).as_ref() == Some(*mount))
                .and_then(|mount| tree.find_node_by_widget_id(mount.owner()));
            let root = self.active_modal_input_root_node().or(self.base_screen_node).unwrap_or(self.active_root_node());
            cursor = cursor.filter(|node| tree.is_descendant_or_same(*node, root));

            while let Some(node) = cursor {
                if let Some(widget) = tree.node(node)
                    && declared(widget.widget.action_definitions())
                    && let Some(provider) = tree.action_provider(node)
                {
                    if let Some(candidate) = evaluate(provider, widget.widget.default_action_request(id))? {
                        return Ok(candidate);
                    }
                }

                if node == root {
                    break;
                }

                cursor = tree.parent(node);
            }
        }

        if scope.overlay.is_none() {
            if let Some(entry) = self.screens.stack.last()
                && Some(&entry.action_lifetime) == scope.screen.as_ref()
                && declared(entry.screen.action_definitions())
            {
                if let Some(candidate) =
                    evaluate(ActionProviderId(ActionOwner::Screen(entry.action_lifetime.clone())), entry.screen.default_action_request(id))?
                {
                    return Ok(candidate);
                }
            }

            let request = if let Some(operation) = self.context.registry.app_operation(id) {
                Some(operation.default_request(&self.context))
            } else if self.context.registry.app_handler(id).is_some() {
                Some(self.context.registry.definition(id).and_then(ActionDefinition::unit_request))
            } else {
                None
            };

            if let Some(request) = request {
                if let Some(candidate) = evaluate(self.context.app_action_provider(), request)? {
                    return Ok(candidate);
                }
            }
        } else if self.context.registry.app_handler(id).is_some()
            || self.context.registry.app_operation(id).is_some()
            || self.screens.stack.last().is_some_and(|entry| declared(entry.screen.action_definitions()))
        {
            return Err(ActionRefusal::BlockedContext);
        }

        Err(ActionRefusal::Absent)
    }

    fn application_default_matches(&self, tree: &WidgetTree, candidate: &Candidate) -> bool {
        let action = &candidate.action;
        self.resolve_default_action(tree, action.request.id(), false, &action.scope)
            .is_ok_and(|default| default.action == *action)
    }

    pub(super) fn capture_palette_actions(&mut self, tree: &WidgetTree) {
        let publishing = self.context.semantic_actions.publishing.replace(true);
        let mut ids = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut extend = |definitions: &[ActionDefinition]| {
            ids.extend(definitions.iter().map(|definition| definition.id).filter(|id| seen.insert(*id)));
        };

        if let Some(entry) = self.modals.top_entry() {
            extend(entry.screen.action_definitions());
        }

        let root = self.active_modal_input_root_node().or(self.base_screen_node).unwrap_or(self.active_root_node());
        let mut cursor = self
            .context
            .semantic_actions
            .route
            .focus
            .as_ref()
            .filter(|mount| tree.concrete_mount(mount.owner()).as_ref() == Some(*mount))
            .and_then(|mount| tree.find_node_by_widget_id(mount.owner()))
            .filter(|node| tree.is_descendant_or_same(*node, root));

        while let Some(node) = cursor {
            if let Some(node) = tree.node(node) {
                extend(node.widget.action_definitions());
            }

            if node == root {
                break;
            }

            cursor = tree.parent(node);
        }

        if self.modals.is_empty() {
            if let Some(entry) = self.screens.stack.last() {
                extend(entry.screen.action_definitions());
            }
            ids.extend(self.context.registry.app_action_ids().filter(|id| seen.insert(*id)));
        }

        // Capture each palette row's current owner and subject before opening its chooser.
        self.context.semantic_actions.palette.clear();
        self.context.semantic_actions.chooser_rows.clear();
        self.context.action_palette_projection.clear();
        let scope = self.action_scope();

        for id in ids {
            if id.is_engine_action() || id == ActionId(2) {
                continue;
            }

            let candidate = self.resolve_default_action(tree, id, true, &scope).ok();
            let live = self.projection(tree, candidate, &LiveProjection::default(), true, 0);

            if let (Some(projection), Some(qualification)) = (&live.presentation, &live.qualification) {
                self.context.semantic_actions.palette.insert(projection.activation, qualification.clone());
                self.context.action_palette_projection.push(projection.clone());
                self.context.semantic_actions.chooser_rows.push(ChooserRow {
                    item: None,
                    origin: qualification.clone(),
                    live,
                });
            }
        }

        self.context.semantic_actions.publishing.set(publishing);
    }

    pub(super) fn record_palette_overlay(&mut self, overlay: Option<OverlayId>) {
        self.context.semantic_actions.palette_overlay = overlay;
    }

    pub(super) fn prepare_action_chooser(&mut self, tree: &WidgetTree, modal: &mut dyn super::Screen) {
        if modal.is_action_palette() {
            self.capture_palette_actions(tree);
            self.context.semantic_actions.opening_chooser = true;
            return;
        }

        let bindings = modal.action_chooser_bindings();

        if bindings.is_empty() {
            return;
        }

        let publishing = self.context.semantic_actions.publishing.replace(true);
        let mut projections = Vec::with_capacity(bindings.len());
        self.context.semantic_actions.palette.clear();
        self.context.semantic_actions.chooser_rows.clear();

        for (id, exposure) in bindings {
            let candidate = self.resolve_action(tree, &exposure, true).ok();
            let live = self.projection(tree, candidate, &LiveProjection::default(), true, 0);

            if let (Some(projection), Some(qualification)) = (&live.presentation, &live.qualification) {
                self.context.semantic_actions.palette.insert(projection.activation, qualification.clone());
                self.context.semantic_actions.chooser_rows.push(ChooserRow {
                    item:   Some(id),
                    origin: qualification.clone(),
                    live:   live.clone(),
                });
            }

            projections.push((id, live.presentation));
        }

        modal.publish_action_chooser(projections);
        self.context.semantic_actions.opening_chooser = true;
        self.context.semantic_actions.publishing.set(publishing);
    }

    fn refresh_action_chooser(&mut self, tree: &WidgetTree) {
        let Some(chooser) = self.context.semantic_actions.palette_overlay else {
            return;
        };

        if self.overlay_root.top_id() != Some(chooser) {
            return;
        }

        let mut rows = std::mem::take(&mut self.context.semantic_actions.chooser_rows);

        if rows.is_empty() {
            return;
        }

        let scope = ActionScopeSnapshot {
            screen:  self.screens.stack.last().map(|entry| entry.action_lifetime.clone()),
            overlay: self
                .overlay_root
                .iter()
                .zip(self.modals.stack.iter())
                .filter(|(overlay, _)| overlay.id != chooser)
                .last()
                .map(|(overlay, entry)| (overlay.id, entry.action_lifetime.clone())),
        };

        let mut modal = Vec::new();
        let mut palette = Vec::new();
        self.context.semantic_actions.palette.clear();

        for row in &mut rows {
            let origin = &row.origin;
            let candidate = (origin.scope == scope)
                .then(|| {
                    self.evaluate_action_owner(tree, &origin.owner, &origin.scope, &origin.request, Some(&origin.subject))
                        .ok()
                        .flatten()
                })
                .flatten();

            row.live = self.projection(tree, candidate, &row.live, true, 0);

            if let Some(projection) = &row.live.presentation
                && projection.facts.availability == ActionAvailability::Enabled
            {
                self.context.semantic_actions.palette.insert(projection.activation, origin.clone());
            }

            if let Some(item) = row.item {
                modal.push((item, row.live.presentation.clone()));
            } else if let Some(projection) = &row.live.presentation {
                palette.push(projection.clone());
            }
        }

        self.context.semantic_actions.chooser_rows = rows;

        if !modal.is_empty() {
            if let Some(entry) = self.modals.stack.last_mut() {
                entry.screen.publish_action_chooser(modal);
            }
        } else {
            self.context.action_palette_projection = palette;
        }
    }

    pub(super) fn finish_opening_action_chooser(&mut self) {
        if std::mem::take(&mut self.context.semantic_actions.opening_chooser) {
            self.record_palette_overlay(self.overlay_root.top_id());
        }
    }

    pub(super) fn dispatch_bound_action(&mut self, tree: &mut WidgetTree, id: ActionId) -> bool {
        if id.is_engine_action() {
            return false;
        }

        if id == ActionId(2) && self.context.registry.app_handler(id).is_some() {
            if self.context.semantic_actions.palette_overlay == self.overlay_root.top_id() && self.context.semantic_actions.palette_overlay.is_some() {
                return true;
            }

            self.capture_palette_actions(tree);
            self.open_modal(Box::new(crate::core::action_palette_modal::ActionPaletteModal::new()));
            self.record_palette_overlay(self.overlay_root.top_id());
            return true;
        }

        let scope = self.action_scope();
        let candidate = self.resolve_default_action(tree, id, false, &scope);

        match candidate.and_then(Candidate::admit) {
            Ok(action) => {
                if self.context.registry.app_handler(action.request.id()).is_some() && matches!(action.owner.0, ActionOwner::App(_)) {
                    self.execute_qualified_action(tree, action, None);
                } else {
                    self.context.semantic_actions.pending.push_back(PendingAction::Shortcut(action));
                }

                true
            }
            Err(ActionRefusal::Absent) => false,
            Err(_) => true,
        }
    }

    pub(super) fn action_shortcut_claims(&self, tree: &WidgetTree, id: ActionId) -> bool {
        !matches!(self.resolve_default_action(tree, id, false, &self.action_scope()), Err(ActionRefusal::Absent))
    }

    pub(super) fn action_shortcut_is_admitted(&self, id: ActionId, modifiers: crate::core::event::Modifiers) -> bool {
        if self.context.registry.app_handler(id).is_some() {
            return true;
        }

        let route = &self.context.semantic_actions.route;

        if route.keyboard_mode == Some(KeyboardAuthorityMode::Capture) || route.interaction_policy == Some(UiInteractionPolicy::PointerDriven) {
            return modifiers.ctrl || modifiers.alt || modifiers.meta;
        }

        true
    }

    /// Invoke an owned typed operation through the ordinary active application scope.
    pub fn invoke_action(&mut self, tree: &mut WidgetTree, exposure: ActionExposure) -> ActionOutcome {
        let action = self.resolve_action(tree, &exposure, true).and_then(Candidate::admit);

        match action {
            Ok(action) => {
                let outcome = self.execute_qualified_action(tree, action, None);
                self.settle_action_owner(tree, None);
                outcome
            }
            Err(reason) => ActionOutcome::Rejected(reason),
        }
    }

    /// Invoke with the application's actual interaction domain and current mounted context.
    pub fn invoke_action_in_domain(
        &mut self,
        tree: &mut WidgetTree,
        router: &mut crate::core::event_router::EventRouter,
        domains: &mut crate::core::event::InteractionDomains,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
        exposure: ActionExposure,
    ) -> ActionOutcome {
        if domains.active_window().is_some_and(|window| window != self.composition_window) {
            return ActionOutcome::Rejected(ActionRefusal::BlockedContext);
        }

        self.observe_action_window(domains.active_window());
        let Some(domain) = domains.resolve_window_mut(self.composition_window) else {
            return ActionOutcome::Rejected(ActionRefusal::BlockedContext);
        };

        self.index_component_actions(tree);
        self.observe_action_route(tree, domain);
        let action = self.resolve_action(tree, &exposure, true).and_then(Candidate::admit);

        match action {
            Ok(action) => {
                let mut resources = CompositeEditorScreenResources {
                    frame_time_ms: router.frame_time_ms(),
                    router,
                    domain,
                    text_engine,
                };

                let outcome = self.execute_qualified_action(tree, action, Some(resources.reborrow()));
                self.settle_action_owner(tree, Some(resources));
                outcome
            }
            Err(reason) => ActionOutcome::Rejected(reason),
        }
    }

    fn execute_qualified_action(
        &mut self,
        tree: &mut WidgetTree,
        action: QualifiedAction,
        resources: Option<CompositeEditorScreenResources<'_>>,
    ) -> ActionOutcome {
        self.handoff_action(tree, action, resources, false)
    }

    fn handoff_action(
        &mut self,
        tree: &mut WidgetTree,
        action: QualifiedAction,
        mut resources: Option<CompositeEditorScreenResources<'_>>,
        confirming: bool,
    ) -> ActionOutcome {
        // A published presentation is not execution permission: revalidate its original
        // scope, provider, subject and participation before invoking the owner.
        if self.context.semantic_actions.active_provider.is_some() {
            return ActionOutcome::Rejected(ActionRefusal::Reentrant);
        }

        if !self.action_window_is_admitted() {
            return ActionOutcome::Rejected(ActionRefusal::BlockedContext);
        }

        if self.action_scope() != action.scope {
            return ActionOutcome::Rejected(ActionRefusal::ObsoleteLifetime);
        }

        let admitted = self
            .evaluate_action_owner_at(tree, &action.owner, &action.scope, &action.request, Some(&action.subject), confirming)
            .and_then(|candidate| candidate.ok_or(ActionRefusal::ObsoleteLifetime))
            .and_then(Candidate::admit);

        match admitted {
            Err(reason) => return ActionOutcome::Rejected(reason),
            Ok(current) if current.participation != action.participation => return ActionOutcome::Rejected(ActionRefusal::BlockedContext),
            Ok(_) => {}
        }

        self.context.semantic_actions.active_provider = Some(action.owner.clone());
        self.context.semantic_actions.executing = !confirming;

        let outcome = match &action.owner.0 {
            ActionOwner::App(_) => {
                if let Some(operation) = self.context.registry.app_operation(action.request.id()) {
                    operation.execute(&mut self.context, &action.request, &action.subject)
                } else {
                    let handler = self.context.registry.app_handler(action.request.id()).unwrap();
                    handler(&mut self.context);
                    ActionOutcome::Handled
                }
            }
            ActionOwner::Screen(_) | ActionOwner::Overlay(_, _) => {
                let overlay = matches!(&action.owner.0, ActionOwner::Overlay(..));
                let mut entry = if overlay { self.modals.pop_entry() } else { self.screens.pop_entry() }.unwrap();
                let mut cx = ScreenContext {
                    window_binding:    self.window_context_binding(&entry.action_lifetime, overlay),
                    app:               &mut self.context,
                    screens:           &mut self.screens,
                    modals:            &mut self.modals,
                    tree:              Some(tree),
                    composite_editors: resources.as_mut().map(|r| r.reborrow()),
                };

                let outcome = if confirming {
                    entry.screen.complete_action(&mut cx, &action.request, &action.subject)
                } else {
                    entry.screen.execute_action(&mut cx, &action.request, &action.subject)
                };

                if overlay {
                    self.modals.open_entry(entry);
                } else {
                    self.screens.push_entry(entry);
                }

                outcome
            }
            ActionOwner::Widget(mount) => {
                if let Some(resources) = resources.as_mut() {
                    resources
                        .router
                        .dispatch_component_action(tree, mount, resources.domain, resources.text_engine, &action.request, &action.subject)
                } else {
                    ActionOutcome::Rejected(ActionRefusal::BlockedContext)
                }
            }
        };

        self.end_action_settlement();
        let state = &mut self.context.semantic_actions;
        state.executing = false;
        let issued = state.issued_confirmation.take();

        if let ActionOutcome::Deferred(token) = outcome {
            if issued != Some(token) {
                return ActionOutcome::Rejected(ActionRefusal::InvalidRequest);
            }

            state.confirmations.insert(token, Confirmation { action, dialog: None });
        }

        outcome
    }

    pub(super) fn drain_action_activations(&mut self, tree: &mut WidgetTree, mut resources: Option<CompositeEditorScreenResources<'_>>) {
        self.index_component_actions(tree);

        while let Some((mount, token, session, revision)) = tree.pop_action_activation_in_root(self.root_node) {
            self.context
                .semantic_actions
                .pending
                .push_back(PendingAction::Widget(mount, token, session, revision));
        }

        // Keep this drain bounded by its starting queue length across owner callbacks.
        let pending_count = self.context.semantic_actions.pending.len();
        for _ in 0..pending_count {
            self.publish_action_exposures(tree);

            let Some(pending) = self.context.semantic_actions.pending.pop_front() else {
                break;
            };

            if let PendingAction::Widget(mount, token, None, revision) = &pending
                && self.queue_chrome_activation(
                    tree,
                    mount,
                    *token,
                    *revision,
                    resources.as_ref().map(|resources| resources.domain.focus_manager.interaction_domain_id()),
                    self.context.semantic_actions.active_window,
                )
            {
                continue;
            }

            let find = |live: &LiveProjection, token| {
                live.presentation
                    .as_ref()
                    .is_some_and(|p| p.activation == token && p.facts.availability == ActionAvailability::Enabled)
                    .then(|| live.qualification.clone())
                    .flatten()
            };

            let legacy = match &pending {
                PendingAction::Menu(activation) if activation.action_token().is_none() => self
                    .context
                    .menu_model
                    .as_ref()
                    .filter(|model| model.admits_activation(*activation))
                    .and_then(|model| model.bound_action(activation.id()))
                    .filter(|id| self.context.registry.app_handler(*id).is_some())
                    .and_then(|id| {
                        self.resolve_action(
                            tree,
                            &ActionExposure::new(
                                ActionKey::unit(id).request(()),
                                ActionTarget::explicit(self.context.app_action_provider(), ActionSubject::unit()),
                            ),
                            false,
                        )
                        .ok()
                    })
                    .and_then(|candidate| candidate.admit().ok()),
                _ => None,
            };

            let state = &mut self.context.semantic_actions;
            let action = match pending {
                PendingAction::Shortcut(action) => Some(action),
                PendingAction::Menu(activation) if activation.action_token().is_some() => self
                    .context
                    .menu_model
                    .as_ref()
                    .filter(|model| model.admits_activation(activation))
                    .and_then(|_| state.menu.get(&activation.id()))
                    .and_then(|live| find(live, activation.action_token()?)),
                PendingAction::Menu(_) => legacy,
                PendingAction::Activation(token) => {
                    if state.palette_overlay.is_some()
                        && self.overlay_root.top_id() == state.palette_overlay
                        && let Some(action) = state.palette.remove(&token)
                        && state.deferred_chooser.is_none()
                    {
                        state.deferred_chooser = Some(action);
                    }
                    None
                }
                PendingAction::Widget(mount, token, session, revision) => {
                    let node = tree
                        .find_node_by_widget_id(mount.owner())
                        .filter(|node| tree.concrete_mount(mount.owner()).as_ref() == Some(&mount) && tree.participates_in_frame(*node));

                    if let Some(session) = session {
                        node.and_then(|node| tree.node(node))
                            .and_then(|node| node.widget.as_any().downcast_ref::<DropdownMenu>())
                            .filter(|widget| !widget.is_disabled() && widget.action_session() == session && widget.action_gate_revision() == revision)
                            .and_then(|_| state.dropdowns.iter().find(|entry| entry.mount == mount))
                            .and_then(|entry| entry.rows.iter().find_map(|(_, live)| find(live, token)))
                    } else {
                        node.filter(|&node| discrete_presentation_enabled(tree, node) == Some(true))
                            .and_then(|node| tree.node(node))
                            .and_then(|node| node.widget.discrete_activation_state())
                            .filter(|activation| activation.managed_gate_revision() == Some(revision))
                            .and_then(|_| state.discrete_presentations.iter().find(|entry| entry.gate && entry.mount == mount))
                            .and_then(|entry| find(&entry.live, token))
                    }
                }
            };

            if let Some(action) = action {
                self.execute_qualified_action(tree, action, resources.as_mut().map(|r| r.reborrow()));
                self.settle_action_owner(tree, resources.as_mut().map(|r| r.reborrow()));
            }
        }
    }

    pub(super) fn drain_component_action_requests(&mut self, tree: &mut WidgetTree, mut resources: Option<CompositeEditorScreenResources<'_>>) {
        self.index_component_actions(tree);
        let count = tree.pending_component_action_count();
        for _ in 0..count {
            let Some(exposure) = tree.pop_component_action_request_in_root(self.root_node) else {
                break;
            };

            if let Ok(action) = self.resolve_action(tree, &exposure, true).and_then(Candidate::admit) {
                self.execute_qualified_action(tree, action, resources.as_mut().map(|r| r.reborrow()));
                self.settle_action_owner(tree, resources.as_mut().map(|r| r.reborrow()));
            }
        }
    }

    fn settle_action_owner(&mut self, tree: &mut WidgetTree, mut resources: Option<CompositeEditorScreenResources<'_>>) {
        self.flush_screen_action_reducers(tree, resources.as_mut().map(|r| r.reborrow()));

        if let Some(resources) = resources {
            self.process_nav_queue_with_actions(tree, resources.router, resources.domain, resources.text_engine);
        } else {
            self.process_nav_queue_inner(Some(tree));
        }

        self.publish_action_exposures(tree);
    }

    pub(super) fn has_pending_semantic_actions(&self, tree: &WidgetTree) -> bool {
        tree.has_pending_semantic_actions()
            || !self.context.semantic_actions.pending.is_empty()
            || self.context.semantic_actions.dirty
            || self.context.semantic_actions.route.tree_revision != tree.action_revision()
            || self.context.semantic_actions.observed_menu != self.context.menu_model.as_ref().map(|model| model.action_revision())
            || self.context.semantic_actions.observed_registry != self.context.registry.definition_revision()
            || self.context.semantic_actions.route.binding_revision != self.context.registry.binding_registry.effective_revision()
    }

    pub(super) fn settle_chooser_action(&mut self, tree: &mut WidgetTree, mut resources: CompositeEditorScreenResources<'_>) {
        if let Some(overlay) = self.context.semantic_actions.palette_overlay
            && self.overlay_root.top_id() != Some(overlay)
        {
            self.context.semantic_actions.palette_overlay = None;
            self.context.semantic_actions.palette.clear();
            self.context.semantic_actions.chooser_rows.clear();
            self.context.action_palette_projection.clear();

            if let Some(action) = self.context.semantic_actions.deferred_chooser.take() {
                self.execute_qualified_action(tree, action, Some(resources.reborrow()));
                self.flush_screen_action_reducers(tree, Some(resources.reborrow()));
                self.process_nav_queue_inner(Some(tree));
            }
        }

        while let Some((token, accepted)) = self.context.semantic_actions.completed_confirmations.pop_front() {
            if let Some(confirmation) = self.context.semantic_actions.confirmations.remove(&token)
                && accepted
            {
                self.handoff_action(tree, confirmation.action, Some(resources.reborrow()), true);
                self.flush_screen_action_reducers(tree, Some(resources.reborrow()));
                self.process_nav_queue_inner(Some(tree));
            }
        }

        let scope = self.action_scope();
        let mut confirmations = std::mem::take(&mut self.context.semantic_actions.confirmations);

        confirmations.retain(|_, confirmation| {
            if !self.action_provider_is_live(tree, &confirmation.action.owner) {
                return false;
            }

            if let Some(dialog) = confirmation.dialog {
                self.overlay_root.iter().any(|entry| entry.id == dialog)
            } else if scope != confirmation.action.scope {
                confirmation.dialog = scope.overlay.as_ref().map(|(id, _)| *id);
                confirmation.dialog.is_some()
            } else {
                false
            }
        });

        self.context.semantic_actions.confirmations = confirmations;
    }

    fn action_provider_is_live(&self, tree: &WidgetTree, provider: &ActionProviderId) -> bool {
        match &provider.0 {
            ActionOwner::App(lifetime) => *lifetime == self.context.semantic_actions.app,
            ActionOwner::Screen(lifetime) => self.screens.stack.iter().any(|entry| entry.action_lifetime == *lifetime),
            ActionOwner::Overlay(lifetime, id) => self
                .overlay_root
                .iter()
                .zip(self.modals.stack.iter())
                .any(|(overlay, entry)| overlay.id == *id && entry.action_lifetime == *lifetime),
            ActionOwner::Widget(mount) => mount.is_live() && tree.owns_mount_tree(mount),
        }
    }
}
