//! Explicit per-host navigation projection bindings and guarded frame pulls.
//!
//! The application declares context sources and their testimony order. A pull
//! reads navigation, overlay and focus from their separate owners and stores one
//! resolved view in the named ScreenHost (SPEC-HAL-246/248).
//!
//! This boundary does not select visible roots, change visual surface order or
//! supply renderer input. The registry stores bindings and epochs, not views.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use crate::{
    compositor::{Compositor, CompositorIdentity, FrameProjectionError, NavigationFrameProjection, NavigationProjectionContext},
    core::{
        event::{InteractionDomainId, InteractionDomains, WindowId},
        focus_authority::{FocusAuthorityError, FocusResolver},
        navigation_domain_router::{NavigationDomainRouter, NavigationDomainRouterError},
        navigation_orchestrator::{
            FrameProjectionParticipationError, NavigationProjectionError, NavigationRootId, NavigationRootRegistry, NavigationSurfaceOrchestratorHandle,
            PreparedFrameProjectionParticipation,
        },
        overlay_domain_coordinator::{DomainTransitionGuardToken, OverlayDomainCoordinator, OverlayDomainError},
        widget_tree::{NodeId, WidgetTree},
    },
    widgets::screen_host::ScreenHost,
};

/// Checked, non-reused identity of one installed binding version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FrameProjectionEpoch(u64);

impl FrameProjectionEpoch {
    /// Return the allocated epoch value; gaps carry no additional meaning.
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Explicit window and node address of one ScreenHost projection binding.
///
/// This address alone does not prove a live host or a particular retained mount.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScreenHostProjectionKey {
    /// Window whose explicit access must qualify the named host.
    pub window_id: WindowId,

    /// Node address to validate as the actual ScreenHost before use.
    pub node_id: NodeId,
}

impl ScreenHostProjectionKey {
    /// Construct an address without validating host residency or window membership.
    pub const fn new(window_id: WindowId, node_id: NodeId) -> Self {
        Self { window_id, node_id }
    }
}

/// One explicitly declared navigation-context source for a frame binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationProjectionSource {
    /// A caller-named standalone source whose domain and compositor are validated.
    StandaloneOrchestrator {
        /// Declared domain, required to match the enclosing binding.
        bound_domain_id: InteractionDomainId,

        /// Projection port whose owner must remain live for a pull.
        orchestrator: NavigationSurfaceOrchestratorHandle,
    },

    /// A root resolved through the explicitly supplied registry and domain router.
    RegisteredRoot(NavigationRootId),
}

impl NavigationProjectionSource {
    /// Declare a standalone source without installing or validating a binding.
    pub fn standalone(bound_domain_id: InteractionDomainId, orchestrator: NavigationSurfaceOrchestratorHandle) -> Self {
        Self::StandaloneOrchestrator { bound_domain_id, orchestrator }
    }

    /// Declare a registered-root source without selecting or looking up that root.
    pub const fn registered_root(root_id: NavigationRootId) -> Self {
        Self::RegisteredRoot(root_id)
    }
}

/// Desired context testimony for one ScreenHost in one interaction domain.
///
/// Source order is preserved during the guarded pull. It does not choose
/// compositor visibility or z-order. An empty source list is valid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameProjectionBinding {
    interaction_domain_id: InteractionDomainId,
    navigation_sources:    Vec<NavigationProjectionSource>,
}

impl FrameProjectionBinding {
    /// Construct a source declaration without installing or validating it.
    ///
    /// Registry admission checks the domain, window, compositor and live sources.
    pub fn new(interaction_domain_id: InteractionDomainId, navigation_sources: Vec<NavigationProjectionSource>) -> Self {
        Self {
            interaction_domain_id,
            navigation_sources,
        }
    }

    /// Return the binding's declared, lifecycle-immutable interaction domain.
    pub const fn interaction_domain_id(&self) -> InteractionDomainId {
        self.interaction_domain_id
    }

    /// Borrow the source declarations in their original testimony order.
    pub fn navigation_sources(&self) -> &[NavigationProjectionSource] {
        &self.navigation_sources
    }

    /// Test only explicit registered-root entries for the supplied root ID.
    pub fn references_root(&self, root_id: NavigationRootId) -> bool {
        self.navigation_sources
            .iter()
            .any(|source| matches!(source, NavigationProjectionSource::RegisteredRoot(id) if *id == root_id))
    }

    fn registered_roots(&self) -> HashSet<NavigationRootId> {
        self.navigation_sources
            .iter()
            .filter_map(|source| match source {
                NavigationProjectionSource::RegisteredRoot(root_id) => Some(*root_id),
                NavigationProjectionSource::StandaloneOrchestrator { .. } => None,
            })
            .collect()
    }
}

/// Owned snapshot of one installed binding and its checked epoch.
///
/// Cloning this value neither installs a binding nor acquires another source
/// participation claim. Keep the matching domain guard for a coherent pull.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionedFrameProjectionBinding {
    epoch:        FrameProjectionEpoch,
    binding:      FrameProjectionBinding,
    participants: Vec<NavigationSurfaceOrchestratorHandle>,
}

impl VersionedFrameProjectionBinding {
    /// Return the installed version's checked epoch.
    pub const fn epoch(&self) -> FrameProjectionEpoch {
        self.epoch
    }

    /// Borrow the exact source declaration associated with that epoch.
    pub const fn binding(&self) -> &FrameProjectionBinding {
        &self.binding
    }
}

/// Call-scoped, explicitly supplied authority bundle for binding validation.
///
/// The registry stores none of these references. Registered-root sources require
/// both optional multiroot authorities; standalone-only bindings may omit them.
#[derive(Clone, Copy)]
pub struct FrameProjectionAuthorityAccess<'a> {
    interaction_domains:        &'a InteractionDomains,
    navigation_root_registry:   Option<&'a NavigationRootRegistry>,
    navigation_domain_router:   Option<&'a NavigationDomainRouter>,
    overlay_domain_coordinator: &'a OverlayDomainCoordinator,
    focus_resolver:             &'a FocusResolver,
}

impl<'a> FrameProjectionAuthorityAccess<'a> {
    /// Borrow the required authorities with registered-root access initially absent.
    pub const fn new(
        interaction_domains: &'a InteractionDomains,
        overlay_domain_coordinator: &'a OverlayDomainCoordinator,
        focus_resolver: &'a FocusResolver,
    ) -> Self {
        Self {
            interaction_domains,
            navigation_root_registry: None,
            navigation_domain_router: None,
            overlay_domain_coordinator,
            focus_resolver,
        }
    }

    /// Add the explicit registry/router pair required for registered-root sources.
    pub const fn with_registered_roots(
        mut self,
        navigation_root_registry: &'a NavigationRootRegistry,
        navigation_domain_router: &'a NavigationDomainRouter,
    ) -> Self {
        self.navigation_root_registry = Some(navigation_root_registry);
        self.navigation_domain_router = Some(navigation_domain_router);
        self
    }
}

/// Call-scoped access to one window context and its actual owning widget tree.
///
/// This borrows existing storage; it does not allocate a tree per window. The
/// captured compositor identity and, for retained hosts, concrete mount testimony
/// are checked by binding admission and frame-pull validation.
pub struct FrameProjectionWindowAccess<'a> {
    /// Explicit window context to match against the projection key.
    pub window_id: WindowId,

    /// Declared interaction domain to validate against the window authority.
    pub interaction_domain_id: InteractionDomainId,

    compositor_identity: CompositorIdentity,

    /// Existing tree access used to qualify the host and replace or clear its view.
    pub widget_tree: &'a mut WidgetTree,

    retained_host: Option<crate::core::widget_tree::WidgetMountToken>,
}

impl<'a> FrameProjectionWindowAccess<'a> {
    /// Capture compositor identity and borrow direct-consumer tree access.
    ///
    /// This constructor carries no retained-host mount testimony. Engine-attached
    /// retained hosts use the engine's qualified access path instead.
    pub fn new(window_id: WindowId, interaction_domain_id: InteractionDomainId, compositor: &Compositor, widget_tree: &'a mut WidgetTree) -> Self {
        Self {
            window_id,
            interaction_domain_id,
            compositor_identity: compositor.identity(),
            widget_tree,
            retained_host: None,
        }
    }

    pub(crate) fn for_retained_host(
        window_id: WindowId,
        interaction_domain_id: InteractionDomainId,
        compositor: &Compositor,
        widget_tree: &'a mut WidgetTree,
        host: crate::core::widget_tree::WidgetMountToken,
    ) -> Self {
        Self {
            window_id,
            interaction_domain_id,
            compositor_identity: compositor.identity(),
            widget_tree,
            retained_host: Some(host),
        }
    }
}

/// Explicit split access for one bounded runtime projection pull.
///
/// Construction only bundles these borrows. The pull validates their window,
/// domain, compositor, host and authority relationships before publication.
pub struct FrameProjectionRuntimeAccess<'a> {
    /// Binding/epoch owner used for guarded lookup and final revalidation.
    pub bindings: &'a mut FrameProjectionBindingRegistry,

    /// Independent authority sources; no service is discovered globally.
    pub authorities: FrameProjectionAuthorityAccess<'a>,

    /// Live compositor used for mapping and validation without mutation.
    pub compositor: &'a Compositor,

    /// Access to the actual host's window context and existing tree.
    pub window: FrameProjectionWindowAccess<'a>,
}

impl<'a> FrameProjectionRuntimeAccess<'a> {
    /// Bundle one pull's supplied accesses without validating or retaining them.
    pub fn new(
        bindings: &'a mut FrameProjectionBindingRegistry,
        authorities: FrameProjectionAuthorityAccess<'a>,
        compositor: &'a Compositor,
        window: FrameProjectionWindowAccess<'a>,
    ) -> Self {
        Self {
            bindings,
            authorities,
            compositor,
            window,
        }
    }
}

/// Logical completion of a guarded frame-projection pull.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameProjectionPullOutcome {
    /// The bootstrap found no binding, so no frame pull was attempted.
    NoBinding,

    /// The named host received one complete resolved view at this binding epoch.
    Published {
        /// Binding version used by the successful guarded publication.
        epoch: FrameProjectionEpoch,
    },
}

/// Explicit refusal or stale-bootstrap result from the frame pull.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameProjectionPullError {
    /// The bootstrapped domain/epoch became stale; no current snapshot is published.
    ///
    /// This outcome does not clear a successor epoch's view or schedule a retry.
    RetryNextFrame,

    /// Binding, window, source or host-lifecycle validation failed.
    Binding(FrameProjectionBindingError),

    /// The domain transition or overlay authority refused its guarded operation.
    Overlay(OverlayDomainError),

    /// The independent focus authority could not supply valid testimony.
    Focus(FocusAuthorityError),

    /// A navigation source refused a complete committed context projection.
    Navigation(NavigationProjectionError),

    /// A registered root's active-surface testimony disagrees with its admitted binding.
    RegisteredRootFocusMismatch {
        /// Registered root whose explicit association was checked.
        root_id: NavigationRootId,

        /// Active surface returned by that root's navigation projection.
        projected: Option<crate::compositor::SurfaceId>,

        /// Navigation surface required by the admitted root/focus binding.
        bound: crate::compositor::SurfaceId,
    },

    /// Compositor identity or referenced-surface resolution failed.
    Compositor(FrameProjectionError),
}

impl From<FrameProjectionBindingError> for FrameProjectionPullError {
    fn from(value: FrameProjectionBindingError) -> Self {
        Self::Binding(value)
    }
}

impl From<FocusAuthorityError> for FrameProjectionPullError {
    fn from(value: FocusAuthorityError) -> Self {
        Self::Focus(value)
    }
}

impl From<NavigationProjectionError> for FrameProjectionPullError {
    fn from(value: NavigationProjectionError) -> Self {
        Self::Navigation(value)
    }
}

impl From<FrameProjectionError> for FrameProjectionPullError {
    fn from(value: FrameProjectionError) -> Self {
        Self::Compositor(value)
    }
}

/// Pull and publish one complete frame view for an explicitly bound ScreenHost.
///
/// Bootstraps only domain/epoch identity, then holds one domain token while
/// validating every declared source and composing independent navigation, overlay
/// and focus testimony. Success replaces the host's whole resolved view. The
/// renderer continues to consume its separate compositor snapshot path.
///
/// A stale bootstrap returns [`FrameProjectionPullError::RetryNextFrame`] without
/// clearing a successor view. Non-stale failures during source composition or
/// compositor resolution clear the validated current host's view. A proven
/// orphan is repaired through the registry and reported as a lifecycle error.
/// No partial source set is published.
pub fn pull_navigation_frame_projection(
    runtime: FrameProjectionRuntimeAccess<'_>,
    key: ScreenHostProjectionKey,
) -> Result<FrameProjectionPullOutcome, FrameProjectionPullError> {
    let bootstrap = runtime.bindings.guard_identity(key);
    pull_navigation_frame_projection_with_bootstrap(runtime, key, bootstrap)
}

pub(crate) fn pull_navigation_frame_projection_with_bootstrap(
    mut runtime: FrameProjectionRuntimeAccess<'_>,
    key: ScreenHostProjectionKey,
    bootstrap: Option<(InteractionDomainId, FrameProjectionEpoch)>,
) -> Result<FrameProjectionPullOutcome, FrameProjectionPullError> {
    let Some((domain_id, epoch_hint)) = bootstrap else {
        return Ok(FrameProjectionPullOutcome::NoBinding);
    };

    // Bootstrap grants only identity; read the binding again under its domain token.
    let guard = runtime
        .authorities
        .overlay_domain_coordinator
        .begin_domain_transition(domain_id)
        .map_err(FrameProjectionPullError::Overlay)?;
    let versioned = runtime.bindings.binding_guarded(&guard, key)?;
    let Some(versioned) = versioned else {
        return Err(FrameProjectionPullError::RetryNextFrame);
    };

    // A stale bootstrap must not clear a successor epoch's view.
    if versioned.epoch != epoch_hint || versioned.binding.interaction_domain_id != domain_id {
        return Err(FrameProjectionPullError::RetryNextFrame);
    }

    runtime.bindings.validate_window_identity(&runtime.window, key, domain_id)?;

    match runtime.authorities.interaction_domains.domain_for_window(runtime.window.window_id) {
        Some(actual) if actual == domain_id => {}
        Some(_) => {
            return Err(FrameProjectionBindingError::WindowDomainMismatch.into());
        }
        None => {
            return Err(FrameProjectionBindingError::UnknownWindowDomain(runtime.window.window_id).into());
        }
    }

    if let Err(error) = FrameProjectionBindingRegistry::validate_screen_host(&runtime.window, key) {
        if matches!(error, FrameProjectionBindingError::MissingScreenHost(_) | FrameProjectionBindingError::WrongScreenHost(_)) {
            let error = runtime
                .bindings
                .invalidate_missing_screen_host(key, &guard)
                .expect_err("orphan invalidation reports the repaired lifecycle breach");
            return Err(error.into());
        }

        return Err(error.into());
    }

    // Collect complete independent testimony before touching the ScreenHost sink.
    let resolved = (|| {
        let binding = versioned.binding();
        let mut navigation_contexts = Vec::with_capacity(binding.navigation_sources.len());

        for source in &binding.navigation_sources {
            let projection = match source {
                NavigationProjectionSource::StandaloneOrchestrator { bound_domain_id, orchestrator } => {
                    // The declared domain is testimony, never inferred from the handle.
                    if *bound_domain_id != domain_id {
                        return Err(FrameProjectionBindingError::StandaloneDomainMismatch.into());
                    }

                    // Another compositor's surface addresses cannot enter this host's frame.
                    if orchestrator.compositor_identity() != runtime.window.compositor_identity {
                        return Err(FrameProjectionBindingError::WrongCompositor.into());
                    }

                    // A cloned handle does not keep its source owner alive.
                    if !orchestrator.is_live() {
                        return Err(FrameProjectionBindingError::SourceUnavailable.into());
                    }

                    orchestrator.project()?
                }
                NavigationProjectionSource::RegisteredRoot(root_id) => {
                    let registry = runtime
                        .authorities
                        .navigation_root_registry
                        .ok_or(FrameProjectionBindingError::MissingNavigationRootRegistry)?;
                    let router = runtime
                        .authorities
                        .navigation_domain_router
                        .ok_or(FrameProjectionBindingError::MissingNavigationDomainRouter)?;
                    let root = registry.root(*root_id).ok_or(FrameProjectionBindingError::UnknownRoot(*root_id))?;

                    if root.compositor_identity() != runtime.window.compositor_identity {
                        return Err(FrameProjectionBindingError::WrongCompositor.into());
                    }

                    // Qualify the registered root's admitted domain/surface association.
                    let focus_binding = router
                        .validate_projection_root_guarded(&guard, *root_id)
                        .map_err(FrameProjectionBindingError::Router)?;
                    let projection = root.project()?;

                    // Independent association and navigation testimony must name the same active surface.
                    if projection.active_surface != Some(focus_binding.navigation_surface_id) {
                        return Err(FrameProjectionPullError::RegisteredRootFocusMismatch {
                            root_id:   *root_id,
                            projected: projection.active_surface,
                            bound:     focus_binding.navigation_surface_id,
                        });
                    }

                    projection
                }
            };

            navigation_contexts.push(NavigationProjectionContext {
                navigation_surfaces: projection.navigation_surfaces,
                active_surface:      projection.active_surface,
            });
        }

        // Overlay and focus testimony come from their own authorities.
        let overlay_surfaces = runtime
            .authorities
            .overlay_domain_coordinator
            .active_projection_guarded(&guard)
            .map_err(FrameProjectionPullError::Overlay)?
            .map(|projection| projection.surfaces_bottom_first)
            .unwrap_or_default();

        let interaction_domain = runtime
            .authorities
            .interaction_domains
            .state(domain_id)
            .ok_or(FrameProjectionBindingError::UnknownWindowDomain(runtime.window.window_id))?;
        let focus = runtime
            .authorities
            .focus_resolver
            .focus_projection_guarded(guard.focus_capability(), &interaction_domain.focus_manager, domain_id)?;

        let frame_projection = NavigationFrameProjection::new(runtime.window.compositor_identity, navigation_contexts, overlay_surfaces, focus.focused_surface);
        let view = runtime.compositor.apply_frame_projection(&frame_projection)?;

        // Revalidate the original binding epoch before any sink publication.
        let current = runtime.bindings.binding_guarded(&guard, key)?;

        if current.as_ref().map(VersionedFrameProjectionBinding::epoch) != Some(epoch_hint)
            || current.as_ref().map(|current| current.binding.interaction_domain_id) != Some(domain_id)
        {
            return Err(FrameProjectionPullError::RetryNextFrame);
        }

        Ok(view)
    })();

    // Publish one complete sink, or clear it for a non-stale composition refusal.
    match resolved {
        Ok(view) => {
            FrameProjectionBindingRegistry::screen_host_mut(&mut runtime.window, key)?.set_projected_view(view);
            Ok(FrameProjectionPullOutcome::Published { epoch: epoch_hint })
        }
        Err(FrameProjectionPullError::RetryNextFrame) => Err(FrameProjectionPullError::RetryNextFrame),
        Err(error) => {
            FrameProjectionBindingRegistry::screen_host_mut(&mut runtime.window, key)
                .expect("guarded live ScreenHost changed during projection pull")
                .clear_projected_view();
            Err(error)
        }
    }
}

/// Binding admission, reservation, identity or lifecycle validation failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameProjectionBindingError {
    /// The supplied guard belongs to a different overlay coordinator.
    GuardMismatch,

    /// The guard's interaction domain differs from the required binding domain.
    GuardDomainMismatch {
        /// Domain required by the binding or guarded operation.
        expected: InteractionDomainId,

        /// Domain carried by the supplied transition token.
        actual: InteractionDomainId,
    },

    /// The projection key and supplied window access name different windows.
    WindowMismatch,

    /// Supplied window/domain testimony does not match the binding or authority.
    WindowDomainMismatch,

    /// The named window or its interaction-domain record is unavailable.
    UnknownWindowDomain(WindowId),

    /// The key does not resolve to a live node in the supplied tree.
    MissingScreenHost(ScreenHostProjectionKey),

    /// The node is not ScreenHost or fails the required retained-mount identity.
    WrongScreenHost(ScreenHostProjectionKey),

    /// Orphan repair removed the binding, reverse indexes and participation claims.
    ///
    /// This reports a lifecycle breach after successful repair, not a refusal
    /// that left the registry unchanged.
    MissingScreenHostInvalidated(ScreenHostProjectionKey),

    /// The operation requires a binding that is absent for this key.
    UnknownBinding(ScreenHostProjectionKey),

    /// The installed version no longer matches the preparation's expected epoch.
    StaleEpoch {
        /// Epoch supplied by the caller's prior guarded observation.
        expected: FrameProjectionEpoch,

        /// Epoch currently installed for the key.
        actual: FrameProjectionEpoch,
    },

    /// An existing key cannot be moved to another interaction domain in place.
    BindingDomainImmutable,

    /// Another prepared mutation already reserves this ScreenHost key.
    Busy(ScreenHostProjectionKey),

    /// A registered-root source lacks its explicitly supplied registry.
    MissingNavigationRootRegistry,

    /// A registered-root source lacks its explicitly supplied domain router.
    MissingNavigationDomainRouter,

    /// The supplied root registry has no entry for the declared root.
    UnknownRoot(NavigationRootId),

    /// The named orchestrator is no longer a live source.
    SourceUnavailable,

    /// A standalone source's declared domain differs from its frame binding.
    StandaloneDomainMismatch,

    /// A source or runtime compositor differs from captured window testimony.
    WrongCompositor,

    /// Reverse-reference indexes disagree with the complete binding records.
    ReverseIndexMismatch,

    /// A source-held participation reservation could not be prepared.
    Participation(FrameProjectionParticipationError),

    /// A checked epoch or preparation identity cannot advance.
    Exhausted,

    /// Registered-root domain or root/focus-association validation failed.
    Router(NavigationDomainRouterError),
}

impl From<NavigationDomainRouterError> for FrameProjectionBindingError {
    fn from(value: NavigationDomainRouterError) -> Self {
        Self::Router(value)
    }
}

impl From<FrameProjectionParticipationError> for FrameProjectionBindingError {
    fn from(value: FrameProjectionParticipationError) -> Self {
        Self::Participation(value)
    }
}

#[derive(Debug)]
struct FrameProjectionBindingRegistryState {
    bindings:             HashMap<ScreenHostProjectionKey, VersionedFrameProjectionBinding>,
    root_consumers:       HashMap<NavigationRootId, HashSet<ScreenHostProjectionKey>>,
    domain_consumers:     HashMap<InteractionDomainId, HashSet<ScreenHostProjectionKey>>,
    next_epoch:           u64,
    pending_preparations: HashMap<ScreenHostProjectionKey, u64>,
}

impl FrameProjectionBindingRegistryState {
    fn reserve_epoch(&mut self) -> Result<FrameProjectionEpoch, FrameProjectionBindingError> {
        let epoch = FrameProjectionEpoch(self.next_epoch);
        self.next_epoch = self.next_epoch.checked_add(1).ok_or(FrameProjectionBindingError::Exhausted)?;
        Ok(epoch)
    }

    fn add_reverse_indexes(&mut self, key: ScreenHostProjectionKey, binding: &FrameProjectionBinding) {
        let domain_inserted = self.domain_consumers.entry(binding.interaction_domain_id).or_default().insert(key);
        assert!(domain_inserted, "projection domain index already contained key");
        for root_id in binding.registered_roots() {
            let root_inserted = self.root_consumers.entry(root_id).or_default().insert(key);
            assert!(root_inserted, "projection root index already contained key");
        }
    }

    fn remove_reverse_indexes(&mut self, key: ScreenHostProjectionKey, binding: &FrameProjectionBinding) {
        let remove_domain = {
            let consumers = self
                .domain_consumers
                .get_mut(&binding.interaction_domain_id)
                .expect("projection domain index disappeared");
            assert!(consumers.remove(&key), "projection domain index missed key");
            consumers.is_empty()
        };
        if remove_domain {
            self.domain_consumers.remove(&binding.interaction_domain_id);
        }
        for root_id in binding.registered_roots() {
            let remove_root = {
                let consumers = self.root_consumers.get_mut(&root_id).expect("projection root index disappeared");
                assert!(consumers.remove(&key), "projection root index missed key");
                consumers.is_empty()
            };
            if remove_root {
                self.root_consumers.remove(&root_id);
            }
        }
    }

    fn install_binding(&mut self, key: ScreenHostProjectionKey, versioned: VersionedFrameProjectionBinding) {
        assert!(!self.bindings.contains_key(&key), "projection binding unexpectedly replaced");
        self.add_reverse_indexes(key, &versioned.binding);
        let previous = self.bindings.insert(key, versioned);
        assert!(previous.is_none());
    }

    fn reverse_indexes_match(&self, key: ScreenHostProjectionKey, binding: &FrameProjectionBinding) -> bool {
        let domain_membership_matches = self
            .domain_consumers
            .iter()
            .all(|(domain_id, keys)| keys.contains(&key) == (*domain_id == binding.interaction_domain_id));
        let registered_roots = binding.registered_roots();
        let root_membership_matches = self
            .root_consumers
            .iter()
            .all(|(root_id, keys)| keys.contains(&key) == registered_roots.contains(root_id));
        domain_membership_matches
            && root_membership_matches
            && self
                .domain_consumers
                .get(&binding.interaction_domain_id)
                .is_some_and(|keys| keys.contains(&key))
            && registered_roots
                .iter()
                .all(|root_id| self.root_consumers.get(root_id).is_some_and(|keys| keys.contains(&key)))
    }

    fn remove_binding(&mut self, key: ScreenHostProjectionKey) -> VersionedFrameProjectionBinding {
        let removed = self.bindings.remove(&key).expect("prepared projection binding must remain installed");
        self.remove_reverse_indexes(key, &removed.binding);
        removed
    }
}

/// Application-owned binding, epoch and reverse-reference lifecycle registry.
///
/// Clones address the same records and reservation lanes. The registry is bound
/// to the supplied overlay coordinator and stores neither widget references nor
/// resolved views. ScreenHost remains the sole resolved-view sink.
#[derive(Debug, Clone)]
pub struct FrameProjectionBindingRegistry {
    coordinator_identity: u64,
    inner:                Rc<RefCell<FrameProjectionBindingRegistryState>>,
}

static NEXT_PROJECTION_PREPARATION_IDENTITY: AtomicU64 = AtomicU64::new(1);

fn allocate_projection_preparation_identity() -> Result<u64, FrameProjectionBindingError> {
    NEXT_PROJECTION_PREPARATION_IDENTITY
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |current| current.checked_add(1))
        .map_err(|_| FrameProjectionBindingError::Exhausted)
}

impl FrameProjectionBindingRegistry {
    /// Create an empty registry bound to the explicit coordinator's identity.
    pub fn new(coordinator: &OverlayDomainCoordinator) -> Self {
        Self {
            coordinator_identity: coordinator.identity(),
            inner:                Rc::new(RefCell::new(FrameProjectionBindingRegistryState {
                bindings:             HashMap::new(),
                root_consumers:       HashMap::new(),
                domain_consumers:     HashMap::new(),
                next_epoch:           1,
                pending_preparations: HashMap::new(),
            })),
        }
    }

    /// Bootstrap only a key's immutable domain and current epoch without a token.
    ///
    /// This does not expose binding contents or grant snapshot validity. Acquire
    /// that domain's guard and revalidate through [`Self::binding_guarded`].
    pub fn guard_identity(&self, key: ScreenHostProjectionKey) -> Option<(InteractionDomainId, FrameProjectionEpoch)> {
        self.inner
            .borrow()
            .bindings
            .get(&key)
            .map(|versioned| (versioned.binding.interaction_domain_id, versioned.epoch))
    }

    /// Validate and install a binding, or prepare and commit its replacement.
    ///
    /// Requires matching explicit authority/window access and the domain token.
    /// The domain of an existing key is immutable. Success clears the old host
    /// view and commits a fresh checked epoch, reverse indexes and source claims.
    pub fn install_or_replace(
        &self,
        authorities: FrameProjectionAuthorityAccess<'_>,
        mut window: FrameProjectionWindowAccess<'_>,
        key: ScreenHostProjectionKey,
        binding: FrameProjectionBinding,
        guard: &DomainTransitionGuardToken,
    ) -> Result<FrameProjectionEpoch, FrameProjectionBindingError> {
        if let Some((domain_id, expected_epoch)) = self.guard_identity(key) {
            if domain_id != binding.interaction_domain_id {
                return Err(FrameProjectionBindingError::BindingDomainImmutable);
            }

            let prepared = self.prepare_remove_or_replace_guarded(authorities, &window, key, expected_epoch, Some(binding), guard)?;
            return Ok(self
                .commit_remove_or_replace_guarded(&mut window, guard, prepared)
                .expect("prepared projection replacement has an epoch"));
        }

        let participants = self.validate_binding(authorities, &window, key, &binding, guard)?;
        let participant_changes = Self::prepare_participant_changes(&[], &participants, guard)?;

        // Reserve an epoch only after all source participation changes prepare.
        let epoch = {
            let mut state = self.inner.borrow_mut();
            if state.pending_preparations.contains_key(&key) {
                return Err(FrameProjectionBindingError::Busy(key));
            }
            state.reserve_epoch()?
        };

        Self::screen_host_mut(&mut window, key)?.clear_projected_view();
        self.inner
            .borrow_mut()
            .install_binding(key, VersionedFrameProjectionBinding { epoch, binding, participants });

        for prepared in participant_changes {
            prepared.commit();
        }

        Ok(epoch)
    }

    /// Prepare and commit removal of an existing binding under its domain guard.
    ///
    /// Success clears the actual ScreenHost view and releases reverse references
    /// and source claims. An absent key returns [`FrameProjectionBindingError::UnknownBinding`].
    pub fn remove(
        &self,
        mut window: FrameProjectionWindowAccess<'_>,
        key: ScreenHostProjectionKey,
        guard: &DomainTransitionGuardToken,
    ) -> Result<(), FrameProjectionBindingError> {
        let current = self
            .inner
            .borrow()
            .bindings
            .get(&key)
            .cloned()
            .ok_or(FrameProjectionBindingError::UnknownBinding(key))?;
        let domain_id = current.binding.interaction_domain_id;
        let expected_epoch = current.epoch;
        self.validate_guard(guard, domain_id)?;
        self.validate_window_identity(&window, key, domain_id)?;
        Self::validate_screen_host(&window, key)?;
        let participant_changes = Self::prepare_participant_changes(&current.participants, &[], guard)?;
        let prepared = self.reserve_prepared_mutation(key, expected_epoch, None, participant_changes, guard)?;
        self.commit_remove_or_replace_guarded(&mut window, guard, prepared);
        Ok(())
    }

    /// Reserve removal or replacement against one exact current binding epoch.
    ///
    /// Validates the host, reverse indexes and optional replacement, then reserves
    /// participant changes and a replacement epoch. Committed binding records,
    /// indexes and the host view remain unchanged until commit. Dropping the
    /// preparation releases its reservations; allocated epochs are not reused.
    pub fn prepare_remove_or_replace_guarded(
        &self,
        authorities: FrameProjectionAuthorityAccess<'_>,
        window: &FrameProjectionWindowAccess<'_>,
        key: ScreenHostProjectionKey,
        expected_epoch: FrameProjectionEpoch,
        replacement: Option<FrameProjectionBinding>,
        guard: &DomainTransitionGuardToken,
    ) -> Result<PreparedFrameProjectionBindingMutation, FrameProjectionBindingError> {
        let current = {
            let state = self.inner.borrow();
            let current = state.bindings.get(&key).ok_or(FrameProjectionBindingError::UnknownBinding(key))?;

            if !state.reverse_indexes_match(key, &current.binding) {
                return Err(FrameProjectionBindingError::ReverseIndexMismatch);
            }

            current.clone()
        };

        // An observed binding version cannot prepare a successor after replacement.
        if current.epoch != expected_epoch {
            return Err(FrameProjectionBindingError::StaleEpoch {
                expected: expected_epoch,
                actual:   current.epoch,
            });
        }

        self.validate_guard(guard, current.binding.interaction_domain_id)?;
        self.validate_window(authorities, window, key, current.binding.interaction_domain_id)?;

        let replacement = if let Some(replacement) = replacement {
            if replacement.interaction_domain_id != current.binding.interaction_domain_id {
                return Err(FrameProjectionBindingError::BindingDomainImmutable);
            }
            let participants = self.resolve_participants(authorities, window, &replacement, guard)?;
            Some((replacement, participants))
        } else {
            None
        };

        let replacement_participants = replacement.as_ref().map_or(&[][..], |(_, participants)| participants.as_slice());
        let participant_changes = Self::prepare_participant_changes(&current.participants, replacement_participants, guard)?;

        self.reserve_prepared_mutation(key, expected_epoch, replacement, participant_changes, guard)
    }

    /// Commit a matching prepared removal/replacement without another fallible phase.
    ///
    /// Clears the host view, installs or removes the binding, updates reverse
    /// indexes and commits participant changes. Returns the new epoch for a
    /// replacement, or `None` for removal.
    ///
    /// # Panics
    ///
    /// Panics if the registry, guard identity/generation, window identity/domain,
    /// live host, installed epoch or reservation no longer matches preparation.
    /// Supply the same qualified window access and held token used to prepare.
    pub fn commit_remove_or_replace_guarded(
        &self,
        window: &mut FrameProjectionWindowAccess<'_>,
        guard: &DomainTransitionGuardToken,
        mut prepared: PreparedFrameProjectionBindingMutation,
    ) -> Option<FrameProjectionEpoch> {
        assert!(Rc::ptr_eq(&self.inner, &prepared.registry.inner), "projection mutation belongs to another registry");
        assert_eq!(self.coordinator_identity, prepared.registry.coordinator_identity);
        assert_eq!(guard.coordinator_identity(), self.coordinator_identity);
        assert_eq!(guard.interaction_domain_id(), prepared.domain_id);
        assert_eq!(guard.generation(), prepared.guard_generation);
        assert_eq!(window.window_id, prepared.key.window_id);
        assert_eq!(window.interaction_domain_id, prepared.domain_id);

        // Clear the old sink before changing its binding epoch.
        Self::screen_host_mut(window, prepared.key)
            .expect("prepared ScreenHost must remain live under the domain guard")
            .clear_projected_view();

        let result_epoch = prepared.replacement.as_ref().map(|replacement| replacement.epoch);
        let mut state = self.inner.borrow_mut();
        assert_eq!(state.pending_preparations.get(&prepared.key), Some(&prepared.preparation_identity));
        let current = state.bindings.get(&prepared.key).expect("prepared projection binding disappeared");
        assert_eq!(current.epoch, prepared.expected_epoch);

        state.remove_binding(prepared.key);
        if let Some(replacement) = prepared.replacement.take() {
            state.install_binding(prepared.key, replacement);
        }

        state.pending_preparations.remove(&prepared.key);
        drop(state);

        // End the registry write borrow before committing source-held participation deltas.
        for participant_change in prepared.participant_changes.drain(..) {
            participant_change.commit();
        }

        prepared.committed = true;

        result_epoch
    }

    /// Remove a binding whose missing or wrong-type ScreenHost was already proven.
    ///
    /// The caller must establish that orphan fact while holding this domain's
    /// guard; this method has no tree access and cannot prove it independently.
    /// Successful repair removes binding/index/participation state and returns
    /// [`FrameProjectionBindingError::MissingScreenHostInvalidated`] as `Err`.
    /// It performs no widget call and does not replace remove-before-destroy.
    pub fn invalidate_missing_screen_host(&self, key: ScreenHostProjectionKey, guard: &DomainTransitionGuardToken) -> Result<(), FrameProjectionBindingError> {
        let current = self
            .inner
            .borrow()
            .bindings
            .get(&key)
            .cloned()
            .ok_or(FrameProjectionBindingError::UnknownBinding(key))?;
        let domain_id = current.binding.interaction_domain_id;

        self.validate_guard(guard, domain_id)?;

        let participant_changes = Self::prepare_participant_changes(&current.participants, &[], guard)?;
        let mut state = self.inner.borrow_mut();

        // Refuse a competing key reservation before retiring the binding.
        if state.pending_preparations.contains_key(&key) {
            return Err(FrameProjectionBindingError::Busy(key));
        }

        state.remove_binding(key);
        drop(state);

        for participant_change in participant_changes {
            participant_change.commit();
        }

        // Repair succeeded; Err records the lifecycle breach rather than a rollback.
        Err(FrameProjectionBindingError::MissingScreenHostInvalidated(key))
    }

    /// Return owned keys referencing the root, checked against guarded records.
    ///
    /// Reverse-index disagreement is an error; no partial consumer set is returned.
    /// Keep the domain token while preparing the complete lifecycle operation.
    pub fn root_consumers(
        &self,
        guard: &DomainTransitionGuardToken,
        root_id: NavigationRootId,
    ) -> Result<HashSet<ScreenHostProjectionKey>, FrameProjectionBindingError> {
        self.validate_guard_identity(guard)?;
        let state = self.inner.borrow();
        let consumers = state.root_consumers.get(&root_id).cloned().unwrap_or_default();
        let expected: HashSet<_> = state
            .bindings
            .iter()
            .filter_map(|(key, versioned)| {
                (versioned.binding.interaction_domain_id == guard.interaction_domain_id() && versioned.binding.registered_roots().contains(&root_id))
                    .then_some(*key)
            })
            .collect();
        if consumers != expected {
            return Err(FrameProjectionBindingError::ReverseIndexMismatch);
        }
        Ok(consumers)
    }

    /// Return the domain's complete owned consumer-key snapshot under its token.
    ///
    /// Validates the reverse index against binding records without exposing a
    /// live iterator that teardown could invalidate.
    pub fn domain_consumers(
        &self,
        guard: &DomainTransitionGuardToken,
        domain_id: InteractionDomainId,
    ) -> Result<HashSet<ScreenHostProjectionKey>, FrameProjectionBindingError> {
        self.validate_guard(guard, domain_id)?;
        let state = self.inner.borrow();
        let consumers = state.domain_consumers.get(&domain_id).cloned().unwrap_or_default();
        let expected: HashSet<_> = state
            .bindings
            .iter()
            .filter_map(|(key, versioned)| (versioned.binding.interaction_domain_id == domain_id).then_some(*key))
            .collect();
        if consumers != expected {
            return Err(FrameProjectionBindingError::ReverseIndexMismatch);
        }
        Ok(consumers)
    }

    /// Read an owned binding/version snapshot under the matching domain guard.
    ///
    /// A missing key returns `None`. A foreign coordinator or domain is refused.
    /// Retain the token while using the snapshot in a coherent frame operation.
    pub fn binding_guarded(
        &self,
        guard: &DomainTransitionGuardToken,
        key: ScreenHostProjectionKey,
    ) -> Result<Option<VersionedFrameProjectionBinding>, FrameProjectionBindingError> {
        self.validate_guard_identity(guard)?;
        let binding = self.inner.borrow().bindings.get(&key).cloned();
        if let Some(binding) = binding.as_ref()
            && binding.binding.interaction_domain_id != guard.interaction_domain_id()
        {
            return Err(FrameProjectionBindingError::GuardDomainMismatch {
                expected: binding.binding.interaction_domain_id,
                actual:   guard.interaction_domain_id(),
            });
        }
        Ok(binding)
    }

    fn reserve_prepared_mutation(
        &self,
        key: ScreenHostProjectionKey,
        expected_epoch: FrameProjectionEpoch,
        replacement: Option<(FrameProjectionBinding, Vec<NavigationSurfaceOrchestratorHandle>)>,
        participant_changes: Vec<PreparedFrameProjectionParticipation>,
        guard: &DomainTransitionGuardToken,
    ) -> Result<PreparedFrameProjectionBindingMutation, FrameProjectionBindingError> {
        let preparation_identity = allocate_projection_preparation_identity()?;
        let mut state = self.inner.borrow_mut();
        let current = state.bindings.get(&key).ok_or(FrameProjectionBindingError::UnknownBinding(key))?;

        // Only the exact observed binding version can reserve a successor.
        if current.epoch != expected_epoch {
            return Err(FrameProjectionBindingError::StaleEpoch {
                expected: expected_epoch,
                actual:   current.epoch,
            });
        }

        let domain_id = current.binding.interaction_domain_id;

        // A single key has one live preparation lane.
        if state.pending_preparations.contains_key(&key) {
            return Err(FrameProjectionBindingError::Busy(key));
        }

        let replacement = match replacement {
            Some((binding, participants)) => Some(VersionedFrameProjectionBinding {
                epoch: state.reserve_epoch()?,
                binding,
                participants,
            }),
            None => None,
        };

        state.pending_preparations.insert(key, preparation_identity);

        Ok(PreparedFrameProjectionBindingMutation {
            registry: self.clone(),
            key,
            domain_id,
            guard_generation: guard.generation(),
            preparation_identity,
            expected_epoch,
            replacement,
            participant_changes,
            committed: false,
        })
    }

    fn validate_binding(
        &self,
        authorities: FrameProjectionAuthorityAccess<'_>,
        window: &FrameProjectionWindowAccess<'_>,
        key: ScreenHostProjectionKey,
        binding: &FrameProjectionBinding,
        guard: &DomainTransitionGuardToken,
    ) -> Result<Vec<NavigationSurfaceOrchestratorHandle>, FrameProjectionBindingError> {
        self.validate_guard(guard, binding.interaction_domain_id)?;
        self.validate_window(authorities, window, key, binding.interaction_domain_id)?;
        self.resolve_participants(authorities, window, binding, guard)
    }

    fn validate_window(
        &self,
        authorities: FrameProjectionAuthorityAccess<'_>,
        window: &FrameProjectionWindowAccess<'_>,
        key: ScreenHostProjectionKey,
        domain_id: InteractionDomainId,
    ) -> Result<(), FrameProjectionBindingError> {
        self.validate_window_identity(window, key, domain_id)?;
        match authorities.interaction_domains.domain_for_window(window.window_id) {
            Some(actual) if actual == domain_id => {}
            Some(_) => return Err(FrameProjectionBindingError::WindowDomainMismatch),
            None => {
                return Err(FrameProjectionBindingError::UnknownWindowDomain(window.window_id));
            }
        }
        Self::validate_screen_host(window, key)
    }

    fn validate_window_identity(
        &self,
        window: &FrameProjectionWindowAccess<'_>,
        key: ScreenHostProjectionKey,
        domain_id: InteractionDomainId,
    ) -> Result<(), FrameProjectionBindingError> {
        if key.window_id != window.window_id {
            return Err(FrameProjectionBindingError::WindowMismatch);
        }
        if window.interaction_domain_id != domain_id {
            return Err(FrameProjectionBindingError::WindowDomainMismatch);
        }
        Ok(())
    }

    fn resolve_participants(
        &self,
        authorities: FrameProjectionAuthorityAccess<'_>,
        window: &FrameProjectionWindowAccess<'_>,
        binding: &FrameProjectionBinding,
        guard: &DomainTransitionGuardToken,
    ) -> Result<Vec<NavigationSurfaceOrchestratorHandle>, FrameProjectionBindingError> {
        let mut participants = Vec::new();

        for source in &binding.navigation_sources {
            let participant = match source {
                NavigationProjectionSource::StandaloneOrchestrator { bound_domain_id, orchestrator } => {
                    // A standalone declaration must qualify its domain explicitly.
                    if *bound_domain_id != binding.interaction_domain_id {
                        return Err(FrameProjectionBindingError::StandaloneDomainMismatch);
                    }

                    // Cross-compositor addresses cannot satisfy this window's binding.
                    if orchestrator.compositor_identity() != window.compositor_identity {
                        return Err(FrameProjectionBindingError::WrongCompositor);
                    }

                    // Retained mechanics do not prove that the source owner is still live.
                    if !orchestrator.is_live() {
                        return Err(FrameProjectionBindingError::SourceUnavailable);
                    }

                    orchestrator.clone()
                }
                NavigationProjectionSource::RegisteredRoot(root_id) => {
                    let registry = authorities
                        .navigation_root_registry
                        .ok_or(FrameProjectionBindingError::MissingNavigationRootRegistry)?;
                    let router = authorities
                        .navigation_domain_router
                        .ok_or(FrameProjectionBindingError::MissingNavigationDomainRouter)?;
                    let root = registry.root(*root_id).ok_or(FrameProjectionBindingError::UnknownRoot(*root_id))?;

                    if root.compositor_identity() != window.compositor_identity {
                        return Err(FrameProjectionBindingError::WrongCompositor);
                    }

                    router.validate_projection_root_guarded(guard, *root_id)?;

                    root.projection_handle()
                }
            };

            // Deduplicate source claims without changing the declared projection order.
            if !participants.contains(&participant) {
                participants.push(participant);
            }
        }

        Ok(participants)
    }

    fn prepare_participant_changes(
        current: &[NavigationSurfaceOrchestratorHandle],
        replacement: &[NavigationSurfaceOrchestratorHandle],
        guard: &DomainTransitionGuardToken,
    ) -> Result<Vec<PreparedFrameProjectionParticipation>, FrameProjectionBindingError> {
        let mut prepared = Vec::new();
        for participant in current {
            if !replacement.contains(participant) {
                prepared.push(participant.prepare_frame_projection_participation_remove(guard)?);
            }
        }
        for participant in replacement {
            if !current.contains(participant) {
                prepared.push(participant.prepare_frame_projection_participation_add(guard)?);
            }
        }
        Ok(prepared)
    }

    fn validate_guard(&self, guard: &DomainTransitionGuardToken, domain_id: InteractionDomainId) -> Result<(), FrameProjectionBindingError> {
        self.validate_guard_identity(guard)?;
        if guard.interaction_domain_id() != domain_id {
            return Err(FrameProjectionBindingError::GuardDomainMismatch {
                expected: domain_id,
                actual:   guard.interaction_domain_id(),
            });
        }
        Ok(())
    }

    fn validate_guard_identity(&self, guard: &DomainTransitionGuardToken) -> Result<(), FrameProjectionBindingError> {
        if guard.coordinator_identity() != self.coordinator_identity {
            return Err(FrameProjectionBindingError::GuardMismatch);
        }
        Ok(())
    }

    fn validate_screen_host(window: &FrameProjectionWindowAccess<'_>, key: ScreenHostProjectionKey) -> Result<(), FrameProjectionBindingError> {
        let node = window
            .widget_tree
            .node(key.node_id)
            .ok_or(FrameProjectionBindingError::MissingScreenHost(key))?;
        if node.widget.as_any().downcast_ref::<ScreenHost>().is_none() {
            return Err(FrameProjectionBindingError::WrongScreenHost(key));
        }
        if window.widget_tree.allocated_host(key.node_id).is_some() {
            let actual = window.widget_tree.concrete_mount(node.id);
            if actual.as_ref() != window.retained_host.as_ref() {
                return Err(FrameProjectionBindingError::WrongScreenHost(key));
            }
        }
        Ok(())
    }

    fn screen_host_mut<'a>(
        window: &'a mut FrameProjectionWindowAccess<'_>,
        key: ScreenHostProjectionKey,
    ) -> Result<&'a mut ScreenHost, FrameProjectionBindingError> {
        let node = window
            .widget_tree
            .node_mut(key.node_id)
            .ok_or(FrameProjectionBindingError::MissingScreenHost(key))?;
        node.widget
            .as_any_mut()
            .downcast_mut::<ScreenHost>()
            .ok_or(FrameProjectionBindingError::WrongScreenHost(key))
    }
}

/// Single-use reservation for one binding's removal or replacement.
///
/// Dropping an uncommitted value releases only its own pending-key reservation
/// and participant changes. The committed binding and host view stay unchanged;
/// an epoch reserved for an abandoned replacement is not reused.
#[derive(Debug)]
pub struct PreparedFrameProjectionBindingMutation {
    registry:             FrameProjectionBindingRegistry,
    key:                  ScreenHostProjectionKey,
    domain_id:            InteractionDomainId,
    guard_generation:     u64,
    preparation_identity: u64,
    expected_epoch:       FrameProjectionEpoch,
    replacement:          Option<VersionedFrameProjectionBinding>,
    participant_changes:  Vec<PreparedFrameProjectionParticipation>,
    committed:            bool,
}

impl PreparedFrameProjectionBindingMutation {
    /// Return the exact ScreenHost key reserved by this preparation.
    pub const fn key(&self) -> ScreenHostProjectionKey {
        self.key
    }
}

impl Drop for PreparedFrameProjectionBindingMutation {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        let mut state = self.registry.inner.borrow_mut();
        if state.pending_preparations.get(&self.key) == Some(&self.preparation_identity) {
            state.pending_preparations.remove(&self.key);
        }
    }
}
