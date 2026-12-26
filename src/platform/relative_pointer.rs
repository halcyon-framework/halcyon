//! Fakeable platform contract for relative pointer locking (SPEC-HAL-362).

use crate::core::{
    event::WindowId,
    math::Point,
    relative_pointer::{CursorRestoreOutcome, CursorRestorePolicy, RelativePointerAdmissionError, RelativePointerLeaseId, RelativePointerNormalizationEpoch},
};

/// Read-only capability result for one live window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelativePointerPlatformSupport {
    /// Relative-pointer locking is unavailable for the queried window.
    Unsupported,

    /// The backend reports unavailable coordinate normalization for this window.
    NormalizationUnavailable,

    /// Capability information for a prospective lock on the queried window.
    Supported {
        /// The epoch reported for the window's coordinate normalization.
        normalization_epoch: RelativePointerNormalizationEpoch,

        /// Whether the backend reports support for positioning the cursor at the down anchor.
        restore_down_anchor: bool,
    },
}

/// Typed platform failure retained inside the engine/platform boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelativePointerPlatformError {
    /// The requested relative-pointer capability is unavailable.
    Unsupported,

    /// The coordinate normalization required for the window is unavailable.
    NormalizationUnavailable,

    /// The requested down-anchor restoration capability is unavailable.
    RestorationUnsupported,

    /// The platform refused the requested operation.
    Denied,

    /// The platform denied the operation for security reasons.
    SecurityDenied,

    /// The backend reported an operation failure.
    FailedPlatformOperation,
}

/// Platform operations needed by the relative-pointer lease protocol.
///
/// `support` must be side-effect free. `release` and `show_cursor` must be
/// idempotent so every failure path can attempt complete cleanup.
pub trait RelativePointerPlatform {
    /// Report capability for this window in a side-effect-free query.
    fn support(&self, window_id: WindowId) -> RelativePointerPlatformSupport;

    /// Acquire the platform lock for an engine-admitted request on this window.
    fn acquire(&mut self, window_id: WindowId) -> Result<(), RelativePointerPlatformError>;

    /// Release the window's relative-pointer lock idempotently.
    fn release(&mut self, window_id: WindowId) -> Result<(), RelativePointerPlatformError>;

    /// Hide the cursor for this window after the lock has been acquired.
    fn hide_cursor(&mut self, window_id: WindowId) -> Result<(), RelativePointerPlatformError>;

    /// Show the cursor for this window idempotently, including during rollback.
    fn show_cursor(&mut self, window_id: WindowId) -> Result<(), RelativePointerPlatformError>;

    /// Position the cursor at the engine-qualified logical anchor in this window.
    fn restore_cursor(&mut self, window_id: WindowId, anchor: Point) -> Result<(), RelativePointerPlatformError>;
}

/// Acquired platform lock. The engine may publish its closed-ingress lease
/// before consuming this token with `hide_cursor`.
#[derive(Debug)]
#[must_use = "a relative-pointer platform lock must be hidden or explicitly released"]
pub struct RelativePointerPlatformLock {
    window_id:           WindowId,
    restore_policy:      CursorRestorePolicy,
    normalization_epoch: RelativePointerNormalizationEpoch,
}

impl RelativePointerPlatformLock {
    /// Return the window ID recorded for this lock.
    pub const fn window_id(&self) -> WindowId {
        self.window_id
    }

    /// Return the restore policy stored in this lock.
    pub const fn restore_policy(&self) -> CursorRestorePolicy {
        self.restore_policy
    }

    /// Return the normalization epoch recorded for this lock.
    pub const fn normalization_epoch(&self) -> RelativePointerNormalizationEpoch {
        self.normalization_epoch
    }
}

/// Platform lock whose cursor presentation is known hidden.
#[derive(Debug)]
#[must_use = "a hidden relative-pointer platform state must be terminated"]
pub struct HiddenRelativePointerPlatformState {
    lease_id:            RelativePointerLeaseId,
    window_id:           WindowId,
    restore_policy:      CursorRestorePolicy,
    normalization_epoch: RelativePointerNormalizationEpoch,
}

impl HiddenRelativePointerPlatformState {
    /// Return the lease ID supplied when hiding the cursor.
    pub const fn lease_id(&self) -> RelativePointerLeaseId {
        self.lease_id
    }

    /// Return the window ID carried forward from the acquired lock.
    pub const fn window_id(&self) -> WindowId {
        self.window_id
    }

    /// Return the restore policy carried forward from the acquired lock.
    pub const fn restore_policy(&self) -> CursorRestorePolicy {
        self.restore_policy
    }

    /// Return the normalization epoch carried forward from the acquired lock.
    pub const fn normalization_epoch(&self) -> RelativePointerNormalizationEpoch {
        self.normalization_epoch
    }
}

/// Admission failure returned when hiding the cursor fails.
///
/// Records the mapped admission reason and the outcomes of attempting to
/// show the cursor and then release the lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelativePointerPlatformActivationError {
    reason:         RelativePointerAdmissionError,
    show_result:    Result<(), RelativePointerPlatformError>,
    release_result: Result<(), RelativePointerPlatformError>,
}

impl RelativePointerPlatformActivationError {
    /// Return the mapped admission reason for the hide failure.
    pub const fn reason(&self) -> RelativePointerAdmissionError {
        self.reason
    }

    /// Borrow the result of the rollback attempt to show the cursor.
    pub const fn show_result(&self) -> &Result<(), RelativePointerPlatformError> {
        &self.show_result
    }

    /// Borrow the result of the rollback attempt to release the lock.
    pub const fn release_result(&self) -> &Result<(), RelativePointerPlatformError> {
        &self.release_result
    }
}

/// Separate termination outcomes for cursor restoration, lock release, and cursor visibility.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelativePointerPlatformCleanupOutcome {
    restore:        CursorRestoreOutcome,
    release_result: Result<(), RelativePointerPlatformError>,
    show_result:    Result<(), RelativePointerPlatformError>,
}

impl RelativePointerPlatformCleanupOutcome {
    /// Return the recorded outcome of the restore decision or attempt.
    pub const fn restore(&self) -> CursorRestoreOutcome {
        self.restore
    }

    /// Borrow the result of attempting to release the lock during termination.
    pub const fn release_result(&self) -> &Result<(), RelativePointerPlatformError> {
        &self.release_result
    }

    /// Borrow the result of attempting to show the cursor during termination.
    pub const fn show_result(&self) -> &Result<(), RelativePointerPlatformError> {
        &self.show_result
    }

    /// Return `true` exactly when release and show both report success.
    ///
    /// [`Self::restore`] reports the restoration outcome separately.
    pub fn is_clean(&self) -> bool {
        self.release_result.is_ok() && self.show_result.is_ok()
    }
}

/// Explicit platform protocol driver. It performs work only when called.
pub struct RelativePointerPlatformMediator<P> {
    platform: P,
}

impl<P: RelativePointerPlatform> RelativePointerPlatformMediator<P> {
    /// Store the supplied backend in a mediator.
    pub const fn new(platform: P) -> Self {
        Self { platform }
    }

    /// Borrow the stored backend.
    pub const fn platform(&self) -> &P {
        &self.platform
    }

    /// Return the backend by ownership. Token cleanup is the caller's responsibility.
    pub fn into_inner(self) -> P {
        self.platform
    }

    /// Query capability for the window and restore policy, returning the reported epoch.
    ///
    /// An unsupported report returns `CapabilityUnsupported`. An unavailable
    /// normalization basis returns `NormalizationUnavailable`. A `DownAnchor`
    /// request requires reported restoration support, or it returns
    /// `RestorationUnsupported`.
    pub fn support(
        &self,
        window_id: WindowId,
        restore_policy: CursorRestorePolicy,
    ) -> Result<RelativePointerNormalizationEpoch, RelativePointerAdmissionError> {
        match self.platform.support(window_id) {
            RelativePointerPlatformSupport::Unsupported => Err(RelativePointerAdmissionError::CapabilityUnsupported),
            RelativePointerPlatformSupport::NormalizationUnavailable => Err(RelativePointerAdmissionError::NormalizationUnavailable),
            RelativePointerPlatformSupport::Supported {
                normalization_epoch,
                restore_down_anchor,
            } => {
                if restore_policy == CursorRestorePolicy::DownAnchor && !restore_down_anchor {
                    Err(RelativePointerAdmissionError::RestorationUnsupported)
                } else {
                    Ok(normalization_epoch)
                }
            }
        }
    }

    /// Check support and acquire the platform lock for an admitted request.
    ///
    /// The returned token records the reported epoch and the requested restore
    /// policy for the separate hide or release step. Backend lock errors map
    /// to admission reasons. The caller owns admission and lease identity.
    pub fn acquire(&mut self, window_id: WindowId, restore_policy: CursorRestorePolicy) -> Result<RelativePointerPlatformLock, RelativePointerAdmissionError> {
        // Resolve capability before requesting the lock.
        let normalization_epoch = self.support(window_id, restore_policy)?;
        self.platform.acquire(window_id).map_err(map_lock_error)?;

        Ok(RelativePointerPlatformLock {
            window_id,
            restore_policy,
            normalization_epoch,
        })
    }

    /// Consume a lock token before the hide step and return the backend's release result.
    pub fn release_unhidden(&mut self, lock: RelativePointerPlatformLock) -> Result<(), RelativePointerPlatformError> {
        self.platform.release(lock.window_id)
    }

    /// Consume the lock token and request cursor hiding for its window.
    ///
    /// Success returns hidden state carrying the supplied lease ID. On hide
    /// failure, the mediator attempts to show the cursor, then to release the
    /// lock. The error contains both rollback results and the mapped reason.
    pub fn hide_cursor(
        &mut self,
        lock: RelativePointerPlatformLock,
        lease_id: RelativePointerLeaseId,
    ) -> Result<HiddenRelativePointerPlatformState, RelativePointerPlatformActivationError> {
        if let Err(error) = self.platform.hide_cursor(lock.window_id) {
            // Attempt both rollback operations in show-then-release order.
            let show_result = self.platform.show_cursor(lock.window_id);
            let release_result = self.platform.release(lock.window_id);

            return Err(RelativePointerPlatformActivationError {
                reason: map_hide_error(error),
                show_result,
                release_result,
            });
        }

        Ok(HiddenRelativePointerPlatformState {
            lease_id,
            window_id: lock.window_id,
            restore_policy: lock.restore_policy,
            normalization_epoch: lock.normalization_epoch,
        })
    }

    /// Consume hidden state and attempt restoration, release, and show.
    ///
    /// The caller qualifies the restoration context before supplying the
    /// down anchor. `CursorRestorePolicy::None` records `NotRequested`.
    /// `DownAnchor` with a finite supplied point attempts restoration,
    /// recording `Restored` or `FailedPlatformOperation`. A missing or
    /// nonfinite point for `DownAnchor` records `SkippedUnsafeContext`.
    ///
    /// After the restore decision or attempt, the mediator always attempts
    /// release and then show. Each result is recorded independently.
    pub fn terminate(&mut self, hidden: HiddenRelativePointerPlatformState, safe_down_anchor: Option<Point>) -> RelativePointerPlatformCleanupOutcome {
        let restore = match (hidden.restore_policy, safe_down_anchor) {
            (CursorRestorePolicy::None, _) => CursorRestoreOutcome::NotRequested,
            (CursorRestorePolicy::DownAnchor, Some(anchor)) if anchor.x.is_finite() && anchor.y.is_finite() => {
                match self.platform.restore_cursor(hidden.window_id, anchor) {
                    Ok(()) => CursorRestoreOutcome::Restored,
                    Err(_) => CursorRestoreOutcome::FailedPlatformOperation,
                }
            }
            (CursorRestorePolicy::DownAnchor, _) => CursorRestoreOutcome::SkippedUnsafeContext,
        };

        // Attempt release and show in order, even after an earlier failure.
        let release_result = self.platform.release(hidden.window_id);
        let show_result = self.platform.show_cursor(hidden.window_id);

        RelativePointerPlatformCleanupOutcome {
            restore,
            release_result,
            show_result,
        }
    }
}

fn map_lock_error(error: RelativePointerPlatformError) -> RelativePointerAdmissionError {
    match error {
        RelativePointerPlatformError::Unsupported => RelativePointerAdmissionError::CapabilityUnsupported,
        RelativePointerPlatformError::NormalizationUnavailable => RelativePointerAdmissionError::NormalizationUnavailable,
        RelativePointerPlatformError::RestorationUnsupported => RelativePointerAdmissionError::RestorationUnsupported,
        RelativePointerPlatformError::SecurityDenied => RelativePointerAdmissionError::SecurityDenied,
        RelativePointerPlatformError::Denied | RelativePointerPlatformError::FailedPlatformOperation => RelativePointerAdmissionError::PlatformLockDenied,
    }
}

fn map_hide_error(error: RelativePointerPlatformError) -> RelativePointerAdmissionError {
    match error {
        RelativePointerPlatformError::SecurityDenied => RelativePointerAdmissionError::SecurityDenied,
        _ => RelativePointerAdmissionError::CursorHideDenied,
    }
}
