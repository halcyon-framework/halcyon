//! Stored drag/drop session and ghost-animation state for an interaction domain.
//!
//! The input router retains drag initiation, target eligibility, drop delivery and leave
//! notifications. These helpers store or remove a session and update its ghost values;
//! the caller retains frame pacing and animation scheduling. The historical HAL-241
//! reference does not add process-global drag state or change the current drop protocol.

use std::any::{Any, TypeId};

use crate::{
    core::math::{Point, Size},
    utils::id::TreeWidgetId,
};

/// Payload and ghost-animation state retained for one drag/drop session.
///
/// The initial payload type is cached separately from the mutable payload slot. The session
/// can remain present during ghost fade-out after that payload has been taken; its presence
/// alone does not establish a pending drop or a live capture.
pub struct DragSession {
    /// Source widget identity recorded when the session is constructed.
    pub source_widget: TreeWidgetId,

    /// Owned drag payload; fade-out replaces this slot with boxed `()` after returning the previous value.
    pub payload: Box<dyn Any>,

    /// Type identity captured from the initial payload; taking the payload for fade-out does not update it.
    pub payload_type: TypeId,

    /// Current drop-target identity recorded by the router; this slot performs no eligibility check.
    pub current_target: Option<TreeWidgetId>,

    /// Original drag position in the router's existing logical coordinate context.
    pub origin: Point,

    /// Latest drag position recorded by the router, used as the ghost smoothing target.
    pub current_pos: Point,

    /// Source widget's layout size recorded at drag initiation.
    pub source_size: Size,

    /// Smoothed ghost position in the same logical coordinate context as the recorded drag position.
    pub display_pos: Point,

    /// Current ghost opacity updated by the existing fade formula; initially zero.
    pub ghost_alpha: f32,

    /// Whether ghost updates decrease opacity toward the existing cleanup threshold.
    pub fading_out: bool,
}

impl DragSession {
    /// Stores the source, owned payload, origin and layout size for a new session.
    /// Caches the payload's dynamic type, clears the target, initializes both positions to the
    /// origin and starts at zero opacity without fade-out. This does not register the session,
    /// acquire capture, resolve a target or invoke a widget callback.
    pub fn new(source: TreeWidgetId, payload: Box<dyn Any>, origin: Point, source_size: Size) -> Self {
        let payload_type = (*payload).type_id();

        Self {
            source_widget: source,
            payload,
            payload_type,
            current_target: None,
            origin,
            current_pos: origin,
            source_size,
            display_pos: origin,
            ghost_alpha: 0.0,
            fading_out: false,
        }
    }

    /// Advances stored ghost smoothing and opacity using the supplied frame delta in seconds.
    ///
    /// The caller supplies a finite, nonnegative delta. The existing position factor is
    /// `1 - exp(-18 * dt)` and the opacity step is `dt / 0.08`; this method does not validate
    /// or clamp the delta. It changes no payload, target or logical drag position and requests
    /// no frame; the caller retains scheduling and eventual cleanup.
    pub fn update(&mut self, dt: f32) {
        // Smooth the stored ghost point toward the recorded drag position.
        let factor = 1.0 - (-dt * 18.0_f32).exp();
        self.display_pos.x += (self.current_pos.x - self.display_pos.x) * factor;
        self.display_pos.y += (self.current_pos.y - self.display_pos.y) * factor;

        // Alpha ramp
        if self.fading_out {
            // Fade out: 80ms
            self.ghost_alpha = (self.ghost_alpha - dt / 0.08).max(0.0);
        } else {
            // Fade in: 80ms
            self.ghost_alpha = (self.ghost_alpha + dt / 0.08).min(1.0);
        }
    }

    /// Reports completion only when fade-out is active and stored opacity is at most `0.001`.
    /// This query does not remove the session.
    pub fn is_fade_complete(&self) -> bool {
        self.fading_out && self.ghost_alpha <= 0.001
    }
}

/// Optional drag/drop session stored by an interaction-domain owner.
///
/// Presence includes the ghost fade-out period. Input routing, capture, target admission,
/// callbacks and frame scheduling remain outside these storage helpers.
pub struct DragDropState {
    session: Option<DragSession>,
}

impl DragDropState {
    /// Constructs an empty drag/drop state without registering any input or animation work.
    pub fn new() -> Self {
        Self { session: None }
    }

    /// Stores the supplied session. The caller must ensure that no session is already present,
    /// including a session retained for ghost fade-out.
    ///
    /// # Panics
    /// Panics on an occupied slot when debug assertions are enabled. The precondition has no
    /// release-mode runtime guard; this helper does not perform drag or capture admission.
    pub fn start(&mut self, session: DragSession) {
        debug_assert!(self.session.is_none(), "Cannot start drag while another is active");
        self.session = Some(session);
    }

    /// Reports whether a session is stored, including ghost fade-out after payload extraction.
    pub fn active(&self) -> bool {
        self.session.is_some()
    }

    /// Borrows the stored session, including any fade-out state, or returns `None` when empty.
    pub fn session(&self) -> Option<&DragSession> {
        self.session.as_ref()
    }

    /// Mutably borrows the stored session without admission checks, callbacks or automatic frame requests.
    pub fn session_mut(&mut self) -> Option<&mut DragSession> {
        self.session.as_mut()
    }

    /// Removes and returns the stored session, or returns `None` when empty.
    /// The caller owns payload delivery and leave notification; a previously faded session
    /// contains the replacement payload rather than the original value.
    pub fn end(&mut self) -> Option<DragSession> {
        self.session.take()
    }

    /// Drops the stored session and payload, returning its current target identity when present.
    /// The caller owns any drag-leave notification; this helper invokes no widget callback.
    pub fn cancel(&mut self) -> Option<TreeWidgetId> {
        let target = self.session.as_ref().and_then(|s| s.current_target);
        self.session = None;
        target
    }

    /// Keeps the session for ghost rendering while returning its previous payload.
    ///
    /// Marks fade-out, clears the target and replaces the payload with boxed `()`; the cached
    /// initial payload type is unchanged. Returns `None` only when there is no session.
    /// A repeated call on the same session returns the replacement unit payload. Delivery,
    /// leave notification, frame scheduling and final removal remain with the caller.
    pub fn begin_fade_out(&mut self) -> Option<Box<dyn Any>> {
        if let Some(session) = &mut self.session {
            session.fading_out = true;
            session.current_target = None;

            // Take payload so it's not held during fade-out
            let payload = std::mem::replace(&mut session.payload, Box::new(()));
            Some(payload)
        } else {
            None
        }
    }

    /// Removes the stored session only when its fade-out completion predicate succeeds.
    /// This performs no frame update, payload delivery or widget notification.
    pub fn cleanup_if_faded(&mut self) {
        if self.session.as_ref().map_or(false, |s| s.is_fade_complete()) {
            self.session = None;
        }
    }
}

impl Default for DragDropState {
    /// Constructs the same empty drag/drop state as `Self::new`.
    fn default() -> Self {
        Self::new()
    }
}
