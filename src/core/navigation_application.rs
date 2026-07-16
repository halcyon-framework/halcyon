use std::any::Any;

use crate::compositor::Compositor;
use crate::core::event::{InteractionDomainId, InteractionDomains};
use crate::core::focus_authority::{
    FocusAuthorityError, FocusDomainAddition, FocusDomainId, FocusResolver,
    PreparedFocusDomainActivation, PreparedFocusDomainGraphMutation,
};
use crate::core::math::RectF;
use crate::core::navigation_domain_router::{
    NavigationDomainRouter, NavigationDomainRouterError, NavigationRootFocusBindingError,
    NavigationRootFocusBindingPort, NavigationRootFocusBindingPortId,
    NavigationRootFocusBindingReplacement, PreparedRootAssociation,
    PreparedRootFocusBindingPortAdmission, PreparedRootFocusBindingReplacement,
    PreparedRootFocusMembershipChange, PreparedRootOwnedFocusDomainChange,
    PreparedRoutedNavigationRouterCommit, RoutedNavigationCandidate,
    RoutedNavigationSnapshot as RouterRoutedNavigationSnapshot,
};
use crate::core::navigation_orchestrator::{
    CommittedNavigationSurfaceTransition, NavigationOrchestrationGeneration, NavigationRootId,
    NavigationRootPreparationError, NavigationRootRegistry, NavigationSurfacePreparationError,
    PreparedNavigationSurfaceTransition, PreparedRegistryRoot, RootAdmissionPublicationCapability,
    SceneKeyAllocator, SurfaceTransitionPublicationCapability,
};
use crate::core::overlay_domain_coordinator::{
    ActiveOverlayStackBinding, DomainTransitionGuardToken, OverlayActivationAdmission,
    OverlayDisposition, OverlayDomainCoordinator, OverlayDomainError, OverlayOwnerLifecyclePort,
    PreparedOverlayDeactivationToDomain, PreparedOverlayFocusGraphTransition,
    PreparedOverlayOwnerRegistration,
};
use crate::model::navigation_host::{
    NavigationAuthorizationResult, NavigationGuardAuthorization, NavigationGuardContextGeneration,
    NavigationHost, NavigationIntent, NavigationMechanicsSnapshot, NavigationOutcome,
    NavigationPreparationError, PreparedNavigationCommit,
};

#[derive(Debug, Clone)]
pub struct RoutedNavigationSnapshot {
    routing: RouterRoutedNavigationSnapshot,
    host: NavigationMechanicsSnapshot,
    orchestration_generation: NavigationOrchestrationGeneration,
}

impl RoutedNavigationSnapshot {
    pub fn interaction_domain_id(&self) -> InteractionDomainId {
        self.routing.interaction_domain_id
    }

    pub fn root_id(&self) -> NavigationRootId {
        self.routing.root_id
    }

    pub fn host_snapshot(&self) -> &NavigationMechanicsSnapshot {
        &self.host
    }

    pub fn orchestration_generation(&self) -> NavigationOrchestrationGeneration {
        self.orchestration_generation
    }
}

#[derive(Debug, Clone)]
pub enum RoutedNavigationSnapshotResult {
    Snapshot(RoutedNavigationSnapshot),
    RoutingUnavailable,
    Retry,
}

#[derive(Debug)]
pub enum RoutedNavigationPreparationError {
    RegistryRootUnavailable(NavigationRootId),
    EmptyFocusGraphChange,
    ActiveOverlayRequiresExit(ActiveOverlayStackBinding),
    ActivePeerOverlay(ActiveOverlayStackBinding),
    Host(NavigationPreparationError),
    Surface(NavigationSurfacePreparationError),
    Overlay(OverlayDomainError),
    Focus(FocusAuthorityError),
    FocusBinding(NavigationRootFocusBindingError),
    Router(NavigationDomainRouterError),
}

impl From<NavigationPreparationError> for RoutedNavigationPreparationError {
    fn from(value: NavigationPreparationError) -> Self {
        Self::Host(value)
    }
}

impl From<NavigationSurfacePreparationError> for RoutedNavigationPreparationError {
    fn from(value: NavigationSurfacePreparationError) -> Self {
        Self::Surface(value)
    }
}

impl From<OverlayDomainError> for RoutedNavigationPreparationError {
    fn from(value: OverlayDomainError) -> Self {
        Self::Overlay(value)
    }
}

impl From<FocusAuthorityError> for RoutedNavigationPreparationError {
    fn from(value: FocusAuthorityError) -> Self {
        Self::Focus(value)
    }
}

impl From<NavigationRootFocusBindingError> for RoutedNavigationPreparationError {
    fn from(value: NavigationRootFocusBindingError) -> Self {
        Self::FocusBinding(value)
    }
}

impl From<NavigationDomainRouterError> for RoutedNavigationPreparationError {
    fn from(value: NavigationDomainRouterError) -> Self {
        Self::Router(value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationRootAdmissionError {
    UnknownInteractionDomain(InteractionDomainId),
    OwnerInteractionDomainMismatch,
    Registry(NavigationRootPreparationError),
    Overlay(OverlayDomainError),
    Focus(FocusAuthorityError),
    FocusBinding(NavigationRootFocusBindingError),
    Router(NavigationDomainRouterError),
}

impl From<NavigationRootPreparationError> for NavigationRootAdmissionError {
    fn from(value: NavigationRootPreparationError) -> Self {
        Self::Registry(value)
    }
}

impl From<OverlayDomainError> for NavigationRootAdmissionError {
    fn from(value: OverlayDomainError) -> Self {
        Self::Overlay(value)
    }
}

impl From<FocusAuthorityError> for NavigationRootAdmissionError {
    fn from(value: FocusAuthorityError) -> Self {
        Self::Focus(value)
    }
}

impl From<NavigationRootFocusBindingError> for NavigationRootAdmissionError {
    fn from(value: NavigationRootFocusBindingError) -> Self {
        Self::FocusBinding(value)
    }
}

impl From<NavigationDomainRouterError> for NavigationRootAdmissionError {
    fn from(value: NavigationDomainRouterError) -> Self {
        Self::Router(value)
    }
}

#[derive(Debug, Clone)]
pub struct NavigationApplicationCoordinator {
    overlay_domains: OverlayDomainCoordinator,
    navigation_domains: NavigationDomainRouter,
}

impl NavigationApplicationCoordinator {
    pub fn new(overlay_domains: OverlayDomainCoordinator) -> Self {
        Self {
            navigation_domains: NavigationDomainRouter::new(overlay_domains.clone()),
            overlay_domains,
        }
    }

    pub fn overlay_domains(&self) -> &OverlayDomainCoordinator {
        &self.overlay_domains
    }

    pub fn navigation_domains(&self) -> &NavigationDomainRouter {
        &self.navigation_domains
    }

    pub fn route_snapshot(
        &self,
        registry: &NavigationRootRegistry,
        interaction_domain_id: InteractionDomainId,
        explicitly_scoped_root: Option<NavigationRootId>,
    ) -> RoutedNavigationSnapshotResult {
        let routing = match self
            .navigation_domains
            .route_snapshot(interaction_domain_id, explicitly_scoped_root)
        {
            RoutedNavigationCandidate::Snapshot(snapshot) => snapshot,
            RoutedNavigationCandidate::RoutingUnavailable => {
                return RoutedNavigationSnapshotResult::RoutingUnavailable;
            }
            RoutedNavigationCandidate::Retry => return RoutedNavigationSnapshotResult::Retry,
        };
        let Some(root) = registry.root(routing.root_id) else {
            return RoutedNavigationSnapshotResult::Retry;
        };
        let host = match root.nav_host().snapshot() {
            Ok(snapshot) => snapshot,
            Err(_) => return RoutedNavigationSnapshotResult::Retry,
        };
        let orchestration_generation = root.orchestration_generation();

        let second_routing = self
            .navigation_domains
            .route_snapshot(interaction_domain_id, explicitly_scoped_root);
        if second_routing != RoutedNavigationCandidate::Snapshot(routing.clone()) {
            return RoutedNavigationSnapshotResult::Retry;
        }
        let Some(second_root) = registry.root(routing.root_id) else {
            return RoutedNavigationSnapshotResult::Retry;
        };
        let second_host_generation = match second_root.nav_host().snapshot() {
            Ok(snapshot) => snapshot.generation(),
            Err(_) => return RoutedNavigationSnapshotResult::Retry,
        };
        if second_host_generation != host.generation()
            || second_root.orchestration_generation() != orchestration_generation
        {
            return RoutedNavigationSnapshotResult::Retry;
        }

        RoutedNavigationSnapshotResult::Snapshot(RoutedNavigationSnapshot {
            routing,
            host,
            orchestration_generation,
        })
    }

    pub fn authorize_routed_navigation(
        &self,
        registry: &NavigationRootRegistry,
        snapshot: &RoutedNavigationSnapshot,
        intent: NavigationIntent,
        context: Option<&dyn Any>,
        guard_context_generation: Option<NavigationGuardContextGeneration>,
    ) -> NavigationAuthorizationResult {
        let scoped_root = snapshot
            .routing
            .explicitly_scoped
            .then_some(snapshot.routing.root_id);
        if self
            .navigation_domains
            .route_snapshot(snapshot.routing.interaction_domain_id, scoped_root)
            != RoutedNavigationCandidate::Snapshot(snapshot.routing.clone())
        {
            return NavigationAuthorizationResult::Retry;
        }
        let Some(root) = registry.root(snapshot.routing.root_id) else {
            return NavigationAuthorizationResult::Retry;
        };
        let current_host_generation = match root.nav_host().snapshot() {
            Ok(current) => current.generation(),
            Err(_) => return NavigationAuthorizationResult::Retry,
        };
        if current_host_generation != snapshot.host.generation()
            || root.orchestration_generation() != snapshot.orchestration_generation
        {
            return NavigationAuthorizationResult::Retry;
        }
        root.nav_host()
            .authorize(&snapshot.host, intent, context, guard_context_generation)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn prepare_routed_navigation<'compositor, 'focus>(
        &self,
        interaction_domains: &'focus mut InteractionDomains,
        registry: &mut NavigationRootRegistry,
        compositor: &'compositor mut Compositor,
        snapshot: &RoutedNavigationSnapshot,
        authorization: NavigationGuardAuthorization,
        current_guard_context_generation: Option<NavigationGuardContextGeneration>,
        target_focus_domain: FocusDomainId,
    ) -> Result<
        PreparedRoutedNavigationTransaction<'compositor, 'focus>,
        RoutedNavigationPreparationError,
    > {
        let guard = self
            .overlay_domains
            .begin_domain_transition(snapshot.routing.interaction_domain_id)?;
        let focus_binding_port = self
            .navigation_domains
            .focus_binding_port_for_routed_snapshot_guarded(&guard, &snapshot.routing)?;
        if let Some(active_overlay) = self.overlay_domains.active_binding_guarded(&guard)? {
            return Err(RoutedNavigationPreparationError::ActiveOverlayRequiresExit(
                active_overlay,
            ));
        }

        let root = registry.root_mut(snapshot.routing.root_id).ok_or(
            RoutedNavigationPreparationError::RegistryRootUnavailable(snapshot.routing.root_id),
        )?;
        if root.orchestration_generation() != snapshot.orchestration_generation {
            return Err(RoutedNavigationPreparationError::Surface(
                NavigationSurfacePreparationError::StaleGeneration,
            ));
        }
        let host_commit = root.nav_host().prepare_commit(
            authorization,
            snapshot.host.generation(),
            current_guard_context_generation,
        )?;
        let surface_transition = root.prepare_navigation_surface_transition(
            &host_commit,
            snapshot.orchestration_generation,
            compositor,
        )?;
        let binding_replacement = focus_binding_port.prepare_replace_guarded(
            &guard,
            snapshot.routing.focus_binding.navigation_surface_id,
            surface_transition.next_active_surface(),
            target_focus_domain,
        )?;
        let focus_manager = &mut interaction_domains
            .state_mut(snapshot.routing.interaction_domain_id)
            .ok_or(FocusAuthorityError::CapabilityMismatch)?
            .focus_manager;
        let focus_activation = FocusResolver::new().prepare_focus_domain_activation(
            guard.focus_capability(),
            focus_manager,
            target_focus_domain,
        )?;
        let router_commit = self.navigation_domains.prepare_routed_navigation_guarded(
            &guard,
            &snapshot.routing,
            binding_replacement.testimony(),
        )?;

        Ok(PreparedRoutedNavigationTransaction {
            application: self.clone(),
            router_commit: Some(router_commit),
            focus_activation: Some(focus_activation),
            focus_binding_port,
            binding_replacement: Some(binding_replacement),
            surface_transition: Some(surface_transition),
            host_commit: Some(host_commit),
            guard: Some(guard),
            completed: false,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn prepare_routed_navigation_with_focus_graph<'compositor, 'focus>(
        &self,
        interaction_domains: &'focus mut InteractionDomains,
        registry: &mut NavigationRootRegistry,
        compositor: &'compositor mut Compositor,
        snapshot: &RoutedNavigationSnapshot,
        authorization: NavigationGuardAuthorization,
        current_guard_context_generation: Option<NavigationGuardContextGeneration>,
        focus_domain_additions: &[FocusDomainAddition],
        complete_focus_subtree_removals: &[FocusDomainId],
        optional_replacement_active_domain: Option<FocusDomainId>,
        next_focus_domain: FocusDomainId,
    ) -> Result<
        PreparedRoutedNavigationFocusGraphTransaction<'compositor, 'focus>,
        RoutedNavigationPreparationError,
    > {
        if focus_domain_additions.is_empty() && complete_focus_subtree_removals.is_empty() {
            return Err(RoutedNavigationPreparationError::EmptyFocusGraphChange);
        }
        let guard = self
            .overlay_domains
            .begin_domain_transition(snapshot.routing.interaction_domain_id)?;
        let focus_binding_port = self
            .navigation_domains
            .focus_binding_port_for_routed_snapshot_guarded(&guard, &snapshot.routing)?;
        if let Some(active_overlay) = self.overlay_domains.active_binding_guarded(&guard)? {
            return Err(RoutedNavigationPreparationError::ActiveOverlayRequiresExit(
                active_overlay,
            ));
        }

        let root = registry.root_mut(snapshot.routing.root_id).ok_or(
            RoutedNavigationPreparationError::RegistryRootUnavailable(snapshot.routing.root_id),
        )?;
        if root.orchestration_generation() != snapshot.orchestration_generation {
            return Err(RoutedNavigationPreparationError::Surface(
                NavigationSurfacePreparationError::StaleGeneration,
            ));
        }
        let host_commit = root.nav_host().prepare_commit(
            authorization,
            snapshot.host.generation(),
            current_guard_context_generation,
        )?;
        let surface_transition = root.prepare_navigation_surface_transition(
            &host_commit,
            snapshot.orchestration_generation,
            compositor,
        )?;
        let focus_manager = &mut interaction_domains
            .state_mut(snapshot.routing.interaction_domain_id)
            .ok_or(FocusAuthorityError::CapabilityMismatch)?
            .focus_manager;
        let focus_graph = FocusResolver::new().prepare_focus_domain_graph_mutation(
            guard.focus_capability(),
            focus_manager,
            focus_domain_additions,
            complete_focus_subtree_removals,
            vec![],
            optional_replacement_active_domain,
        )?;
        let binding_change = focus_binding_port.prepare_owned_domain_change_guarded(
            &guard,
            snapshot.routing.focus_binding.generation,
            focus_graph.testimony(),
            Some(NavigationRootFocusBindingReplacement::new(
                snapshot.routing.focus_binding.navigation_surface_id,
                snapshot.routing.focus_binding.focus_domain_id,
                surface_transition.next_active_surface(),
                next_focus_domain,
            )),
        )?;
        let router_commit = self
            .navigation_domains
            .prepare_root_focus_membership_change_guarded(
                &guard,
                snapshot.routing.root_id,
                snapshot.routing.router_generation,
                binding_change.testimony(),
                focus_graph.testimony(),
            )?;

        Ok(PreparedRoutedNavigationFocusGraphTransaction {
            application: self.clone(),
            router_commit: Some(router_commit),
            focus_graph: Some(focus_graph),
            focus_binding_port,
            binding_change: Some(binding_change),
            surface_transition: Some(surface_transition),
            host_commit: Some(host_commit),
            guard: Some(guard),
            completed: false,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn prepare_routed_navigation_with_overlay_exit<'compositor, 'focus>(
        &self,
        interaction_domains: &'focus mut InteractionDomains,
        registry: &mut NavigationRootRegistry,
        compositor: &'compositor mut Compositor,
        snapshot: &RoutedNavigationSnapshot,
        authorization: NavigationGuardAuthorization,
        current_guard_context_generation: Option<NavigationGuardContextGeneration>,
        disposition: OverlayDisposition,
        target_focus_domain: FocusDomainId,
    ) -> Result<
        PreparedRoutedNavigationOverlayExitTransaction<'compositor, 'focus>,
        RoutedNavigationPreparationError,
    > {
        let guard = self
            .overlay_domains
            .begin_domain_transition(snapshot.routing.interaction_domain_id)?;
        let focus_binding_port = self
            .navigation_domains
            .focus_binding_port_for_routed_snapshot_guarded(&guard, &snapshot.routing)?;
        let active_overlay = self.overlay_domains.active_binding_guarded(&guard)?.ok_or(
            OverlayDomainError::OwnerInactive(snapshot.routing.overlay_owner_id),
        )?;
        if active_overlay.owner_id != snapshot.routing.overlay_owner_id {
            return Err(RoutedNavigationPreparationError::ActivePeerOverlay(
                active_overlay,
            ));
        }
        let overlay_exit = self.overlay_domains.prepare_deactivation_to_domain(
            &guard,
            interaction_domains,
            snapshot.routing.overlay_owner_id,
            disposition,
            target_focus_domain,
        )?;

        let root = registry.root_mut(snapshot.routing.root_id).ok_or(
            RoutedNavigationPreparationError::RegistryRootUnavailable(snapshot.routing.root_id),
        )?;
        if root.orchestration_generation() != snapshot.orchestration_generation {
            return Err(RoutedNavigationPreparationError::Surface(
                NavigationSurfacePreparationError::StaleGeneration,
            ));
        }
        let host_commit = root.nav_host().prepare_commit(
            authorization,
            snapshot.host.generation(),
            current_guard_context_generation,
        )?;
        let surface_transition = root.prepare_navigation_surface_transition_with_overlay_exit(
            &host_commit,
            snapshot.orchestration_generation,
            compositor,
            overlay_exit.surface_exit_testimony(),
        )?;
        let binding_replacement = focus_binding_port.prepare_replace_guarded(
            &guard,
            snapshot.routing.focus_binding.navigation_surface_id,
            surface_transition.next_active_surface(),
            target_focus_domain,
        )?;
        let router_commit = self.navigation_domains.prepare_routed_navigation_guarded(
            &guard,
            &snapshot.routing,
            binding_replacement.testimony(),
        )?;

        Ok(PreparedRoutedNavigationOverlayExitTransaction {
            application: self.clone(),
            router_commit: Some(router_commit),
            overlay_exit: Some(overlay_exit),
            focus_binding_port,
            binding_replacement: Some(binding_replacement),
            surface_transition: Some(surface_transition),
            host_commit: Some(host_commit),
            guard: Some(guard),
            completed: false,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn prepare_routed_navigation_with_overlay_and_focus_graph<'compositor, 'focus>(
        &self,
        interaction_domains: &'focus mut InteractionDomains,
        registry: &mut NavigationRootRegistry,
        compositor: &'compositor mut Compositor,
        snapshot: &RoutedNavigationSnapshot,
        authorization: NavigationGuardAuthorization,
        current_guard_context_generation: Option<NavigationGuardContextGeneration>,
        disposition: OverlayDisposition,
        focus_domain_additions: &[FocusDomainAddition],
        complete_focus_subtree_removals: &[FocusDomainId],
        optional_replacement_active_domain: Option<FocusDomainId>,
        next_focus_domain: FocusDomainId,
    ) -> Result<
        PreparedRoutedNavigationOverlayFocusGraphTransaction<'compositor, 'focus>,
        RoutedNavigationPreparationError,
    > {
        if focus_domain_additions.is_empty() && complete_focus_subtree_removals.is_empty() {
            return Err(RoutedNavigationPreparationError::EmptyFocusGraphChange);
        }
        let guard = self
            .overlay_domains
            .begin_domain_transition(snapshot.routing.interaction_domain_id)?;
        let focus_binding_port = self
            .navigation_domains
            .focus_binding_port_for_routed_snapshot_guarded(&guard, &snapshot.routing)?;
        let active_overlay = self.overlay_domains.active_binding_guarded(&guard)?.ok_or(
            OverlayDomainError::OwnerInactive(snapshot.routing.overlay_owner_id),
        )?;
        if active_overlay.owner_id != snapshot.routing.overlay_owner_id {
            return Err(RoutedNavigationPreparationError::ActivePeerOverlay(
                active_overlay,
            ));
        }
        let overlay_graph = self
            .overlay_domains
            .prepare_deactivate_for_focus_graph_mutation_guarded(
                &guard,
                interaction_domains,
                snapshot.routing.overlay_owner_id,
                disposition,
                focus_domain_additions,
                complete_focus_subtree_removals,
                optional_replacement_active_domain,
            )?;

        let root = registry.root_mut(snapshot.routing.root_id).ok_or(
            RoutedNavigationPreparationError::RegistryRootUnavailable(snapshot.routing.root_id),
        )?;
        if root.orchestration_generation() != snapshot.orchestration_generation {
            return Err(RoutedNavigationPreparationError::Surface(
                NavigationSurfacePreparationError::StaleGeneration,
            ));
        }
        let host_commit = root.nav_host().prepare_commit(
            authorization,
            snapshot.host.generation(),
            current_guard_context_generation,
        )?;
        let surface_transition = root.prepare_navigation_surface_transition_with_overlay_exit(
            &host_commit,
            snapshot.orchestration_generation,
            compositor,
            overlay_graph.surface_exit_testimony(),
        )?;
        let binding_change = focus_binding_port.prepare_owned_domain_change_guarded(
            &guard,
            snapshot.routing.focus_binding.generation,
            overlay_graph.focus_graph_testimony(),
            Some(NavigationRootFocusBindingReplacement::new(
                snapshot.routing.focus_binding.navigation_surface_id,
                snapshot.routing.focus_binding.focus_domain_id,
                surface_transition.next_active_surface(),
                next_focus_domain,
            )),
        )?;
        let router_commit = self
            .navigation_domains
            .prepare_root_focus_membership_change_guarded(
                &guard,
                snapshot.routing.root_id,
                snapshot.routing.router_generation,
                binding_change.testimony(),
                overlay_graph.focus_graph_testimony(),
            )?;

        Ok(PreparedRoutedNavigationOverlayFocusGraphTransaction {
            application: self.clone(),
            router_commit: Some(router_commit),
            overlay_graph: Some(overlay_graph),
            focus_binding_port,
            binding_change: Some(binding_change),
            surface_transition: Some(surface_transition),
            host_commit: Some(host_commit),
            guard: Some(guard),
            completed: false,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn prepare_root_admission<'registry, 'compositor, 'focus>(
        &self,
        interaction_domains: &'focus mut InteractionDomains,
        registry: &'registry mut NavigationRootRegistry,
        compositor: &'compositor mut Compositor,
        interaction_domain_id: InteractionDomainId,
        root_id: NavigationRootId,
        host: NavigationHost,
        viewport: RectF,
        allocator: Box<dyn SceneKeyAllocator>,
        overlay_owner_port: OverlayOwnerLifecyclePort,
        focus_binding_port_id: NavigationRootFocusBindingPortId,
        initial_focus_domain_additions: &[FocusDomainAddition],
        initial_focus_domain_id: FocusDomainId,
    ) -> Result<
        PreparedNavigationRootAdmission<'registry, 'compositor, 'focus>,
        NavigationRootAdmissionError,
    > {
        if interaction_domains.state(interaction_domain_id).is_none() {
            return Err(NavigationRootAdmissionError::UnknownInteractionDomain(
                interaction_domain_id,
            ));
        }
        if overlay_owner_port.interaction_domain_id() != interaction_domain_id {
            return Err(NavigationRootAdmissionError::OwnerInteractionDomainMismatch);
        }
        let guard = self
            .overlay_domains
            .begin_domain_transition(interaction_domain_id)?;
        self.navigation_domains
            .validate_root_admission_absence_guarded(
                &guard,
                root_id,
                overlay_owner_port.owner_id(),
                focus_binding_port_id,
            )?;

        let prepared_root =
            registry.prepare_create_root(root_id, host, viewport, compositor, allocator)?;
        let prepared_initial_surface = prepared_root.current_surface();
        let prepared_owner = self.overlay_domains.prepare_owner_registration(
            overlay_owner_port,
            OverlayActivationAdmission::RouterEligibilityRequired,
        )?;
        let focus_manager = &mut interaction_domains
            .state_mut(interaction_domain_id)
            .expect("interaction domain was validated before root preparation")
            .focus_manager;
        let optional_initial_activation = focus_manager
            .active_focus_domain()
            .is_none()
            .then_some(initial_focus_domain_id);
        let resolver = FocusResolver::new();
        let prepared_focus_graph = resolver.prepare_focus_domain_graph_mutation(
            guard.focus_capability(),
            focus_manager,
            initial_focus_domain_additions,
            &[],
            vec![],
            optional_initial_activation,
        )?;
        let prepared_focus_binding = NavigationRootFocusBindingPort::prepare_create_guarded(
            &guard,
            prepared_root.root_id(),
            focus_binding_port_id,
            prepared_initial_surface,
            initial_focus_domain_id,
            prepared_focus_graph.testimony(),
        )?;
        let prepared_router_association =
            self.navigation_domains.prepare_root_association_guarded(
                &guard,
                prepared_root.root_id(),
                prepared_owner.owner_id(),
                prepared_focus_binding.testimony(),
                prepared_focus_graph.testimony(),
            )?;

        Ok(PreparedNavigationRootAdmission {
            application: self.clone(),
            prepared_router_association: Some(prepared_router_association),
            prepared_focus_binding: Some(prepared_focus_binding),
            prepared_focus_graph: Some(prepared_focus_graph),
            prepared_owner: Some(prepared_owner),
            prepared_root: Some(prepared_root),
            guard: Some(guard),
            completed: false,
        })
    }
}

pub struct PreparedRoutedNavigationTransaction<'compositor, 'focus> {
    application: NavigationApplicationCoordinator,
    router_commit: Option<PreparedRoutedNavigationRouterCommit>,
    focus_activation: Option<PreparedFocusDomainActivation<'focus>>,
    focus_binding_port: NavigationRootFocusBindingPort,
    binding_replacement: Option<PreparedRootFocusBindingReplacement>,
    surface_transition: Option<PreparedNavigationSurfaceTransition<'compositor>>,
    host_commit: Option<PreparedNavigationCommit>,
    guard: Option<DomainTransitionGuardToken>,
    completed: bool,
}

impl PreparedRoutedNavigationTransaction<'_, '_> {
    pub fn staged_surfaces(&self) -> &[crate::compositor::SurfaceId] {
        self.surface_transition
            .as_ref()
            .expect("prepared routed surface transition is live")
            .staged_surfaces()
    }

    pub fn next_active_surface(&self) -> crate::compositor::SurfaceId {
        self.surface_transition
            .as_ref()
            .expect("prepared routed surface transition is live")
            .next_active_surface()
    }

    pub fn commit(mut self) -> CommittedRoutedNavigation {
        let guard = self
            .guard
            .as_ref()
            .expect("prepared routed-navigation guard is live");
        self.application
            .navigation_domains
            .begin_routed_navigation_commit_guarded(
                guard,
                self.router_commit
                    .as_mut()
                    .expect("prepared routed router commit is live"),
            );
        FocusResolver::new().commit_focus_domain_activation(
            guard.focus_capability(),
            self.focus_activation
                .take()
                .expect("prepared routed focus activation is live"),
        );
        self.focus_binding_port.commit_replace_guarded(
            guard,
            self.binding_replacement
                .take()
                .expect("prepared routed focus binding replacement is live"),
        );
        let outcome = self
            .host_commit
            .take()
            .expect("prepared routed host commit is live")
            .commit();
        let surface_transition = self
            .surface_transition
            .take()
            .expect("prepared routed surface transition is live");
        let publication =
            SurfaceTransitionPublicationCapability::new(surface_transition.publication_binding());
        let surface_transition = surface_transition.commit_guarded(publication);
        self.application
            .navigation_domains
            .finish_routed_navigation_commit_guarded(
                guard,
                self.router_commit
                    .take()
                    .expect("prepared routed router commit is live"),
            );
        self.completed = true;
        self.guard.take();
        CommittedRoutedNavigation {
            outcome,
            surface_transition,
        }
    }
}

impl Drop for PreparedRoutedNavigationTransaction<'_, '_> {
    fn drop(&mut self) {
        if self.completed {
            return;
        }
        self.router_commit.take();
        self.focus_activation.take();
        self.binding_replacement.take();
        self.surface_transition.take();
        self.host_commit.take();
        self.guard.take();
    }
}

pub struct PreparedRoutedNavigationOverlayExitTransaction<'compositor, 'focus> {
    application: NavigationApplicationCoordinator,
    router_commit: Option<PreparedRoutedNavigationRouterCommit>,
    overlay_exit: Option<PreparedOverlayDeactivationToDomain<'focus>>,
    focus_binding_port: NavigationRootFocusBindingPort,
    binding_replacement: Option<PreparedRootFocusBindingReplacement>,
    surface_transition: Option<PreparedNavigationSurfaceTransition<'compositor>>,
    host_commit: Option<PreparedNavigationCommit>,
    guard: Option<DomainTransitionGuardToken>,
    completed: bool,
}

impl PreparedRoutedNavigationOverlayExitTransaction<'_, '_> {
    pub fn staged_surfaces(&self) -> &[crate::compositor::SurfaceId] {
        self.surface_transition
            .as_ref()
            .expect("prepared routed overlay surface transition is live")
            .staged_surfaces()
    }

    pub fn next_active_surface(&self) -> crate::compositor::SurfaceId {
        self.surface_transition
            .as_ref()
            .expect("prepared routed overlay surface transition is live")
            .next_active_surface()
    }

    pub fn commit(mut self) -> CommittedRoutedNavigation {
        let guard = self
            .guard
            .as_ref()
            .expect("prepared routed overlay guard is live");
        self.application
            .navigation_domains
            .begin_routed_navigation_commit_guarded(
                guard,
                self.router_commit
                    .as_mut()
                    .expect("prepared routed overlay router commit is live"),
            );
        self.application
            .overlay_domains
            .commit_deactivation_to_domain(
                guard,
                self.overlay_exit
                    .take()
                    .expect("prepared routed overlay exit is live"),
            );
        self.focus_binding_port.commit_replace_guarded(
            guard,
            self.binding_replacement
                .take()
                .expect("prepared routed overlay focus binding replacement is live"),
        );
        let outcome = self
            .host_commit
            .take()
            .expect("prepared routed overlay host commit is live")
            .commit();
        let surface_transition = self
            .surface_transition
            .take()
            .expect("prepared routed overlay surface transition is live");
        let publication =
            SurfaceTransitionPublicationCapability::new(surface_transition.publication_binding());
        let surface_transition = surface_transition.commit_guarded(publication);
        self.application
            .navigation_domains
            .finish_routed_navigation_commit_guarded(
                guard,
                self.router_commit
                    .take()
                    .expect("prepared routed overlay router commit is live"),
            );
        self.completed = true;
        self.guard.take();
        CommittedRoutedNavigation {
            outcome,
            surface_transition,
        }
    }
}

impl Drop for PreparedRoutedNavigationOverlayExitTransaction<'_, '_> {
    fn drop(&mut self) {
        if self.completed {
            return;
        }
        self.router_commit.take();
        self.binding_replacement.take();
        self.surface_transition.take();
        self.host_commit.take();
        self.overlay_exit.take();
        self.guard.take();
    }
}

pub struct PreparedRoutedNavigationOverlayFocusGraphTransaction<'compositor, 'focus> {
    application: NavigationApplicationCoordinator,
    router_commit: Option<PreparedRootFocusMembershipChange>,
    overlay_graph: Option<PreparedOverlayFocusGraphTransition<'focus>>,
    focus_binding_port: NavigationRootFocusBindingPort,
    binding_change: Option<PreparedRootOwnedFocusDomainChange>,
    surface_transition: Option<PreparedNavigationSurfaceTransition<'compositor>>,
    host_commit: Option<PreparedNavigationCommit>,
    guard: Option<DomainTransitionGuardToken>,
    completed: bool,
}

impl PreparedRoutedNavigationOverlayFocusGraphTransaction<'_, '_> {
    pub fn staged_surfaces(&self) -> &[crate::compositor::SurfaceId] {
        self.surface_transition
            .as_ref()
            .expect("prepared routed overlay graph surface transition is live")
            .staged_surfaces()
    }

    pub fn next_active_surface(&self) -> crate::compositor::SurfaceId {
        self.surface_transition
            .as_ref()
            .expect("prepared routed overlay graph surface transition is live")
            .next_active_surface()
    }

    pub fn commit(mut self) -> CommittedRoutedNavigation {
        let guard = self
            .guard
            .as_ref()
            .expect("prepared routed overlay graph guard is live");
        self.application
            .navigation_domains
            .begin_root_focus_membership_commit_guarded(
                guard,
                self.router_commit
                    .as_mut()
                    .expect("prepared routed overlay graph router commit is live"),
            );
        self.application
            .overlay_domains
            .commit_deactivate_for_focus_graph_mutation_guarded(
                guard,
                self.overlay_graph
                    .take()
                    .expect("prepared routed overlay focus graph is live"),
            );
        self.focus_binding_port.commit_owned_domain_change_guarded(
            guard,
            self.binding_change
                .take()
                .expect("prepared routed overlay binding membership change is live"),
        );
        self.application
            .navigation_domains
            .apply_root_focus_membership_commit_guarded(
                guard,
                self.router_commit
                    .as_mut()
                    .expect("prepared routed overlay graph router commit is live"),
            );
        let outcome = self
            .host_commit
            .take()
            .expect("prepared routed overlay graph host commit is live")
            .commit();
        let surface_transition = self
            .surface_transition
            .take()
            .expect("prepared routed overlay graph surface transition is live");
        let publication =
            SurfaceTransitionPublicationCapability::new(surface_transition.publication_binding());
        let surface_transition = surface_transition.commit_guarded(publication);
        self.application
            .navigation_domains
            .finish_root_focus_membership_commit_guarded(
                guard,
                self.router_commit
                    .take()
                    .expect("prepared routed overlay graph router commit is live"),
            );
        self.completed = true;
        self.guard.take();
        CommittedRoutedNavigation {
            outcome,
            surface_transition,
        }
    }
}

impl Drop for PreparedRoutedNavigationOverlayFocusGraphTransaction<'_, '_> {
    fn drop(&mut self) {
        if self.completed {
            return;
        }
        self.router_commit.take();
        self.binding_change.take();
        self.surface_transition.take();
        self.host_commit.take();
        self.overlay_graph.take();
        self.guard.take();
    }
}

#[derive(Debug, Clone)]
pub struct CommittedRoutedNavigation {
    pub outcome: NavigationOutcome,
    surface_transition: CommittedNavigationSurfaceTransition,
}

impl CommittedRoutedNavigation {
    pub fn active_surface(&self) -> Option<crate::compositor::SurfaceId> {
        self.surface_transition.active_surface
    }

    pub fn terminated_surfaces(
        &self,
    ) -> &[(
        crate::compositor::SurfaceId,
        crate::core::navigation_orchestrator::SurfaceTerminationReason,
    )] {
        &self.surface_transition.terminated_surfaces
    }
}

pub struct PreparedRoutedNavigationFocusGraphTransaction<'compositor, 'focus> {
    application: NavigationApplicationCoordinator,
    router_commit: Option<PreparedRootFocusMembershipChange>,
    focus_graph: Option<PreparedFocusDomainGraphMutation<'focus>>,
    focus_binding_port: NavigationRootFocusBindingPort,
    binding_change: Option<PreparedRootOwnedFocusDomainChange>,
    surface_transition: Option<PreparedNavigationSurfaceTransition<'compositor>>,
    host_commit: Option<PreparedNavigationCommit>,
    guard: Option<DomainTransitionGuardToken>,
    completed: bool,
}

impl PreparedRoutedNavigationFocusGraphTransaction<'_, '_> {
    pub fn staged_surfaces(&self) -> &[crate::compositor::SurfaceId] {
        self.surface_transition
            .as_ref()
            .expect("prepared routed graph surface transition is live")
            .staged_surfaces()
    }

    pub fn next_active_surface(&self) -> crate::compositor::SurfaceId {
        self.surface_transition
            .as_ref()
            .expect("prepared routed graph surface transition is live")
            .next_active_surface()
    }

    pub fn commit(mut self) -> CommittedRoutedNavigation {
        let guard = self
            .guard
            .as_ref()
            .expect("prepared routed graph guard is live");
        self.application
            .navigation_domains
            .begin_root_focus_membership_commit_guarded(
                guard,
                self.router_commit
                    .as_mut()
                    .expect("prepared routed graph router commit is live"),
            );
        FocusResolver::new().commit_focus_domain_graph_mutation(
            guard.focus_capability(),
            self.focus_graph
                .take()
                .expect("prepared routed focus graph is live"),
        );
        self.focus_binding_port.commit_owned_domain_change_guarded(
            guard,
            self.binding_change
                .take()
                .expect("prepared routed binding membership change is live"),
        );
        self.application
            .navigation_domains
            .apply_root_focus_membership_commit_guarded(
                guard,
                self.router_commit
                    .as_mut()
                    .expect("prepared routed graph router commit is live"),
            );
        let outcome = self
            .host_commit
            .take()
            .expect("prepared routed graph host commit is live")
            .commit();
        let surface_transition = self
            .surface_transition
            .take()
            .expect("prepared routed graph surface transition is live");
        let publication =
            SurfaceTransitionPublicationCapability::new(surface_transition.publication_binding());
        let surface_transition = surface_transition.commit_guarded(publication);
        self.application
            .navigation_domains
            .finish_root_focus_membership_commit_guarded(
                guard,
                self.router_commit
                    .take()
                    .expect("prepared routed graph router commit is live"),
            );
        self.completed = true;
        self.guard.take();
        CommittedRoutedNavigation {
            outcome,
            surface_transition,
        }
    }
}

impl Drop for PreparedRoutedNavigationFocusGraphTransaction<'_, '_> {
    fn drop(&mut self) {
        if self.completed {
            return;
        }
        self.router_commit.take();
        self.focus_graph.take();
        self.binding_change.take();
        self.surface_transition.take();
        self.host_commit.take();
        self.guard.take();
    }
}

pub struct PreparedNavigationRootAdmission<'registry, 'compositor, 'focus> {
    application: NavigationApplicationCoordinator,
    prepared_router_association: Option<PreparedRootAssociation>,
    prepared_focus_binding: Option<PreparedRootFocusBindingPortAdmission>,
    prepared_focus_graph: Option<PreparedFocusDomainGraphMutation<'focus>>,
    prepared_owner: Option<PreparedOverlayOwnerRegistration>,
    prepared_root: Option<PreparedRegistryRoot<'registry, 'compositor>>,
    guard: Option<DomainTransitionGuardToken>,
    completed: bool,
}

impl PreparedNavigationRootAdmission<'_, '_, '_> {
    pub fn root_id(&self) -> NavigationRootId {
        self.prepared_root
            .as_ref()
            .expect("prepared root admission is live")
            .root_id()
    }

    pub fn prepared_surface(&self) -> crate::compositor::SurfaceId {
        self.prepared_root
            .as_ref()
            .expect("prepared root admission is live")
            .current_surface()
    }

    pub fn prepared_surface_visibility(&self) -> Option<crate::compositor::SurfaceVisibility> {
        self.prepared_root
            .as_ref()
            .expect("prepared root admission is live")
            .current_surface_visibility()
    }

    pub fn commit(mut self) -> CommittedNavigationRootAdmission {
        let guard = self
            .guard
            .as_ref()
            .expect("prepared root admission guard is live");
        let association = self
            .prepared_router_association
            .as_mut()
            .expect("prepared router association is live");
        self.application
            .navigation_domains
            .begin_root_association_commit_guarded(guard, association);

        self.application.overlay_domains.commit_owner_registration(
            self.prepared_owner
                .take()
                .expect("prepared owner registration is live"),
        );
        FocusResolver::new().commit_focus_domain_graph_mutation(
            guard.focus_capability(),
            self.prepared_focus_graph
                .take()
                .expect("prepared focus graph is live"),
        );
        let focus_binding = NavigationRootFocusBindingPort::commit_create_guarded(
            guard,
            self.prepared_focus_binding
                .take()
                .expect("prepared focus binding is live"),
        );
        self.application
            .navigation_domains
            .apply_root_association_commit_guarded(guard, association, focus_binding.clone());

        let prepared_root = self
            .prepared_root
            .take()
            .expect("prepared registry root is live");
        let root_capability =
            RootAdmissionPublicationCapability::new(prepared_root.publication_binding());
        let root_id = prepared_root.commit_guarded(root_capability);
        self.application
            .navigation_domains
            .finish_root_association_commit_guarded(
                guard,
                self.prepared_router_association
                    .take()
                    .expect("prepared router association is live"),
            );
        self.completed = true;
        self.guard.take();
        CommittedNavigationRootAdmission {
            root_id,
            focus_binding,
        }
    }
}

impl Drop for PreparedNavigationRootAdmission<'_, '_, '_> {
    fn drop(&mut self) {
        if self.completed {
            return;
        }
        self.prepared_router_association.take();
        self.prepared_focus_binding.take();
        self.prepared_focus_graph.take();
        self.prepared_owner.take();
        self.prepared_root.take();
        self.guard.take();
    }
}

#[derive(Debug, Clone)]
pub struct CommittedNavigationRootAdmission {
    pub root_id: NavigationRootId,
    pub focus_binding: NavigationRootFocusBindingPort,
}
