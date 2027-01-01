//! Navigation-root surface ownership, staged lifecycle changes, and compatibility dispatch.
//!
//! `NavigationHost` owns navigation state and guard decisions. This module owns the
//! corresponding complete-entry surface mapping and compositor mutations. Ordinary
//! application transactions coordinate these mechanics with domain focus, overlays,
//! projection bindings, and routing before publishing one prepared result.
//!
//! Direct dispatch and the local overlay stack remain compatibility paths; their
//! surface-focus observations do not replace the domain's input-focus authority.

use std::{
    any::Any,
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::{Rc, Weak},
    sync::atomic::{AtomicU64, Ordering},
};

use crate::{
    compositor::{
        Compositor, CompositorIdentity, PreparedSurfaceBatch, SceneKey, SurfaceBatchPreparationError, SurfaceId as CompositorSurfaceId, SurfaceMutationBatch,
        SurfaceVisibility,
    },
    core::{
        math::RectF,
        overlay_domain_coordinator::{DomainTransitionGuardToken, OverlayDisposition, OverlayOwnerId, OverlayStackId, PreparedOverlaySurfaceExitTestimony},
    },
    model::navigation_host::{
        NavigationAuthorizationResult, NavigationCommitParticipationError, NavigationCommitParticipationGate, NavigationCommitParticipationIdentity,
        NavigationDecision, NavigationEntry, NavigationGuardAuthorization, NavigationGuardContextGeneration, NavigationHost, NavigationIntent,
        NavigationMechanicsGeneration, NavigationNodeId, NavigationOutcome, NavigationPreparationError, PreparedNavigationCommit,
    },
};

/// Supplies scene keys for surfaces created by a navigation owner.
///
/// Implementations must keep allocated keys distinct within the compositor namespace
/// shared by their callers; the trait does not reserve a process-wide namespace.
pub trait SceneKeyAllocator {
    /// Allocate the next key for one newly created surface.
    fn allocate(&mut self) -> SceneKey;
}

/// Independent sequential allocator starting at `SceneKey::BASE.get() + 1`.
///
/// Each instance starts the same local sequence. Callers sharing a compositor must
/// coordinate their allocators and any keys already used by other surface owners.
pub struct IncrementalSceneKeyAllocator {
    next: u64,
}

impl IncrementalSceneKeyAllocator {
    /// Start a fresh local sequence immediately after the base scene key.
    pub fn new() -> Self {
        Self {
            next: SceneKey::BASE.get() + 1,
        }
    }
}

impl SceneKeyAllocator for IncrementalSceneKeyAllocator {
    fn allocate(&mut self) -> SceneKey {
        let key = SceneKey::new(self.next);
        self.next += 1;
        key
    }
}

/// Change to the complete-entry path suffix after a navigation dispatch.
///
/// Derived from the common prefix of the old and new paths (SPEC-HAL-233), not from
/// navigation history or the current input-focus target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepTransition {
    /// The path gained exactly one entry without removing an existing entry.
    Advance,

    /// The path lost exactly one entry without adding a replacement.
    Retreat,

    /// Path diverged beyond single-step advance/retreat.
    /// Covers multi-step jumps and redirected replacements.
    Replace {
        /// Number of complete entries removed from the old path suffix.
        removed: usize,

        /// Number of complete entries added in the new path suffix.
        added: usize,
    },

    /// The path suffix did not change, or dispatch reported no committed path change.
    ///
    /// This path classification alone does not describe overlay or focus effects.
    NoOp,
}

/// Compatibility observation of the orchestrator's surface-focus change.
///
/// Derived from its old and new focused surfaces. Domain input focus remains owned
/// by the focus coordinator (SPEC-HAL-235); this value grants no routing authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusTransition {
    /// A surface became the compatibility focus holder when no previous holder existed.
    Gained {
        /// Newly recorded compatibility focus holder.
        surface: CompositorSurfaceId,
    },

    /// The previous compatibility focus holder was removed without a successor.
    Lost {
        /// Previous compatibility focus holder.
        surface: CompositorSurfaceId,
    },

    /// The compatibility focus holder changed from one surface to another.
    Transferred {
        /// Compatibility focus holder before publication.
        from: CompositorSurfaceId,

        /// Compatibility focus holder after publication.
        to: CompositorSurfaceId,
    },

    /// Compatibility marker for clearing all surface focus.
    ///
    /// Pairwise reconciliation currently reports a removed holder through `Lost`.
    Cleared,
}

/// Semantic label retained by the local compatibility overlay stack.
///
/// The label alone does not admit a modal, popover, or context-menu owner into the
/// domain overlay/focus coordinator (SPEC-HAL-236).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayKind {
    /// Modal-style compatibility overlay.
    Modal,

    /// Popover-style compatibility overlay.
    Popover,

    /// Context-menu-style compatibility overlay.
    ContextMenu,
}

/// Per-root z-band size. Each root gets Z_BAND_SIZE z-indices for navigation + overlay surfaces (SPEC-HAL-237).
const Z_BAND_SIZE: i32 = 1000;

/// Offset within a root's z-band where overlay surfaces begin.
/// Navigation surfaces: [z_base, z_base + OVERLAY_Z_OFFSET)
/// Overlay surfaces: [z_base + OVERLAY_Z_OFFSET, z_base + Z_BAND_SIZE)
const OVERLAY_Z_OFFSET: i32 = 500;

/// Unique identifier for a navigation root in a multiroot registry (SPEC-HAL-237).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NavigationRootId(pub u32);

/// Why a navigation-owned surface was terminated (SPEC-HAL-234).
/// Orchestrator-local: not exposed to compositor. Used for enforcement and diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceTerminationReason {
    /// Single step backward (removed == 1, added == 0).
    StepRetreat,

    /// Multi-step path change (removed > 1, or removed > 0 with added > 0).
    StepReplace,

    /// A path replacement left only the root; a single-entry retreat remains `StepRetreat`.
    RootReset,

    /// The owning navigation root or domain was torn down.
    HostTeardown,

    /// An overlay was explicitly dismissed by its compatibility or coordinated owner.
    OverlayClosed,

    /// Overlay auto-terminated by navigation path change (SPEC-HAL-236 INV-236-N1).
    OverlayReplaced,
}

/// Outcome of the direct compatibility navigation-dispatch path.
///
/// Only an allowed or redirected prepared commit publishes path and surface changes.
/// Refusals and retries retain the current host state; these observations do not
/// replace an ordinary application coordinator's combined transaction result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrchestratedNavigationResult {
    /// Guard/commit decision, including unchanged-state refusal and retry outcomes.
    pub decision: NavigationDecision,

    /// Host's current node when the dispatch returns.
    pub current_node: NavigationNodeId,

    /// Published active surface, also exposed for an unchanged `NoOp` decision.
    ///
    /// Denied, unavailable, and retry outcomes deliberately report `None`.
    pub active_surface: Option<CompositorSurfaceId>,

    /// Common-prefix classification of the committed path change, or `NoOp`.
    pub step_transition: StepTransition,

    /// Surfaces terminated by this publication, each paired with its owner-level reason.
    pub terminated_surfaces: Vec<(CompositorSurfaceId, SurfaceTerminationReason)>,

    /// Compatibility surface-focus change, if its old and new holders differ.
    pub focus_transition: Option<FocusTransition>,
}

/// Owned navigation-only snapshot of one committed context (SPEC-HAL-246).
///
/// Runtime glue obtains this value during a bounded frame pull. Overlay and focus
/// testimony come from their separate owners. Reconstruct the snapshot for each
/// pull; do not cache it across mutations or pass it to widgets or the renderer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationProjection {
    /// Ordered navigation surfaces from path bottom to top.
    /// Index 0 = root surface. Index N-1 = active navigation surface.
    /// Directly sourced from the committed projection path through the
    /// entry-to-surface map in path order.
    pub navigation_surfaces: Vec<CompositorSurfaceId>,

    /// Currently active (topmost visible) navigation surface.
    /// Directly sourced from orchestrator's active_surface field.
    /// A live frame-bound context must provide `Some`; successful projection
    /// validates this value against the last committed path surface.
    pub active_surface: Option<CompositorSurfaceId>,
}

/// Failure to obtain one complete committed navigation-context snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationProjectionError {
    /// The handle's owning orchestrator has been dropped.
    SourceUnavailable,

    /// A mutable mechanics borrow or prepared transition prevents a stable read.
    Busy,

    /// The committed path is empty, differs from its host, lacks an exact mapping,
    /// or contains a surface inconsistent with the window projection.
    PathMappingMismatch,

    /// The committed active surface differs from the last mapped path surface.
    ActiveSurfaceMismatch,
}

/// Checked, non-reused generation of one orchestrator's lifecycle/mapping state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NavigationOrchestrationGeneration(u64);

impl NavigationOrchestrationGeneration {
    /// Return the checked lifecycle/mapping generation as its raw value.
    pub fn get(self) -> u64 {
        self.0
    }

    fn checked_next(self) -> Option<Self> {
        self.0.checked_add(1).map(Self)
    }
}

/// Semantic lifecycle state owned by NavigationSurfaceOrchestrator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationSurfaceLifecycle {
    /// Allocated for this owner and still awaiting activation.
    Created,

    /// Current navigation entry after activation/publication.
    Active,

    /// Retained ancestor entry outside the currently active navigation step.
    Inactive,

    /// Lifecycle classification for a surface being retired by its owner.
    Terminating,

    /// Terminal lifecycle classification after the surface is destroyed.
    Destroyed,
}

#[derive(Debug, Clone)]
struct NavigationSurfaceRecord {
    surface:   CompositorSurfaceId,
    lifecycle: NavigationSurfaceLifecycle,
}

#[derive(Debug, Clone)]
struct NavigationOverlayRecord {
    surface:      CompositorSurfaceId,
    kind:         OverlayKind,
    host_surface: CompositorSurfaceId,
}

#[derive(Debug)]
struct NavigationSurfaceMechanics {
    // The ordinary App owns one render target for the whole window.
    window_surface:    Option<CompositorSurfaceId>,
    projection_path:   Vec<NavigationEntry>,
    entry_surface_map: HashMap<NavigationEntry, NavigationSurfaceRecord>,
    active_surface:    Option<CompositorSurfaceId>,
    focused_surface:   Option<CompositorSurfaceId>,
    overlay_stack:     Vec<NavigationOverlayRecord>,
    generation:        NavigationOrchestrationGeneration,
    live_preparation:  Option<u64>,
}

/// Refusal to prepare or perform a navigation-owned surface operation.
///
/// Failures leave the prepared host transition unpublished. Variants distinguish
/// owner/generation mismatches, required application participation, overlay ownership,
/// and compositor batch validation; callers must retain the original failure cause.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationSurfacePreparationError {
    /// Another surface preparation already holds this owner's exclusive lease.
    Busy,

    /// The supplied compositor differs from the orchestrator's bound compositor.
    WrongCompositor,

    /// The captured orchestration generation is no longer current.
    StaleGeneration,

    /// An application-participating host requires its domain transition guard.
    FrameProjectionGuardRequired,

    /// The guard does not validate the current participation identity or admission state.
    FrameProjectionGuardMismatch,

    /// The host state, complete-entry mapping, or active surface does not match the prepared transition.
    HostStateMismatch,

    /// The path change would replace or remove the root entry.
    RootMutationForbidden,

    /// A required owner surface no longer exists in the bound compositor.
    MissingSurface(CompositorSurfaceId),

    /// A surface selected for retirement still has an overlay without a qualifying dismissal.
    ExternalOverlayAttached {
        /// Navigation surface that cannot retire while its overlay remains attached.
        surface: CompositorSurfaceId,

        /// Attached overlay missing the required dismissal testimony.
        overlay: CompositorSurfaceId,
    },

    /// An overlay named by the prepared owner's exit testimony no longer exists.
    OverlayExitSurfaceMissing {
        /// Owner identified by the prepared overlay-exit testimony.
        owner_id: OverlayOwnerId,

        /// Stack identified by the prepared overlay-exit testimony.
        stack_id: OverlayStackId,

        /// Missing overlay surface.
        surface: CompositorSurfaceId,
    },

    /// An overlay's mechanical parent does not belong to this root's navigation surfaces.
    OverlayExitSurfaceOutsideRoot {
        /// Owner identified by the prepared overlay-exit testimony.
        owner_id: OverlayOwnerId,

        /// Stack identified by the prepared overlay-exit testimony.
        stack_id: OverlayStackId,

        /// Overlay whose parent is absent or belongs outside this root.
        surface: CompositorSurfaceId,
    },

    /// An exit surface is duplicated or also belongs to the compatibility overlay stack.
    OverlayExitOwnershipConflict(CompositorSurfaceId),

    /// The compositor rejected the complete staged mutation batch.
    MechanicalBatch(SurfaceBatchPreparationError),

    /// A checked orchestration generation or transition identity cannot advance.
    Exhausted,
}

impl From<SurfaceBatchPreparationError> for NavigationSurfacePreparationError {
    fn from(error: SurfaceBatchPreparationError) -> Self {
        Self::MechanicalBatch(error)
    }
}

/// Opaque identity of the exact prepared lifecycle result that may be published.
///
/// Equality binds related prepared work to this exact lease. The value carries no
/// publication authority; the application publication capability remains internal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceTransitionPublicationBinding {
    transition_identity: u64,
    generation:          NavigationOrchestrationGeneration,
}

/// Sealed proof that external overlay/focus/binding detach or replacement has
/// entered the same non-fallible publication sequence.
#[derive(Debug)]
pub(crate) struct SurfaceTransitionPublicationCapability {
    binding:       SurfaceTransitionPublicationBinding,
    participation: Option<NavigationCommitParticipationIdentity>,
}

impl SurfaceTransitionPublicationCapability {
    pub(crate) fn new(prepared: &PreparedNavigationSurfaceTransition<'_>, guard: Option<&DomainTransitionGuardToken>) -> Self {
        let participation = prepared.frame_projection_participation;
        if let Some(required) = participation {
            assert_eq!(guard.map(navigation_commit_participation_identity), Some(required), "surface publication guard does not match frame participation");
        }
        Self {
            binding: prepared.publication_binding(),
            participation,
        }
    }

    pub(crate) fn for_overlay_exit(binding: SurfaceTransitionPublicationBinding) -> Self {
        Self { binding, participation: None }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CommittedNavigationSurfaceTransition {
    pub active_surface:      Option<CompositorSurfaceId>,
    pub step_transition:     StepTransition,
    pub terminated_surfaces: Vec<(CompositorSurfaceId, SurfaceTerminationReason)>,
    pub focus_transition:    Option<FocusTransition>,
}

/// Owns one navigation root's complete-entry mapping and compositor surface mechanics.
///
/// `NavigationHost` owns state and guard decisions. This owner stages the matching
/// surface delta; ordinary application coordination separately settles routing,
/// projection bindings, overlays, and domain input focus before publication.
///
/// Direct dispatch and the local overlay helpers are compatibility paths. Their
/// surface-focus bookkeeping is not the domain's input-focus authority (SPEC-HAL-235).
/// The compositor receives mechanical mutations without navigation semantics.
pub struct NavigationSurfaceOrchestrator {
    nav_host:            NavigationHost,
    mechanics:           Rc<RefCell<NavigationSurfaceMechanics>>,
    liveness:            Rc<()>,
    compositor_identity: CompositorIdentity,
    z_base:              i32,
    scene_key_allocator: Box<dyn SceneKeyAllocator>,
    viewport:            RectF,
}

/// Cloneable projection port for one orchestrator's committed mechanics.
///
/// Cloning retains shared mechanics, but does not keep the orchestrator alive.
/// [`Self::project`] checks the owner's weak liveness token before reading.
/// This public port grants no navigation, focus or surface-mutation authority.
#[derive(Clone)]
pub struct NavigationSurfaceOrchestratorHandle {
    mechanics:            Rc<RefCell<NavigationSurfaceMechanics>>,
    commit_participation: NavigationCommitParticipationGate,
    liveness:             Weak<()>,
    compositor_identity:  CompositorIdentity,
}

impl std::fmt::Debug for NavigationSurfaceOrchestratorHandle {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NavigationSurfaceOrchestratorHandle")
            .field("identity", &(Rc::as_ptr(&self.mechanics) as usize))
            .field("compositor_identity", &self.compositor_identity)
            .finish()
    }
}

impl PartialEq for NavigationSurfaceOrchestratorHandle {
    fn eq(&self, other: &Self) -> bool {
        self.compositor_identity == other.compositor_identity && Rc::ptr_eq(&self.mechanics, &other.mechanics)
    }
}

impl Eq for NavigationSurfaceOrchestratorHandle {}

impl NavigationSurfaceOrchestratorHandle {
    /// Return the owning compositor's opaque identity for binding validation.
    pub const fn compositor_identity(&self) -> CompositorIdentity {
        self.compositor_identity
    }

    pub(crate) fn is_live(&self) -> bool {
        if self.liveness.upgrade().is_none() {
            return false;
        }

        let mechanics = self.mechanics.borrow();
        !mechanics.entry_surface_map.is_empty() && mechanics.active_surface.is_some()
    }

    pub(crate) fn prepare_frame_projection_participation_add(
        &self,
        guard: &DomainTransitionGuardToken,
    ) -> Result<PreparedFrameProjectionParticipation, FrameProjectionParticipationError> {
        if !self.is_live() {
            return Err(FrameProjectionParticipationError::SourceUnavailable);
        }
        self.prepare_frame_projection_participation(guard, true)
    }

    pub(crate) fn prepare_frame_projection_participation_remove(
        &self,
        guard: &DomainTransitionGuardToken,
    ) -> Result<PreparedFrameProjectionParticipation, FrameProjectionParticipationError> {
        self.prepare_frame_projection_participation(guard, false)
    }

    fn prepare_frame_projection_participation(
        &self,
        guard: &DomainTransitionGuardToken,
        add: bool,
    ) -> Result<PreparedFrameProjectionParticipation, FrameProjectionParticipationError> {
        let preparation_identity = allocate_surface_transition_identity().ok_or(FrameProjectionParticipationError::Exhausted)?;
        if self.mechanics.borrow().live_preparation.is_some() {
            return Err(FrameProjectionParticipationError::Busy);
        }
        let identity = navigation_commit_participation_identity(guard);
        let result = if add {
            self.commit_participation.prepare_add(preparation_identity, identity)
        } else {
            self.commit_participation.prepare_remove(preparation_identity, identity)
        };
        result.map_err(FrameProjectionParticipationError::from_commit_error)?;
        Ok(PreparedFrameProjectionParticipation {
            commit_participation: self.commit_participation.clone(),
            preparation_identity,
            committed: false,
        })
    }

    /// Pull one complete navigation-only snapshot while its owner remains alive.
    ///
    /// Returns [`NavigationProjectionError::SourceUnavailable`] after owner drop,
    /// [`NavigationProjectionError::Busy`] while mechanics are borrowed mutably
    /// or a transition is prepared, and mapping errors for inconsistent committed
    /// state. Failure returns no partial snapshot.
    ///
    /// Runtime glue uses the snapshot within its bounded frame pull. It must not
    /// cache the value across mutations or expose it to widgets or the renderer.
    pub fn project(&self) -> Result<NavigationProjection, NavigationProjectionError> {
        if self.liveness.upgrade().is_none() {
            return Err(NavigationProjectionError::SourceUnavailable);
        }

        let mechanics = self.mechanics.try_borrow().map_err(|_| NavigationProjectionError::Busy)?;
        Self::project_mechanics(&mechanics)
    }

    fn project_mechanics(mechanics: &NavigationSurfaceMechanics) -> Result<NavigationProjection, NavigationProjectionError> {
        if mechanics.live_preparation.is_some() {
            return Err(NavigationProjectionError::Busy);
        }

        if mechanics.projection_path.is_empty() || mechanics.entry_surface_map.len() != mechanics.projection_path.len() {
            return Err(NavigationProjectionError::PathMappingMismatch);
        }

        let navigation_surfaces = mechanics
            .projection_path
            .iter()
            .map(|entry| {
                mechanics
                    .entry_surface_map
                    .get(entry)
                    .map(|record| record.surface)
                    .ok_or(NavigationProjectionError::PathMappingMismatch)
            })
            .collect::<Result<Vec<_>, _>>()?;

        if mechanics.active_surface != navigation_surfaces.last().copied() {
            return Err(NavigationProjectionError::ActiveSurfaceMismatch);
        }

        if let Some(surface) = mechanics.window_surface {
            if navigation_surfaces.iter().any(|candidate| *candidate != surface) {
                return Err(NavigationProjectionError::PathMappingMismatch);
            }
        }

        Ok(NavigationProjection {
            navigation_surfaces,
            active_surface: mechanics.active_surface,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameProjectionParticipationError {
    SourceUnavailable,
    Busy,
    GuardMismatch,
    MissingClaim,
    Exhausted,
}

impl FrameProjectionParticipationError {
    fn from_commit_error(error: NavigationCommitParticipationError) -> Self {
        match error {
            NavigationCommitParticipationError::Busy => Self::Busy,
            NavigationCommitParticipationError::GuardRequired | NavigationCommitParticipationError::GuardMismatch => Self::GuardMismatch,
            NavigationCommitParticipationError::MissingClaim => Self::MissingClaim,
            NavigationCommitParticipationError::Exhausted => Self::Exhausted,
        }
    }
}

#[derive(Debug)]
pub(crate) struct PreparedFrameProjectionParticipation {
    commit_participation: NavigationCommitParticipationGate,
    preparation_identity: u64,
    committed:            bool,
}

impl PreparedFrameProjectionParticipation {
    pub(crate) fn commit(mut self) {
        self.commit_participation.commit(self.preparation_identity);
        self.committed = true;
    }
}

impl Drop for PreparedFrameProjectionParticipation {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        self.commit_participation.abort(self.preparation_identity);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FrameProjectionPublicationGuardError {
    Required,
    Mismatch,
}

fn validate_frame_projection_publication_guard(
    commit_participation: &NavigationCommitParticipationGate,
    guard: Option<&DomainTransitionGuardToken>,
) -> Result<Option<NavigationCommitParticipationIdentity>, FrameProjectionPublicationGuardError> {
    commit_participation
        .validate(guard.map(navigation_commit_participation_identity))
        .map_err(|error| match error {
            NavigationCommitParticipationError::GuardRequired => FrameProjectionPublicationGuardError::Required,
            NavigationCommitParticipationError::Busy
            | NavigationCommitParticipationError::GuardMismatch
            | NavigationCommitParticipationError::MissingClaim
            | NavigationCommitParticipationError::Exhausted => FrameProjectionPublicationGuardError::Mismatch,
        })
}

fn navigation_commit_participation_identity(guard: &DomainTransitionGuardToken) -> NavigationCommitParticipationIdentity {
    NavigationCommitParticipationIdentity::new(guard.coordinator_identity(), guard.interaction_domain_id().0)
}

static NEXT_SURFACE_TRANSITION_IDENTITY: AtomicU64 = AtomicU64::new(1);

fn allocate_surface_transition_identity() -> Option<u64> {
    NEXT_SURFACE_TRANSITION_IDENTITY
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |current| current.checked_add(1))
        .ok()
}

impl NavigationSurfaceOrchestrator {
    /// App shutdown of its legacy standalone source. Projection participants
    /// must already have been removed. Refusal preserves the owning source;
    /// success commits its surface batch before dropping its liveness owner.
    pub(crate) fn retire_standalone(owner: &mut Option<Self>, compositor: &mut Compositor) -> Result<(), NavigationRootPreparationError> {
        let Some(source) = owner.as_ref() else {
            return Ok(());
        };
        if source.compositor_identity != compositor.identity() {
            return Err(NavigationRootPreparationError::WrongCompositor);
        }
        validate_frame_projection_publication_guard(&source.nav_host.commit_participation_gate(), None).map_err(|error| match error {
            FrameProjectionPublicationGuardError::Required => NavigationRootPreparationError::FrameProjectionGuardRequired,
            FrameProjectionPublicationGuardError::Mismatch => NavigationRootPreparationError::FrameProjectionGuardMismatch,
        })?;
        let mechanics = source.mechanics.try_borrow().map_err(|_| NavigationRootPreparationError::Busy)?;
        if mechanics.live_preparation.is_some() {
            return Err(NavigationRootPreparationError::Busy);
        }
        let mut batch = SurfaceMutationBatch::new();
        let mut scheduled = HashSet::new();
        for surface in mechanics.overlay_stack.iter().rev().map(|record| record.surface).chain(
            mechanics
                .projection_path
                .iter()
                .rev()
                .filter_map(|entry| mechanics.entry_surface_map.get(entry).map(|record| record.surface)),
        ) {
            if !scheduled.insert(surface) {
                return Err(NavigationRootPreparationError::OverlayExitOwnershipConflict(surface));
            }
            batch.destroy(surface);
        }
        for surface in &scheduled {
            if let Some(overlay) = compositor.overlays_of(*surface).into_iter().find(|overlay| !scheduled.contains(overlay)) {
                return Err(NavigationRootPreparationError::ExternalOverlayAttached { surface: *surface, overlay });
            }
        }
        drop(mechanics);
        compositor.prepare_surface_batch(batch)?.commit();
        drop(owner.take());
        Ok(())
    }

    /// Create a cloneable read port without extending this orchestrator's lifetime.
    ///
    /// The handle retains mechanics for inspection but refuses projection after
    /// this owner is dropped. It carries no navigation or surface-mutation API.
    pub fn projection_handle(&self) -> NavigationSurfaceOrchestratorHandle {
        NavigationSurfaceOrchestratorHandle {
            mechanics:            Rc::clone(&self.mechanics),
            commit_participation: self.nav_host.commit_participation_gate(),
            liveness:             Rc::downgrade(&self.liveness),
            compositor_identity:  self.compositor_identity,
        }
    }

    /// Return the owning compositor's opaque identity for binding validation.
    pub const fn compositor_identity(&self) -> CompositorIdentity {
        self.compositor_identity
    }

    /// Create a standalone owner with the host's current step visible.
    ///
    /// Allocate a surface for each complete path entry, retain ancestors hidden, and
    /// bind the owner to this compositor. This immediate constructor does not perform
    /// application root admission; the root registry stages that separately.
    pub fn new(nav_host: NavigationHost, viewport: RectF, compositor: &mut Compositor, scene_key_allocator: Box<dyn SceneKeyAllocator>) -> Self {
        Self::new_with_z_base(nav_host, viewport, compositor, scene_key_allocator, 0)
    }

    /// Use an existing compositor surface for the root entry of a standalone owner.
    ///
    /// Update its bounds and z-index, allocate hidden descendant surfaces, and expose
    /// only the host's current entry. The existing surface becomes part of this owner's
    /// lifecycle mapping; it is not merely borrowed for rendering.
    ///
    /// # Panics
    ///
    /// Panics if `root_surface` is absent from the supplied compositor.
    pub fn new_with_existing_root_surface(
        nav_host: NavigationHost,
        viewport: RectF,
        root_surface: CompositorSurfaceId,
        compositor: &mut Compositor,
        mut scene_key_allocator: Box<dyn SceneKeyAllocator>,
    ) -> Self {
        assert!(compositor.has_surface(root_surface), "existing navigation root surface must exist");

        let initial_path = nav_host.path_entries();
        let last_index = initial_path.len() - 1;
        let mut entry_surface_map = HashMap::new();

        // Reuse only the root allocation; descendants receive their own scene keys.
        for (depth, entry) in initial_path.iter().enumerate() {
            let surface = if depth == 0 {
                root_surface
            } else {
                let scene_key = scene_key_allocator.allocate();
                compositor.create_hidden_surface(depth as i32, viewport, scene_key)
            };

            compositor.set_surface_z_index(surface, depth as i32);
            compositor.set_surface_bounds(surface, viewport);

            let lifecycle = if depth == last_index {
                compositor.set_surface_visibility(surface, SurfaceVisibility::Visible);
                NavigationSurfaceLifecycle::Active
            } else {
                compositor.set_surface_visibility(surface, SurfaceVisibility::Hidden);
                NavigationSurfaceLifecycle::Inactive
            };
            entry_surface_map.insert(entry.clone(), NavigationSurfaceRecord { surface, lifecycle });
        }

        let active_surface = initial_path.last().and_then(|entry| entry_surface_map.get(entry)).map(|record| record.surface);

        Self {
            nav_host,
            mechanics: Rc::new(RefCell::new(NavigationSurfaceMechanics {
                window_surface: None,
                projection_path: initial_path,
                entry_surface_map,
                active_surface,
                focused_surface: active_surface,
                overlay_stack: Vec::new(),
                generation: NavigationOrchestrationGeneration(1),
                live_preparation: None,
            })),
            liveness: Rc::new(()),
            compositor_identity: compositor.identity(),
            z_base: 0,
            scene_key_allocator,
            viewport,
        }
    }

    /// The App realizes the current route inside its existing ScreenHost. The
    /// prepared navigation transaction retains the window's render target.
    #[cfg(any(target_arch = "wasm32", test))]
    pub(crate) fn with_window_projection(self, surface: CompositorSurfaceId) -> Self {
        {
            let mut mechanics = self.mechanics.borrow_mut();
            assert_eq!(mechanics.projection_path.len(), 1);
            assert_eq!(mechanics.active_surface, Some(surface));
            mechanics.window_surface = Some(surface);
        }
        self
    }

    /// Create an orchestrator with an explicit root-local z-band.
    fn new_with_z_base(
        nav_host: NavigationHost,
        viewport: RectF,
        compositor: &mut Compositor,
        mut scene_key_allocator: Box<dyn SceneKeyAllocator>,
        z_base: i32,
    ) -> Self {
        let initial_path = nav_host.path_entries();
        let last_index = initial_path.len() - 1;
        let mut entry_surface_map = HashMap::new();

        for (depth, entry) in initial_path.iter().enumerate() {
            let scene_key = scene_key_allocator.allocate();
            let surface = compositor.create_hidden_surface(z_base + depth as i32, viewport, scene_key);
            let lifecycle = if depth == last_index {
                compositor.set_surface_visibility(surface, SurfaceVisibility::Visible);
                NavigationSurfaceLifecycle::Active
            } else {
                NavigationSurfaceLifecycle::Inactive
            };
            entry_surface_map.insert(entry.clone(), NavigationSurfaceRecord { surface, lifecycle });
        }

        let active_surface = initial_path.last().and_then(|entry| entry_surface_map.get(entry)).map(|record| record.surface);

        Self {
            nav_host,
            mechanics: Rc::new(RefCell::new(NavigationSurfaceMechanics {
                window_surface: None,
                projection_path: initial_path,
                entry_surface_map,
                active_surface,
                focused_surface: active_surface,
                overlay_stack: Vec::new(),
                generation: NavigationOrchestrationGeneration(1),
                live_preparation: None,
            })),
            liveness: Rc::new(()),
            compositor_identity: compositor.identity(),
            z_base,
            scene_key_allocator,
            viewport,
        }
    }

    fn new_hidden_with_z_base(
        nav_host: NavigationHost,
        viewport: RectF,
        compositor: &mut Compositor,
        mut scene_key_allocator: Box<dyn SceneKeyAllocator>,
        z_base: i32,
    ) -> (Self, Vec<CompositorSurfaceId>) {
        let initial_path = nav_host.path_entries();
        let mut entry_surface_map = HashMap::new();
        let mut staged_surfaces = Vec::with_capacity(initial_path.len());

        for (depth, entry) in initial_path.iter().enumerate() {
            let scene_key = scene_key_allocator.allocate();
            let surface = compositor.create_hidden_surface(z_base + depth as i32, viewport, scene_key);
            staged_surfaces.push(surface);
            entry_surface_map.insert(
                entry.clone(),
                NavigationSurfaceRecord {
                    surface,
                    lifecycle: NavigationSurfaceLifecycle::Created,
                },
            );
        }

        (
            Self {
                nav_host,
                mechanics: Rc::new(RefCell::new(NavigationSurfaceMechanics {
                    window_surface: None,
                    projection_path: initial_path,
                    entry_surface_map,
                    active_surface: None,
                    focused_surface: None,
                    overlay_stack: Vec::new(),
                    generation: NavigationOrchestrationGeneration(1),
                    live_preparation: None,
                })),
                liveness: Rc::new(()),
                compositor_identity: compositor.identity(),
                z_base,
                scene_key_allocator,
                viewport,
            },
            staged_surfaces,
        )
    }

    fn activate_prepared_root(&mut self) {
        let path = self.nav_host.path_entries();
        let mut mechanics = self.mechanics.borrow_mut();
        for (depth, entry) in path.iter().enumerate() {
            let record = mechanics.entry_surface_map.get_mut(entry).expect("prepared root mapping is complete");
            record.lifecycle = if depth + 1 == path.len() {
                NavigationSurfaceLifecycle::Active
            } else {
                NavigationSurfaceLifecycle::Inactive
            };
        }
        let active = path
            .last()
            .and_then(|entry| mechanics.entry_surface_map.get(entry))
            .map(|record| record.surface);
        mechanics.active_surface = active;
        mechanics.focused_surface = active;
    }

    /// Compatibility dispatch lowered through the prepared host and surface seams.
    ///
    /// Authorize and publish a standalone host/surface transition without guard context.
    /// Refusals preserve state; preparation failures become `NavigationDecision::Retry`.
    /// Application-participating hosts require the ordinary guarded coordinator path.
    pub fn dispatch(&mut self, intent: NavigationIntent, compositor: &mut Compositor) -> OrchestratedNavigationResult {
        self.dispatch_guarded(intent, compositor, None)
    }

    /// Run direct compatibility dispatch with borrowed application guard context.
    ///
    /// The context is supplied only to host authorization; it is not retained. The same
    /// standalone publication and retry behavior as `dispatch` applies, without granting
    /// domain focus, overlay, routing, or projection-publication authority.
    pub fn dispatch_with_context(&mut self, intent: NavigationIntent, compositor: &mut Compositor, context: &dyn Any) -> OrchestratedNavigationResult {
        self.dispatch_guarded(intent, compositor, Some(context))
    }

    fn dispatch_guarded(&mut self, intent: NavigationIntent, compositor: &mut Compositor, context: Option<&dyn Any>) -> OrchestratedNavigationResult {
        let snapshot = match self.nav_host.snapshot() {
            Ok(snapshot) => snapshot,
            Err(_) => return self.no_mutation_result(NavigationDecision::Retry, false),
        };

        let authorization = self.nav_host.authorize(&snapshot, intent, context, None);
        let authorization = match authorization {
            NavigationAuthorizationResult::Authorized(authorization) => authorization,
            NavigationAuthorizationResult::Denied => {
                return self.no_mutation_result(NavigationDecision::Deny, false);
            }
            NavigationAuthorizationResult::Unavailable => {
                return self.no_mutation_result(NavigationDecision::Unavailable, false);
            }
            NavigationAuthorizationResult::NoOp => {
                return self.no_mutation_result(NavigationDecision::NoOp, true);
            }
            NavigationAuthorizationResult::Retry => {
                return self.no_mutation_result(NavigationDecision::Retry, false);
            }
        };

        let prepared_host = match self.nav_host.prepare_commit(authorization, snapshot.generation(), None) {
            Ok(prepared) => prepared,
            Err(_) => return self.no_mutation_result(NavigationDecision::Retry, false),
        };

        let expected_generation = self.orchestration_generation();
        let prepared_surfaces = match self.prepare_navigation_surface_transition(&prepared_host, expected_generation, compositor) {
            Ok(prepared) => prepared,
            Err(_) => return self.no_mutation_result(NavigationDecision::Retry, false),
        };

        let publication = SurfaceTransitionPublicationCapability::new(&prepared_surfaces, None);

        let decision = match prepared_host.commit() {
            NavigationOutcome::Committed { redirected: false } => NavigationDecision::Allow,
            NavigationOutcome::Committed { redirected: true } => NavigationDecision::Redirect,
            NavigationOutcome::Denied | NavigationOutcome::Unavailable | NavigationOutcome::NoOp => unreachable!("prepared host commit always commits"),
        };
        let committed = prepared_surfaces.commit_guarded(publication);

        OrchestratedNavigationResult {
            decision,
            current_node: self.nav_host.current(),
            active_surface: committed.active_surface,
            step_transition: committed.step_transition,
            terminated_surfaces: committed.terminated_surfaces,
            focus_transition: committed.focus_transition,
        }
    }

    fn no_mutation_result(&self, decision: NavigationDecision, expose_active_surface: bool) -> OrchestratedNavigationResult {
        OrchestratedNavigationResult {
            decision,
            current_node: self.nav_host.current(),
            active_surface: expose_active_surface.then(|| self.mechanics.borrow().active_surface).flatten(),
            step_transition: StepTransition::NoOp,
            terminated_surfaces: Vec::new(),
            focus_transition: None,
        }
    }

    /// Read the current host node, independently of compatibility overlay focus.
    pub fn current_node(&self) -> NavigationNodeId {
        self.nav_host.current()
    }

    /// Find the deepest current-path entry carrying this node ID.
    ///
    /// Repeated node IDs are resolved from the active end of the path. Use
    /// `surface_for_entry` when entry parameters must participate in identity.
    pub fn surface_for_node(&self, node: NavigationNodeId) -> Option<CompositorSurfaceId> {
        let mechanics = self.mechanics.borrow();
        self.nav_host
            .path_entries()
            .iter()
            .rev()
            .find(|entry| entry.node_id() == node)
            .and_then(|entry| mechanics.entry_surface_map.get(entry))
            .map(|record| record.surface)
    }

    /// Look up a surface by complete entry identity, including its parameters.
    ///
    /// Return `None` when the entry is absent from this owner's current mapping.
    pub fn surface_for_entry(&self, entry: &NavigationEntry) -> Option<CompositorSurfaceId> {
        self.mechanics.borrow().entry_surface_map.get(entry).map(|record| record.surface)
    }

    /// Borrow the underlying navigation host without changing its state.
    pub fn nav_host(&self) -> &NavigationHost {
        &self.nav_host
    }

    /// Borrow the underlying host, including its guard-configuration APIs.
    ///
    /// This does not synchronize a separate host mutation with compositor mechanics or
    /// grant application publication authority; coordinated transitions use prepared work.
    pub fn nav_host_mut(&mut self) -> &mut NavigationHost {
        &mut self.nav_host
    }

    pub(crate) fn prepare_host_commit_guarded(
        &self,
        authorization: NavigationGuardAuthorization,
        expected_generation: NavigationMechanicsGeneration,
        current_guard_context_generation: Option<NavigationGuardContextGeneration>,
        guard: &DomainTransitionGuardToken,
    ) -> Result<PreparedNavigationCommit, NavigationPreparationError> {
        self.nav_host.prepare_commit_guarded(
            authorization,
            expected_generation,
            current_guard_context_generation,
            navigation_commit_participation_identity(guard),
        )
    }

    /// Current step index (0-based position of active node in path).
    /// Derived from path length, not stored redundantly (SPEC-HAL-233 §5).
    pub fn step_index(&self) -> usize {
        self.nav_host.path().len().saturating_sub(1)
    }

    /// Total number of steps in current navigation path.
    /// Derived from path length, not stored redundantly (SPEC-HAL-233 §5).
    pub fn step_count(&self) -> usize {
        self.nav_host.path_entries().len()
    }

    /// Read the checked generation of this owner's published surface/mapping state.
    pub fn orchestration_generation(&self) -> NavigationOrchestrationGeneration {
        self.mechanics.borrow().generation
    }

    /// Read a lifecycle classification from the current navigation-entry mapping.
    ///
    /// Compatibility overlays are outside this lookup. Retired entries are removed,
    /// so a destroyed surface is not retained here merely to expose `Destroyed`.
    pub fn surface_lifecycle(&self, surface: CompositorSurfaceId) -> Option<NavigationSurfaceLifecycle> {
        let mechanics = self.mechanics.borrow();
        mechanics
            .entry_surface_map
            .values()
            .find(|record| record.surface == surface)
            .map(|record| record.lifecycle)
    }

    /// Read the compatibility surface-focus holder recorded by this owner.
    ///
    /// A local overlay can replace the active navigation surface as that holder. This
    /// observation is not the domain coordinator's current input-focus target.
    pub fn focused_surface(&self) -> Option<CompositorSurfaceId> {
        self.mechanics.borrow().focused_surface
    }

    /// Open a visible overlay on the local compatibility stack.
    ///
    /// Equivalent to `try_open_overlay` followed by an expectation of success. This
    /// helper does not perform domain overlay/focus admission.
    ///
    /// # Panics
    ///
    /// Panics if the fallible compatibility operation refuses the mutation.
    pub fn open_overlay(&mut self, kind: OverlayKind, compositor: &mut Compositor) -> CompositorSurfaceId {
        self.try_open_overlay(kind, compositor)
            .expect("legacy overlay mutation attempted while orchestration was busy")
    }

    /// Create a compatibility overlay above the current active navigation surface.
    ///
    /// Capture its host surface and stack depth, reject an active preparation or foreign
    /// compositor, then allocate/show the overlay and advance the checked generation.
    /// Record it as the compatibility focus holder. `kind` remains a local semantic label.
    pub fn try_open_overlay(&mut self, kind: OverlayKind, compositor: &mut Compositor) -> Result<CompositorSurfaceId, NavigationSurfacePreparationError> {
        let (host_surface, depth, next_generation) = {
            let mechanics = self.mechanics.borrow();
            if mechanics.live_preparation.is_some() {
                return Err(NavigationSurfacePreparationError::Busy);
            }

            let host_surface = mechanics.active_surface.ok_or(NavigationSurfacePreparationError::HostStateMismatch)?;
            let next_generation = mechanics.generation.checked_next().ok_or(NavigationSurfacePreparationError::Exhausted)?;
            (host_surface, mechanics.overlay_stack.len(), next_generation)
        };

        // Validate the compositor before allocating or exposing a compatibility overlay.
        if compositor.identity() != self.compositor_identity {
            return Err(NavigationSurfacePreparationError::WrongCompositor);
        }

        let scene_key = self.scene_key_allocator.allocate();
        let z = self.z_base + OVERLAY_Z_OFFSET + depth as i32;
        let surface_id = compositor.create_hidden_surface(z, self.viewport, scene_key);
        compositor.set_surface_visibility(surface_id, SurfaceVisibility::Visible);

        let mut mechanics = self.mechanics.borrow_mut();
        mechanics.overlay_stack.push(NavigationOverlayRecord {
            surface: surface_id,
            kind,
            host_surface,
        });
        mechanics.focused_surface = Some(surface_id);
        mechanics.generation = next_generation;

        Ok(surface_id)
    }

    /// Close one member of the local compatibility overlay stack.
    ///
    /// Return the destroyed surface/reason, or `None` for an unknown member when the
    /// fallible operation permits the lookup. This is not a domain-coordinated dismissal.
    ///
    /// # Panics
    ///
    /// Panics if `try_close_overlay` refuses the compatibility mutation.
    pub fn close_overlay(&mut self, surface_id: CompositorSurfaceId, compositor: &mut Compositor) -> Option<(CompositorSurfaceId, SurfaceTerminationReason)> {
        self.try_close_overlay(surface_id, compositor)
            .expect("legacy overlay mutation attempted while orchestration was busy")
    }

    /// Destroy one recorded compatibility overlay and restore its local focus holder.
    ///
    /// While no preparation is active, an unknown stack member returns `Ok(None)` before
    /// compositor validation. For a known member, validate the compositor and destruction
    /// before removing its record; focus then follows the remaining top overlay or active
    /// navigation surface. Removal need not target the topmost member.
    pub fn try_close_overlay(
        &mut self,
        surface_id: CompositorSurfaceId,
        compositor: &mut Compositor,
    ) -> Result<Option<(CompositorSurfaceId, SurfaceTerminationReason)>, NavigationSurfacePreparationError> {
        let (position, next_generation) = {
            let mechanics = self.mechanics.borrow();
            if mechanics.live_preparation.is_some() {
                return Err(NavigationSurfacePreparationError::Busy);
            }

            let Some(position) = mechanics.overlay_stack.iter().position(|record| record.surface == surface_id) else {
                return Ok(None);
            };

            let next_generation = mechanics.generation.checked_next().ok_or(NavigationSurfacePreparationError::Exhausted)?;
            (position, next_generation)
        };

        // A missing stack member was already handled; validate the real destruction owner.
        if compositor.identity() != self.compositor_identity {
            return Err(NavigationSurfacePreparationError::WrongCompositor);
        }

        if !compositor.destroy_surface(surface_id) {
            return Err(NavigationSurfacePreparationError::MissingSurface(surface_id));
        }

        // Publish bookkeeping only after the compositor confirms destruction.
        let mut mechanics = self.mechanics.borrow_mut();
        mechanics.overlay_stack.remove(position);
        mechanics.focused_surface = mechanics.overlay_stack.last().map(|record| record.surface).or(mechanics.active_surface);
        mechanics.generation = next_generation;

        Ok(Some((surface_id, SurfaceTerminationReason::OverlayClosed)))
    }

    /// Read the topmost surface in this owner's compatibility overlay stack.
    pub fn active_overlay(&self) -> Option<CompositorSurfaceId> {
        self.mechanics.borrow().overlay_stack.last().map(|record| record.surface)
    }

    /// Read the semantic label of the topmost compatibility overlay, if any.
    pub fn active_overlay_kind(&self) -> Option<OverlayKind> {
        self.mechanics.borrow().overlay_stack.last().map(|record| record.kind)
    }

    /// Read the navigation host surface captured when a compatibility overlay opened.
    ///
    /// Return `None` when this owner has no stack record for the supplied overlay.
    pub fn overlay_host_surface(&self, overlay: CompositorSurfaceId) -> Option<CompositorSurfaceId> {
        self.mechanics
            .borrow()
            .overlay_stack
            .iter()
            .find(|record| record.surface == overlay)
            .map(|record| record.host_surface)
    }

    /// Count the retained members of the local compatibility overlay stack.
    pub fn overlay_stack_depth(&self) -> usize {
        self.mechanics.borrow().overlay_stack.len()
    }

    /// Pull one complete navigation-only snapshot from this live orchestrator.
    ///
    /// Validates the host path against committed surface mechanics, then rejects
    /// busy preparation, incomplete mappings or an invalid active surface through
    /// [`NavigationProjectionError`]. No partial snapshot or compositor mutation
    /// is produced. Runtime glue consumes the owned result within its bounded
    /// frame pull; it is not a cache or a renderer input (SPEC-HAL-246/248).
    pub fn project(&self) -> Result<NavigationProjection, NavigationProjectionError> {
        let path = self.nav_host.path_entries();
        let mechanics = self.mechanics.try_borrow().map_err(|_| NavigationProjectionError::Busy)?;

        if mechanics.projection_path != path {
            return Err(NavigationProjectionError::PathMappingMismatch);
        }

        NavigationSurfaceOrchestratorHandle::project_mechanics(&mechanics)
    }

    /// Stage the surface delta for an already-authorized prepared host commit.
    ///
    /// Validate the complete current entry mapping, compositor identity, and captured
    /// generation before acquiring the exclusive preparation lease. New allocations stay
    /// hidden; live mapping and visibility are not published by this method.
    ///
    /// This unguarded entry is for standalone hosts. Application-participating hosts must
    /// use their coordinator's guarded preparation; attached external overlays also require
    /// the owner's coordinated exit testimony. Dropping or aborting the result discards
    /// its new hidden allocations and releases its lease without committing the host.
    pub fn prepare_navigation_surface_transition<'a>(
        &mut self,
        host_commit: &PreparedNavigationCommit,
        expected_generation: NavigationOrchestrationGeneration,
        compositor: &'a mut Compositor,
    ) -> Result<PreparedNavigationSurfaceTransition<'a>, NavigationSurfacePreparationError> {
        self.prepare_navigation_surface_transition_inner(host_commit, expected_generation, compositor, None, None)
    }

    pub(crate) fn prepare_navigation_surface_transition_guarded<'a>(
        &mut self,
        host_commit: &PreparedNavigationCommit,
        expected_generation: NavigationOrchestrationGeneration,
        compositor: &'a mut Compositor,
        guard: &DomainTransitionGuardToken,
    ) -> Result<PreparedNavigationSurfaceTransition<'a>, NavigationSurfacePreparationError> {
        self.prepare_navigation_surface_transition_inner(host_commit, expected_generation, compositor, None, Some(guard))
    }

    pub(crate) fn prepare_navigation_surface_transition_with_overlay_exit<'a>(
        &mut self,
        host_commit: &PreparedNavigationCommit,
        expected_generation: NavigationOrchestrationGeneration,
        compositor: &'a mut Compositor,
        overlay_exit: PreparedOverlaySurfaceExitTestimony<'_>,
        guard: &DomainTransitionGuardToken,
    ) -> Result<PreparedNavigationSurfaceTransition<'a>, NavigationSurfacePreparationError> {
        self.prepare_navigation_surface_transition_inner(host_commit, expected_generation, compositor, Some(overlay_exit), Some(guard))
    }

    pub(crate) fn prepare_overlay_surface_exit<'a>(
        &mut self,
        expected_generation: NavigationOrchestrationGeneration,
        compositor: &'a mut Compositor,
        overlay_exit: PreparedOverlaySurfaceExitTestimony<'_>,
    ) -> Result<PreparedNavigationOverlaySurfaceExit<'a>, NavigationSurfacePreparationError> {
        if compositor.identity() != self.compositor_identity {
            return Err(NavigationSurfacePreparationError::WrongCompositor);
        }

        // Qualify the complete exit against one committed mechanics snapshot.
        let next_generation = {
            let mechanics = self.mechanics.borrow();

            // The preparation lease stays exclusive before its successor generation is assigned.
            if mechanics.live_preparation.is_some() {
                return Err(NavigationSurfacePreparationError::Busy);
            }

            // An old exit plan cannot target a newer committed mapping.
            if mechanics.generation != expected_generation {
                return Err(NavigationSurfacePreparationError::StaleGeneration);
            }

            let navigation_surfaces = mechanics.entry_surface_map.values().map(|record| record.surface).collect::<HashSet<_>>();
            let compatibility_overlays = mechanics.overlay_stack.iter().map(|record| record.surface).collect::<HashSet<_>>();
            let mut exit_surfaces = HashSet::new();

            // Check each claimed surface before building exit commands.
            for surface in overlay_exit.surfaces_top_first().iter().copied() {
                if !exit_surfaces.insert(surface) || compatibility_overlays.contains(&surface) {
                    return Err(NavigationSurfacePreparationError::OverlayExitOwnershipConflict(surface));
                }

                // Exit testimony cannot resurrect a surface dropped since its snapshot.
                if !compositor.has_surface(surface) {
                    return Err(NavigationSurfacePreparationError::OverlayExitSurfaceMissing {
                        owner_id: overlay_exit.owner_id(),
                        stack_id: overlay_exit.stack_id(),
                        surface,
                    });
                }

                // Read actual compositor parentage rather than inferring it from the exit.
                let Some(parent) = compositor.overlay_parent(surface) else {
                    return Err(NavigationSurfacePreparationError::OverlayExitSurfaceOutsideRoot {
                        owner_id: overlay_exit.owner_id(),
                        stack_id: overlay_exit.stack_id(),
                        surface,
                    });
                };

                // Parent membership keeps this exit inside the owning navigation root.
                if !navigation_surfaces.contains(&parent) {
                    return Err(NavigationSurfacePreparationError::OverlayExitSurfaceOutsideRoot {
                        owner_id: overlay_exit.owner_id(),
                        stack_id: overlay_exit.stack_id(),
                        surface,
                    });
                }
            }

            mechanics.generation.checked_next().ok_or(NavigationSurfacePreparationError::Exhausted)?
        };

        let transition_identity = allocate_surface_transition_identity().ok_or(NavigationSurfacePreparationError::Exhausted)?;
        let mut mechanical_batch = SurfaceMutationBatch::new();
        let mut terminated_surfaces = Vec::new();

        // Preserve the owner's top-first exit order in the mechanical batch.
        for surface in overlay_exit.surfaces_top_first().iter().copied() {
            match overlay_exit.disposition() {
                OverlayDisposition::Suspend => {
                    mechanical_batch.set_visibility(surface, SurfaceVisibility::Hidden);
                }
                OverlayDisposition::Dismiss => {
                    mechanical_batch.destroy(surface);
                    terminated_surfaces.push((surface, SurfaceTerminationReason::OverlayClosed));
                }
            }
        }

        compositor.validate_surface_batch(&mechanical_batch)?;

        // Claim the preparation only after the complete batch validates.
        {
            let mut mechanics = self.mechanics.borrow_mut();

            if mechanics.live_preparation.is_some() {
                return Err(NavigationSurfacePreparationError::Busy);
            }

            // Recheck the committed generation before claiming the source lane.
            if mechanics.generation != expected_generation {
                return Err(NavigationSurfacePreparationError::StaleGeneration);
            }

            mechanics.live_preparation = Some(transition_identity);
        }

        let prepared_batch = compositor
            .prepare_surface_batch(mechanical_batch)
            .expect("overlay surface batch changed after validation without compositor access");

        Ok(PreparedNavigationOverlaySurfaceExit {
            mechanics: Rc::clone(&self.mechanics),
            batch: Some(prepared_batch),
            transition_identity,
            expected_generation,
            next_generation,
            terminated_surfaces,
            completed: false,
        })
    }

    fn prepare_navigation_surface_transition_inner<'a>(
        &mut self,
        host_commit: &PreparedNavigationCommit,
        expected_generation: NavigationOrchestrationGeneration,
        compositor: &'a mut Compositor,
        overlay_exit: Option<PreparedOverlaySurfaceExitTestimony<'_>>,
        guard: Option<&DomainTransitionGuardToken>,
    ) -> Result<PreparedNavigationSurfaceTransition<'a>, NavigationSurfacePreparationError> {
        if compositor.identity() != self.compositor_identity {
            return Err(NavigationSurfacePreparationError::WrongCompositor);
        }

        // The prepared host must still name this orchestrator's committed starting state.
        if self.nav_host.state() != *host_commit.from() {
            return Err(NavigationSurfacePreparationError::HostStateMismatch);
        }

        let commit_participation = self.nav_host.commit_participation_gate();

        let from_path = host_commit.from().path();
        let to_path = host_commit.to().path();
        let prefix_len = from_path.iter().zip(to_path.iter()).take_while(|(from, to)| from == to).count();

        if prefix_len == 0 {
            return Err(NavigationSurfacePreparationError::RootMutationForbidden);
        }

        // Capture guarded mechanics and its checked successor before ending the read borrow.
        let (old_map, old_focused, old_overlays, next_generation, frame_projection_participation, window_surface) = {
            let mechanics = self.mechanics.borrow();

            // Reject a competing preparation before taking the source snapshot.
            if mechanics.live_preparation.is_some() {
                return Err(NavigationSurfacePreparationError::Busy);
            }

            let frame_projection_participation = validate_frame_projection_publication_guard(&commit_participation, guard).map_err(|error| match error {
                FrameProjectionPublicationGuardError::Required => NavigationSurfacePreparationError::FrameProjectionGuardRequired,
                FrameProjectionPublicationGuardError::Mismatch => NavigationSurfacePreparationError::FrameProjectionGuardMismatch,
            })?;

            // The source must still be at the caller's expected generation.
            if mechanics.generation != expected_generation {
                return Err(NavigationSurfacePreparationError::StaleGeneration);
            }

            // Require a complete mapping of the prepared host's original path.
            if mechanics.entry_surface_map.len() != from_path.len() || from_path.iter().any(|entry| !mechanics.entry_surface_map.contains_key(entry)) {
                return Err(NavigationSurfacePreparationError::HostStateMismatch);
            }

            // Check active-surface association separately from path membership.
            let expected_active = mechanics.entry_surface_map.get(host_commit.from().current()).map(|record| record.surface);

            if mechanics.active_surface != expected_active {
                return Err(NavigationSurfacePreparationError::HostStateMismatch);
            }

            let next_generation = mechanics.generation.checked_next().ok_or(NavigationSurfacePreparationError::Exhausted)?;

            (
                mechanics.entry_surface_map.clone(),
                mechanics.focused_surface,
                mechanics.overlay_stack.clone(),
                next_generation,
                frame_projection_participation,
                mechanics.window_surface,
            )
        };

        for record in old_map.values() {
            if !compositor.has_surface(record.surface) {
                return Err(NavigationSurfacePreparationError::MissingSurface(record.surface));
            }
        }

        for overlay in &old_overlays {
            if !compositor.has_surface(overlay.surface) {
                return Err(NavigationSurfacePreparationError::MissingSurface(overlay.surface));
            }
        }

        // Qualify explicit overlay exits without borrowing compatibility-stack ownership.
        let navigation_surfaces = old_map.values().map(|record| record.surface).collect::<HashSet<_>>();
        let compatibility_overlays = old_overlays.iter().map(|record| record.surface).collect::<HashSet<_>>();
        let mut exit_surfaces = HashSet::new();

        if let Some(exit) = overlay_exit {
            for surface in exit.surfaces_top_first().iter().copied() {
                if !exit_surfaces.insert(surface) || compatibility_overlays.contains(&surface) {
                    return Err(NavigationSurfacePreparationError::OverlayExitOwnershipConflict(surface));
                }

                // Exit testimony cannot resurrect a surface dropped since its snapshot.
                if !compositor.has_surface(surface) {
                    return Err(NavigationSurfacePreparationError::OverlayExitSurfaceMissing {
                        owner_id: exit.owner_id(),
                        stack_id: exit.stack_id(),
                        surface,
                    });
                }

                // Require the compositor's actual parent testimony.
                let Some(parent) = compositor.overlay_parent(surface) else {
                    return Err(NavigationSurfacePreparationError::OverlayExitSurfaceOutsideRoot {
                        owner_id: exit.owner_id(),
                        stack_id: exit.stack_id(),
                        surface,
                    });
                };

                // An exit may affect only overlays parented to this root's navigation surfaces.
                if !navigation_surfaces.contains(&parent) {
                    return Err(NavigationSurfacePreparationError::OverlayExitSurfaceOutsideRoot {
                        owner_id: exit.owner_id(),
                        stack_id: exit.stack_id(),
                        surface,
                    });
                }
            }
        }

        // A window projection keeps its single allocation; only separate path surfaces retire.
        let retired_path = if window_surface.is_some() { &[][..] } else { &from_path[prefix_len..] };
        for entry in retired_path.iter().rev() {
            let surface = old_map.get(entry).ok_or(NavigationSurfacePreparationError::HostStateMismatch)?.surface;

            for overlay in compositor.overlays_of(surface) {
                let exits_before_parent =
                    exit_surfaces.contains(&overlay) && overlay_exit.is_some_and(|exit| exit.disposition() == OverlayDisposition::Dismiss);
                if !exits_before_parent {
                    return Err(NavigationSurfacePreparationError::ExternalOverlayAttached { surface, overlay });
                }
            }
        }

        // Classify the path-tail change before installing new mechanics.
        let transition_identity = allocate_surface_transition_identity().ok_or(NavigationSurfacePreparationError::Exhausted)?;
        let removed = from_path.len() - prefix_len;
        let added = to_path.len() - prefix_len;
        let step_transition = match (removed, added) {
            (0, 0) => StepTransition::NoOp,
            (0, 1) => StepTransition::Advance,
            (1, 0) => StepTransition::Retreat,
            _ => StepTransition::Replace { removed, added },
        };

        if step_transition == StepTransition::NoOp && window_surface.is_none() {
            return Err(NavigationSurfacePreparationError::HostStateMismatch);
        }

        // Preserve the shared prefix, then stage hidden surfaces for newly added entries.
        let mut new_map = HashMap::new();
        for entry in &to_path[..prefix_len] {
            let record = old_map.get(entry).ok_or(NavigationSurfacePreparationError::HostStateMismatch)?;
            new_map.insert(entry.clone(), record.clone());
        }

        let mut staged_surfaces = Vec::with_capacity(added);
        for (offset, entry) in to_path[prefix_len..].iter().enumerate() {
            let surface = if let Some(surface) = window_surface {
                surface
            } else {
                let scene_key = self.scene_key_allocator.allocate();
                let surface = compositor.create_hidden_surface(self.z_base + (prefix_len + offset) as i32, self.viewport, scene_key);
                staged_surfaces.push(surface);
                surface
            };
            new_map.insert(
                entry.clone(),
                NavigationSurfaceRecord {
                    surface,
                    lifecycle: NavigationSurfaceLifecycle::Created,
                },
            );
        }

        // Assign the next lifecycle values in the private candidate map.
        let new_active = new_map
            .get(host_commit.to().current())
            .map(|record| record.surface)
            .ok_or(NavigationSurfacePreparationError::HostStateMismatch)?;

        for (depth, entry) in to_path.iter().enumerate() {
            let record = new_map.get_mut(entry).ok_or(NavigationSurfacePreparationError::HostStateMismatch)?;
            record.lifecycle = if depth + 1 == to_path.len() {
                NavigationSurfaceLifecycle::Active
            } else {
                NavigationSurfaceLifecycle::Inactive
            };
        }

        // Build compositor commands without publishing the prepared host change.
        let mut mechanical_batch = SurfaceMutationBatch::new();
        if window_surface.is_none() {
            for (depth, entry) in to_path.iter().enumerate() {
                let surface = new_map[entry].surface;
                mechanical_batch.set_z_index(surface, self.z_base + depth as i32);
                mechanical_batch.set_bounds(surface, self.viewport);
            }
        }

        mechanical_batch.set_visibility(new_active, SurfaceVisibility::Visible);
        if window_surface.is_none() {
            for entry in to_path.iter().take(to_path.len() - 1) {
                mechanical_batch.set_visibility(new_map[entry].surface, SurfaceVisibility::Hidden);
            }
        }

        // Retire compatibility overlays, apply the explicit exit, then retire old path surfaces.
        let dismissed_overlay_count = overlay_exit
            .filter(|exit| exit.disposition() == OverlayDisposition::Dismiss)
            .map_or(0, |exit| exit.surfaces_top_first().len());
        let mut terminated_surfaces = Vec::with_capacity(old_overlays.len() + dismissed_overlay_count + removed);
        for overlay in old_overlays.iter().rev() {
            mechanical_batch.destroy(overlay.surface);
            terminated_surfaces.push((overlay.surface, SurfaceTerminationReason::OverlayReplaced));
        }

        if let Some(exit) = overlay_exit {
            for surface in exit.surfaces_top_first().iter().copied() {
                match exit.disposition() {
                    OverlayDisposition::Suspend => {
                        mechanical_batch.set_visibility(surface, SurfaceVisibility::Hidden);
                    }
                    OverlayDisposition::Dismiss => {
                        mechanical_batch.destroy(surface);
                        terminated_surfaces.push((surface, SurfaceTerminationReason::OverlayClosed));
                    }
                }
            }
        }

        if removed > 0 {
            let reason = Self::classify_termination_reason(removed, added, to_path.len());
            for entry in retired_path.iter().rev() {
                let surface = old_map[entry].surface;
                mechanical_batch.destroy(surface);
                terminated_surfaces.push((surface, reason));
            }
        }

        // Validate the complete batch and dispose hidden staging on this refusal path.
        if let Err(error) = compositor.validate_surface_batch(&mechanical_batch) {
            for surface in staged_surfaces {
                compositor.destroy_surface(surface);
            }

            return Err(error.into());
        }

        // Revalidate source custody before claiming the exclusive preparation lane.
        {
            let mut mechanics = self.mechanics.borrow_mut();

            if mechanics.live_preparation.is_some() {
                for surface in staged_surfaces {
                    compositor.destroy_surface(surface);
                }

                return Err(NavigationSurfacePreparationError::Busy);
            }

            // The publication capability must still match the proof captured above.
            if validate_frame_projection_publication_guard(&commit_participation, guard).map_err(|error| match error {
                FrameProjectionPublicationGuardError::Required => NavigationSurfacePreparationError::FrameProjectionGuardRequired,
                FrameProjectionPublicationGuardError::Mismatch => NavigationSurfacePreparationError::FrameProjectionGuardMismatch,
            })? != frame_projection_participation
            {
                for surface in staged_surfaces {
                    compositor.destroy_surface(surface);
                }

                return Err(NavigationSurfacePreparationError::FrameProjectionGuardMismatch);
            }

            // Hidden staging cannot replace a changed committed generation.
            if mechanics.generation != expected_generation {
                for surface in staged_surfaces {
                    compositor.destroy_surface(surface);
                }

                return Err(NavigationSurfacePreparationError::StaleGeneration);
            }

            mechanics.live_preparation = Some(transition_identity);
        }

        let prepared_batch = compositor
            .prepare_surface_batch(mechanical_batch)
            .expect("surface batch changed after validation without compositor access");

        Ok(PreparedNavigationSurfaceTransition {
            mechanics: Rc::clone(&self.mechanics),
            batch: Some(prepared_batch),
            transition_identity,
            expected_generation,
            next_generation,
            new_map: Some(new_map),
            new_projection_path: Some(to_path.to_vec()),
            new_active: Some(new_active),
            new_focused: Some(new_active),
            new_overlay_stack: Some(Vec::new()),
            staged_surfaces,
            step_transition,
            terminated_surfaces,
            old_focused,
            frame_projection_participation,
            completed: false,
        })
    }

    /// Classify why surfaces are being terminated, from prefix-diff shape (SPEC-HAL-234).
    /// Mechanically derivable — no guessing.
    fn classify_termination_reason(removed: usize, added: usize, new_path_len: usize) -> SurfaceTerminationReason {
        if removed == 1 && added == 0 {
            SurfaceTerminationReason::StepRetreat
        } else if new_path_len == 1 {
            SurfaceTerminationReason::RootReset
        } else {
            SurfaceTerminationReason::StepReplace
        }
    }
}

/// Exclusive staged surface delta paired with one prepared navigation-host commit.
///
/// Owns the validated compositor batch, new hidden allocations, and the orchestrator's
/// preparation lease. Read methods expose preparation testimony without publishing it.
/// The ordinary application owner controls the internal publication capability; abort
/// or `Drop` removes only newly staged allocations and leaves live owner state intact.
pub struct PreparedNavigationSurfaceTransition<'a> {
    mechanics:                      Rc<RefCell<NavigationSurfaceMechanics>>,
    batch:                          Option<PreparedSurfaceBatch<'a>>,
    transition_identity:            u64,
    expected_generation:            NavigationOrchestrationGeneration,
    next_generation:                NavigationOrchestrationGeneration,
    new_map:                        Option<HashMap<NavigationEntry, NavigationSurfaceRecord>>,
    new_projection_path:            Option<Vec<NavigationEntry>>,
    new_active:                     Option<CompositorSurfaceId>,
    new_focused:                    Option<CompositorSurfaceId>,
    new_overlay_stack:              Option<Vec<NavigationOverlayRecord>>,
    staged_surfaces:                Vec<CompositorSurfaceId>,
    step_transition:                StepTransition,
    terminated_surfaces:            Vec<(CompositorSurfaceId, SurfaceTerminationReason)>,
    old_focused:                    Option<CompositorSurfaceId>,
    frame_projection_participation: Option<NavigationCommitParticipationIdentity>,
    completed:                      bool,
}

impl PreparedNavigationSurfaceTransition<'_> {
    /// Read the identity/generation binding of this exact preparation.
    ///
    /// The binding is testimony for related prepared work, not a publication capability.
    pub fn publication_binding(&self) -> SurfaceTransitionPublicationBinding {
        SurfaceTransitionPublicationBinding {
            transition_identity: self.transition_identity,
            generation:          self.expected_generation,
        }
    }

    /// Borrow the newly allocated hidden surfaces owned by this preparation.
    ///
    /// Reused path surfaces and a retained App window surface are not new allocations.
    pub fn staged_surfaces(&self) -> &[CompositorSurfaceId] {
        &self.staged_surfaces
    }

    /// Read the navigation surface selected as active by a successful publication.
    pub fn next_active_surface(&self) -> CompositorSurfaceId {
        self.new_active.expect("prepared navigation transition must publish one active surface")
    }

    /// Read current compositor visibility while the prepared batch holds the compositor.
    ///
    /// Despite the method name, this delegates to the batch's current-surface lookup;
    /// it does not predict the visibility requested by the pending mutation batch.
    pub fn staged_surface_visibility(&self, surface: CompositorSurfaceId) -> Option<SurfaceVisibility> {
        self.batch.as_ref().and_then(|batch| batch.surface_visibility(surface))
    }

    /// Borrow the surfaces/reasons scheduled for termination by publication.
    pub fn terminating_surfaces(&self) -> &[(CompositorSurfaceId, SurfaceTerminationReason)] {
        &self.terminated_surfaces
    }

    /// Read the common-prefix path-change classification of this preparation.
    pub fn step_transition(&self) -> StepTransition {
        self.step_transition
    }

    /// Discard the staged batch and new hidden allocations, then release this lease.
    ///
    /// The host commit is not consumed here. Dropping the preparation performs the same
    /// surface cleanup without publishing its replacement mapping or focus bookkeeping.
    pub fn abort(mut self) {
        self.abort_inner();
    }

    pub(crate) fn commit_guarded(mut self, capability: SurfaceTransitionPublicationCapability) -> CommittedNavigationSurfaceTransition {
        assert_eq!(capability.binding, self.publication_binding(), "surface publication capability does not match prepared transition");
        assert_eq!(capability.participation, self.frame_projection_participation, "surface publication capability does not prove frame participation");

        // Mechanical publication precedes replacement of the owner's committed mapping.
        let batch = self.batch.take().expect("prepared surface batch is single-use");
        let _ = batch.commit();

        // Surface focus is compatibility bookkeeping; domain focus is settled by its owner.
        let focus_transition = Self::derive_focus_transition(self.old_focused, self.new_focused);
        let mut mechanics = self.mechanics.borrow_mut();
        assert_eq!(mechanics.live_preparation, Some(self.transition_identity), "prepared surface transition lost its exclusive lease");
        assert_eq!(mechanics.generation, self.expected_generation, "prepared surface transition generation changed under lease");
        mechanics.entry_surface_map = self.new_map.take().expect("prepared surface mapping is single-use");
        mechanics.projection_path = self.new_projection_path.take().expect("prepared projection path is single-use");
        mechanics.active_surface = self.new_active;
        mechanics.focused_surface = self.new_focused;
        mechanics.overlay_stack = self.new_overlay_stack.take().expect("prepared overlay result is single-use");
        mechanics.generation = self.next_generation;
        mechanics.live_preparation = None;
        drop(mechanics);

        self.completed = true;
        self.staged_surfaces.clear();

        CommittedNavigationSurfaceTransition {
            active_surface: self.new_active,
            step_transition: self.step_transition,
            terminated_surfaces: self.terminated_surfaces.clone(),
            focus_transition,
        }
    }

    fn derive_focus_transition(old: Option<CompositorSurfaceId>, new: Option<CompositorSurfaceId>) -> Option<FocusTransition> {
        match (old, new) {
            (Some(from), Some(to)) if from != to => Some(FocusTransition::Transferred { from, to }),
            (None, Some(surface)) => Some(FocusTransition::Gained { surface }),
            (Some(surface), None) => Some(FocusTransition::Lost { surface }),
            _ => None,
        }
    }

    fn abort_inner(&mut self) {
        if self.completed {
            return;
        }

        // Discard the batch before reclaiming only allocations created by this preparation.
        if let Some(batch) = self.batch.take() {
            let compositor = batch.abort();

            for surface in self.staged_surfaces.drain(..) {
                let removed = compositor.destroy_surface(surface);
                debug_assert!(removed, "hidden staged surface disappeared before abort");
            }
        }

        // Release only this preparation's lease; a different live identity is not ours.
        let mut mechanics = self.mechanics.borrow_mut();
        if mechanics.live_preparation == Some(self.transition_identity) {
            mechanics.live_preparation = None;
        }

        self.completed = true;
    }
}

impl Drop for PreparedNavigationSurfaceTransition<'_> {
    fn drop(&mut self) {
        self.abort_inner();
    }
}

/// Exclusive prepared mechanical exit for an externally owned overlay stack
/// when the navigation path itself does not change.
pub(crate) struct PreparedNavigationOverlaySurfaceExit<'a> {
    mechanics:           Rc<RefCell<NavigationSurfaceMechanics>>,
    batch:               Option<PreparedSurfaceBatch<'a>>,
    transition_identity: u64,
    expected_generation: NavigationOrchestrationGeneration,
    next_generation:     NavigationOrchestrationGeneration,
    terminated_surfaces: Vec<(CompositorSurfaceId, SurfaceTerminationReason)>,
    completed:           bool,
}

impl PreparedNavigationOverlaySurfaceExit<'_> {
    pub(crate) fn publication_binding(&self) -> SurfaceTransitionPublicationBinding {
        SurfaceTransitionPublicationBinding {
            transition_identity: self.transition_identity,
            generation:          self.expected_generation,
        }
    }

    pub(crate) fn commit_guarded(mut self, capability: SurfaceTransitionPublicationCapability) -> Vec<(CompositorSurfaceId, SurfaceTerminationReason)> {
        assert_eq!(capability.binding, self.publication_binding(), "overlay surface publication capability does not match prepared exit");
        assert_eq!(capability.participation, None, "overlay-only publication cannot carry frame participation");
        let batch = self.batch.take().expect("prepared overlay surface batch is single-use");
        let _ = batch.commit();
        let mut mechanics = self.mechanics.borrow_mut();
        assert_eq!(mechanics.live_preparation, Some(self.transition_identity), "prepared overlay exit lost its exclusive lease");
        assert_eq!(mechanics.generation, self.expected_generation);
        mechanics.generation = self.next_generation;
        mechanics.live_preparation = None;
        drop(mechanics);
        self.completed = true;
        self.terminated_surfaces.clone()
    }

    fn abort_inner(&mut self) {
        if self.completed {
            return;
        }
        if let Some(batch) = self.batch.take() {
            let _ = batch.abort();
        }
        let mut mechanics = self.mechanics.borrow_mut();
        if mechanics.live_preparation == Some(self.transition_identity) {
            mechanics.live_preparation = None;
        }
        self.completed = true;
    }
}

impl Drop for PreparedNavigationOverlaySurfaceExit<'_> {
    fn drop(&mut self) {
        self.abort_inner();
    }
}

/// Refusal while staging root admission or complete root-surface teardown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationRootPreparationError {
    /// The requested root ID is already resident in this registry.
    DuplicateRoot(NavigationRootId),

    /// A required retiring or peer root is absent or invalid for this teardown.
    UnknownRoot(NavigationRootId),

    /// A root, participation gate or mechanical preparation is already reserved.
    Busy,

    /// The supplied compositor differs from registry or root affinity.
    WrongCompositor,

    /// A root's surface-lifecycle generation changed since capture.
    StaleGeneration,

    /// Active commit participation requires a domain publication guard.
    FrameProjectionGuardRequired,

    /// Commit participation could not validate the supplied domain guard.
    FrameProjectionGuardMismatch,

    /// A recorded navigation or compatibility-overlay surface is missing.
    MissingSurface(CompositorSurfaceId),

    /// An attached external overlay has not been authorized for this root teardown.
    ExternalOverlayAttached {
        /// Root navigation surface retaining the unqualified attachment.
        surface: CompositorSurfaceId,

        /// Attached overlay that prevented complete teardown.
        overlay: CompositorSurfaceId,
    },

    /// A testified overlay exit uses a disposition other than dismissal.
    OverlayExitMustDismiss(OverlayOwnerId),

    /// A testified overlay surface no longer exists in the compositor.
    OverlayExitSurfaceMissing {
        /// Owner that supplied the explicit overlay-exit testimony.
        owner_id: OverlayOwnerId,

        /// Overlay stack named by that testimony.
        stack_id: OverlayStackId,

        /// Missing surface named by that testimony.
        surface: CompositorSurfaceId,
    },

    /// A testified overlay has no navigation-surface parent in its expected root.
    OverlayExitSurfaceOutsideRoot {
        /// Owner that supplied the explicit overlay-exit testimony.
        owner_id: OverlayOwnerId,

        /// Overlay stack named by that testimony.
        stack_id: OverlayStackId,

        /// Surface whose parent did not belong to the testified root.
        surface: CompositorSurfaceId,
    },

    /// Overlay teardown testimonies overlap or conflict with existing ownership.
    OverlayExitOwnershipConflict(CompositorSurfaceId),

    /// The compositor refused the complete prepared surface-mutation batch.
    MechanicalBatch(SurfaceBatchPreparationError),

    /// Checked preparation, generation or z-band identity space is exhausted.
    Exhausted,
}

impl From<SurfaceBatchPreparationError> for NavigationRootPreparationError {
    fn from(error: SurfaceBatchPreparationError) -> Self {
        Self::MechanicalBatch(error)
    }
}

/// Exact staged root, preparation and z-band identity used for publication.
///
/// This copyable testimony is not a publication capability or a committed root.
/// The internal admission owner must still consume the matching prepared value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RootAdmissionPublicationBinding {
    root_id:              NavigationRootId,
    preparation_identity: u64,
    band_index:           i32,
}

#[derive(Debug)]
pub(crate) struct RootAdmissionPublicationCapability {
    binding: RootAdmissionPublicationBinding,
}

impl RootAdmissionPublicationCapability {
    pub(crate) fn new(binding: RootAdmissionPublicationBinding) -> Self {
        Self { binding }
    }
}

/// Exact root, preparation, generation and surface set bound to a teardown.
///
/// This owned testimony grants no publication authority. The internal retirement
/// owner supplies the matching capability and any required domain participation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootSurfaceTeardownPublicationBinding {
    root_id:              NavigationRootId,
    preparation_identity: u64,
    generation:           NavigationOrchestrationGeneration,
    surfaces:             Vec<CompositorSurfaceId>,
}

#[derive(Debug)]
pub(crate) struct RootSurfaceTeardownPublicationCapability {
    binding:       RootSurfaceTeardownPublicationBinding,
    participation: Option<NavigationCommitParticipationIdentity>,
}

impl RootSurfaceTeardownPublicationCapability {
    pub(crate) fn new(prepared: &PreparedRootSurfaceTeardown<'_, '_>, guard: Option<&DomainTransitionGuardToken>) -> Self {
        let participation = prepared.frame_projection_participation;
        if let Some(required) = participation {
            assert_eq!(guard.map(navigation_commit_participation_identity), Some(required), "root teardown guard does not match frame participation");
        }
        Self {
            binding: prepared.publication_binding(),
            participation,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct RootTeardownPeerOverlayExit<'a> {
    pub root_id:             NavigationRootId,
    pub expected_generation: NavigationOrchestrationGeneration,
    pub testimony:           PreparedOverlaySurfaceExitTestimony<'a>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct DomainRootSurfaceTeardownRequest {
    pub root_id:             NavigationRootId,
    pub expected_generation: NavigationOrchestrationGeneration,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct DomainSurfaceTeardownOverlayExit<'a> {
    pub root_id:   NavigationRootId,
    pub testimony: PreparedOverlaySurfaceExitTestimony<'a>,
}

/// Hidden, non-resident navigation root prepared for compound admission.
///
/// Owns a hidden staged batch while borrowing the registry and compositor.
/// The root is not resident until the internal admission owner publishes it.
/// Abort or drop discards the batch, destroys staged surfaces and releases the
/// reserved z-band; the publication binding alone grants no commit authority.
pub struct PreparedRegistryRoot<'registry, 'compositor> {
    registry:                  &'registry mut NavigationRootRegistry,
    batch:                     Option<PreparedSurfaceBatch<'compositor>>,
    orchestrator:              Option<NavigationSurfaceOrchestrator>,
    root_id:                   NavigationRootId,
    preparation_identity:      u64,
    band_index:                i32,
    staged_surfaces:           Vec<CompositorSurfaceId>,
    application_participation: Option<(NavigationCommitParticipationGate, u64)>,
    completed:                 bool,
}

impl PreparedRegistryRoot<'_, '_> {
    /// Return the still-staged root ID.
    pub fn root_id(&self) -> NavigationRootId {
        self.root_id
    }

    /// Return the host's current entry while this root remains staged.
    pub fn current_entry(&self) -> NavigationEntry {
        self.orchestrator.as_ref().expect("prepared root is live").nav_host.current_entry()
    }

    /// Return the hidden surface mapped to the staged root's current host entry.
    pub fn current_surface(&self) -> CompositorSurfaceId {
        let orchestrator = self.orchestrator.as_ref().expect("prepared root is live");
        let entry = orchestrator.nav_host.current_entry();

        orchestrator
            .mechanics
            .borrow()
            .entry_surface_map
            .get(&entry)
            .expect("prepared root current surface exists")
            .surface
    }

    /// Read the staged surface's current compositor visibility.
    ///
    /// This observes the compositor through the retained prepared batch; it is not
    /// native presentation or a prediction of the batch's later publication.
    pub fn current_surface_visibility(&self) -> Option<SurfaceVisibility> {
        let surface = self.current_surface();
        self.batch.as_ref().and_then(|batch| batch.surface_visibility(surface))
    }

    pub(crate) fn prepare_application_participation(&mut self, guard: &DomainTransitionGuardToken) -> Result<(), NavigationRootPreparationError> {
        if self.application_participation.is_some() {
            return Err(NavigationRootPreparationError::Busy);
        }

        let preparation_identity = allocate_surface_transition_identity().ok_or(NavigationRootPreparationError::Exhausted)?;
        let gate = self.orchestrator.as_ref().expect("prepared root is live").nav_host.commit_participation_gate();
        gate.prepare_add(preparation_identity, navigation_commit_participation_identity(guard))
            .map_err(|error| match error {
                NavigationCommitParticipationError::Busy => NavigationRootPreparationError::Busy,
                NavigationCommitParticipationError::GuardRequired
                | NavigationCommitParticipationError::GuardMismatch
                | NavigationCommitParticipationError::MissingClaim => NavigationRootPreparationError::FrameProjectionGuardMismatch,
                NavigationCommitParticipationError::Exhausted => NavigationRootPreparationError::Exhausted,
            })?;

        self.application_participation = Some((gate, preparation_identity));

        Ok(())
    }

    /// Copy the exact staged admission identity without publishing the root.
    pub fn publication_binding(&self) -> RootAdmissionPublicationBinding {
        RootAdmissionPublicationBinding {
            root_id:              self.root_id,
            preparation_identity: self.preparation_identity,
            band_index:           self.band_index,
        }
    }

    /// Cancel the staged admission and release its hidden surfaces and z-band.
    ///
    /// Drop uses the same cleanup if the internal admission owner has not committed.
    pub fn abort(mut self) {
        self.abort_inner();
    }

    pub(crate) fn commit_guarded(mut self, capability: RootAdmissionPublicationCapability) -> NavigationRootId {
        assert_eq!(capability.binding, self.publication_binding(), "root admission capability does not match prepared root");

        // Publish the validated compositor batch before making the root resident.
        let batch = self.batch.take().expect("prepared root batch is single-use");
        let _ = batch.commit();
        let mut orchestrator = self.orchestrator.take().expect("prepared root orchestrator is single-use");

        if let Some((gate, preparation_identity)) = self.application_participation.take() {
            gate.commit(preparation_identity);
        }

        orchestrator.activate_prepared_root();
        match self.registry.compositor_identity {
            Some(identity) => assert_eq!(identity, orchestrator.compositor_identity),
            None => self.registry.compositor_identity = Some(orchestrator.compositor_identity),
        }

        let replaced = self.registry.roots.insert(self.root_id, orchestrator);
        assert!(replaced.is_none(), "prepared root ID became resident");

        self.staged_surfaces.clear();
        self.completed = true;

        self.root_id
    }

    fn abort_inner(&mut self) {
        if self.completed {
            return;
        }

        if let Some(batch) = self.batch.take() {
            let compositor = batch.abort();
            for surface in self.staged_surfaces.drain(..).rev() {
                let removed = compositor.destroy_surface(surface);
                debug_assert!(removed, "hidden prepared-root surface disappeared");
            }
        }

        if let Some((gate, preparation_identity)) = self.application_participation.take() {
            gate.abort(preparation_identity);
        }

        self.orchestrator.take();
        self.registry.release_band(self.band_index);
        self.completed = true;
    }
}

impl Drop for PreparedRegistryRoot<'_, '_> {
    fn drop(&mut self) {
        self.abort_inner();
    }
}

/// Prepared destruction of every surface in one externally detached live root.
///
/// Retains a validated surface-destruction batch and exclusive mechanical
/// preparation. Publication still belongs to the internal retirement owner,
/// including any required domain-guard participation. Abort or drop discards
/// the pending batch and releases only this preparation's leases.
pub struct PreparedRootSurfaceTeardown<'registry, 'compositor> {
    registry:                       &'registry mut NavigationRootRegistry,
    mechanics:                      Rc<RefCell<NavigationSurfaceMechanics>>,
    batch:                          Option<PreparedSurfaceBatch<'compositor>>,
    root_id:                        NavigationRootId,
    preparation_identity:           u64,
    expected_generation:            NavigationOrchestrationGeneration,
    next_generation:                NavigationOrchestrationGeneration,
    band_index:                     i32,
    terminated_surfaces:            Vec<(CompositorSurfaceId, SurfaceTerminationReason)>,
    peer_overlay_exit:              Option<PreparedRootTeardownPeerOverlayExit>,
    frame_projection_participation: Option<NavigationCommitParticipationIdentity>,
    completed:                      bool,
}

pub(crate) struct PreparedDomainSurfaceTeardown<'registry, 'compositor> {
    registry:              &'registry mut NavigationRootRegistry,
    batch:                 Option<PreparedSurfaceBatch<'compositor>>,
    roots:                 Vec<PreparedDomainRootSurfaceTeardown>,
    terminated_surfaces:   Vec<(CompositorSurfaceId, SurfaceTerminationReason)>,
    coordinator_identity:  u64,
    interaction_domain_id: crate::core::event::InteractionDomainId,
    guard_generation:      u64,
    preparation_identity:  u64,
    completed:             bool,
}

struct PreparedDomainRootSurfaceTeardown {
    root_id:                        NavigationRootId,
    mechanics:                      Rc<RefCell<NavigationSurfaceMechanics>>,
    expected_generation:            NavigationOrchestrationGeneration,
    next_generation:                NavigationOrchestrationGeneration,
    band_index:                     i32,
    frame_projection_participation: Option<NavigationCommitParticipationIdentity>,
}

impl PreparedDomainSurfaceTeardown<'_, '_> {
    pub(crate) fn commit_guarded(mut self, guard: &DomainTransitionGuardToken) -> Vec<(CompositorSurfaceId, SurfaceTerminationReason)> {
        assert_eq!(self.coordinator_identity, guard.coordinator_identity());
        assert_eq!(self.interaction_domain_id, guard.interaction_domain_id());
        assert_eq!(self.guard_generation, guard.generation());
        let participation = navigation_commit_participation_identity(guard);

        // Every included root must still match this same domain guard.
        for root in &self.roots {
            if let Some(required) = root.frame_projection_participation {
                assert_eq!(required, participation, "domain teardown guard does not match frame participation");
            }
        }

        // Publish the complete compositor batch before retiring root bookkeeping.
        let batch = self.batch.take().expect("prepared domain teardown batch is single-use");
        let _ = batch.commit();

        for root in &self.roots {
            let mut mechanics = root.mechanics.borrow_mut();
            assert_eq!(mechanics.live_preparation, Some(self.preparation_identity), "prepared domain root teardown lost its exclusive lease");
            assert_eq!(mechanics.generation, root.expected_generation);

            mechanics.entry_surface_map.clear();
            mechanics.overlay_stack.clear();
            mechanics.active_surface = None;
            mechanics.focused_surface = None;
            mechanics.generation = root.next_generation;
            mechanics.live_preparation = None;
        }

        // Remove residency and return bands only after all root mechanics are retired.
        for root in &self.roots {
            let removed = self.registry.roots.remove(&root.root_id);
            assert!(removed.is_some(), "prepared domain teardown root disappeared");
            self.registry.release_band(root.band_index);
        }

        self.completed = true;

        self.terminated_surfaces.clone()
    }

    fn abort_inner(&mut self) {
        if self.completed {
            return;
        }

        if let Some(batch) = self.batch.take() {
            let _ = batch.abort();
        }

        // Abandon only the leases still carrying this preparation identity.
        for root in &self.roots {
            let mut mechanics = root.mechanics.borrow_mut();
            if mechanics.live_preparation == Some(self.preparation_identity) {
                mechanics.live_preparation = None;
            }
        }

        self.completed = true;
    }
}

impl Drop for PreparedDomainSurfaceTeardown<'_, '_> {
    fn drop(&mut self) {
        self.abort_inner();
    }
}

struct PreparedRootTeardownPeerOverlayExit {
    mechanics:           Rc<RefCell<NavigationSurfaceMechanics>>,
    expected_generation: NavigationOrchestrationGeneration,
    next_generation:     NavigationOrchestrationGeneration,
}

impl PreparedRootSurfaceTeardown<'_, '_> {
    /// Capture the exact root, preparation, generation and terminating-surface set.
    pub fn publication_binding(&self) -> RootSurfaceTeardownPublicationBinding {
        RootSurfaceTeardownPublicationBinding {
            root_id:              self.root_id,
            preparation_identity: self.preparation_identity,
            generation:           self.expected_generation,
            surfaces:             self.terminated_surfaces.iter().map(|(surface, _)| *surface).collect(),
        }
    }

    /// Borrow the surface/reason records prepared for teardown, before commit.
    pub fn terminating_surfaces(&self) -> &[(CompositorSurfaceId, SurfaceTerminationReason)] {
        &self.terminated_surfaces
    }

    /// Abandon the prepared teardown without removing the resident root.
    ///
    /// Discards the pending surface batch and releases matching preparation leases;
    /// drop uses the same cleanup when no internal publication has occurred.
    pub fn abort(mut self) {
        self.abort_inner();
    }

    pub(crate) fn commit_guarded(mut self, capability: RootSurfaceTeardownPublicationCapability) -> Vec<(CompositorSurfaceId, SurfaceTerminationReason)> {
        assert_eq!(capability.binding, self.publication_binding(), "root teardown capability does not match prepared root");
        assert_eq!(capability.participation, self.frame_projection_participation, "root teardown capability does not prove frame participation");

        // Publish only the complete validated batch bound to this retirement.
        let batch = self.batch.take().expect("prepared root teardown batch is single-use");
        let _ = batch.commit();

        if let Some(peer_overlay_exit) = self.peer_overlay_exit.take() {
            let mut peer_mechanics = peer_overlay_exit.mechanics.borrow_mut();
            assert_eq!(peer_mechanics.live_preparation, Some(self.preparation_identity), "prepared peer overlay exit lost its exclusive lease");
            assert_eq!(peer_mechanics.generation, peer_overlay_exit.expected_generation);
            peer_mechanics.generation = peer_overlay_exit.next_generation;
            peer_mechanics.live_preparation = None;
        }

        // Retire root mechanics after any explicitly included peer-overlay revision.
        let mut mechanics = self.mechanics.borrow_mut();
        assert_eq!(mechanics.live_preparation, Some(self.preparation_identity), "prepared root teardown lost its exclusive lease");
        assert_eq!(mechanics.generation, self.expected_generation);
        mechanics.entry_surface_map.clear();
        mechanics.overlay_stack.clear();
        mechanics.active_surface = None;
        mechanics.focused_surface = None;
        mechanics.generation = self.next_generation;
        mechanics.live_preparation = None;
        drop(mechanics);

        let removed = self.registry.roots.remove(&self.root_id);
        assert!(removed.is_some(), "prepared teardown root disappeared");
        self.registry.release_band(self.band_index);
        self.completed = true;

        self.terminated_surfaces.clone()
    }

    fn abort_inner(&mut self) {
        if self.completed {
            return;
        }

        if let Some(batch) = self.batch.take() {
            let _ = batch.abort();
        }

        if let Some(peer_overlay_exit) = self.peer_overlay_exit.take() {
            let mut peer_mechanics = peer_overlay_exit.mechanics.borrow_mut();
            if peer_mechanics.live_preparation == Some(self.preparation_identity) {
                peer_mechanics.live_preparation = None;
            }
        }

        let mut mechanics = self.mechanics.borrow_mut();
        if mechanics.live_preparation == Some(self.preparation_identity) {
            mechanics.live_preparation = None;
        }

        self.completed = true;
    }
}

impl Drop for PreparedRootSurfaceTeardown<'_, '_> {
    fn drop(&mut self) {
        self.abort_inner();
    }
}

/// Registry for multiple independent navigation roots sharing a compositor (SPEC-HAL-237).
/// Each root is an authority island: no cross-root surface ownership, focus, or overlay leakage.
/// Z-index bands are partitioned per-root to prevent cross-root collisions.
///
/// Owns root residency, compositor affinity and reusable z-bands, not application
/// routing, focus or overlay-owner registration. Compound application admission
/// and retirement coordinate those authorities before registry publication.
pub struct NavigationRootRegistry {
    roots:               HashMap<NavigationRootId, NavigationSurfaceOrchestrator>,
    compositor_identity: Option<CompositorIdentity>,
    next_band_index:     i32,
    free_band_indices:   Vec<i32>,
}

impl NavigationRootRegistry {
    /// Create an empty registry with no compositor affinity until its first root commits.
    pub fn new() -> Self {
        Self {
            roots:               HashMap::new(),
            compositor_identity: None,
            next_band_index:     0,
            free_band_indices:   Vec::new(),
        }
    }

    /// Return the compositor affinity established by the first committed root.
    ///
    /// Removing every root does not reset this registry identity.
    pub const fn compositor_identity(&self) -> Option<CompositorIdentity> {
        self.compositor_identity
    }

    fn allocate_band(&mut self) -> Result<i32, NavigationRootPreparationError> {
        if let Some(index) = self.free_band_indices.pop() {
            return Ok(index);
        }

        let index = self.next_band_index;
        self.next_band_index = self.next_band_index.checked_add(1).ok_or(NavigationRootPreparationError::Exhausted)?;

        Ok(index)
    }

    fn release_band(&mut self, band_index: i32) {
        if !self.free_band_indices.contains(&band_index) {
            self.free_band_indices.push(band_index);
        }
    }

    /// Stage a hidden non-resident root and its complete initial surface batch.
    ///
    /// Checks root-ID uniqueness and compositor affinity, reserves a checked z-band,
    /// and validates the whole initial batch. The current surface becomes visible
    /// only when the internal admission owner publishes it; until then the returned
    /// value retains the registry/compositor borrows and cleans up on abort or drop.
    pub fn prepare_create_root<'registry, 'compositor>(
        &'registry mut self,
        root_id: NavigationRootId,
        host: NavigationHost,
        viewport: RectF,
        compositor: &'compositor mut Compositor,
        allocator: Box<dyn SceneKeyAllocator>,
    ) -> Result<PreparedRegistryRoot<'registry, 'compositor>, NavigationRootPreparationError> {
        if self.roots.contains_key(&root_id) {
            return Err(NavigationRootPreparationError::DuplicateRoot(root_id));
        }

        // A registry stays bound to its first committed compositor.
        if self.compositor_identity.is_some_and(|identity| identity != compositor.identity()) {
            return Err(NavigationRootPreparationError::WrongCompositor);
        }

        let preparation_identity = allocate_surface_transition_identity().ok_or(NavigationRootPreparationError::Exhausted)?;
        let band_index = self.allocate_band()?;

        let Some(z_base) = band_index.checked_mul(Z_BAND_SIZE) else {
            self.release_band(band_index);
            return Err(NavigationRootPreparationError::Exhausted);
        };

        let (orchestrator, staged_surfaces) = NavigationSurfaceOrchestrator::new_hidden_with_z_base(host, viewport, compositor, allocator, z_base);

        let path = orchestrator.nav_host.path_entries();
        let mechanics = orchestrator.mechanics.borrow();
        let current_surface = mechanics
            .entry_surface_map
            .get(orchestrator.nav_host.state().current())
            .expect("prepared root current surface exists")
            .surface;

        // Plan the complete initial path while the created surfaces remain hidden.
        let mut mechanical_batch = SurfaceMutationBatch::new();
        for (depth, entry) in path.iter().enumerate() {
            let surface = mechanics.entry_surface_map[entry].surface;
            mechanical_batch.set_z_index(surface, z_base + depth as i32);
            mechanical_batch.set_bounds(surface, viewport);
            mechanical_batch.set_visibility(surface, if surface == current_surface { SurfaceVisibility::Visible } else { SurfaceVisibility::Hidden });
        }
        drop(mechanics);

        if let Err(error) = compositor.validate_surface_batch(&mechanical_batch) {
            for surface in staged_surfaces.into_iter().rev() {
                compositor.destroy_surface(surface);
            }
            self.release_band(band_index);
            return Err(error.into());
        }

        let batch = compositor
            .prepare_surface_batch(mechanical_batch)
            .expect("prepared-root batch changed after validation");

        Ok(PreparedRegistryRoot {
            registry: self,
            batch: Some(batch),
            orchestrator: Some(orchestrator),
            root_id,
            preparation_identity,
            band_index,
            staged_surfaces,
            application_participation: None,
            completed: false,
        })
    }

    /// Compatibility root creation lowered through hidden prepared admission.
    ///
    /// Publishes the staged root immediately through the registry compatibility path.
    /// Application-owned routing, focus and overlay associations still require their
    /// coordinator; this wrapper does not create those registrations.
    ///
    /// # Panics
    ///
    /// Panics when root preparation fails, including duplicate identity, compositor
    /// affinity, checked-capacity or surface-batch refusal.
    pub fn create_root(
        &mut self,
        root_id: NavigationRootId,
        host: NavigationHost,
        viewport: RectF,
        compositor: &mut Compositor,
        allocator: Box<dyn SceneKeyAllocator>,
    ) {
        let prepared = self
            .prepare_create_root(root_id, host, viewport, compositor, allocator)
            .expect("duplicate or exhausted navigation root admission");

        let capability = RootAdmissionPublicationCapability::new(prepared.publication_binding());
        let _ = prepared.commit_guarded(capability);
    }

    /// Prepare complete surface teardown for an externally detached root.
    ///
    /// Checks compositor, generation, exclusive preparation and complete surface
    /// ownership. This unguarded entry refuses active commit participation that
    /// requires a domain guard; compound application retirement supplies its own
    /// guarded path. No root or surface is removed until internal publication.
    pub fn prepare_root_surface_teardown<'registry, 'compositor>(
        &'registry mut self,
        root_id: NavigationRootId,
        expected_generation: NavigationOrchestrationGeneration,
        compositor: &'compositor mut Compositor,
    ) -> Result<PreparedRootSurfaceTeardown<'registry, 'compositor>, NavigationRootPreparationError> {
        self.prepare_root_surface_teardown_inner(root_id, expected_generation, compositor, None, None, None)
    }

    pub(crate) fn prepare_domain_surface_teardown<'registry, 'compositor>(
        &'registry mut self,
        mut requests: Vec<DomainRootSurfaceTeardownRequest>,
        compositor: &'compositor mut Compositor,
        active_overlay_exit: Option<DomainSurfaceTeardownOverlayExit<'_>>,
        guard: &DomainTransitionGuardToken,
    ) -> Result<PreparedDomainSurfaceTeardown<'registry, 'compositor>, NavigationRootPreparationError> {
        // Every root in this batch must retain the registry's compositor identity.
        if self.compositor_identity.is_some_and(|identity| identity != compositor.identity()) {
            return Err(NavigationRootPreparationError::WrongCompositor);
        }

        requests.sort_by_key(|request| request.root_id.0);

        // Reject duplicate requests before constructing per-root ownership candidates.
        if requests.windows(2).any(|pair| pair[0].root_id == pair[1].root_id) {
            return Err(NavigationRootPreparationError::DuplicateRoot(
                requests
                    .windows(2)
                    .find(|pair| pair[0].root_id == pair[1].root_id)
                    .expect("duplicate root request was detected")[0]
                    .root_id,
            ));
        }

        struct Candidate {
            root_id:                        NavigationRootId,
            mechanics:                      Rc<RefCell<NavigationSurfaceMechanics>>,
            commit_participation:           NavigationCommitParticipationGate,
            frame_projection_participation: Option<NavigationCommitParticipationIdentity>,
            expected_generation:            NavigationOrchestrationGeneration,
            next_generation:                NavigationOrchestrationGeneration,
            band_index:                     i32,
            external_overlays:              Vec<CompositorSurfaceId>,
            overlays:                       Vec<CompositorSurfaceId>,
            navigation_surfaces:            Vec<CompositorSurfaceId>,
        }

        let mut candidates = Vec::with_capacity(requests.len());
        let mut all_scheduled_surfaces = HashSet::new();
        for request in requests {
            let orchestrator = self
                .roots
                .get(&request.root_id)
                .ok_or(NavigationRootPreparationError::UnknownRoot(request.root_id))?;

            if orchestrator.compositor_identity != compositor.identity() {
                return Err(NavigationRootPreparationError::WrongCompositor);
            }

            let commit_participation = orchestrator.nav_host.commit_participation_gate();
            let frame_projection_participation =
                validate_frame_projection_publication_guard(&commit_participation, Some(guard)).map_err(|error| match error {
                    FrameProjectionPublicationGuardError::Required => NavigationRootPreparationError::FrameProjectionGuardRequired,
                    FrameProjectionPublicationGuardError::Mismatch => NavigationRootPreparationError::FrameProjectionGuardMismatch,
                })?;

            let path = orchestrator.nav_host.path_entries();
            let mechanics_ref = Rc::clone(&orchestrator.mechanics);
            let (overlays, navigation_surfaces, next_generation, band_index) = {
                let mechanics = mechanics_ref.borrow();

                // The captured root must remain available for one exclusive teardown.
                if mechanics.live_preparation.is_some() {
                    return Err(NavigationRootPreparationError::Busy);
                }

                // Retain the generation requested for this same root.
                if mechanics.generation != request.expected_generation {
                    return Err(NavigationRootPreparationError::StaleGeneration);
                }

                let next_generation = mechanics.generation.checked_next().ok_or(NavigationRootPreparationError::Exhausted)?;
                let overlays = mechanics.overlay_stack.iter().rev().map(|record| record.surface).collect::<Vec<_>>();
                let navigation_surfaces = path
                    .iter()
                    .rev()
                    .map(|entry| mechanics.entry_surface_map.get(entry).expect("live root mapping is complete").surface)
                    .collect::<Vec<_>>();

                (overlays, navigation_surfaces, next_generation, orchestrator.z_base / Z_BAND_SIZE)
            };

            // Qualify explicit overlay exits against this root's captured navigation surfaces.
            let navigation_surface_set = navigation_surfaces.iter().copied().collect::<HashSet<_>>();
            let compatibility_overlay_set = overlays.iter().copied().collect::<HashSet<_>>();
            let mut authorized_overlays = compatibility_overlay_set.clone();
            let mut external_overlays = Vec::new();

            if let Some(exit) = active_overlay_exit.filter(|exit| exit.root_id == request.root_id) {
                if exit.testimony.disposition() != OverlayDisposition::Dismiss {
                    return Err(NavigationRootPreparationError::OverlayExitMustDismiss(exit.testimony.owner_id()));
                }

                for surface in exit.testimony.surfaces_top_first().iter().copied() {
                    if !authorized_overlays.insert(surface) {
                        if compatibility_overlay_set.contains(&surface) {
                            continue;
                        }
                        return Err(NavigationRootPreparationError::OverlayExitOwnershipConflict(surface));
                    }

                    if !compositor.has_surface(surface) {
                        return Err(NavigationRootPreparationError::OverlayExitSurfaceMissing {
                            owner_id: exit.testimony.owner_id(),
                            stack_id: exit.testimony.stack_id(),
                            surface,
                        });
                    }

                    let Some(parent) = compositor.overlay_parent(surface) else {
                        return Err(NavigationRootPreparationError::OverlayExitSurfaceOutsideRoot {
                            owner_id: exit.testimony.owner_id(),
                            stack_id: exit.testimony.stack_id(),
                            surface,
                        });
                    };

                    if !navigation_surface_set.contains(&parent) {
                        return Err(NavigationRootPreparationError::OverlayExitSurfaceOutsideRoot {
                            owner_id: exit.testimony.owner_id(),
                            stack_id: exit.testimony.stack_id(),
                            surface,
                        });
                    }

                    external_overlays.push(surface);
                }
            }

            for surface in overlays.iter().chain(&navigation_surfaces) {
                if !compositor.has_surface(*surface) {
                    return Err(NavigationRootPreparationError::MissingSurface(*surface));
                }
            }

            // Do not silently remove an attached overlay absent from this root's authorization.
            for surface in &navigation_surfaces {
                if let Some(overlay) = compositor
                    .overlays_of(*surface)
                    .iter()
                    .copied()
                    .find(|overlay| !authorized_overlays.contains(overlay))
                {
                    return Err(NavigationRootPreparationError::ExternalOverlayAttached { surface: *surface, overlay });
                }
            }

            // A surface cannot belong to two root candidates in the same complete batch.
            for surface in external_overlays.iter().chain(&overlays).chain(&navigation_surfaces) {
                if !all_scheduled_surfaces.insert(*surface) {
                    return Err(NavigationRootPreparationError::OverlayExitOwnershipConflict(*surface));
                }
            }

            candidates.push(Candidate {
                root_id: request.root_id,
                mechanics: mechanics_ref,
                commit_participation,
                frame_projection_participation,
                expected_generation: request.expected_generation,
                next_generation,
                band_index,
                external_overlays,
                overlays,
                navigation_surfaces,
            });
        }

        if active_overlay_exit.is_some_and(|exit| !candidates.iter().any(|candidate| candidate.root_id == exit.root_id)) {
            return Err(NavigationRootPreparationError::UnknownRoot(active_overlay_exit.expect("missing active overlay root was detected").root_id));
        }

        // Build one complete transaction after all root and overlay identities are qualified.
        let preparation_identity = allocate_surface_transition_identity().ok_or(NavigationRootPreparationError::Exhausted)?;
        let mut mechanical_batch = SurfaceMutationBatch::new();
        let mut terminated_surfaces = Vec::new();
        for candidate in &candidates {
            for surface in &candidate.external_overlays {
                mechanical_batch.destroy(*surface);
                terminated_surfaces.push((*surface, SurfaceTerminationReason::OverlayClosed));
            }

            for surface in candidate.overlays.iter().chain(&candidate.navigation_surfaces) {
                mechanical_batch.destroy(*surface);
                terminated_surfaces.push((*surface, SurfaceTerminationReason::HostTeardown));
            }
        }

        // Validate the complete compositor transaction before claiming any root lease.
        compositor.validate_surface_batch(&mechanical_batch)?;

        // Retain participation errors so earlier leases can be unwound before refusal.
        let mut leased: Vec<Rc<RefCell<NavigationSurfaceMechanics>>> = Vec::new();
        for candidate in &candidates {
            let mut mechanics = candidate.mechanics.borrow_mut();
            let participation = validate_frame_projection_publication_guard(&candidate.commit_participation, Some(guard)).map_err(|error| match error {
                FrameProjectionPublicationGuardError::Required => NavigationRootPreparationError::FrameProjectionGuardRequired,
                FrameProjectionPublicationGuardError::Mismatch => NavigationRootPreparationError::FrameProjectionGuardMismatch,
            });

            if mechanics.live_preparation.is_some()
                || mechanics.generation != candidate.expected_generation
                || participation.as_ref().ok() != Some(&candidate.frame_projection_participation)
            {
                for mechanics in leased {
                    let mut mechanics: std::cell::RefMut<'_, NavigationSurfaceMechanics> = mechanics.borrow_mut();
                    if mechanics.live_preparation == Some(preparation_identity) {
                        mechanics.live_preparation = None;
                    }
                }

                return Err(match participation {
                    Err(error) => error,
                    Ok(_) => NavigationRootPreparationError::Busy,
                });
            }

            mechanics.live_preparation = Some(preparation_identity);
            leased.push(Rc::clone(&candidate.mechanics));
        }

        // All root leases now protect the already validated surface batch.
        let batch = compositor
            .prepare_surface_batch(mechanical_batch)
            .expect("domain teardown batch changed after validation");

        Ok(PreparedDomainSurfaceTeardown {
            registry: self,
            batch: Some(batch),
            roots: candidates
                .into_iter()
                .map(|candidate| PreparedDomainRootSurfaceTeardown {
                    root_id:                        candidate.root_id,
                    mechanics:                      candidate.mechanics,
                    expected_generation:            candidate.expected_generation,
                    next_generation:                candidate.next_generation,
                    band_index:                     candidate.band_index,
                    frame_projection_participation: candidate.frame_projection_participation,
                })
                .collect(),
            terminated_surfaces,
            coordinator_identity: guard.coordinator_identity(),
            interaction_domain_id: guard.interaction_domain_id(),
            guard_generation: guard.generation(),
            preparation_identity,
            completed: false,
        })
    }

    pub(crate) fn prepare_root_surface_teardown_with_overlay_exits<'registry, 'compositor>(
        &'registry mut self,
        root_id: NavigationRootId,
        expected_generation: NavigationOrchestrationGeneration,
        compositor: &'compositor mut Compositor,
        retiring_root_overlay_exit: Option<PreparedOverlaySurfaceExitTestimony<'_>>,
        peer_overlay_exit: Option<RootTeardownPeerOverlayExit<'_>>,
        guard: &DomainTransitionGuardToken,
    ) -> Result<PreparedRootSurfaceTeardown<'registry, 'compositor>, NavigationRootPreparationError> {
        self.prepare_root_surface_teardown_inner(root_id, expected_generation, compositor, retiring_root_overlay_exit, peer_overlay_exit, Some(guard))
    }

    fn prepare_root_surface_teardown_inner<'registry, 'compositor>(
        &'registry mut self,
        root_id: NavigationRootId,
        expected_generation: NavigationOrchestrationGeneration,
        compositor: &'compositor mut Compositor,
        retiring_root_overlay_exit: Option<PreparedOverlaySurfaceExitTestimony<'_>>,
        peer_overlay_exit: Option<RootTeardownPeerOverlayExit<'_>>,
        guard: Option<&DomainTransitionGuardToken>,
    ) -> Result<PreparedRootSurfaceTeardown<'registry, 'compositor>, NavigationRootPreparationError> {
        // Registry affinity and root residency must refer to the supplied compositor.
        if self.compositor_identity.is_some_and(|identity| identity != compositor.identity()) {
            return Err(NavigationRootPreparationError::WrongCompositor);
        }

        let orchestrator = self.roots.get(&root_id).ok_or(NavigationRootPreparationError::UnknownRoot(root_id))?;

        if orchestrator.compositor_identity != compositor.identity() {
            return Err(NavigationRootPreparationError::WrongCompositor);
        }

        let commit_participation = orchestrator.nav_host.commit_participation_gate();
        let path = orchestrator.nav_host.path_entries();
        let band_index = orchestrator.z_base / Z_BAND_SIZE;
        let mechanics_ref = Rc::clone(&orchestrator.mechanics);
        let (overlays, navigation_surfaces, next_generation, frame_projection_participation) = {
            let mechanics = mechanics_ref.borrow();

            // Capture only a root without a competing mechanical preparation.
            if mechanics.live_preparation.is_some() {
                return Err(NavigationRootPreparationError::Busy);
            }

            let frame_projection_participation = validate_frame_projection_publication_guard(&commit_participation, guard).map_err(|error| match error {
                FrameProjectionPublicationGuardError::Required => NavigationRootPreparationError::FrameProjectionGuardRequired,
                FrameProjectionPublicationGuardError::Mismatch => NavigationRootPreparationError::FrameProjectionGuardMismatch,
            })?;

            // The captured mechanical generation must match the caller's root snapshot.
            if mechanics.generation != expected_generation {
                return Err(NavigationRootPreparationError::StaleGeneration);
            }

            let next_generation = mechanics.generation.checked_next().ok_or(NavigationRootPreparationError::Exhausted)?;
            let overlays = mechanics.overlay_stack.iter().rev().map(|record| record.surface).collect::<Vec<_>>();
            let navigation_surfaces = path
                .iter()
                .rev()
                .map(|entry| mechanics.entry_surface_map.get(entry).expect("live root mapping is complete").surface)
                .collect::<Vec<_>>();

            (overlays, navigation_surfaces, next_generation, frame_projection_participation)
        };

        // Authorize overlay exits only against their captured root ownership.
        let navigation_surface_set = navigation_surfaces.iter().copied().collect::<HashSet<_>>();
        let compatibility_overlay_set = overlays.iter().copied().collect::<HashSet<_>>();
        let mut retiring_external_overlays = Vec::new();
        let mut authorized_retiring_overlays = compatibility_overlay_set.clone();

        if let Some(exit) = retiring_root_overlay_exit {
            if exit.disposition() != OverlayDisposition::Dismiss {
                return Err(NavigationRootPreparationError::OverlayExitMustDismiss(exit.owner_id()));
            }

            for surface in exit.surfaces_top_first().iter().copied() {
                if !authorized_retiring_overlays.insert(surface) {
                    if compatibility_overlay_set.contains(&surface) {
                        continue;
                    }
                    return Err(NavigationRootPreparationError::OverlayExitOwnershipConflict(surface));
                }

                if !compositor.has_surface(surface) {
                    return Err(NavigationRootPreparationError::OverlayExitSurfaceMissing {
                        owner_id: exit.owner_id(),
                        stack_id: exit.stack_id(),
                        surface,
                    });
                }

                let Some(parent) = compositor.overlay_parent(surface) else {
                    return Err(NavigationRootPreparationError::OverlayExitSurfaceOutsideRoot {
                        owner_id: exit.owner_id(),
                        stack_id: exit.stack_id(),
                        surface,
                    });
                };

                if !navigation_surface_set.contains(&parent) {
                    return Err(NavigationRootPreparationError::OverlayExitSurfaceOutsideRoot {
                        owner_id: exit.owner_id(),
                        stack_id: exit.stack_id(),
                        surface,
                    });
                }

                retiring_external_overlays.push(surface);
            }
        }

        for surface in overlays.iter().chain(&navigation_surfaces) {
            if !compositor.has_surface(*surface) {
                return Err(NavigationRootPreparationError::MissingSurface(*surface));
            }
        }

        // Reject every remaining external attachment before preparing destruction.
        for surface in &navigation_surfaces {
            if let Some(overlay) = compositor
                .overlays_of(*surface)
                .iter()
                .copied()
                .find(|overlay| !authorized_retiring_overlays.contains(overlay))
            {
                return Err(NavigationRootPreparationError::ExternalOverlayAttached { surface: *surface, overlay });
            }
        }

        // Peer testimony must qualify a separate live root before its exit can join this batch.
        let prepared_peer_overlay_exit = if let Some(peer_exit) = peer_overlay_exit {
            if peer_exit.root_id == root_id {
                return Err(NavigationRootPreparationError::UnknownRoot(peer_exit.root_id));
            }

            // An included peer exit must dismiss its explicitly testified overlay stack.
            if peer_exit.testimony.disposition() != OverlayDisposition::Dismiss {
                return Err(NavigationRootPreparationError::OverlayExitMustDismiss(peer_exit.testimony.owner_id()));
            }

            let peer_orchestrator = self
                .roots
                .get(&peer_exit.root_id)
                .ok_or(NavigationRootPreparationError::UnknownRoot(peer_exit.root_id))?;

            if peer_orchestrator.compositor_identity != compositor.identity() {
                return Err(NavigationRootPreparationError::WrongCompositor);
            }

            let peer_mechanics = Rc::clone(&peer_orchestrator.mechanics);
            let peer_next_generation = {
                let mechanics = peer_mechanics.borrow();

                if mechanics.live_preparation.is_some() {
                    return Err(NavigationRootPreparationError::Busy);
                }

                if mechanics.generation != peer_exit.expected_generation {
                    return Err(NavigationRootPreparationError::StaleGeneration);
                }

                let peer_navigation_surfaces = mechanics.entry_surface_map.values().map(|record| record.surface).collect::<HashSet<_>>();
                let peer_compatibility_overlays = mechanics.overlay_stack.iter().map(|record| record.surface).collect::<HashSet<_>>();
                let mut seen = HashSet::new();
                for surface in peer_exit.testimony.surfaces_top_first().iter().copied() {
                    if !seen.insert(surface) || peer_compatibility_overlays.contains(&surface) || authorized_retiring_overlays.contains(&surface) {
                        return Err(NavigationRootPreparationError::OverlayExitOwnershipConflict(surface));
                    }

                    if !compositor.has_surface(surface) {
                        return Err(NavigationRootPreparationError::OverlayExitSurfaceMissing {
                            owner_id: peer_exit.testimony.owner_id(),
                            stack_id: peer_exit.testimony.stack_id(),
                            surface,
                        });
                    }

                    let Some(parent) = compositor.overlay_parent(surface) else {
                        return Err(NavigationRootPreparationError::OverlayExitSurfaceOutsideRoot {
                            owner_id: peer_exit.testimony.owner_id(),
                            stack_id: peer_exit.testimony.stack_id(),
                            surface,
                        });
                    };

                    if !peer_navigation_surfaces.contains(&parent) {
                        return Err(NavigationRootPreparationError::OverlayExitSurfaceOutsideRoot {
                            owner_id: peer_exit.testimony.owner_id(),
                            stack_id: peer_exit.testimony.stack_id(),
                            surface,
                        });
                    }
                }

                mechanics.generation.checked_next().ok_or(NavigationRootPreparationError::Exhausted)?
            };

            Some((peer_mechanics, peer_exit.expected_generation, peer_next_generation, peer_exit.testimony.surfaces_top_first().to_vec()))
        } else {
            None
        };

        let preparation_identity = allocate_surface_transition_identity().ok_or(NavigationRootPreparationError::Exhausted)?;
        let mut mechanical_batch = SurfaceMutationBatch::new();
        let peer_surface_count = prepared_peer_overlay_exit.as_ref().map_or(0, |(_, _, _, surfaces)| surfaces.len());
        let mut terminated_surfaces = Vec::with_capacity(peer_surface_count + retiring_external_overlays.len() + overlays.len() + navigation_surfaces.len());

        // Preserve explicit peer-overlay termination before the retiring root's host teardown.
        if let Some((_, _, _, surfaces)) = &prepared_peer_overlay_exit {
            for surface in surfaces.iter().copied() {
                mechanical_batch.destroy(surface);
                terminated_surfaces.push((surface, SurfaceTerminationReason::OverlayClosed));
            }
        }

        for surface in retiring_external_overlays.into_iter().chain(overlays).chain(navigation_surfaces) {
            mechanical_batch.destroy(surface);
            terminated_surfaces.push((surface, SurfaceTerminationReason::HostTeardown));
        }

        // Validate every scheduled destruction before reserving mechanical owners.
        compositor.validate_surface_batch(&mechanical_batch)?;
        {
            let mut mechanics = mechanics_ref.borrow_mut();

            if mechanics.live_preparation.is_some() {
                return Err(NavigationRootPreparationError::Busy);
            }

            if validate_frame_projection_publication_guard(&commit_participation, guard).map_err(|error| match error {
                FrameProjectionPublicationGuardError::Required => NavigationRootPreparationError::FrameProjectionGuardRequired,
                FrameProjectionPublicationGuardError::Mismatch => NavigationRootPreparationError::FrameProjectionGuardMismatch,
            })? != frame_projection_participation
            {
                return Err(NavigationRootPreparationError::FrameProjectionGuardMismatch);
            }

            if mechanics.generation != expected_generation {
                return Err(NavigationRootPreparationError::StaleGeneration);
            }

            mechanics.live_preparation = Some(preparation_identity);
        }

        // Claim the peer only after the root; unwind that root lease if the peer changed.
        if let Some((peer_mechanics, expected, _, _)) = &prepared_peer_overlay_exit {
            let mut mechanics = peer_mechanics.borrow_mut();

            if mechanics.live_preparation.is_some() || mechanics.generation != *expected {
                let mut retiring_mechanics = mechanics_ref.borrow_mut();
                retiring_mechanics.live_preparation = None;
                return Err(NavigationRootPreparationError::Busy);
            }

            mechanics.live_preparation = Some(preparation_identity);
        }

        // Matching leases now protect the complete already validated batch.
        let batch = compositor
            .prepare_surface_batch(mechanical_batch)
            .expect("root teardown batch changed after validation");

        let peer_overlay_exit = prepared_peer_overlay_exit.map(|(mechanics, expected_generation, next_generation, _)| PreparedRootTeardownPeerOverlayExit {
            mechanics,
            expected_generation,
            next_generation,
        });

        Ok(PreparedRootSurfaceTeardown {
            registry: self,
            mechanics: mechanics_ref,
            batch: Some(batch),
            root_id,
            preparation_identity,
            expected_generation,
            next_generation,
            band_index,
            terminated_surfaces,
            peer_overlay_exit,
            frame_projection_participation,
            completed: false,
        })
    }

    /// Compatibility teardown lowered through the explicit whole-root path.
    ///
    /// Returns an empty vector for an unknown root. For a live root, callers must
    /// already have detached external routing, focus, overlay-owner and projection
    /// consumers; application-owned retirement coordinates them through its owner.
    ///
    /// # Panics
    ///
    /// Panics when preparation is refused, including guard-required participation,
    /// stale/busy mechanics, compositor mismatch or an unqualified external overlay.
    pub fn destroy_root(&mut self, root_id: NavigationRootId, compositor: &mut Compositor) -> Vec<(CompositorSurfaceId, SurfaceTerminationReason)> {
        let Some(generation) = self.roots.get(&root_id).map(NavigationSurfaceOrchestrator::orchestration_generation) else {
            return Vec::new();
        };

        let prepared = self
            .prepare_root_surface_teardown(root_id, generation, compositor)
            .expect("navigation root teardown preparation failed");

        let capability = RootSurfaceTeardownPublicationCapability::new(&prepared, None);
        prepared.commit_guarded(capability)
    }

    /// Dispatch a navigation intent to a specific root.
    /// Returns None if root_id is not registered.
    ///
    /// Selects no fallback root. This compatibility dispatch supplies no domain
    /// transition token; routed application navigation retains its coordinator path.
    pub fn dispatch(&mut self, root_id: NavigationRootId, intent: NavigationIntent, compositor: &mut Compositor) -> Option<OrchestratedNavigationResult> {
        self.roots.get_mut(&root_id).map(|orch| orch.dispatch(intent, compositor))
    }

    /// Read-only: reference to a root's orchestrator.
    ///
    /// Only resident roots are exposed; a hidden staged admission is not included.
    pub fn root(&self, root_id: NavigationRootId) -> Option<&NavigationSurfaceOrchestrator> {
        self.roots.get(&root_id)
    }

    /// Mutable reference to a root's orchestrator (for overlay operations, guard changes, etc.).
    ///
    /// The borrow does not replace required routing/focus/overlay coordination.
    pub fn root_mut(&mut self, root_id: NavigationRootId) -> Option<&mut NavigationSurfaceOrchestrator> {
        self.roots.get_mut(&root_id)
    }

    /// Number of registered roots.
    ///
    /// Hidden staged admissions are excluded until publication.
    pub fn root_count(&self) -> usize {
        self.roots.len()
    }
}
