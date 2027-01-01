//! Application-level navigation and root lifecycle transactions.
//!
//! Joins host history, root surfaces, domain routing, overlays and central focus
//! through their existing owners (SPEC-HAL-237, SPEC-HAL-246 and SPEC-HAL-248).
//! Standalone navigation omits root routing; routed navigation, delegation and
//! root/domain lifecycle remain explicitly scoped to one interaction domain.
//!
//! Navigation evaluates application guards before acquiring its domain token.
//! Prepared commit or drop retains domain exclusion through complete publication
//! or cleanup. Projection consumers are removed or replaced before a retiring
//! source is destroyed.
//!
//! The coordinator does not own application policy, choose visual roots, derive
//! routing from focus/visibility or certify native presentation.

use std::{any::Any, collections::HashSet};

use crate::{
    compositor::Compositor,
    core::{
        event::{InteractionDomainId, InteractionDomains, PreparedInteractionDomainUnregistration, WindowId},
        focus_authority::{
            FocusAuthorityError, FocusDomainAddition, FocusDomainGraphMutationTestimony, FocusDomainId, FocusResolver, PreparedCompleteFocusDomainRetirement,
            PreparedFocusDomainActivation, PreparedFocusDomainGraphMutation, PreparedFocusDomainRetirement,
        },
        frame_projection_binding_registry::{
            FrameProjectionAuthorityAccess, FrameProjectionBinding, FrameProjectionBindingError, FrameProjectionBindingRegistry, FrameProjectionWindowAccess,
            PreparedFrameProjectionBindingMutation, ScreenHostProjectionKey,
        },
        math::RectF,
        navigation_domain_router::{
            DelegationFrame, NavigationDomainRouter, NavigationDomainRouterError, NavigationRootFocusBindingError, NavigationRootFocusBindingPort,
            NavigationRootFocusBindingPortId, NavigationRootFocusBindingReplacement, PreparedDelegationPush, PreparedDelegationReturn,
            PreparedNavigationDomainRetirement as PreparedNavigationDomainRouterRetirement, PreparedRootAssociation, PreparedRootFocusBindingPortAdmission,
            PreparedRootFocusBindingReplacement, PreparedRootFocusBindingRetirement, PreparedRootFocusMembershipChange, PreparedRootOwnedFocusDomainChange,
            PreparedRootRetirement, PreparedRoutedNavigationRouterCommit, RoutedNavigationCandidate,
            RoutedNavigationSnapshot as RouterRoutedNavigationSnapshot,
        },
        navigation_orchestrator::{
            CommittedNavigationSurfaceTransition, DomainRootSurfaceTeardownRequest, DomainSurfaceTeardownOverlayExit, NavigationOrchestrationGeneration,
            NavigationRootId, NavigationRootPreparationError, NavigationRootRegistry, NavigationSurfaceOrchestrator, NavigationSurfacePreparationError,
            PreparedDomainSurfaceTeardown, PreparedNavigationOverlaySurfaceExit, PreparedNavigationSurfaceTransition, PreparedRegistryRoot,
            PreparedRootSurfaceTeardown, RootAdmissionPublicationCapability, RootSurfaceTeardownPublicationCapability, RootTeardownPeerOverlayExit,
            SceneKeyAllocator, SurfaceTerminationReason, SurfaceTransitionPublicationCapability,
        },
        overlay_domain_coordinator::{
            ActiveOverlayStackBinding, DomainTransitionGuardToken, OverlayActivationAdmission, OverlayDisposition, OverlayDomainCoordinator,
            OverlayDomainError, OverlayOwnerLifecyclePort, PreparedOverlayCompleteDomainRetirement, PreparedOverlayDeactivationToDomain,
            PreparedOverlayDomainUnregistration, PreparedOverlayFocusGraphTransition, PreparedOverlayOwnerRegistration, PreparedOverlayOwnerUnregistration,
        },
    },
    model::navigation_host::{
        NavigationAuthorizationResult, NavigationGuardAuthorization, NavigationGuardContextGeneration, NavigationHost, NavigationIntent,
        NavigationMechanicsSnapshot, NavigationOutcome, NavigationPreparationError, PreparedNavigationCommit,
    },
};

/// Optimistic routed target with its host and surface generations.
///
/// The snapshot binds one domain, root and routing/focus-port decision to the
/// captured host mechanics. It pins no state and grants no commit permission;
/// guarded preparation must revalidate it before publication.
#[derive(Debug, Clone)]
pub struct RoutedNavigationSnapshot {
    routing:                  RouterRoutedNavigationSnapshot,
    host:                     NavigationMechanicsSnapshot,
    orchestration_generation: NavigationOrchestrationGeneration,
}

impl RoutedNavigationSnapshot {
    /// Return the interaction domain captured by this routing decision.
    pub fn interaction_domain_id(&self) -> InteractionDomainId {
        self.routing.interaction_domain_id
    }

    /// Return the single root selected by the captured routing decision.
    pub fn root_id(&self) -> NavigationRootId {
        self.routing.root_id
    }

    /// Borrow that root's captured host/history mechanics for candidate resolution.
    pub fn host_snapshot(&self) -> &NavigationMechanicsSnapshot {
        &self.host
    }

    /// Return the captured surface-lifecycle generation used for revalidation.
    pub fn orchestration_generation(&self) -> NavigationOrchestrationGeneration {
        self.orchestration_generation
    }
}

/// Result of capturing one coherent routed navigation candidate.
#[derive(Debug, Clone)]
pub enum RoutedNavigationSnapshotResult {
    /// One target whose routing, host and surface observations passed revalidation.
    Snapshot(RoutedNavigationSnapshot),

    /// No eligible explicitly scoped or effective root is available in this domain.
    RoutingUnavailable,

    /// A read was unavailable or became unstable; reacquire the complete snapshot.
    Retry,
}

/// Captured host and surface generations for a declared standalone domain.
///
/// Capture records the caller-supplied domain; it does not acquire a domain token
/// or establish domain membership. Preparation later validates the authorization
/// and current generations under that domain's guard.
#[derive(Debug, Clone)]
pub struct StandaloneNavigationSnapshot {
    interaction_domain_id:    InteractionDomainId,
    host:                     NavigationMechanicsSnapshot,
    orchestration_generation: NavigationOrchestrationGeneration,
}

impl StandaloneNavigationSnapshot {
    /// Return the interaction domain declared when the snapshot was captured.
    pub fn interaction_domain_id(&self) -> InteractionDomainId {
        self.interaction_domain_id
    }

    /// Borrow the captured host/history mechanics used for candidate resolution.
    pub fn host_snapshot(&self) -> &NavigationMechanicsSnapshot {
        &self.host
    }

    /// Return the captured surface-lifecycle generation used for revalidation.
    pub fn orchestration_generation(&self) -> NavigationOrchestrationGeneration {
        self.orchestration_generation
    }
}

/// Result of capturing a coherent standalone navigation snapshot.
#[derive(Debug, Clone)]
pub enum StandaloneNavigationSnapshotResult {
    /// A snapshot whose host and surface generations survived the bounded reread.
    Snapshot(StandaloneNavigationSnapshot),

    /// A host read failed or a captured generation changed; no snapshot is returned.
    Retry,
}

/// Refusal while preparing a guarded standalone host/surface transaction.
#[derive(Debug)]
pub enum StandaloneNavigationPreparationError {
    /// The domain has an active overlay requiring an explicit exit transaction.
    ActiveOverlayRequiresExit(ActiveOverlayStackBinding),

    /// Host authorization, generation or exclusive preparation admission failed.
    Host(NavigationPreparationError),

    /// Surface preparation or surface-generation validation failed.
    Surface(NavigationSurfacePreparationError),

    /// The domain guard or overlay authority refused preparation.
    Overlay(OverlayDomainError),
}

impl From<NavigationPreparationError> for StandaloneNavigationPreparationError {
    fn from(value: NavigationPreparationError) -> Self {
        Self::Host(value)
    }
}

impl From<NavigationSurfacePreparationError> for StandaloneNavigationPreparationError {
    fn from(value: NavigationSurfacePreparationError) -> Self {
        Self::Surface(value)
    }
}

impl From<OverlayDomainError> for StandaloneNavigationPreparationError {
    fn from(value: OverlayDomainError) -> Self {
        Self::Overlay(value)
    }
}

/// Refusal while preparing a routed host, focus, binding and surface transaction.
#[derive(Debug)]
pub enum RoutedNavigationPreparationError {
    /// The captured root is absent from the supplied registry.
    RegistryRootUnavailable(NavigationRootId),

    /// Both focus-domain addition and complete-subtree removal slices are empty.
    EmptyFocusGraphChange,

    /// An active domain overlay requires an explicit overlay-exit variant.
    ActiveOverlayRequiresExit(ActiveOverlayStackBinding),

    /// The active overlay belongs to a peer rather than the captured root owner.
    ActivePeerOverlay(ActiveOverlayStackBinding),

    /// Host authorization, generation or exclusive preparation admission failed.
    Host(NavigationPreparationError),

    /// Surface preparation or captured surface-generation validation failed.
    Surface(NavigationSurfacePreparationError),

    /// Domain exclusion or the explicit owner's overlay preparation failed.
    Overlay(OverlayDomainError),

    /// The focus capability, domain or requested graph/activation change was refused.
    Focus(FocusAuthorityError),

    /// The root's surface/domain association or owned-focus membership was refused.
    FocusBinding(NavigationRootFocusBindingError),

    /// The captured route, binding generation or root claim preparation was refused.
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

/// Refusal while preparing explicit delegation or return within one domain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationDelegationError {
    /// The interaction domain is not registered.
    UnknownInteractionDomain(InteractionDomainId),

    /// A captured source or destination root is absent from the registry.
    RegistryRootUnavailable(NavigationRootId),

    /// The destination root's current surface differs from its router focus association.
    RegistryFocusSurfaceMismatch(NavigationRootId),

    /// The active overlay owner is not permitted by this delegation or return.
    ActivePeerOverlay(ActiveOverlayStackBinding),

    /// Explicit overlay-surface exit or captured surface-generation validation failed.
    Surface(NavigationSurfacePreparationError),

    /// Domain exclusion or the explicit owner's overlay/focus exit was refused.
    Overlay(OverlayDomainError),

    /// Destination focus activation was refused.
    Focus(FocusAuthorityError),

    /// Root eligibility, cycle checks, LIFO return or router reservation was refused.
    Router(NavigationDomainRouterError),
}

impl From<NavigationSurfacePreparationError> for NavigationDelegationError {
    fn from(value: NavigationSurfacePreparationError) -> Self {
        Self::Surface(value)
    }
}

impl From<OverlayDomainError> for NavigationDelegationError {
    fn from(value: OverlayDomainError) -> Self {
        Self::Overlay(value)
    }
}

impl From<FocusAuthorityError> for NavigationDelegationError {
    fn from(value: FocusAuthorityError) -> Self {
        Self::Focus(value)
    }
}

impl From<NavigationDomainRouterError> for NavigationDelegationError {
    fn from(value: NavigationDomainRouterError) -> Self {
        Self::Router(value)
    }
}

/// Refusal while preparing guarded admission of a navigation root and its owners.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationRootAdmissionError {
    /// The interaction domain is not registered.
    UnknownInteractionDomain(InteractionDomainId),

    /// The supplied overlay-owner port belongs to another interaction domain.
    OwnerInteractionDomainMismatch,

    /// Hidden root/surface staging or registry admission was refused.
    Registry(NavigationRootPreparationError),

    /// Domain exclusion or overlay-owner registration was refused.
    Overlay(OverlayDomainError),

    /// The initial focus graph or activation was refused.
    Focus(FocusAuthorityError),

    /// The initial surface/focus association was refused.
    FocusBinding(NavigationRootFocusBindingError),

    /// Root/owner/port uniqueness or routed association preparation was refused.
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

/// Explicit remove-or-replace request for one retiring root's projection consumer.
///
/// This bundles a request only. Root-retirement preparation validates the complete
/// consumer set, current epochs, window/domain identities and replacement sources.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameProjectionRootConsumerPlan {
    key:         ScreenHostProjectionKey,
    replacement: Option<FrameProjectionBinding>,
}

impl FrameProjectionRootConsumerPlan {
    /// Request removal of this consumer's current projection binding.
    pub const fn remove(key: ScreenHostProjectionKey) -> Self {
        Self { key, replacement: None }
    }

    /// Request replacement with an explicitly supplied binding.
    ///
    /// The retirement preparation must still validate it and refuse a replacement
    /// that continues to reference the retiring root.
    pub fn replace(key: ScreenHostProjectionKey, replacement: FrameProjectionBinding) -> Self {
        Self {
            key,
            replacement: Some(replacement),
        }
    }
}

/// Refusal while preparing one root's complete guarded retirement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationRootRetirementError {
    /// The interaction domain is not registered.
    UnknownInteractionDomain(InteractionDomainId),

    /// A retiring, delegated or replacement root is absent from the registry.
    RegistryRootUnavailable(NavigationRootId),

    /// A registry root's current surface differs from its router focus association.
    RegistryFocusSurfaceMismatch(NavigationRootId),

    /// The same projection window was supplied more than once.
    DuplicateProjectionWindow(WindowId),

    /// The same projection consumer key was planned more than once.
    DuplicateProjectionPlan(ScreenHostProjectionKey),

    /// Planned consumer keys differ from the registry's complete root-consumer set.
    ProjectionPlanMismatch,

    /// A projection consumer's window access was not supplied.
    MissingProjectionWindow(WindowId),

    /// A replacement binding still refers to the root being retired.
    ReplacementReferencesRetiringRoot(ScreenHostProjectionKey),

    /// A peer overlay is active while an explicit replacement primed root was requested.
    ActivePeerOverlayWithReplacement(ActiveOverlayStackBinding),

    /// An active overlay differs from the owner required by delegation unwind.
    ActiveDelegationOverlayOwnerMismatch {
        /// Owner expected by the captured delegation-retirement plan.
        expected_owner: crate::core::overlay_domain_coordinator::OverlayOwnerId,

        /// Actual active overlay that prevented the prepared unwind.
        active: ActiveOverlayStackBinding,
    },

    /// An overlay's surface association does not match the retirement.
    OverlaySurfaceMismatch,

    /// Registry or staged surface teardown preparation was refused.
    Registry(NavigationRootPreparationError),

    /// Projection binding validation, reservation or replacement preparation was refused.
    Projection(FrameProjectionBindingError),

    /// Domain exclusion, overlay retirement or owner removal was refused.
    Overlay(OverlayDomainError),

    /// Focus retirement or its explicit replacement was refused.
    Focus(FocusAuthorityError),

    /// Root-owned focus-association retirement was refused.
    FocusBinding(NavigationRootFocusBindingError),

    /// Router, claim, replacement-root or delegation-unwind preparation was refused.
    Router(NavigationDomainRouterError),
}

impl From<NavigationRootPreparationError> for NavigationRootRetirementError {
    fn from(value: NavigationRootPreparationError) -> Self {
        Self::Registry(value)
    }
}

impl From<FrameProjectionBindingError> for NavigationRootRetirementError {
    fn from(value: FrameProjectionBindingError) -> Self {
        Self::Projection(value)
    }
}

impl From<OverlayDomainError> for NavigationRootRetirementError {
    fn from(value: OverlayDomainError) -> Self {
        Self::Overlay(value)
    }
}

impl From<FocusAuthorityError> for NavigationRootRetirementError {
    fn from(value: FocusAuthorityError) -> Self {
        Self::Focus(value)
    }
}

impl From<NavigationRootFocusBindingError> for NavigationRootRetirementError {
    fn from(value: NavigationRootFocusBindingError) -> Self {
        Self::FocusBinding(value)
    }
}

impl From<NavigationDomainRouterError> for NavigationRootRetirementError {
    fn from(value: NavigationDomainRouterError) -> Self {
        Self::Router(value)
    }
}

/// Refusal while preparing complete guarded retirement of an interaction domain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationDomainRetirementError {
    /// The interaction domain is not registered.
    UnknownInteractionDomain(InteractionDomainId),

    /// No coherent interaction-domain/window unregistration could be prepared.
    InteractionDomainWindowMismatch(InteractionDomainId),

    /// A router-owned root is absent from the supplied registry.
    RegistryRootUnavailable(NavigationRootId),

    /// A registry root's current surface differs from its router focus association.
    RegistryFocusSurfaceMismatch(NavigationRootId),

    /// The same projection window was supplied more than once.
    DuplicateProjectionWindow(WindowId),

    /// A domain projection consumer's window access was not supplied.
    MissingProjectionWindow(WindowId),

    /// The active overlay has no owning root in the captured domain snapshot.
    ActiveOverlayOwnerUnavailable(ActiveOverlayStackBinding),

    /// The registry's root set differs from the retiring router domain.
    RegistryRootSetMismatch,

    /// Registry or staged domain-surface teardown preparation was refused.
    Registry(NavigationRootPreparationError),

    /// A current projection consumer could not be validated or reserved for removal.
    Projection(FrameProjectionBindingError),

    /// Overlay focus/owner/domain retirement or domain exclusion was refused.
    Overlay(OverlayDomainError),

    /// Complete focus-domain retirement was refused.
    Focus(FocusAuthorityError),

    /// A root-owned surface/focus association could not be retired.
    FocusBinding(NavigationRootFocusBindingError),

    /// Router-domain snapshot, claim or retirement preparation was refused.
    Router(NavigationDomainRouterError),
}

impl From<NavigationRootPreparationError> for NavigationDomainRetirementError {
    fn from(value: NavigationRootPreparationError) -> Self {
        Self::Registry(value)
    }
}

impl From<FrameProjectionBindingError> for NavigationDomainRetirementError {
    fn from(value: FrameProjectionBindingError) -> Self {
        Self::Projection(value)
    }
}

impl From<OverlayDomainError> for NavigationDomainRetirementError {
    fn from(value: OverlayDomainError) -> Self {
        Self::Overlay(value)
    }
}

impl From<FocusAuthorityError> for NavigationDomainRetirementError {
    fn from(value: FocusAuthorityError) -> Self {
        Self::Focus(value)
    }
}

impl From<NavigationRootFocusBindingError> for NavigationDomainRetirementError {
    fn from(value: NavigationRootFocusBindingError) -> Self {
        Self::FocusBinding(value)
    }
}

impl From<NavigationDomainRouterError> for NavigationDomainRetirementError {
    fn from(value: NavigationDomainRouterError) -> Self {
        Self::Router(value)
    }
}

/// Application-owned entry point for navigation snapshot and transaction work.
///
/// Couples the supplied overlay-domain authority with its navigation-domain
/// router. Navigation mechanics stay with each host, and scenario permission
/// stays with the host's application guard.
#[derive(Debug, Clone)]
pub struct NavigationApplicationCoordinator {
    overlay_domains:    OverlayDomainCoordinator,
    navigation_domains: NavigationDomainRouter,
}

impl NavigationApplicationCoordinator {
    /// Create a navigation-domain router around the supplied overlay authority.
    pub fn new(overlay_domains: OverlayDomainCoordinator) -> Self {
        Self {
            navigation_domains: NavigationDomainRouter::new(overlay_domains.clone()),
            overlay_domains,
        }
    }

    /// Borrow the explicit overlay-domain authority used by this coordinator.
    pub fn overlay_domains(&self) -> &OverlayDomainCoordinator {
        &self.overlay_domains
    }

    /// Borrow the navigation-domain router coupled to that overlay authority.
    pub fn navigation_domains(&self) -> &NavigationDomainRouter {
        &self.navigation_domains
    }

    /// Capture coherent host and surface generations before authorization.
    ///
    /// Rechecks both generations and returns [`StandaloneNavigationSnapshotResult::Retry`]
    /// if a host read fails or the source changes. The supplied domain is recorded
    /// as caller testimony; this operation acquires no domain guard.
    pub fn standalone_snapshot(
        &self,
        orchestrator: &NavigationSurfaceOrchestrator,
        interaction_domain_id: InteractionDomainId,
    ) -> StandaloneNavigationSnapshotResult {
        let host = match orchestrator.nav_host().snapshot() {
            Ok(snapshot) => snapshot,
            Err(_) => return StandaloneNavigationSnapshotResult::Retry,
        };

        let orchestration_generation = orchestrator.orchestration_generation();
        let second_host_generation = match orchestrator.nav_host().snapshot() {
            Ok(snapshot) => snapshot.generation(),
            Err(_) => return StandaloneNavigationSnapshotResult::Retry,
        };

        if second_host_generation != host.generation() || orchestrator.orchestration_generation() != orchestration_generation {
            return StandaloneNavigationSnapshotResult::Retry;
        }

        StandaloneNavigationSnapshotResult::Snapshot(StandaloneNavigationSnapshot {
            interaction_domain_id,
            host,
            orchestration_generation,
        })
    }

    /// Resolve and authorize an intent against the captured standalone snapshot.
    ///
    /// Call before acquiring a domain transition token: this evaluates the
    /// application guard against the captured host snapshot.
    /// A changed host or surface generation returns [`NavigationAuthorizationResult::Retry`].
    /// `context` is the application's opaque guard input; the optional context
    /// generation is bound to the authorization for later revalidation.
    /// An authorized result permits preparation; it does not commit navigation.
    pub fn authorize_standalone_navigation(
        &self,
        orchestrator: &NavigationSurfaceOrchestrator,
        snapshot: &StandaloneNavigationSnapshot,
        intent: NavigationIntent,
        context: Option<&dyn Any>,
        guard_context_generation: Option<NavigationGuardContextGeneration>,
    ) -> NavigationAuthorizationResult {
        let current_host_generation = match orchestrator.nav_host().snapshot() {
            Ok(current) => current.generation(),
            Err(_) => return NavigationAuthorizationResult::Retry,
        };

        if current_host_generation != snapshot.host.generation() || orchestrator.orchestration_generation() != snapshot.orchestration_generation {
            return NavigationAuthorizationResult::Retry;
        }

        orchestrator.nav_host().authorize(&snapshot.host, intent, context, guard_context_generation)
    }

    /// Acquire the declared domain guard and prepare an authorized standalone move.
    ///
    /// Rejects an active overlay, a stale surface generation or a failed host or
    /// surface preparation. Host preparation also revalidates the captured host
    /// and optional guard-context generations without invoking application code.
    /// The returned transaction retains the guard until commit or drop; dropping
    /// it abandons staging rather than committing history or surface publication.
    pub fn prepare_standalone_navigation<'compositor>(
        &self,
        orchestrator: &mut NavigationSurfaceOrchestrator,
        compositor: &'compositor mut Compositor,
        snapshot: &StandaloneNavigationSnapshot,
        authorization: NavigationGuardAuthorization,
        current_guard_context_generation: Option<NavigationGuardContextGeneration>,
    ) -> Result<PreparedStandaloneNavigationTransaction<'compositor>, StandaloneNavigationPreparationError> {
        let guard = self.overlay_domains.begin_domain_transition(snapshot.interaction_domain_id)?;

        // An active overlay requires an explicit exit plan, never implicit dismissal.
        if let Some(active_overlay) = self.overlay_domains.active_binding_guarded(&guard)? {
            return Err(StandaloneNavigationPreparationError::ActiveOverlayRequiresExit(active_overlay));
        }

        // Revalidate surface state while the declared domain token is held.
        if orchestrator.orchestration_generation() != snapshot.orchestration_generation {
            return Err(StandaloneNavigationPreparationError::Surface(NavigationSurfacePreparationError::StaleGeneration));
        }

        let host_commit = orchestrator.prepare_host_commit_guarded(authorization, snapshot.host.generation(), current_guard_context_generation, &guard)?;
        let surface_transition =
            orchestrator.prepare_navigation_surface_transition_guarded(&host_commit, snapshot.orchestration_generation, compositor, &guard)?;

        Ok(PreparedStandaloneNavigationTransaction {
            surface_transition: Some(surface_transition),
            host_commit:        Some(host_commit),
            guard:              Some(guard),
            completed:          false,
        })
    }

    /// Capture one optimistic routed target and its host/surface versions.
    ///
    /// An explicit root selects only that eligible non-suspended root. Otherwise
    /// the router uses its delegated target, then its primed root, or reports
    /// routing unavailability. Focus and visibility never select a fallback.
    /// Registry/host reads and routing generations are rechecked before a
    /// snapshot is returned. This read takes no domain token and pins no state.
    pub fn route_snapshot(
        &self,
        registry: &NavigationRootRegistry,
        interaction_domain_id: InteractionDomainId,
        explicitly_scoped_root: Option<NavigationRootId>,
    ) -> RoutedNavigationSnapshotResult {
        let routing = match self.navigation_domains.route_snapshot(interaction_domain_id, explicitly_scoped_root) {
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

        // Revalidate the same routing decision before accepting its host/surface snapshot.
        let second_routing = self.navigation_domains.route_snapshot(interaction_domain_id, explicitly_scoped_root);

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

        if second_host_generation != host.generation() || second_root.orchestration_generation() != orchestration_generation {
            return RoutedNavigationSnapshotResult::Retry;
        }

        RoutedNavigationSnapshotResult::Snapshot(RoutedNavigationSnapshot {
            routing,
            host,
            orchestration_generation,
        })
    }

    /// Resolve and authorize an intent for the captured routed target.
    ///
    /// Call before acquiring a domain transition token. Revalidates routing,
    /// root residency and host/surface generations before evaluating the root's
    /// application guard. A changed observation returns
    /// [`NavigationAuthorizationResult::Retry`].
    /// The opaque context and optional context generation belong to the caller;
    /// authorization grants candidate permission, not execution or delegation.
    pub fn authorize_routed_navigation(
        &self,
        registry: &NavigationRootRegistry,
        snapshot: &RoutedNavigationSnapshot,
        intent: NavigationIntent,
        context: Option<&dyn Any>,
        guard_context_generation: Option<NavigationGuardContextGeneration>,
    ) -> NavigationAuthorizationResult {
        let scoped_root = snapshot.routing.explicitly_scoped.then_some(snapshot.routing.root_id);

        // Reject a changed routing decision before reaching the target host.
        if self.navigation_domains.route_snapshot(snapshot.routing.interaction_domain_id, scoped_root)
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

        // Host and surface generations must still belong to this captured target.
        if current_host_generation != snapshot.host.generation() || root.orchestration_generation() != snapshot.orchestration_generation {
            return NavigationAuthorizationResult::Retry;
        }

        root.nav_host().authorize(&snapshot.host, intent, context, guard_context_generation)
    }

    /// Prepare navigation into an existing registered, root-owned focus domain.
    ///
    /// Acquires the domain token once, revalidates the captured route and
    /// host/surface/context generations, and prepares host, surface, association,
    /// focus activation and router work. An active overlay requires an explicit
    /// exit variant. Use the graph variant when focus membership must change.
    /// No application guard runs here; commit or drop retains the same token
    /// until all prepared publication or cleanup is complete.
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
    ) -> Result<PreparedRoutedNavigationTransaction<'compositor, 'focus>, RoutedNavigationPreparationError> {
        let guard = self.overlay_domains.begin_domain_transition(snapshot.routing.interaction_domain_id)?;
        let focus_binding_port = self
            .navigation_domains
            .focus_binding_port_for_routed_snapshot_guarded(&guard, &snapshot.routing)?;

        // Overlay exit requires its explicit compound variant; do not silently close a stack.
        if let Some(active_overlay) = self.overlay_domains.active_binding_guarded(&guard)? {
            return Err(RoutedNavigationPreparationError::ActiveOverlayRequiresExit(active_overlay));
        }

        let root = registry
            .root_mut(snapshot.routing.root_id)
            .ok_or(RoutedNavigationPreparationError::RegistryRootUnavailable(snapshot.routing.root_id))?;

        // Preparation must retain the captured surface generation.
        if root.orchestration_generation() != snapshot.orchestration_generation {
            return Err(RoutedNavigationPreparationError::Surface(NavigationSurfacePreparationError::StaleGeneration));
        }

        let host_commit = root.prepare_host_commit_guarded(authorization, snapshot.host.generation(), current_guard_context_generation, &guard)?;
        let surface_transition = root.prepare_navigation_surface_transition_guarded(&host_commit, snapshot.orchestration_generation, compositor, &guard)?;

        // Bind the future active surface to the explicitly supplied focus domain.
        let binding_replacement = focus_binding_port.prepare_replace_guarded(
            &guard,
            snapshot.routing.focus_binding.navigation_surface_id,
            surface_transition.next_active_surface(),
            target_focus_domain,
        )?;

        // Central focus authority prepares activation; association alone is not focus.
        let focus_manager = &mut interaction_domains
            .state_mut(snapshot.routing.interaction_domain_id)
            .ok_or(FocusAuthorityError::CapabilityMismatch)?
            .focus_manager;
        let focus_activation = FocusResolver::new().prepare_focus_domain_activation(guard.focus_capability(), focus_manager, target_focus_domain)?;

        let router_commit = self
            .navigation_domains
            .prepare_routed_navigation_guarded(&guard, &snapshot.routing, binding_replacement.testimony())?;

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

    /// Prepare navigation with one focus-graph and root-membership change.
    ///
    /// Addition and complete-subtree removal slices cannot both be empty.
    /// The next focus domain and optional active-domain replacement must satisfy
    /// the prepared graph and root-owned association checks; no replacement is
    /// inferred. An active overlay requires the combined overlay/graph variant.
    /// All participants prepare under one token before any visible publication.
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
    ) -> Result<PreparedRoutedNavigationFocusGraphTransaction<'compositor, 'focus>, RoutedNavigationPreparationError> {
        if focus_domain_additions.is_empty() && complete_focus_subtree_removals.is_empty() {
            return Err(RoutedNavigationPreparationError::EmptyFocusGraphChange);
        }

        let guard = self.overlay_domains.begin_domain_transition(snapshot.routing.interaction_domain_id)?;
        let focus_binding_port = self
            .navigation_domains
            .focus_binding_port_for_routed_snapshot_guarded(&guard, &snapshot.routing)?;

        // Overlay exit requires its explicit compound variant; do not silently close a stack.
        if let Some(active_overlay) = self.overlay_domains.active_binding_guarded(&guard)? {
            return Err(RoutedNavigationPreparationError::ActiveOverlayRequiresExit(active_overlay));
        }

        let root = registry
            .root_mut(snapshot.routing.root_id)
            .ok_or(RoutedNavigationPreparationError::RegistryRootUnavailable(snapshot.routing.root_id))?;

        // Preparation must retain the captured surface generation.
        if root.orchestration_generation() != snapshot.orchestration_generation {
            return Err(RoutedNavigationPreparationError::Surface(NavigationSurfacePreparationError::StaleGeneration));
        }

        let host_commit = root.prepare_host_commit_guarded(authorization, snapshot.host.generation(), current_guard_context_generation, &guard)?;
        let surface_transition = root.prepare_navigation_surface_transition_guarded(&host_commit, snapshot.orchestration_generation, compositor, &guard)?;

        // Prepare the single focus graph before deriving owned-domain testimony.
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

        // Use the exact prepared graph for the root's owned-domain/current-surface change.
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

        // Reserve root claims from the same graph and binding preparation.
        let router_commit = self.navigation_domains.prepare_root_focus_membership_change_guarded(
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

    /// Prepare navigation together with an explicit exit from this root's overlay.
    ///
    /// Requires an active stack owned by the captured root; absent or peer-owned
    /// activity is refused. The supplied disposition and existing target focus
    /// domain feed one overlay/focus exit, association replacement and host/surface
    /// transaction. No peer stack is consumed or implicitly reactivated.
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
    ) -> Result<PreparedRoutedNavigationOverlayExitTransaction<'compositor, 'focus>, RoutedNavigationPreparationError> {
        let guard = self.overlay_domains.begin_domain_transition(snapshot.routing.interaction_domain_id)?;
        let focus_binding_port = self
            .navigation_domains
            .focus_binding_port_for_routed_snapshot_guarded(&guard, &snapshot.routing)?;

        // An explicit exit requires the currently active stack of this routed owner.
        let active_overlay = self
            .overlay_domains
            .active_binding_guarded(&guard)?
            .ok_or(OverlayDomainError::OwnerInactive(snapshot.routing.overlay_owner_id))?;

        // Never consume a peer owner's active overlay as this root's exit.
        if active_overlay.owner_id != snapshot.routing.overlay_owner_id {
            return Err(RoutedNavigationPreparationError::ActivePeerOverlay(active_overlay));
        }

        let overlay_exit = self.overlay_domains.prepare_deactivation_to_domain(
            &guard,
            interaction_domains,
            snapshot.routing.overlay_owner_id,
            disposition,
            target_focus_domain,
        )?;

        let root = registry
            .root_mut(snapshot.routing.root_id)
            .ok_or(RoutedNavigationPreparationError::RegistryRootUnavailable(snapshot.routing.root_id))?;

        // Preparation must retain the captured surface generation.
        if root.orchestration_generation() != snapshot.orchestration_generation {
            return Err(RoutedNavigationPreparationError::Surface(NavigationSurfacePreparationError::StaleGeneration));
        }

        let host_commit = root.prepare_host_commit_guarded(authorization, snapshot.host.generation(), current_guard_context_generation, &guard)?;
        let surface_transition = root.prepare_navigation_surface_transition_with_overlay_exit(
            &host_commit,
            snapshot.orchestration_generation,
            compositor,
            overlay_exit.surface_exit_testimony(),
            &guard,
        )?;

        // Bind the future active surface to the explicitly supplied focus domain.
        let binding_replacement = focus_binding_port.prepare_replace_guarded(
            &guard,
            snapshot.routing.focus_binding.navigation_surface_id,
            surface_transition.next_active_surface(),
            target_focus_domain,
        )?;

        let router_commit = self
            .navigation_domains
            .prepare_routed_navigation_guarded(&guard, &snapshot.routing, binding_replacement.testimony())?;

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

    /// Prepare one combined owner-overlay exit and focus-graph navigation change.
    ///
    /// Requires a nonempty addition/removal change and this root's active stack.
    /// One compound overlay/focus preparation supplies both graph and surface-exit
    /// testimony; it is not paired with a second independent focus plan.
    /// The next focus domain, optional active replacement, binding and root claims
    /// are checked against that exact graph before the transaction can publish.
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
    ) -> Result<PreparedRoutedNavigationOverlayFocusGraphTransaction<'compositor, 'focus>, RoutedNavigationPreparationError> {
        if focus_domain_additions.is_empty() && complete_focus_subtree_removals.is_empty() {
            return Err(RoutedNavigationPreparationError::EmptyFocusGraphChange);
        }

        let guard = self.overlay_domains.begin_domain_transition(snapshot.routing.interaction_domain_id)?;
        let focus_binding_port = self
            .navigation_domains
            .focus_binding_port_for_routed_snapshot_guarded(&guard, &snapshot.routing)?;

        // An explicit exit requires the currently active stack of this routed owner.
        let active_overlay = self
            .overlay_domains
            .active_binding_guarded(&guard)?
            .ok_or(OverlayDomainError::OwnerInactive(snapshot.routing.overlay_owner_id))?;

        // Never consume a peer owner's active overlay as this root's exit.
        if active_overlay.owner_id != snapshot.routing.overlay_owner_id {
            return Err(RoutedNavigationPreparationError::ActivePeerOverlay(active_overlay));
        }

        // Use one combined overlay/focus-graph preparation, not a second focus plan.
        let overlay_graph = self.overlay_domains.prepare_deactivate_for_focus_graph_mutation_guarded(
            &guard,
            interaction_domains,
            snapshot.routing.overlay_owner_id,
            disposition,
            focus_domain_additions,
            complete_focus_subtree_removals,
            optional_replacement_active_domain,
        )?;

        let root = registry
            .root_mut(snapshot.routing.root_id)
            .ok_or(RoutedNavigationPreparationError::RegistryRootUnavailable(snapshot.routing.root_id))?;

        // Preparation must retain the captured surface generation.
        if root.orchestration_generation() != snapshot.orchestration_generation {
            return Err(RoutedNavigationPreparationError::Surface(NavigationSurfacePreparationError::StaleGeneration));
        }

        let host_commit = root.prepare_host_commit_guarded(authorization, snapshot.host.generation(), current_guard_context_generation, &guard)?;
        let surface_transition = root.prepare_navigation_surface_transition_with_overlay_exit(
            &host_commit,
            snapshot.orchestration_generation,
            compositor,
            overlay_graph.surface_exit_testimony(),
            &guard,
        )?;

        // Use the exact prepared graph for the root's owned-domain/current-surface change.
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

        // Reserve root claims from the same graph and binding preparation.
        let router_commit = self.navigation_domains.prepare_root_focus_membership_change_guarded(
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

    /// Prepare explicit delegation from the effective source to one eligible target root.
    ///
    /// Both roots remain in this interaction domain. The router checks current
    /// source, target eligibility and cycles; registry surfaces must match its
    /// captured destination association. An active source overlay uses the supplied
    /// disposition and an explicit surface exit; an already active destination
    /// overlay is retained. Any unrelated active owner is refused.
    /// One token covers all prepared routing, focus and optional surface work.
    /// No host navigation guard or history commit is performed by this operation.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare_delegation<'compositor, 'focus>(
        &self,
        interaction_domains: &'focus mut InteractionDomains,
        registry: &mut NavigationRootRegistry,
        compositor: &'compositor mut Compositor,
        interaction_domain_id: InteractionDomainId,
        source_root: NavigationRootId,
        target_root: NavigationRootId,
        source_overlay_disposition: OverlayDisposition,
    ) -> Result<PreparedNavigationDelegation<'compositor, 'focus>, NavigationDelegationError> {
        if interaction_domains.state(interaction_domain_id).is_none() {
            return Err(NavigationDelegationError::UnknownInteractionDomain(interaction_domain_id));
        }

        let guard = self.overlay_domains.begin_domain_transition(interaction_domain_id)?;
        let prepared_router = self.navigation_domains.prepare_delegation_guarded(&guard, source_root, target_root)?;
        let frame = prepared_router.frame();

        // Retain the source generation and validate the captured destination surface.
        let source_generation = registry
            .root(frame.source_root)
            .map(|root| root.orchestration_generation())
            .ok_or(NavigationDelegationError::RegistryRootUnavailable(frame.source_root))?;
        let target_root_orchestrator = registry
            .root(frame.target_root)
            .ok_or(NavigationDelegationError::RegistryRootUnavailable(frame.target_root))?;

        if target_root_orchestrator.surface_for_node(target_root_orchestrator.current_node())
            != Some(prepared_router.destination_focus_binding().navigation_surface_id)
        {
            return Err(NavigationDelegationError::RegistryFocusSurfaceMismatch(frame.target_root));
        }

        // Prepare focus or the explicit source-overlay exit for this destination.
        let target_focus_domain = prepared_router.destination_focus_binding().focus_domain_id;
        let active_overlay = self.overlay_domains.active_binding_guarded(&guard)?;
        let (focus_transition, surface_exit) = match active_overlay {
            None => {
                let focus_manager = &mut interaction_domains
                    .state_mut(interaction_domain_id)
                    .expect("delegation domain was validated")
                    .focus_manager;
                let activation = FocusResolver::new().prepare_focus_domain_activation(guard.focus_capability(), focus_manager, target_focus_domain)?;
                (PreparedNavigationContextFocus::Activation(activation), None)
            }
            Some(active) if active.owner_id == prepared_router.source_owner_id() => {
                let overlay_exit = self.overlay_domains.prepare_deactivation_to_domain(
                    &guard,
                    interaction_domains,
                    active.owner_id,
                    source_overlay_disposition,
                    target_focus_domain,
                )?;

                let surface_exit = registry
                    .root_mut(frame.source_root)
                    .ok_or(NavigationDelegationError::RegistryRootUnavailable(frame.source_root))?
                    .prepare_overlay_surface_exit(source_generation, compositor, overlay_exit.surface_exit_testimony())?;
                (PreparedNavigationContextFocus::OverlayExit(overlay_exit), Some(surface_exit))
            }
            Some(active) if active.owner_id == prepared_router.target_owner_id() => (PreparedNavigationContextFocus::RetainedDestinationOverlay, None),
            Some(active) => return Err(NavigationDelegationError::ActivePeerOverlay(active)),
        };

        Ok(PreparedNavigationDelegation {
            application: self.clone(),
            router: Some(prepared_router),
            focus_transition: Some(focus_transition),
            surface_exit,
            guard: Some(guard),
            completed: false,
        })
    }

    /// Prepare return through the current top delegation frame of this domain.
    ///
    /// The router checks the suspended source and current target, and the registry
    /// revalidates the captured source surface/focus association. An active target
    /// overlay uses the supplied disposition and explicit surface exit; any other
    /// active overlay owner is refused. This path does not retain a destination
    /// overlay or choose another frame. Commit or drop keeps the same domain token
    /// until all prepared participants have published or been abandoned.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare_delegation_return<'compositor, 'focus>(
        &self,
        interaction_domains: &'focus mut InteractionDomains,
        registry: &mut NavigationRootRegistry,
        compositor: &'compositor mut Compositor,
        interaction_domain_id: InteractionDomainId,
        target_overlay_disposition: OverlayDisposition,
    ) -> Result<PreparedNavigationDelegationReturn<'compositor, 'focus>, NavigationDelegationError> {
        if interaction_domains.state(interaction_domain_id).is_none() {
            return Err(NavigationDelegationError::UnknownInteractionDomain(interaction_domain_id));
        }

        let guard = self.overlay_domains.begin_domain_transition(interaction_domain_id)?;
        let prepared_router = self.navigation_domains.prepare_delegation_return_guarded(&guard)?;
        let frame = prepared_router.frame();

        // Retain the target generation and validate the captured return destination.
        let target_generation = registry
            .root(frame.target_root)
            .map(|root| root.orchestration_generation())
            .ok_or(NavigationDelegationError::RegistryRootUnavailable(frame.target_root))?;
        let source_root_orchestrator = registry
            .root(frame.source_root)
            .ok_or(NavigationDelegationError::RegistryRootUnavailable(frame.source_root))?;

        if source_root_orchestrator.surface_for_node(source_root_orchestrator.current_node())
            != Some(prepared_router.destination_focus_binding().navigation_surface_id)
        {
            return Err(NavigationDelegationError::RegistryFocusSurfaceMismatch(frame.source_root));
        }

        // Prepare focus or the explicit target-overlay exit for the return.
        let source_focus_domain = prepared_router.destination_focus_binding().focus_domain_id;
        let active_overlay = self.overlay_domains.active_binding_guarded(&guard)?;
        let (focus_transition, surface_exit) = match active_overlay {
            None => {
                let focus_manager = &mut interaction_domains
                    .state_mut(interaction_domain_id)
                    .expect("delegation-return domain was validated")
                    .focus_manager;
                let activation = FocusResolver::new().prepare_focus_domain_activation(guard.focus_capability(), focus_manager, source_focus_domain)?;
                (PreparedNavigationContextFocus::Activation(activation), None)
            }
            Some(active) if active.owner_id == prepared_router.target_owner_id() => {
                let overlay_exit = self.overlay_domains.prepare_deactivation_to_domain(
                    &guard,
                    interaction_domains,
                    active.owner_id,
                    target_overlay_disposition,
                    source_focus_domain,
                )?;

                let surface_exit = registry
                    .root_mut(frame.target_root)
                    .ok_or(NavigationDelegationError::RegistryRootUnavailable(frame.target_root))?
                    .prepare_overlay_surface_exit(target_generation, compositor, overlay_exit.surface_exit_testimony())?;
                (PreparedNavigationContextFocus::OverlayExit(overlay_exit), Some(surface_exit))
            }
            Some(active) => return Err(NavigationDelegationError::ActivePeerOverlay(active)),
        };

        Ok(PreparedNavigationDelegationReturn {
            application: self.clone(),
            router: Some(prepared_router),
            focus_transition: Some(focus_transition),
            surface_exit,
            guard: Some(guard),
            completed: false,
        })
    }

    /// Prepare one root's hidden registry entry, overlay owner and initial focus graph.
    ///
    /// Requires the existing interaction domain, a matching owner port and unused
    /// root/owner/focus-port identities. All fallible participants prepare under
    /// one domain token. Initial focus activation is requested only when the
    /// current focus manager has no active domain; existing focus is not stolen.
    /// The returned value publishes admission only on commit; dropping it releases
    /// its reservations and staged root before releasing the token.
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
    ) -> Result<PreparedNavigationRootAdmission<'registry, 'compositor, 'focus>, NavigationRootAdmissionError> {
        if interaction_domains.state(interaction_domain_id).is_none() {
            return Err(NavigationRootAdmissionError::UnknownInteractionDomain(interaction_domain_id));
        }

        // Keep the overlay owner inside the explicitly selected interaction domain.
        if overlay_owner_port.interaction_domain_id() != interaction_domain_id {
            return Err(NavigationRootAdmissionError::OwnerInteractionDomainMismatch);
        }

        let guard = self.overlay_domains.begin_domain_transition(interaction_domain_id)?;
        self.navigation_domains
            .validate_root_admission_absence_guarded(&guard, root_id, overlay_owner_port.owner_id(), focus_binding_port_id)?;

        // Stage the hidden root before preparing its associated owners.
        let mut prepared_root = registry.prepare_create_root(root_id, host, viewport, compositor, allocator)?;
        prepared_root.prepare_application_participation(&guard)?;
        let prepared_initial_surface = prepared_root.current_surface();

        let prepared_owner = self
            .overlay_domains
            .prepare_owner_registration(overlay_owner_port, OverlayActivationAdmission::RouterEligibilityRequired)?;

        // Prepare one initial focus graph without replacing existing active focus.
        let focus_manager = &mut interaction_domains
            .state_mut(interaction_domain_id)
            .expect("interaction domain was validated before root preparation")
            .focus_manager;
        let optional_initial_activation = focus_manager.active_focus_domain().is_none().then_some(initial_focus_domain_id);
        let resolver = FocusResolver::new();
        let prepared_focus_graph = resolver.prepare_focus_domain_graph_mutation(
            guard.focus_capability(),
            focus_manager,
            initial_focus_domain_additions,
            &[],
            vec![],
            optional_initial_activation,
        )?;

        // Derive the root association from that exact prepared focus graph.
        let prepared_focus_binding = NavigationRootFocusBindingPort::prepare_create_guarded(
            &guard,
            prepared_root.root_id(),
            focus_binding_port_id,
            prepared_initial_surface,
            initial_focus_domain_id,
            prepared_focus_graph.testimony(),
        )?;

        let prepared_router_association = self.navigation_domains.prepare_root_association_guarded(
            &guard,
            prepared_root.root_id(),
            prepared_owner.owner_id(),
            prepared_focus_binding.testimony(),
            prepared_focus_graph.testimony(),
        )?;

        Ok(PreparedNavigationRootAdmission {
            application:                 self.clone(),
            prepared_router_association: Some(prepared_router_association),
            prepared_focus_binding:      Some(prepared_focus_binding),
            prepared_focus_graph:        Some(prepared_focus_graph),
            prepared_owner:              Some(prepared_owner),
            prepared_root:               Some(prepared_root),
            guard:                       Some(guard),
            completed:                   false,
        })
    }

    /// Prepare complete retirement of one root and every declared projection consumer.
    ///
    /// Supply exactly one remove/replace plan per current root consumer and the
    /// explicit access for each referenced window. Replacements cannot retain the
    /// root. Preparation validates registry/surface identity, delegation unwind,
    /// replacement focus/primed-root choices and all owner removals under one token.
    /// Peer overlay handling follows the explicit delegation plan; a peer overlay
    /// with an unrelated requested primed replacement is refused.
    /// Commit clears or replaces consumers before routing/owner removal and surface
    /// teardown. Dropping the prepared transaction publishes no retirement.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare_root_retirement<'registry, 'compositor, 'focus, 'windows>(
        &self,
        interaction_domains: &'focus mut InteractionDomains,
        registry: &'registry mut NavigationRootRegistry,
        compositor: &'compositor mut Compositor,
        projection_bindings: &FrameProjectionBindingRegistry,
        mut projection_windows: Vec<FrameProjectionWindowAccess<'windows>>,
        projection_plans: Vec<FrameProjectionRootConsumerPlan>,
        interaction_domain_id: InteractionDomainId,
        root_id: NavigationRootId,
        replacement_primed_root: Option<NavigationRootId>,
    ) -> Result<PreparedNavigationRootRetirement<'registry, 'compositor, 'focus, 'windows>, NavigationRootRetirementError> {
        if interaction_domains.state(interaction_domain_id).is_none() {
            return Err(NavigationRootRetirementError::UnknownInteractionDomain(interaction_domain_id));
        }

        let guard = self.overlay_domains.begin_domain_transition(interaction_domain_id)?;
        let delegation_plan = self
            .navigation_domains
            .root_delegation_retirement_plan_guarded(&guard, root_id, replacement_primed_root)?;
        let retirement_snapshot = self.navigation_domains.root_retirement_snapshot_guarded(&guard, root_id)?;
        let root = registry.root(root_id).ok_or(NavigationRootRetirementError::RegistryRootUnavailable(root_id))?;
        let root_generation = root.orchestration_generation();

        // Revalidate the root's surface against its captured focus association.
        if root.surface_for_node(root.current_node()) != Some(retirement_snapshot.focus_binding().navigation_surface_id) {
            return Err(NavigationRootRetirementError::RegistryFocusSurfaceMismatch(root_id));
        }

        // Retain the current effective root needed for an explicit delegation unwind.
        let delegation_current = if delegation_plan.requires_delegation_unwind() {
            let current_root = delegation_plan
                .current_effective_root()
                .ok_or(NavigationRootRetirementError::Router(NavigationDomainRouterError::PreparedValueMismatch))?;

            if current_root == root_id {
                Some((current_root, retirement_snapshot.overlay_owner_id(), root_generation))
            } else {
                let current = self.navigation_domains.root_retirement_snapshot_guarded(&guard, current_root)?;
                let current_registry_root = registry
                    .root(current_root)
                    .ok_or(NavigationRootRetirementError::RegistryRootUnavailable(current_root))?;

                if current_registry_root.surface_for_node(current_registry_root.current_node()) != Some(current.focus_binding().navigation_surface_id) {
                    return Err(NavigationRootRetirementError::RegistryFocusSurfaceMismatch(current_root));
                }

                Some((current_root, current.overlay_owner_id(), current_registry_root.orchestration_generation()))
            }
        } else {
            None
        };

        // Derive the final focus target from the explicit retirement/delegation plan.
        let final_focus_root = if delegation_plan.requires_delegation_unwind() {
            delegation_plan.final_effective_root()
        } else {
            replacement_primed_root
        };

        let final_effective_focus_domain = match final_focus_root {
            Some(final_root) if final_root != root_id => {
                let replacement = self.navigation_domains.root_retirement_snapshot_guarded(&guard, final_root)?;
                let replacement_root = registry
                    .root(final_root)
                    .ok_or(NavigationRootRetirementError::RegistryRootUnavailable(final_root))?;

                if replacement_root.surface_for_node(replacement_root.current_node()) != Some(replacement.focus_binding().navigation_surface_id) {
                    return Err(NavigationRootRetirementError::RegistryFocusSurfaceMismatch(final_root));
                }

                Some(replacement.focus_binding().focus_domain_id)
            }
            Some(_) => {
                return Err(NavigationRootRetirementError::Router(NavigationDomainRouterError::PreparedValueMismatch));
            }
            None => None,
        };

        // Validate domain-local projection access before reserving consumer changes.
        let mut window_ids = HashSet::new();
        for window in &projection_windows {
            if window.interaction_domain_id != interaction_domain_id {
                return Err(NavigationRootRetirementError::Projection(FrameProjectionBindingError::WindowDomainMismatch));
            }

            // Supply one access record per window identity.
            if !window_ids.insert(window.window_id) {
                return Err(NavigationRootRetirementError::DuplicateProjectionWindow(window.window_id));
            }
        }

        let consumers = projection_bindings.root_consumers(&guard, root_id)?;
        let mut plan_keys = HashSet::new();
        for plan in &projection_plans {
            if !plan_keys.insert(plan.key) {
                return Err(NavigationRootRetirementError::DuplicateProjectionPlan(plan.key));
            }
        }

        // Every current consumer requires exactly one explicit remove/replace plan.
        if plan_keys != consumers {
            return Err(NavigationRootRetirementError::ProjectionPlanMismatch);
        }

        // Reserve projection changes while all source owners are still available.
        let focus_resolver = FocusResolver::new();
        let authorities = FrameProjectionAuthorityAccess::new(interaction_domains, &self.overlay_domains, &focus_resolver)
            .with_registered_roots(registry, &self.navigation_domains);
        let mut projection_mutations = Vec::with_capacity(projection_plans.len());
        for plan in projection_plans {
            if plan.replacement.as_ref().is_some_and(|binding| binding.references_root(root_id)) {
                return Err(NavigationRootRetirementError::ReplacementReferencesRetiringRoot(plan.key));
            }

            let window = projection_windows
                .iter()
                .find(|window| window.window_id == plan.key.window_id)
                .ok_or(NavigationRootRetirementError::MissingProjectionWindow(plan.key.window_id))?;
            let (_, epoch) = projection_bindings
                .guard_identity(plan.key)
                .ok_or(FrameProjectionBindingError::UnknownBinding(plan.key))?;
            let prepared = projection_bindings.prepare_remove_or_replace_guarded(authorities, window, plan.key, epoch, plan.replacement, &guard)?;
            projection_mutations.push(prepared);
        }

        let mut retiring_focus_domains = retirement_snapshot.focus_binding().owned_focus_domains.iter().copied().collect::<Vec<_>>();
        retiring_focus_domains.sort_by_key(|domain_id| domain_id.0);

        let replacement_focus_domain = interaction_domains
            .state(interaction_domain_id)
            .and_then(|state| state.focus_manager.active_focus_domain())
            .filter(|active_domain| retiring_focus_domains.contains(active_domain))
            .and(final_effective_focus_domain);

        // Prepare focus retirement from the exact retired ownership set.
        let active_overlay = self.overlay_domains.active_binding_guarded(&guard)?;
        let prepared_focus_retirement = if delegation_plan.requires_delegation_unwind() {
            match active_overlay {
                Some(active) => {
                    let (_, expected_owner, _) =
                        delegation_current.ok_or(NavigationRootRetirementError::Router(NavigationDomainRouterError::PreparedValueMismatch))?;

                    if active.owner_id != expected_owner {
                        return Err(NavigationRootRetirementError::ActiveDelegationOverlayOwnerMismatch { expected_owner, active });
                    }

                    let prepared = self.overlay_domains.prepare_deactivate_for_focus_retirement_transition_guarded(
                        &guard,
                        interaction_domains,
                        active.owner_id,
                        OverlayDisposition::Dismiss,
                        &retiring_focus_domains,
                        final_effective_focus_domain,
                    )?;

                    if active.owner_id == retirement_snapshot.overlay_owner_id() {
                        PreparedNavigationFocusRetirement::RetiringOwnerOverlay(prepared)
                    } else {
                        PreparedNavigationFocusRetirement::PeerOverlay(prepared)
                    }
                }
                None => {
                    let focus_manager = &mut interaction_domains
                        .state_mut(interaction_domain_id)
                        .expect("retirement domain was validated")
                        .focus_manager;
                    PreparedNavigationFocusRetirement::Direct(FocusResolver::new().prepare_focus_domain_retirement_transition_refs(
                        guard.focus_capability(),
                        focus_manager,
                        &retiring_focus_domains,
                        &[],
                        final_effective_focus_domain,
                    )?)
                }
            }
        } else {
            match active_overlay {
                Some(active) if active.owner_id == retirement_snapshot.overlay_owner_id() => {
                    let prepared = self.overlay_domains.prepare_deactivate_for_focus_retirement_guarded(
                        &guard,
                        interaction_domains,
                        active.owner_id,
                        OverlayDisposition::Dismiss,
                        &retiring_focus_domains,
                        replacement_focus_domain,
                    )?;
                    PreparedNavigationFocusRetirement::RetiringOwnerOverlay(prepared)
                }
                Some(active) => {
                    if replacement_primed_root.is_some() {
                        return Err(NavigationRootRetirementError::ActivePeerOverlayWithReplacement(active));
                    }

                    let focus_manager = &mut interaction_domains
                        .state_mut(interaction_domain_id)
                        .expect("retirement domain was validated")
                        .focus_manager;
                    PreparedNavigationFocusRetirement::Direct(FocusResolver::new().prepare_focus_domain_retirement(
                        guard.focus_capability(),
                        focus_manager,
                        &retiring_focus_domains,
                        vec![],
                        None,
                    )?)
                }
                None => {
                    let focus_manager = &mut interaction_domains
                        .state_mut(interaction_domain_id)
                        .expect("retirement domain was validated")
                        .focus_manager;
                    PreparedNavigationFocusRetirement::Direct(FocusResolver::new().prepare_focus_domain_retirement(
                        guard.focus_capability(),
                        focus_manager,
                        &retiring_focus_domains,
                        vec![],
                        replacement_focus_domain,
                    )?)
                }
            }
        };

        // Retire the association and root claims from the same focus testimony.
        let focus_binding_port = retirement_snapshot.focus_binding_port().clone();
        let prepared_focus_binding_retirement = focus_binding_port.prepare_retire_guarded(&guard, prepared_focus_retirement.testimony())?;
        let prepared_router_retirement = self.navigation_domains.prepare_root_retirement_guarded(
            &guard,
            root_id,
            retirement_snapshot.router_generation(),
            prepared_focus_binding_retirement.testimony(),
            prepared_focus_retirement.testimony(),
            &delegation_plan,
        )?;

        // Reserve overlay-owner removal with its matching focus-retirement path.
        let prepared_owner_unregistration = match &prepared_focus_retirement {
            PreparedNavigationFocusRetirement::RetiringOwnerOverlay(prepared) => self
                .overlay_domains
                .prepare_owner_unregistration_after_focus_retirement_guarded(&guard, prepared)?,
            PreparedNavigationFocusRetirement::Direct(_) | PreparedNavigationFocusRetirement::PeerOverlay(_) => self
                .overlay_domains
                .prepare_owner_unregistration(&guard, retirement_snapshot.overlay_owner_id())?,
        };

        // Capture only overlay exits consumed by this retirement.
        let retiring_root_overlay_exit = match &prepared_focus_retirement {
            PreparedNavigationFocusRetirement::RetiringOwnerOverlay(prepared) => Some(prepared.surface_exit_testimony()),
            PreparedNavigationFocusRetirement::Direct(_) | PreparedNavigationFocusRetirement::PeerOverlay(_) => None,
        };
        let peer_overlay_exit = match &prepared_focus_retirement {
            PreparedNavigationFocusRetirement::PeerOverlay(prepared) => {
                let (peer_root, _, expected_generation) = delegation_current.expect("prepared peer overlay retirement has a delegated current root");
                Some(RootTeardownPeerOverlayExit {
                    root_id: peer_root,
                    expected_generation,
                    testimony: prepared.surface_exit_testimony(),
                })
            }
            PreparedNavigationFocusRetirement::Direct(_) | PreparedNavigationFocusRetirement::RetiringOwnerOverlay(_) => None,
        };

        // Prepare complete surface teardown after every logical participant is reserved.
        let prepared_surface_teardown = registry.prepare_root_surface_teardown_with_overlay_exits(
            root_id,
            root_generation,
            compositor,
            retiring_root_overlay_exit,
            peer_overlay_exit,
            &guard,
        )?;

        projection_windows.sort_by_key(|window| window.window_id.0);
        projection_mutations.sort_by_key(|prepared| {
            let key = prepared.key();
            (key.window_id.0, key.node_id.0)
        });

        Ok(PreparedNavigationRootRetirement {
            application: self.clone(),
            root_id,
            projection_bindings: projection_bindings.clone(),
            projection_windows,
            projection_mutations,
            prepared_router_retirement: Some(prepared_router_retirement),
            focus_binding_port,
            prepared_focus_binding_retirement: Some(prepared_focus_binding_retirement),
            prepared_focus_retirement: Some(prepared_focus_retirement),
            prepared_owner_unregistration: Some(prepared_owner_unregistration),
            prepared_surface_teardown: Some(prepared_surface_teardown),
            guard: Some(guard),
            completed: false,
        })
    }

    /// Prepare removal of one complete interaction domain and its navigation roots.
    ///
    /// Captures the router's complete root set, reserves removal of every current
    /// domain projection consumer, and prepares focus, root associations, overlay
    /// owners, router, surfaces and both domain registrations under one token.
    /// An active overlay must belong to a root in that captured domain. Consumer
    /// window access is explicit, domain-matching and duplicate-free.
    /// The returned transaction commits the complete retirement or abandons its
    /// preparations on drop; it never retires another domain implicitly.
    pub fn prepare_domain_retirement<'registry, 'compositor, 'domains, 'windows>(
        &self,
        interaction_domains: &'domains mut InteractionDomains,
        registry: &'registry mut NavigationRootRegistry,
        compositor: &'compositor mut Compositor,
        projection_bindings: &FrameProjectionBindingRegistry,
        mut projection_windows: Vec<FrameProjectionWindowAccess<'windows>>,
        interaction_domain_id: InteractionDomainId,
    ) -> Result<PreparedNavigationDomainRetirement<'registry, 'compositor, 'domains, 'windows>, NavigationDomainRetirementError> {
        if interaction_domains.state(interaction_domain_id).is_none() {
            return Err(NavigationDomainRetirementError::UnknownInteractionDomain(interaction_domain_id));
        }

        let guard = self.overlay_domains.begin_domain_transition(interaction_domain_id)?;
        let prepared_interaction_domain_unregistration = interaction_domains
            .prepare_domain_unregistration(interaction_domain_id)
            .ok_or(NavigationDomainRetirementError::InteractionDomainWindowMismatch(interaction_domain_id))?;
        let retirement_snapshot = self.navigation_domains.domain_retirement_snapshot_guarded(&guard)?;

        let mut surface_requests = Vec::with_capacity(retirement_snapshot.roots().len());
        for root_snapshot in retirement_snapshot.roots() {
            let root = registry
                .root(root_snapshot.root_id())
                .ok_or(NavigationDomainRetirementError::RegistryRootUnavailable(root_snapshot.root_id()))?;

            if root.surface_for_node(root.current_node()) != Some(root_snapshot.focus_binding().navigation_surface_id) {
                return Err(NavigationDomainRetirementError::RegistryFocusSurfaceMismatch(root_snapshot.root_id()));
            }

            surface_requests.push(DomainRootSurfaceTeardownRequest {
                root_id:             root_snapshot.root_id(),
                expected_generation: root.orchestration_generation(),
            });
        }

        // Validate domain-local projection access before reserving consumer removal.
        let mut window_ids = HashSet::new();
        for window in &projection_windows {
            if window.interaction_domain_id != interaction_domain_id {
                return Err(NavigationDomainRetirementError::Projection(FrameProjectionBindingError::WindowDomainMismatch));
            }

            // Supply one access record per window identity.
            if !window_ids.insert(window.window_id) {
                return Err(NavigationDomainRetirementError::DuplicateProjectionWindow(window.window_id));
            }
        }

        let mut consumers = projection_bindings
            .domain_consumers(&guard, interaction_domain_id)?
            .into_iter()
            .collect::<Vec<_>>();
        consumers.sort_by_key(|key| (key.window_id.0, key.node_id.0));

        // Reserve removal of every current consumer before retiring its sources.
        let focus_resolver = FocusResolver::new();
        let authorities = FrameProjectionAuthorityAccess::new(interaction_domains, &self.overlay_domains, &focus_resolver)
            .with_registered_roots(registry, &self.navigation_domains);
        let mut projection_mutations = Vec::with_capacity(consumers.len());
        for key in consumers {
            let window = projection_windows
                .iter()
                .find(|window| window.window_id == key.window_id)
                .ok_or(NavigationDomainRetirementError::MissingProjectionWindow(key.window_id))?;
            let (_, epoch) = projection_bindings
                .guard_identity(key)
                .ok_or(FrameProjectionBindingError::UnknownBinding(key))?;
            projection_mutations.push(projection_bindings.prepare_remove_or_replace_guarded(authorities, window, key, epoch, None, &guard)?);
        }

        let mut retiring_focus_domains = interaction_domains
            .state(interaction_domain_id)
            .expect("retiring interaction domain was validated")
            .focus_manager
            .focus_domains
            .keys()
            .copied()
            .collect::<Vec<_>>();
        retiring_focus_domains.sort_by_key(|focus_domain_id| focus_domain_id.0);

        // Prepare one complete focus/overlay retirement for this domain.
        let active_overlay = self.overlay_domains.active_binding_guarded(&guard)?;
        let prepared_focus_retirement = match active_overlay {
            Some(active) => {
                if !retirement_snapshot.roots().iter().any(|root| root.overlay_owner_id() == active.owner_id) {
                    return Err(NavigationDomainRetirementError::ActiveOverlayOwnerUnavailable(active));
                }

                PreparedNavigationDomainFocusRetirement::Overlay(self.overlay_domains.prepare_complete_domain_retirement_guarded(
                    &guard,
                    interaction_domains,
                    active.owner_id,
                    &retiring_focus_domains,
                )?)
            }
            None => PreparedNavigationDomainFocusRetirement::Direct(
                FocusResolver::new().prepare_complete_focus_domain_retirement(
                    guard.focus_capability(),
                    &interaction_domains
                        .state(interaction_domain_id)
                        .expect("retiring interaction domain was validated")
                        .focus_manager,
                    &retiring_focus_domains,
                    &[],
                )?,
            ),
        };

        // Derive every root-association retirement from the same focus testimony.
        let mut prepared_focus_bindings = Vec::with_capacity(retirement_snapshot.roots().len());
        for root_snapshot in retirement_snapshot.roots() {
            let port = root_snapshot.focus_binding_port().clone();
            let prepared = port.prepare_retire_for_domain_guarded(&guard, prepared_focus_retirement.testimony())?;
            prepared_focus_bindings.push((port, prepared));
        }

        let port_testimonies = prepared_focus_bindings.iter().map(|(_, prepared)| prepared.testimony()).collect::<Vec<_>>();
        let prepared_router_retirement = self.navigation_domains.prepare_domain_retirement_guarded(
            &guard,
            retirement_snapshot.router_generation(),
            &port_testimonies,
            prepared_focus_retirement.testimony(),
        )?;

        // Reserve removal of overlay owners before their domain registration.
        let active_owner = prepared_focus_retirement.active_owner_id();
        let owner_ids = self.overlay_domains.domain_owner_ids_guarded(&guard)?;
        let mut prepared_owner_unregistrations = Vec::with_capacity(owner_ids.len());
        for owner_id in owner_ids {
            let prepared = if active_owner == Some(owner_id) {
                let PreparedNavigationDomainFocusRetirement::Overlay(focus_retirement) = &prepared_focus_retirement else {
                    unreachable!("active domain owner requires compound overlay retirement");
                };
                self.overlay_domains
                    .prepare_owner_unregistration_after_complete_domain_retirement_guarded(&guard, focus_retirement)?
            } else {
                self.overlay_domains.prepare_owner_unregistration(&guard, owner_id)?
            };
            prepared_owner_unregistrations.push(prepared);
        }

        let owner_unregistration_refs = prepared_owner_unregistrations.iter().collect::<Vec<_>>();
        let prepared_overlay_domain_unregistration = self.overlay_domains.prepare_domain_unregistration_after_owner_reservations(
            &guard,
            &owner_unregistration_refs,
            prepared_focus_retirement.overlay_retirement(),
        )?;

        let active_overlay_exit = if let PreparedNavigationDomainFocusRetirement::Overlay(prepared) = &prepared_focus_retirement {
            let root_id = retirement_snapshot
                .roots()
                .iter()
                .find(|root| root.overlay_owner_id() == prepared.owner_id())
                .expect("prepared active owner must retain its router root")
                .root_id();
            Some(DomainSurfaceTeardownOverlayExit {
                root_id,
                testimony: prepared.surface_exit_testimony(),
            })
        } else {
            None
        };

        // Prepare all root surfaces as one domain teardown.
        let prepared_surface_teardown = registry.prepare_domain_surface_teardown(surface_requests, compositor, active_overlay_exit, &guard)?;

        projection_windows.sort_by_key(|window| window.window_id.0);
        projection_mutations.sort_by_key(|prepared| {
            let key = prepared.key();
            (key.window_id.0, key.node_id.0)
        });

        Ok(PreparedNavigationDomainRetirement {
            application: self.clone(),
            interaction_domain_id,
            interaction_domains,
            prepared_interaction_domain_unregistration: Some(prepared_interaction_domain_unregistration),
            projection_bindings: projection_bindings.clone(),
            projection_windows,
            projection_mutations,
            prepared_router_retirement: Some(prepared_router_retirement),
            prepared_focus_bindings,
            prepared_focus_retirement: Some(prepared_focus_retirement),
            prepared_owner_unregistrations,
            prepared_overlay_domain_unregistration: Some(prepared_overlay_domain_unregistration),
            prepared_surface_teardown: Some(prepared_surface_teardown),
            guard: Some(guard),
            completed: false,
        })
    }
}

enum PreparedNavigationContextFocus<'focus> {
    Activation(PreparedFocusDomainActivation<'focus>),
    OverlayExit(PreparedOverlayDeactivationToDomain<'focus>),
    RetainedDestinationOverlay,
}

/// Single-use prepared delegation with focus and optional source-overlay exit.
///
/// Routing, focus and optional surface work retain one domain token. Commit
/// publishes the delegation frame after these participants; drop abandons the
/// preparations before releasing the token.
pub struct PreparedNavigationDelegation<'compositor, 'focus> {
    application:      NavigationApplicationCoordinator,
    router:           Option<PreparedDelegationPush>,
    focus_transition: Option<PreparedNavigationContextFocus<'focus>>,
    surface_exit:     Option<PreparedNavigationOverlaySurfaceExit<'compositor>>,
    guard:            Option<DomainTransitionGuardToken>,
    completed:        bool,
}

impl PreparedNavigationDelegation<'_, '_> {
    /// Return the source/target frame captured by this live preparation.
    pub fn frame(&self) -> DelegationFrame {
        self.router.as_ref().expect("prepared delegation router value is live").frame()
    }

    /// Commit focus and any source-overlay surface exit, then publish the frame.
    ///
    /// Routing snapshots remain busy until the checked stack push and generation
    /// publication finish. An existing destination overlay stays active without a
    /// second focus plan; token release follows the complete logical commit.
    pub fn commit(mut self) -> CommittedNavigationDelegation {
        let guard = self.guard.as_ref().expect("prepared delegation guard is live");

        // Keep optimistic snapshots busy until all participant effects are complete.
        self.application
            .navigation_domains
            .begin_delegation_commit_guarded(guard, self.router.as_mut().expect("prepared delegation router value is live"));

        // Commit the prepared focus result without disturbing a retained destination overlay.
        match self.focus_transition.take().expect("prepared delegation focus result is live") {
            PreparedNavigationContextFocus::Activation(prepared) => {
                FocusResolver::new().commit_focus_domain_activation(guard.focus_capability(), prepared);
            }
            PreparedNavigationContextFocus::OverlayExit(prepared) => {
                self.application.overlay_domains.commit_deactivation_to_domain(guard, prepared);
            }
            PreparedNavigationContextFocus::RetainedDestinationOverlay => {}
        }

        let terminated_surfaces = self.surface_exit.take().map_or_else(Vec::new, |prepared| {
            let publication = SurfaceTransitionPublicationCapability::for_overlay_exit(prepared.publication_binding());
            prepared.commit_guarded(publication)
        });

        let frame = self.router.as_ref().expect("prepared delegation router value is live").frame();
        self.application
            .navigation_domains
            .finish_delegation_commit_guarded(guard, self.router.take().expect("prepared delegation router value is live"));

        self.completed = true;
        self.guard.take();

        CommittedNavigationDelegation { frame, terminated_surfaces }
    }
}

impl Drop for PreparedNavigationDelegation<'_, '_> {
    fn drop(&mut self) {
        if self.completed {
            return;
        }

        self.router.take();
        self.surface_exit.take();
        self.focus_transition.take();
        self.guard.take();
    }
}

/// Logical frame and explicit surface-termination facts from committed delegation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommittedNavigationDelegation {
    frame:               DelegationFrame,
    terminated_surfaces: Vec<(crate::compositor::SurfaceId, SurfaceTerminationReason)>,
}

impl CommittedNavigationDelegation {
    /// Return the delegation frame pushed by the consumed transaction.
    pub const fn frame(&self) -> DelegationFrame {
        self.frame
    }

    /// Borrow surface/reason records from the optional committed source-overlay exit.
    pub fn terminated_surfaces(&self) -> &[(crate::compositor::SurfaceId, SurfaceTerminationReason)] {
        &self.terminated_surfaces
    }
}

/// Single-use prepared return through one captured top delegation frame.
///
/// Routing, destination focus and optional target-overlay exit retain one domain
/// token. Commit consumes that frame; drop abandons its preparations before
/// releasing the token.
pub struct PreparedNavigationDelegationReturn<'compositor, 'focus> {
    application:      NavigationApplicationCoordinator,
    router:           Option<PreparedDelegationReturn>,
    focus_transition: Option<PreparedNavigationContextFocus<'focus>>,
    surface_exit:     Option<PreparedNavigationOverlaySurfaceExit<'compositor>>,
    guard:            Option<DomainTransitionGuardToken>,
    completed:        bool,
}

impl PreparedNavigationDelegationReturn<'_, '_> {
    /// Return the top source/target frame captured for this return.
    pub fn frame(&self) -> DelegationFrame {
        self.router.as_ref().expect("prepared delegation-return router value is live").frame()
    }

    /// Commit return focus and any target-overlay exit before publishing the pop.
    ///
    /// Routing snapshots remain busy until the captured top frame is removed and
    /// the checked generation is published. This return cannot retain a destination
    /// overlay; token release follows the complete logical commit.
    pub fn commit(mut self) -> CommittedNavigationDelegationReturn {
        let guard = self.guard.as_ref().expect("prepared delegation-return guard is live");

        // Keep optimistic snapshots busy until all return participants are committed.
        self.application
            .navigation_domains
            .begin_delegation_return_commit_guarded(guard, self.router.as_mut().expect("prepared delegation-return router value is live"));

        match self.focus_transition.take().expect("prepared delegation-return focus result is live") {
            PreparedNavigationContextFocus::Activation(prepared) => {
                FocusResolver::new().commit_focus_domain_activation(guard.focus_capability(), prepared);
            }
            PreparedNavigationContextFocus::OverlayExit(prepared) => {
                self.application.overlay_domains.commit_deactivation_to_domain(guard, prepared);
            }
            PreparedNavigationContextFocus::RetainedDestinationOverlay => {
                unreachable!("delegation return cannot retain a target overlay")
            }
        }

        let terminated_surfaces = self.surface_exit.take().map_or_else(Vec::new, |prepared| {
            let publication = SurfaceTransitionPublicationCapability::for_overlay_exit(prepared.publication_binding());
            prepared.commit_guarded(publication)
        });

        let frame = self.router.as_ref().expect("prepared delegation-return router value is live").frame();
        self.application
            .navigation_domains
            .finish_delegation_return_commit_guarded(guard, self.router.take().expect("prepared delegation-return router value is live"));

        self.completed = true;
        self.guard.take();

        CommittedNavigationDelegationReturn { frame, terminated_surfaces }
    }
}

impl Drop for PreparedNavigationDelegationReturn<'_, '_> {
    fn drop(&mut self) {
        if self.completed {
            return;
        }

        self.router.take();
        self.surface_exit.take();
        self.focus_transition.take();
        self.guard.take();
    }
}

/// Logical frame and explicit surface-termination facts from committed return.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommittedNavigationDelegationReturn {
    frame:               DelegationFrame,
    terminated_surfaces: Vec<(crate::compositor::SurfaceId, SurfaceTerminationReason)>,
}

impl CommittedNavigationDelegationReturn {
    /// Return the delegation frame removed by the consumed return transaction.
    pub const fn frame(&self) -> DelegationFrame {
        self.frame
    }

    /// Borrow surface/reason records from the optional committed target-overlay exit.
    pub fn terminated_surfaces(&self) -> &[(crate::compositor::SurfaceId, SurfaceTerminationReason)] {
        &self.terminated_surfaces
    }
}

enum PreparedNavigationFocusRetirement<'focus> {
    Direct(PreparedFocusDomainRetirement<'focus>),
    RetiringOwnerOverlay(PreparedOverlayFocusGraphTransition<'focus>),
    PeerOverlay(PreparedOverlayFocusGraphTransition<'focus>),
}

impl PreparedNavigationFocusRetirement<'_> {
    fn testimony(&self) -> crate::core::focus_authority::FocusDomainGraphMutationTestimony<'_> {
        match self {
            Self::Direct(prepared) => prepared.testimony(),
            Self::RetiringOwnerOverlay(prepared) | Self::PeerOverlay(prepared) => prepared.focus_graph_testimony(),
        }
    }
}

/// Single-use prepared retirement of one root and its dependent consumers.
///
/// Owns all focus, association, projection, routing, overlay-owner and surface
/// preparations under one domain token. Commit follows their checked retirement
/// order; drop abandons these preparations before releasing the token.
pub struct PreparedNavigationRootRetirement<'registry, 'compositor, 'focus, 'windows> {
    application:                       NavigationApplicationCoordinator,
    root_id:                           NavigationRootId,
    projection_bindings:               FrameProjectionBindingRegistry,
    projection_windows:                Vec<FrameProjectionWindowAccess<'windows>>,
    projection_mutations:              Vec<PreparedFrameProjectionBindingMutation>,
    prepared_router_retirement:        Option<PreparedRootRetirement>,
    focus_binding_port:                NavigationRootFocusBindingPort,
    prepared_focus_binding_retirement: Option<PreparedRootFocusBindingRetirement>,
    prepared_focus_retirement:         Option<PreparedNavigationFocusRetirement<'focus>>,
    prepared_owner_unregistration:     Option<PreparedOverlayOwnerUnregistration>,
    prepared_surface_teardown:         Option<PreparedRootSurfaceTeardown<'registry, 'compositor>>,
    guard:                             Option<DomainTransitionGuardToken>,
    completed:                         bool,
}

impl PreparedNavigationRootRetirement<'_, '_, '_, '_> {
    /// Return the root selected by this prepared retirement.
    pub const fn root_id(&self) -> NavigationRootId {
        self.root_id
    }

    /// Commit focus and claims, projection changes, then routing/owner/surface removal.
    ///
    /// Routing snapshots remain busy through publication. The prepared router
    /// finishes before the domain token is released. Returned termination and
    /// delegation facts are logical commit results, not native presentation proof.
    pub fn commit(mut self) -> CommittedNavigationRootRetirement {
        let guard = self.guard.as_ref().expect("prepared root-retirement guard is live");
        let router_retirement = self.prepared_router_retirement.as_mut().expect("prepared router retirement is live");
        let unwound_delegation_frames = router_retirement.unwound_delegation_frames_top_first().to_vec();

        self.application
            .navigation_domains
            .begin_root_retirement_commit_guarded(guard, router_retirement);

        // Retire focus and its owned association before removing dependent consumers.
        match self.prepared_focus_retirement.take().expect("prepared focus retirement is live") {
            PreparedNavigationFocusRetirement::Direct(prepared) => {
                FocusResolver::new().commit_focus_domain_retirement(guard.focus_capability(), prepared);
            }
            PreparedNavigationFocusRetirement::RetiringOwnerOverlay(prepared) | PreparedNavigationFocusRetirement::PeerOverlay(prepared) => {
                self.application.overlay_domains.commit_deactivate_for_focus_retirement_guarded(guard, prepared);
            }
        }
        self.focus_binding_port.commit_retire_guarded(
            guard,
            self.prepared_focus_binding_retirement
                .take()
                .expect("prepared root focus-binding retirement is live"),
        );
        self.application
            .navigation_domains
            .apply_root_retirement_claims_guarded(guard, router_retirement);

        // Clear or replace every validated consumer before retiring its source.
        for prepared in self.projection_mutations.drain(..) {
            let key = prepared.key();
            let window = self
                .projection_windows
                .iter_mut()
                .find(|window| window.window_id == key.window_id)
                .expect("prepared projection consumer window must remain supplied");
            self.projection_bindings.commit_remove_or_replace_guarded(window, guard, prepared);
        }

        // Retire routing and owner registrations only after consumer publication.
        self.application
            .navigation_domains
            .apply_root_routing_retirement_guarded(guard, router_retirement);
        self.application.overlay_domains.commit_owner_unregistration(
            guard,
            self.prepared_owner_unregistration
                .take()
                .expect("prepared overlay owner unregistration is live"),
        );
        self.application.navigation_domains.remove_root_association_guarded(guard, router_retirement);

        let prepared_surface_teardown = self.prepared_surface_teardown.take().expect("prepared root surface teardown is live");
        let teardown_capability = RootSurfaceTeardownPublicationCapability::new(&prepared_surface_teardown, Some(guard));
        let terminated_surfaces = prepared_surface_teardown.commit_guarded(teardown_capability);

        self.application
            .navigation_domains
            .finish_root_retirement_commit_guarded(guard, self.prepared_router_retirement.take().expect("prepared router retirement is live"));

        self.completed = true;
        self.guard.take();

        CommittedNavigationRootRetirement {
            root_id: self.root_id,
            terminated_surfaces,
            unwound_delegation_frames,
        }
    }
}

impl Drop for PreparedNavigationRootRetirement<'_, '_, '_, '_> {
    fn drop(&mut self) {
        if self.completed {
            return;
        }

        self.prepared_router_retirement.take();
        self.prepared_focus_binding_retirement.take();
        self.prepared_owner_unregistration.take();
        self.prepared_focus_retirement.take();
        self.prepared_surface_teardown.take();
        self.projection_mutations.clear();
        self.guard.take();
    }
}

enum PreparedNavigationDomainFocusRetirement {
    Direct(PreparedCompleteFocusDomainRetirement),
    Overlay(PreparedOverlayCompleteDomainRetirement),
}

impl PreparedNavigationDomainFocusRetirement {
    fn testimony(&self) -> FocusDomainGraphMutationTestimony<'_> {
        match self {
            Self::Direct(prepared) => prepared.testimony(),
            Self::Overlay(prepared) => prepared.focus_graph_testimony(),
        }
    }

    fn active_owner_id(&self) -> Option<crate::core::overlay_domain_coordinator::OverlayOwnerId> {
        match self {
            Self::Direct(_) => None,
            Self::Overlay(prepared) => Some(prepared.owner_id()),
        }
    }

    fn overlay_retirement(&self) -> Option<&PreparedOverlayCompleteDomainRetirement> {
        match self {
            Self::Direct(_) => None,
            Self::Overlay(prepared) => Some(prepared),
        }
    }
}

/// Single-use prepared retirement of a complete interaction domain.
///
/// Retains root, focus, projection, overlay and surface work plus both domain
/// unregistrations under one token. Drop abandons the preparations before
/// releasing the token; commit consumes the whole prepared retirement.
pub struct PreparedNavigationDomainRetirement<'registry, 'compositor, 'domains, 'windows> {
    application:                                NavigationApplicationCoordinator,
    interaction_domain_id:                      InteractionDomainId,
    interaction_domains:                        &'domains mut InteractionDomains,
    prepared_interaction_domain_unregistration: Option<PreparedInteractionDomainUnregistration>,
    projection_bindings:                        FrameProjectionBindingRegistry,
    projection_windows:                         Vec<FrameProjectionWindowAccess<'windows>>,
    projection_mutations:                       Vec<PreparedFrameProjectionBindingMutation>,
    prepared_router_retirement:                 Option<PreparedNavigationDomainRouterRetirement>,
    prepared_focus_bindings:                    Vec<(NavigationRootFocusBindingPort, PreparedRootFocusBindingRetirement)>,
    prepared_focus_retirement:                  Option<PreparedNavigationDomainFocusRetirement>,
    prepared_owner_unregistrations:             Vec<PreparedOverlayOwnerUnregistration>,
    prepared_overlay_domain_unregistration:     Option<PreparedOverlayDomainUnregistration>,
    prepared_surface_teardown:                  Option<PreparedDomainSurfaceTeardown<'registry, 'compositor>>,
    guard:                                      Option<DomainTransitionGuardToken>,
    completed:                                  bool,
}

impl PreparedNavigationDomainRetirement<'_, '_, '_, '_> {
    /// Return the interaction domain selected for complete retirement.
    pub const fn interaction_domain_id(&self) -> InteractionDomainId {
        self.interaction_domain_id
    }

    /// Commit the prepared retirement in dependency order through domain removal.
    ///
    /// Retires focus and associations before consumers, then routing, owners,
    /// root surfaces and domain registrations. Routing snapshots remain busy
    /// through the checked router publication; token release is last.
    /// The returned root, termination and unwind records report logical effects.
    pub fn commit(mut self) -> CommittedNavigationDomainRetirement {
        let guard = self.guard.as_ref().expect("prepared domain-retirement guard is live");
        let router_retirement = self.prepared_router_retirement.as_mut().expect("prepared router domain retirement is live");
        let root_ids = self.prepared_focus_bindings.iter().map(|(port, _)| port.root_id()).collect::<Vec<_>>();
        let unwound_delegation_frames = router_retirement.unwound_delegation_frames_top_first();

        self.application
            .navigation_domains
            .begin_domain_retirement_commit_guarded(guard, router_retirement);

        // Retire the complete focus graph before its root associations and claims.
        match self.prepared_focus_retirement.take().expect("prepared complete focus retirement is live") {
            PreparedNavigationDomainFocusRetirement::Direct(prepared) => {
                let manager = &mut self
                    .interaction_domains
                    .state_mut(self.interaction_domain_id)
                    .expect("prepared interaction domain must remain registered")
                    .focus_manager;
                FocusResolver::new().commit_complete_focus_domain_retirement(guard.focus_capability(), manager, prepared);
            }
            PreparedNavigationDomainFocusRetirement::Overlay(prepared) => {
                self.application
                    .overlay_domains
                    .commit_complete_domain_retirement_guarded(guard, self.interaction_domains, prepared);
            }
        }

        for (port, prepared) in self.prepared_focus_bindings.drain(..) {
            port.commit_retire_guarded(guard, prepared);
        }
        self.application
            .navigation_domains
            .apply_domain_retirement_claims_guarded(guard, router_retirement);

        // Remove every validated projection consumer before retiring its sources.
        for prepared in self.projection_mutations.drain(..) {
            let key = prepared.key();
            let window = self
                .projection_windows
                .iter_mut()
                .find(|window| window.window_id == key.window_id)
                .expect("prepared domain projection window must remain supplied");
            self.projection_bindings.commit_remove_or_replace_guarded(window, guard, prepared);
        }

        // Retire routing and overlay owners only after consumer publication.
        self.application
            .navigation_domains
            .apply_domain_routing_retirement_guarded(guard, router_retirement);

        for prepared in self.prepared_owner_unregistrations.drain(..) {
            self.application.overlay_domains.commit_owner_unregistration(guard, prepared);
        }

        self.application
            .navigation_domains
            .remove_domain_root_associations_guarded(guard, router_retirement);

        let terminated_surfaces = self
            .prepared_surface_teardown
            .take()
            .expect("prepared domain surface teardown is live")
            .commit_guarded(guard);

        self.application
            .navigation_domains
            .finish_domain_retirement_commit_guarded(guard, self.prepared_router_retirement.take().expect("prepared router domain retirement is live"));

        // Remove both domain registrations only after their prepared dependents.
        self.application.overlay_domains.commit_domain_unregistration(
            guard,
            self.prepared_overlay_domain_unregistration
                .take()
                .expect("prepared overlay domain unregistration is live"),
        );
        self.interaction_domains.commit_domain_unregistration(
            self.prepared_interaction_domain_unregistration
                .take()
                .expect("prepared interaction-domain unregistration is live"),
        );

        self.completed = true;
        self.guard.take();

        CommittedNavigationDomainRetirement {
            interaction_domain_id: self.interaction_domain_id,
            root_ids,
            terminated_surfaces,
            unwound_delegation_frames,
        }
    }
}

impl Drop for PreparedNavigationDomainRetirement<'_, '_, '_, '_> {
    fn drop(&mut self) {
        if self.completed {
            return;
        }

        self.prepared_router_retirement.take();
        self.prepared_focus_bindings.clear();
        self.prepared_owner_unregistrations.clear();
        self.prepared_overlay_domain_unregistration.take();
        self.prepared_focus_retirement.take();
        self.prepared_surface_teardown.take();
        self.projection_mutations.clear();
        self.guard.take();
    }
}

/// Logical facts from one completely committed interaction-domain retirement.
///
/// These records do not certify native presentation or physical scanout.
#[derive(Debug, Clone)]
pub struct CommittedNavigationDomainRetirement {
    /// Interaction domain removed by the consumed prepared transaction.
    pub interaction_domain_id: InteractionDomainId,

    /// Root IDs whose associations and surfaces were retired.
    pub root_ids: Vec<NavigationRootId>,

    /// Exact surface IDs and termination reasons returned by domain teardown.
    pub terminated_surfaces: Vec<(crate::compositor::SurfaceId, SurfaceTerminationReason)>,

    /// Delegation frames unwound in the router's explicit top-first order.
    pub unwound_delegation_frames: Vec<DelegationFrame>,
}

/// Logical facts from one committed root retirement.
#[derive(Debug, Clone)]
pub struct CommittedNavigationRootRetirement {
    /// Root removed by the consumed prepared transaction.
    pub root_id: NavigationRootId,

    /// Exact surface IDs and termination reasons returned by root teardown.
    pub terminated_surfaces: Vec<(crate::compositor::SurfaceId, SurfaceTerminationReason)>,

    /// Delegation frames unwound in the router's explicit top-first order.
    pub unwound_delegation_frames: Vec<DelegationFrame>,
}

/// Single-use standalone host/surface preparation holding one domain token.
///
/// [`Self::commit`] publishes the already-prepared host and surface changes.
/// Dropping the value aborts surface staging, releases the host reservation, then
/// releases the token without committing the navigation.
pub struct PreparedStandaloneNavigationTransaction<'compositor> {
    surface_transition: Option<PreparedNavigationSurfaceTransition<'compositor>>,
    host_commit:        Option<PreparedNavigationCommit>,
    guard:              Option<DomainTransitionGuardToken>,
    completed:          bool,
}

impl PreparedStandaloneNavigationTransaction<'_> {
    /// Borrow the surface IDs staged by this still-live preparation.
    pub fn staged_surfaces(&self) -> &[crate::compositor::SurfaceId] {
        self.surface_transition
            .as_ref()
            .expect("prepared standalone surface transition is live")
            .staged_surfaces()
    }

    /// Return the surface this prepared transition will make active on commit.
    pub fn next_active_surface(&self) -> crate::compositor::SurfaceId {
        self.surface_transition
            .as_ref()
            .expect("prepared standalone surface transition is live")
            .next_active_surface()
    }

    /// Consume the preparation and publish its host and surface changes.
    ///
    /// Commits host/history first, then the matching guarded surface transition,
    /// and releases the domain token only after publication. This prepared commit
    /// does not reevaluate the application guard.
    pub fn commit(mut self) -> CommittedStandaloneNavigation {
        let guard = self.guard.as_ref().expect("prepared standalone-navigation guard is live");

        let outcome = self.host_commit.take().expect("prepared standalone host commit is live").commit();
        let surface_transition = self.surface_transition.take().expect("prepared standalone surface transition is live");
        let publication = SurfaceTransitionPublicationCapability::new(&surface_transition, Some(guard));
        let surface_transition = surface_transition.commit_guarded(publication);

        self.completed = true;
        self.guard.take();

        CommittedStandaloneNavigation { outcome, surface_transition }
    }
}

impl Drop for PreparedStandaloneNavigationTransaction<'_> {
    fn drop(&mut self) {
        if self.completed {
            return;
        }

        self.surface_transition.take();
        self.host_commit.take();
        self.guard.take();
    }
}

/// Owned host outcome and surface facts from a committed standalone transaction.
///
/// These logical commit facts do not certify native presentation or scanout.
#[derive(Debug, Clone)]
pub struct CommittedStandaloneNavigation {
    /// Host outcome produced by the consumed prepared navigation commit.
    pub outcome: NavigationOutcome,

    surface_transition: CommittedNavigationSurfaceTransition,
}

impl CommittedStandaloneNavigation {
    /// Return the active surface reported by the committed surface transition.
    pub fn active_surface(&self) -> Option<crate::compositor::SurfaceId> {
        self.surface_transition.active_surface
    }

    /// Borrow the exact surface/reason records terminated by this transaction.
    pub fn terminated_surfaces(&self) -> &[(crate::compositor::SurfaceId, crate::core::navigation_orchestrator::SurfaceTerminationReason)] {
        &self.surface_transition.terminated_surfaces
    }
}

/// Single-use routed navigation with an existing-domain focus activation.
///
/// Holds the router, focus, association, host and surface preparations under one
/// domain token. Commit publishes their complete result; drop abandons these
/// preparations before releasing the token.
pub struct PreparedRoutedNavigationTransaction<'compositor, 'focus> {
    application:         NavigationApplicationCoordinator,
    router_commit:       Option<PreparedRoutedNavigationRouterCommit>,
    focus_activation:    Option<PreparedFocusDomainActivation<'focus>>,
    focus_binding_port:  NavigationRootFocusBindingPort,
    binding_replacement: Option<PreparedRootFocusBindingReplacement>,
    surface_transition:  Option<PreparedNavigationSurfaceTransition<'compositor>>,
    host_commit:         Option<PreparedNavigationCommit>,
    guard:               Option<DomainTransitionGuardToken>,
    completed:           bool,
}

impl PreparedRoutedNavigationTransaction<'_, '_> {
    /// Borrow the surface IDs staged by this still-live preparation.
    pub fn staged_surfaces(&self) -> &[crate::compositor::SurfaceId] {
        self.surface_transition
            .as_ref()
            .expect("prepared routed surface transition is live")
            .staged_surfaces()
    }

    /// Return the surface this prepared transition will make active on commit.
    pub fn next_active_surface(&self) -> crate::compositor::SurfaceId {
        self.surface_transition
            .as_ref()
            .expect("prepared routed surface transition is live")
            .next_active_surface()
    }

    /// Commit focus and association before host history and surface publication.
    ///
    /// Keeps optimistic routing snapshots busy until all participant commits
    /// finish, then publishes the prepared router generation and releases the
    /// domain token. The application guard is not reevaluated.
    pub fn commit(mut self) -> CommittedRoutedNavigation {
        let guard = self.guard.as_ref().expect("prepared routed-navigation guard is live");

        self.application
            .navigation_domains
            .begin_routed_navigation_commit_guarded(guard, self.router_commit.as_mut().expect("prepared routed router commit is live"));

        // Publish the prepared focus/binding result before host or surface retirement.
        FocusResolver::new()
            .commit_focus_domain_activation(guard.focus_capability(), self.focus_activation.take().expect("prepared routed focus activation is live"));
        self.focus_binding_port
            .commit_replace_guarded(guard, self.binding_replacement.take().expect("prepared routed focus binding replacement is live"));

        let outcome = self.host_commit.take().expect("prepared routed host commit is live").commit();
        let surface_transition = self.surface_transition.take().expect("prepared routed surface transition is live");
        let publication = SurfaceTransitionPublicationCapability::new(&surface_transition, Some(guard));
        let surface_transition = surface_transition.commit_guarded(publication);

        // Publish one checked routing generation only after all participant commits.
        self.application
            .navigation_domains
            .finish_routed_navigation_commit_guarded(guard, self.router_commit.take().expect("prepared routed router commit is live"));

        self.completed = true;
        self.guard.take();

        CommittedRoutedNavigation { outcome, surface_transition }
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

/// Single-use routed navigation with an explicit owner-overlay exit.
///
/// The prepared overlay/focus exit, association, host, surface and router work
/// share one domain token. Drop abandons the preparations without publishing
/// navigation or releasing the token ahead of their cleanup.
pub struct PreparedRoutedNavigationOverlayExitTransaction<'compositor, 'focus> {
    application:         NavigationApplicationCoordinator,
    router_commit:       Option<PreparedRoutedNavigationRouterCommit>,
    overlay_exit:        Option<PreparedOverlayDeactivationToDomain<'focus>>,
    focus_binding_port:  NavigationRootFocusBindingPort,
    binding_replacement: Option<PreparedRootFocusBindingReplacement>,
    surface_transition:  Option<PreparedNavigationSurfaceTransition<'compositor>>,
    host_commit:         Option<PreparedNavigationCommit>,
    guard:               Option<DomainTransitionGuardToken>,
    completed:           bool,
}

impl PreparedRoutedNavigationOverlayExitTransaction<'_, '_> {
    /// Borrow the surface IDs staged by this still-live preparation.
    pub fn staged_surfaces(&self) -> &[crate::compositor::SurfaceId] {
        self.surface_transition
            .as_ref()
            .expect("prepared routed overlay surface transition is live")
            .staged_surfaces()
    }

    /// Return the surface this prepared transition will make active on commit.
    pub fn next_active_surface(&self) -> crate::compositor::SurfaceId {
        self.surface_transition
            .as_ref()
            .expect("prepared routed overlay surface transition is live")
            .next_active_surface()
    }

    /// Commit the owner-overlay/focus exit and association before host/surfaces.
    ///
    /// Finishes the prepared router generation only after every participant
    /// commits, then releases the domain token without reevaluating the guard.
    pub fn commit(mut self) -> CommittedRoutedNavigation {
        let guard = self.guard.as_ref().expect("prepared routed overlay guard is live");

        self.application
            .navigation_domains
            .begin_routed_navigation_commit_guarded(guard, self.router_commit.as_mut().expect("prepared routed overlay router commit is live"));

        // Publish the prepared focus/binding result before host or surface retirement.
        self.application
            .overlay_domains
            .commit_deactivation_to_domain(guard, self.overlay_exit.take().expect("prepared routed overlay exit is live"));
        self.focus_binding_port.commit_replace_guarded(
            guard,
            self.binding_replacement
                .take()
                .expect("prepared routed overlay focus binding replacement is live"),
        );

        let outcome = self.host_commit.take().expect("prepared routed overlay host commit is live").commit();
        let surface_transition = self.surface_transition.take().expect("prepared routed overlay surface transition is live");
        let publication = SurfaceTransitionPublicationCapability::new(&surface_transition, Some(guard));
        let surface_transition = surface_transition.commit_guarded(publication);

        // Publish one checked routing generation only after all participant commits.
        self.application
            .navigation_domains
            .finish_routed_navigation_commit_guarded(guard, self.router_commit.take().expect("prepared routed overlay router commit is live"));

        self.completed = true;
        self.guard.take();

        CommittedRoutedNavigation { outcome, surface_transition }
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

/// Single-use navigation with one combined overlay/focus-graph preparation.
///
/// Holds that graph, root-owned association/claim changes and host/surface work
/// under one domain token. Drop abandons the prepared participants before
/// releasing the token; no second focus plan is introduced.
pub struct PreparedRoutedNavigationOverlayFocusGraphTransaction<'compositor, 'focus> {
    application:        NavigationApplicationCoordinator,
    router_commit:      Option<PreparedRootFocusMembershipChange>,
    overlay_graph:      Option<PreparedOverlayFocusGraphTransition<'focus>>,
    focus_binding_port: NavigationRootFocusBindingPort,
    binding_change:     Option<PreparedRootOwnedFocusDomainChange>,
    surface_transition: Option<PreparedNavigationSurfaceTransition<'compositor>>,
    host_commit:        Option<PreparedNavigationCommit>,
    guard:              Option<DomainTransitionGuardToken>,
    completed:          bool,
}

impl PreparedRoutedNavigationOverlayFocusGraphTransaction<'_, '_> {
    /// Borrow the surface IDs staged by this still-live preparation.
    pub fn staged_surfaces(&self) -> &[crate::compositor::SurfaceId] {
        self.surface_transition
            .as_ref()
            .expect("prepared routed overlay graph surface transition is live")
            .staged_surfaces()
    }

    /// Return the surface this prepared transition will make active on commit.
    pub fn next_active_surface(&self) -> crate::compositor::SurfaceId {
        self.surface_transition
            .as_ref()
            .expect("prepared routed overlay graph surface transition is live")
            .next_active_surface()
    }

    /// Commit the combined overlay/graph and root claims before host/surfaces.
    ///
    /// Keeps routing snapshots busy through the complete publication, then
    /// publishes the prepared router generation and releases the domain token.
    pub fn commit(mut self) -> CommittedRoutedNavigation {
        let guard = self.guard.as_ref().expect("prepared routed overlay graph guard is live");

        self.application
            .navigation_domains
            .begin_root_focus_membership_commit_guarded(guard, self.router_commit.as_mut().expect("prepared routed overlay graph router commit is live"));

        // Publish the prepared focus/binding result before host or surface retirement.
        self.application
            .overlay_domains
            .commit_deactivate_for_focus_graph_mutation_guarded(guard, self.overlay_graph.take().expect("prepared routed overlay focus graph is live"));
        self.focus_binding_port
            .commit_owned_domain_change_guarded(guard, self.binding_change.take().expect("prepared routed overlay binding membership change is live"));
        self.application
            .navigation_domains
            .apply_root_focus_membership_commit_guarded(guard, self.router_commit.as_mut().expect("prepared routed overlay graph router commit is live"));

        let outcome = self.host_commit.take().expect("prepared routed overlay graph host commit is live").commit();
        let surface_transition = self
            .surface_transition
            .take()
            .expect("prepared routed overlay graph surface transition is live");
        let publication = SurfaceTransitionPublicationCapability::new(&surface_transition, Some(guard));
        let surface_transition = surface_transition.commit_guarded(publication);

        // Publish one checked routing generation only after all participant commits.
        self.application
            .navigation_domains
            .finish_root_focus_membership_commit_guarded(guard, self.router_commit.take().expect("prepared routed overlay graph router commit is live"));

        self.completed = true;
        self.guard.take();

        CommittedRoutedNavigation { outcome, surface_transition }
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

/// Owned host outcome and surface facts from a committed routed transaction.
///
/// These logical commit facts do not certify native presentation or scanout.
#[derive(Debug, Clone)]
pub struct CommittedRoutedNavigation {
    /// Host outcome produced by the consumed prepared navigation commit.
    pub outcome: NavigationOutcome,

    surface_transition: CommittedNavigationSurfaceTransition,
}

impl CommittedRoutedNavigation {
    /// Return the active surface reported by the committed surface transition.
    pub fn active_surface(&self) -> Option<crate::compositor::SurfaceId> {
        self.surface_transition.active_surface
    }

    /// Borrow the exact surface/reason records terminated by this transaction.
    pub fn terminated_surfaces(&self) -> &[(crate::compositor::SurfaceId, crate::core::navigation_orchestrator::SurfaceTerminationReason)] {
        &self.surface_transition.terminated_surfaces
    }
}

/// Single-use routed navigation with a prepared focus-graph membership change.
///
/// Holds the focus graph, root-owned association/claims, host and surface work
/// under one domain token. Drop abandons these participants before releasing
/// the token without publishing a navigation result.
pub struct PreparedRoutedNavigationFocusGraphTransaction<'compositor, 'focus> {
    application:        NavigationApplicationCoordinator,
    router_commit:      Option<PreparedRootFocusMembershipChange>,
    focus_graph:        Option<PreparedFocusDomainGraphMutation<'focus>>,
    focus_binding_port: NavigationRootFocusBindingPort,
    binding_change:     Option<PreparedRootOwnedFocusDomainChange>,
    surface_transition: Option<PreparedNavigationSurfaceTransition<'compositor>>,
    host_commit:        Option<PreparedNavigationCommit>,
    guard:              Option<DomainTransitionGuardToken>,
    completed:          bool,
}

impl PreparedRoutedNavigationFocusGraphTransaction<'_, '_> {
    /// Borrow the surface IDs staged by this still-live preparation.
    pub fn staged_surfaces(&self) -> &[crate::compositor::SurfaceId] {
        self.surface_transition
            .as_ref()
            .expect("prepared routed graph surface transition is live")
            .staged_surfaces()
    }

    /// Return the surface this prepared transition will make active on commit.
    pub fn next_active_surface(&self) -> crate::compositor::SurfaceId {
        self.surface_transition
            .as_ref()
            .expect("prepared routed graph surface transition is live")
            .next_active_surface()
    }

    /// Commit the focus graph and root association/claims before host/surfaces.
    ///
    /// Completes every participant while routing snapshots are busy, then
    /// publishes the prepared router generation and releases the domain token.
    pub fn commit(mut self) -> CommittedRoutedNavigation {
        let guard = self.guard.as_ref().expect("prepared routed graph guard is live");

        self.application
            .navigation_domains
            .begin_root_focus_membership_commit_guarded(guard, self.router_commit.as_mut().expect("prepared routed graph router commit is live"));

        // Publish the prepared focus/binding result before host or surface retirement.
        FocusResolver::new()
            .commit_focus_domain_graph_mutation(guard.focus_capability(), self.focus_graph.take().expect("prepared routed focus graph is live"));
        self.focus_binding_port
            .commit_owned_domain_change_guarded(guard, self.binding_change.take().expect("prepared routed binding membership change is live"));
        self.application
            .navigation_domains
            .apply_root_focus_membership_commit_guarded(guard, self.router_commit.as_mut().expect("prepared routed graph router commit is live"));

        let outcome = self.host_commit.take().expect("prepared routed graph host commit is live").commit();
        let surface_transition = self.surface_transition.take().expect("prepared routed graph surface transition is live");
        let publication = SurfaceTransitionPublicationCapability::new(&surface_transition, Some(guard));
        let surface_transition = surface_transition.commit_guarded(publication);

        // Publish one checked routing generation only after all participant commits.
        self.application
            .navigation_domains
            .finish_root_focus_membership_commit_guarded(guard, self.router_commit.take().expect("prepared routed graph router commit is live"));

        self.completed = true;
        self.guard.take();

        CommittedRoutedNavigation { outcome, surface_transition }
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

/// Single-use prepared admission of one root and its explicit associated owners.
///
/// The root remains staged while owner, focus graph, association and router
/// reservations share one domain token. Commit publishes them together; drop
/// releases all preparations and the staged root before releasing the token.
pub struct PreparedNavigationRootAdmission<'registry, 'compositor, 'focus> {
    application:                 NavigationApplicationCoordinator,
    prepared_router_association: Option<PreparedRootAssociation>,
    prepared_focus_binding:      Option<PreparedRootFocusBindingPortAdmission>,
    prepared_focus_graph:        Option<PreparedFocusDomainGraphMutation<'focus>>,
    prepared_owner:              Option<PreparedOverlayOwnerRegistration>,
    prepared_root:               Option<PreparedRegistryRoot<'registry, 'compositor>>,
    guard:                       Option<DomainTransitionGuardToken>,
    completed:                   bool,
}

impl PreparedNavigationRootAdmission<'_, '_, '_> {
    /// Return the staged root ID before publication.
    pub fn root_id(&self) -> NavigationRootId {
        self.prepared_root.as_ref().expect("prepared root admission is live").root_id()
    }

    /// Return the initial surface ID staged for this root.
    pub fn prepared_surface(&self) -> crate::compositor::SurfaceId {
        self.prepared_root.as_ref().expect("prepared root admission is live").current_surface()
    }

    /// Read the current visibility of the still-staged initial surface.
    pub fn prepared_surface_visibility(&self) -> Option<crate::compositor::SurfaceVisibility> {
        self.prepared_root
            .as_ref()
            .expect("prepared root admission is live")
            .current_surface_visibility()
    }

    /// Publish prepared owners and focus before admitting the staged root.
    ///
    /// Keeps routing snapshots busy until the registry root is committed and
    /// the router generation finishes, then releases the domain token.
    /// The returned association is a logical commit result, not display proof.
    pub fn commit(mut self) -> CommittedNavigationRootAdmission {
        let guard = self.guard.as_ref().expect("prepared root admission guard is live");
        let association = self.prepared_router_association.as_mut().expect("prepared router association is live");

        self.application.navigation_domains.begin_root_association_commit_guarded(guard, association);

        // Publish the prepared owner, focus graph and root association first.
        self.application
            .overlay_domains
            .commit_owner_registration(self.prepared_owner.take().expect("prepared owner registration is live"));
        FocusResolver::new()
            .commit_focus_domain_graph_mutation(guard.focus_capability(), self.prepared_focus_graph.take().expect("prepared focus graph is live"));
        let focus_binding =
            NavigationRootFocusBindingPort::commit_create_guarded(guard, self.prepared_focus_binding.take().expect("prepared focus binding is live"));
        self.application
            .navigation_domains
            .apply_root_association_commit_guarded(guard, association, focus_binding.clone());

        // Admit the staged registry root only after its associated owners are ready.
        let prepared_root = self.prepared_root.take().expect("prepared registry root is live");
        let root_capability = RootAdmissionPublicationCapability::new(prepared_root.publication_binding());
        let root_id = prepared_root.commit_guarded(root_capability);

        self.application
            .navigation_domains
            .finish_root_association_commit_guarded(guard, self.prepared_router_association.take().expect("prepared router association is live"));

        self.completed = true;
        self.guard.take();

        CommittedNavigationRootAdmission { root_id, focus_binding }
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

/// Root identity and focus-association port from a committed admission.
#[derive(Debug, Clone)]
pub struct CommittedNavigationRootAdmission {
    /// Newly admitted root ID.
    pub root_id: NavigationRootId,

    /// Explicit surface/focus association committed for that root.
    pub focus_binding: NavigationRootFocusBindingPort,
}
