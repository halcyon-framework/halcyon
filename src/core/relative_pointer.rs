//! Relative-pointer policies, lease-bound values and typed lifecycle outcomes (HAL-362).
//!
//! These values carry canonical logical motion and the identities needed by the existing
//! relative-pointer owners. Constructors validate only their stated value constraints;
//! they do not acquire a pointer lock, hide the cursor, commit a gesture or admit a lease.
//! InputFusion receives a projection of the active binding; native capability, capture,
//! normalization provenance, routing, restoration and cleanup retain their existing owners.

use std::num::NonZeroU64;

use crate::{
    core::{
        event::{GestureCandidateId, GestureSessionId, InteractionDomainId, PointerButton, PointerId, WindowId},
        math::Point,
    },
    utils::id::TreeWidgetId,
};

/// Motion representation declared by a gesture candidate before commitment (HAL-362).
/// The default is `Absolute`. Storing a policy does not acquire capture or a native capability.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum PointerMotionPolicy {
    /// Default absolute-pointer behavior through the existing gesture path.
    #[default]
    Absolute,

    /// Requests a hidden-cursor, locked relative-motion lease after gesture commitment.
    /// Admission is fallible and cannot silently fall back to absolute motion or confinement.
    RelativeLocked {
        /// Cursor-position restoration requested when the admitted relative lease terminates.
        restore: CursorRestorePolicy,
    },
}

/// Cursor-position restoration requested for a relative-pointer lease (HAL-362).
/// Both policies retain the existing unlock and cursor-visibility cleanup obligations.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum CursorRestorePolicy {
    /// Default policy requesting no cursor-position warp at termination.
    #[default]
    None,

    /// Requests restoration to the original admitted pointer-down anchor when the context is safe.
    DownAnchor,
}

/// Finite displacement in the bound window's logical-point basis: positive X is right and positive Y is down.
///
/// The default is a zero displacement. This value contains no absolute position or native
/// sample units; constructing it does not normalize a backend sample or validate a lease.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RelativeLogicalDelta {
    x: f32,
    y: f32,
}

impl RelativeLogicalDelta {
    /// Constructs a displacement from two finite logical components without rescaling them.
    /// Zero and negative components are accepted.
    ///
    /// # Errors
    /// Returns `NonFiniteX` first when X is not finite, otherwise `NonFiniteY` when Y is not finite.
    pub fn try_new(x: f32, y: f32) -> Result<Self, RelativeLogicalDeltaError> {
        // A canonical logical displacement requires a finite horizontal component.
        if !x.is_finite() {
            return Err(RelativeLogicalDeltaError::NonFiniteX);
        }

        // The vertical component must satisfy the same finite-value constraint.
        if !y.is_finite() {
            return Err(RelativeLogicalDeltaError::NonFiniteY);
        }

        Ok(Self { x, y })
    }

    /// Returns the stored horizontal logical displacement.
    pub const fn x(self) -> f32 {
        self.x
    }

    /// Returns the stored vertical logical displacement.
    pub const fn y(self) -> f32 {
        self.y
    }

    /// Returns the stored logical components in X, Y order.
    pub const fn components(self) -> (f32, f32) {
        (self.x, self.y)
    }
}

/// Component validation failure from `RelativeLogicalDelta::try_new`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelativeLogicalDeltaError {
    /// The horizontal component was NaN or infinite.
    NonFiniteX,

    /// The vertical component was NaN or infinite after the horizontal check passed.
    NonFiniteY,
}

/// Nonzero identity minted by the existing engine-owned relative-lease allocator.
/// Reading or copying the identity does not establish that its lease is still active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RelativePointerLeaseId(NonZeroU64);

impl RelativePointerLeaseId {
    /// Returns the stored nonzero lease number without querying current lease state.
    pub const fn get(self) -> u64 {
        self.0.get()
    }
}

/// Owned lease-ID source. The future engine owner stores one instance per run.
///
/// This deliberately has no global or singleton backing.
#[cfg(any(target_os = "macos", test))]
#[derive(Debug)]
pub(crate) struct RelativePointerLeaseIdAllocator {
    next: Option<NonZeroU64>,
}

#[cfg(any(target_os = "macos", test))]
impl RelativePointerLeaseIdAllocator {
    pub(crate) fn new() -> Self {
        Self { next: NonZeroU64::new(1) }
    }

    pub(crate) fn mint(&mut self) -> Result<RelativePointerLeaseId, RelativePointerIdentityError> {
        let current = self.next.ok_or(RelativePointerIdentityError::Exhausted)?;
        self.next = current.get().checked_add(1).and_then(NonZeroU64::new);
        Ok(RelativePointerLeaseId(current))
    }
}

#[cfg(any(target_os = "macos", test))]
impl Default for RelativePointerLeaseIdAllocator {
    fn default() -> Self {
        Self::new()
    }
}

/// Nonzero identity of the authoritative relative-motion normalization state.
/// The lease owner uses it to keep samples from different normalization states separate;
/// constructing the value does not install or validate that state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RelativePointerNormalizationEpoch(NonZeroU64);

impl RelativePointerNormalizationEpoch {
    /// Stores the supplied nonzero normalization-state number.
    ///
    /// # Errors
    /// Returns `Zero` when the supplied number is zero. This constructor does not allocate
    /// an epoch, inspect normalization provenance or verify that the number is current.
    pub fn new(value: u64) -> Result<Self, RelativePointerIdentityError> {
        NonZeroU64::new(value).map(Self).ok_or(RelativePointerIdentityError::Zero)
    }

    /// Returns the stored nonzero normalization-state number.
    pub const fn get(self) -> u64 {
        self.0.get()
    }
}

/// Failure to represent or allocate a relative-pointer identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelativePointerIdentityError {
    /// A value constructor received zero where a nonzero identity is required.
    Zero,

    /// The owned lease-ID allocator has no unused nonzero number remaining.
    Exhausted,
}

/// Immutable identities and restoration data associated with one relative-pointer lease.
///
/// The value constructor checks candidate/session consistency and the requested anchor shape.
/// Live window/domain membership, gesture commitment, hard capture, owner availability,
/// platform capability and active-lease admission remain with their existing owners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RelativePointerLeaseBinding {
    lease_id:              RelativePointerLeaseId,
    window_id:             WindowId,
    interaction_domain_id: InteractionDomainId,
    pointer_id:            PointerId,
    gesture_session_id:    GestureSessionId,
    winning_candidate_id:  GestureCandidateId,
    capture_owner:         TreeWidgetId,
    pointer_button:        PointerButton,
    restore_policy:        CursorRestorePolicy,
    down_anchor:           Option<Point>,
    normalization_epoch:   RelativePointerNormalizationEpoch,
}

impl RelativePointerLeaseBinding {
    /// Stores the supplied binding after checking candidate/session consistency and restoration data.
    /// This operation performs no native pointer or cursor operation and does not admit a lease.
    ///
    /// # Errors
    /// Returns `CandidateSessionMismatch` before anchor checks when the candidate belongs to
    /// another session. Otherwise returns `UnexpectedDownAnchor` for an anchor with `None`,
    /// `MissingDownAnchor` for `DownAnchor` without an anchor, or `NonFiniteDownAnchor` for a
    /// provided anchor with a non-finite coordinate. Bounds and current window safety are not checked here.
    #[allow(clippy::too_many_arguments)]
    pub fn try_new(
        lease_id: RelativePointerLeaseId,
        window_id: WindowId,
        interaction_domain_id: InteractionDomainId,
        pointer_id: PointerId,
        gesture_session_id: GestureSessionId,
        winning_candidate_id: GestureCandidateId,
        capture_owner: TreeWidgetId,
        pointer_button: PointerButton,
        restore_policy: CursorRestorePolicy,
        down_anchor: Option<Point>,
        normalization_epoch: RelativePointerNormalizationEpoch,
    ) -> Result<Self, RelativePointerBindingError> {
        // The stored candidate must belong to the supplied gesture session.
        if winning_candidate_id.session != gesture_session_id {
            return Err(RelativePointerBindingError::CandidateSessionMismatch);
        }

        // The restoration policy determines whether an original-down anchor is required.
        match (restore_policy, down_anchor) {
            (CursorRestorePolicy::None, Some(_)) => {
                return Err(RelativePointerBindingError::UnexpectedDownAnchor);
            }
            (CursorRestorePolicy::DownAnchor, None) => {
                return Err(RelativePointerBindingError::MissingDownAnchor);
            }
            (_, Some(anchor)) if !anchor.x.is_finite() || !anchor.y.is_finite() => {
                return Err(RelativePointerBindingError::NonFiniteDownAnchor);
            }
            _ => {}
        }

        Ok(Self {
            lease_id,
            window_id,
            interaction_domain_id,
            pointer_id,
            gesture_session_id,
            winning_candidate_id,
            capture_owner,
            pointer_button,
            restore_policy,
            down_anchor,
            normalization_epoch,
        })
    }

    /// Returns the stored lease identity.
    pub const fn lease_id(&self) -> RelativePointerLeaseId {
        self.lease_id
    }

    /// Returns the window identity stored in this binding.
    pub const fn window_id(&self) -> WindowId {
        self.window_id
    }

    /// Returns the interaction-domain identity stored in this binding.
    pub const fn interaction_domain_id(&self) -> InteractionDomainId {
        self.interaction_domain_id
    }

    /// Returns the pointer identity stored in this binding.
    pub const fn pointer_id(&self) -> PointerId {
        self.pointer_id
    }

    /// Returns the gesture session stored in this binding.
    pub const fn gesture_session_id(&self) -> GestureSessionId {
        self.gesture_session_id
    }

    /// Returns the candidate identity whose session was checked during construction.
    pub const fn winning_candidate_id(&self) -> GestureCandidateId {
        self.winning_candidate_id
    }

    /// Returns the stored capture-owner widget identity without checking current mount or capture.
    pub const fn capture_owner(&self) -> TreeWidgetId {
        self.capture_owner
    }

    /// Returns the pointer button stored for this lease.
    pub const fn pointer_button(&self) -> PointerButton {
        self.pointer_button
    }

    /// Returns the stored cursor-position restoration policy.
    pub const fn restore_policy(&self) -> CursorRestorePolicy {
        self.restore_policy
    }

    /// Returns the stored original-down anchor in window-logical content coordinates, when requested.
    pub const fn down_anchor(&self) -> Option<Point> {
        self.down_anchor
    }

    /// Returns the stored normalization-state identity.
    pub const fn normalization_epoch(&self) -> RelativePointerNormalizationEpoch {
        self.normalization_epoch
    }
}

/// Immutable active-binding projection supplied by the semantic lease owner to InputFusion.
///
/// The gate retains lease, window, pointer and normalization-epoch identities for existing
/// ingress checks. It is not the lease owner; creating or retaining a projection does not
/// activate, renew, terminate or prove the current liveness of a lease.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelativePointerIngressGate {
    lease_id:            RelativePointerLeaseId,
    window_id:           WindowId,
    pointer_id:          PointerId,
    normalization_epoch: RelativePointerNormalizationEpoch,
}

impl RelativePointerIngressGate {
    /// Copies the binding's lease, window, pointer and normalization identities into an ingress projection.
    /// This operation performs no current-state admission or native capability check.
    pub const fn from_binding(binding: &RelativePointerLeaseBinding) -> Self {
        Self {
            lease_id:            binding.lease_id(),
            window_id:           binding.window_id(),
            pointer_id:          binding.pointer_id(),
            normalization_epoch: binding.normalization_epoch(),
        }
    }

    /// Returns the lease identity copied into this projection.
    pub const fn lease_id(self) -> RelativePointerLeaseId {
        self.lease_id
    }

    /// Returns the window identity copied into this projection.
    pub const fn window_id(self) -> WindowId {
        self.window_id
    }

    /// Returns the pointer identity copied into this projection.
    pub const fn pointer_id(self) -> PointerId {
        self.pointer_id
    }

    /// Returns the normalization-state identity copied into this projection.
    pub const fn normalization_epoch(self) -> RelativePointerNormalizationEpoch {
        self.normalization_epoch
    }

    pub(crate) fn admits(
        self,
        lease_id: RelativePointerLeaseId,
        window_id: WindowId,
        pointer_id: PointerId,
        normalization_epoch: RelativePointerNormalizationEpoch,
    ) -> bool {
        self.lease_id == lease_id && self.window_id == window_id && self.pointer_id == pointer_id && self.normalization_epoch == normalization_epoch
    }

    pub(crate) fn suppresses_absolute(self, window_id: WindowId, pointer_id: PointerId) -> bool {
        self.window_id == window_id && self.pointer_id == pointer_id
    }
}

/// Structural binding failure from `RelativePointerLeaseBinding::try_new`.
/// Live capability and ownership admission have separate typed outcomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelativePointerBindingError {
    /// The supplied winning candidate belongs to a different gesture session.
    CandidateSessionMismatch,

    /// The restoration policy requests an original-down anchor, but none was supplied.
    MissingDownAnchor,

    /// An anchor was supplied while the policy requests no cursor-position restoration.
    UnexpectedDownAnchor,

    /// At least one coordinate of the supplied anchor is NaN or infinite.
    NonFiniteDownAnchor,
}

/// Stable denial categories for the existing relative-pointer admission path (HAL-362).
/// These values describe refusal before successful activation; the admission owner retains
/// partial-state cleanup and terminal gesture handling. The enum is not a backend support claim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelativePointerAdmissionError {
    /// The requested candidate is not the committed gesture winner.
    GestureNotCommitted,

    /// The winner does not hold the matching hard capture for this pointer and button.
    HardCaptureNotOwned,

    /// The binding, session, declared policy or retained admission facts do not match.
    StaleBinding,

    /// The intended owner is not available for admission in the live domain.
    OwnerUnavailable,

    /// The bound window is not the currently focused window required for admission.
    WindowNotFocused,

    /// The supplied window and interaction domain do not match the admission owner.
    WindowDomainMismatch,

    /// Another active relative-pointer lease conflicts with this request.
    ConflictingLease,

    /// The backend does not provide the requested locked relative-pointer capability.
    CapabilityUnsupported,

    /// The required authoritative conversion to canonical logical motion is unavailable.
    NormalizationUnavailable,

    /// The backend cannot provide the requested cursor-position restoration.
    RestorationUnsupported,

    /// The platform refused pointer-lock acquisition.
    PlatformLockDenied,

    /// The owner-bound hidden-cursor presentation could not be established.
    CursorHideDenied,

    /// The platform or security context refused the requested operation.
    SecurityDenied,

    /// The engine-owned lease-ID allocator cannot mint another identity.
    IdentityExhausted,
}

/// Typed reason delivered by the existing relative-pointer cancellation owner (HAL-362).
/// A reason value does not itself cancel a gesture, restore the cursor or release capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelativePointerCancellationReason {
    /// The consumer or input path explicitly cancelled the semantic gesture.
    ExplicitSemanticCancel,

    /// The bound focus/domain context was lost or deactivated.
    FocusLost,

    /// The matching hard capture was lost or replaced.
    CaptureLost,

    /// The bound owner was unmounted or destroyed.
    OwnerUnmounted,

    /// The bound native window was destroyed.
    WindowDestroyed,

    /// The application is shutting down.
    ApplicationShutdown,

    /// The platform relative-pointer lock was lost.
    PlatformLockLost,

    /// The platform or security context revoked the active capability.
    SecurityRevoked,

    /// The normalization epoch was invalidated, including scale, basis, source-unit or conversion-state changes.
    NormalizationChanged,

    /// Relative ingress supplied motion that cannot be accepted as canonical logical displacement.
    InvalidRelativeMotion,

    /// The active relative-pointer protocol was violated.
    ProtocolViolation,
}

/// Typed result of cursor-position restoration during existing lease termination.
/// This records positioning only; unlock, visibility restoration, capture release and cleanup
/// remain required even when positioning is skipped or fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorRestoreOutcome {
    /// The lease requested no cursor-position restoration.
    NotRequested,

    /// The requested safe anchor positioning succeeded.
    Restored,

    /// The current window/domain, anchor or conversion context was unsafe for positioning.
    SkippedUnsafeContext,

    /// The platform positioning operation failed; subsequent cleanup must still continue.
    FailedPlatformOperation,
}

/// Canonical relative motion associated with an existing lease and pointer.
/// Constructing this payload does not validate current ingress or route motion; the existing
/// lease, window/domain, normalization and hard-capture owners retain those checks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RelativePointerMotionEvent {
    /// Identity of the lease to which the displacement belongs.
    pub lease_id: RelativePointerLeaseId,

    /// Pointer identity bound to that lease.
    pub pointer_id: PointerId,

    /// Finite displacement in the bound window's logical-point basis.
    pub delta: RelativeLogicalDelta,
}

/// Typed terminal category for the existing relative-pointer lifecycle (HAL-362).
/// The value reports completion, cancellation or admission denial; constructing it performs
/// no cleanup. Cursor positioning outcome is separate from semantic gesture success.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelativePointerTerminalOutcome {
    /// The semantic gesture completed; cursor positioning has its own recorded outcome.
    Completed {
        /// Result of the requested cursor-position restoration after semantic completion.
        restore: CursorRestoreOutcome,
    },

    /// The gesture was cancelled with a typed reason and positioning outcome.
    Cancelled {
        /// Reason supplied by the relative-pointer cancellation owner.
        reason: RelativePointerCancellationReason,

        /// Cursor-position restoration result for this cancellation context.
        restore: CursorRestoreOutcome,
    },

    /// The requested lease was denied before successful activation.
    AdmissionDenied(
        /// Stable reason why the requested lease was not admitted.
        RelativePointerAdmissionError,
    ),
}
