//! Ephemeral toast entries and caller-driven queue lifecycle.
//!
//! Design background: SPEC-HAL-269. [`ToastManager`] owns queue membership;
//! [`ToastHandle`] clones and entry snapshots retain the shared entry independently.
//! Callers supply lifecycle time to [`ToastManager::advance_lifecycle`] and remove
//! completed members with [`ToastManager::flush_dismissed`].
//!
//! [`ToastWidget`](crate::widgets::toast::ToastWidget) provides the retained overlay.
//! Persistent notification history belongs to [`crate::model::notification`].

use std::{cell::Cell, rc::Rc};

/// Opaque identity assigned by one [`ToastManager`]'s local counter.
///
/// Values are meaningful within their creating manager; separate managers can
/// produce equal IDs. The inner counter value is private.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ToastId(u64);

/// Lifecycle state shared by a toast entry, its handles and the overlay.
///
/// [`ToastManager::advance_lifecycle`] initializes timing and advances entry states;
/// dismissal methods select the states they can move into exit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DismissState {
    /// Queued entry awaiting its first lifecycle sample.
    Pending,

    /// Entry eligible for display, positive-duration expiry or explicit dismissal.
    Visible,

    /// Entry retained while its exit duration is being completed.
    Exiting,

    /// Completed lifetime eligible for structural removal by the manager.
    Dismissed,
}

/// Optional label presented as a dismissing action by the toast overlay.
///
/// The value contains display text only. The current widget dismisses the toast
/// on a matching action release and invokes no application callback.
pub struct ToastAction {
    /// Text measured and painted for the toast's action target.
    pub label: String,
}

/// Shared toast data and lifecycle cells retained by the queue and entry handles.
///
/// The public [`Cell`] values expose the current timing and state directly;
/// phase restrictions are not enforced by this data type. An [`Rc`] snapshot or
/// [`ToastHandle`] can keep this entry alive after it leaves the queue.
pub struct ToastEntry {
    /// Identity originally assigned by the entry's creating manager.
    pub id: ToastId,

    /// Owned message measured and painted by the toast overlay.
    pub message: String,

    /// Visible lifetime in milliseconds, excluding accumulated pause time.
    /// A value of zero disables timer expiry; explicit dismissal still applies.
    pub duration_ms: u64,

    /// Optional dismissing label displayed alongside the message.
    pub action: Option<ToastAction>,

    /// First lifecycle sample time in caller-supplied milliseconds.
    /// A new entry starts with no sample.
    pub show_at_ms: Cell<Option<u64>>,

    /// Current shared lifecycle state, initially [`DismissState::Pending`].
    pub dismiss_state: Cell<DismissState>,

    /// Caller-supplied start time of exit, initialized when missing during exit.
    pub exit_start_ms: Cell<Option<u64>>,

    /// Accumulated caller-supplied pause increments for a positive-duration
    /// Visible entry; lifecycle advancement adds them with saturating arithmetic.
    pub paused_ms: Cell<u64>,
}

/// Copied manager counters and queue-state counts at the time of observation.
///
/// These values describe retained entries and the capped selection size, rather
/// than an acknowledgment that a toast was painted or presented.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ToastStats {
    /// Stored number of entries admitted by [`ToastManager::push`].
    pub total_pushed: u64,

    /// Manager-local counter value that the next push will use.
    pub next_id: u64,

    /// Total retained queue members, including Exiting and Dismissed entries.
    pub queue_len: usize,

    /// Queue members currently in [`DismissState::Pending`].
    pub pending: usize,

    /// Queue members currently in [`DismissState::Visible`].
    pub visible: usize,

    /// Queue members currently in [`DismissState::Exiting`].
    pub exiting: usize,

    /// Completed queue members still awaiting structural removal.
    pub dismissed: usize,

    /// Sum of Pending, Visible and Exiting queue members.
    pub active: usize,

    /// Active count capped at five, matching the snapshot selection bound.
    /// This is not a measurement of painted or presented toasts.
    pub render_tracked: usize,

    /// Number of Pending/Visible entries moved to Exiting to admit new entries.
    pub capacity_evictions: u64,

    /// Number of Dismissed members actually removed by structural flushes.
    pub flushed_dismissed: u64,
}

/// UI-local handle retaining one shared toast entry.
///
/// Cloning shares the same [`Rc`] entry and extends its lifetime, including after
/// queue removal. Dismissal reads the retained entry, independently of the copied
/// public [`id`](Self::id) field.
#[derive(Clone)]
pub struct ToastHandle {
    /// Copied entry identity for use with its creating manager.
    /// Changing this field does not retarget the handle's retained entry.
    pub id: ToastId,

    inner: Rc<ToastEntry>,
}

impl ToastHandle {
    /// Tests whether the retained entry is exactly [`DismissState::Dismissed`].
    ///
    /// Exiting entries return false. This checks the state cell, not queue membership.
    pub fn is_dismissed(&self) -> bool {
        self.inner.dismiss_state.get() == DismissState::Dismissed
    }

    /// Moves the retained entry from Visible to Exiting.
    ///
    /// Pending, Exiting and Dismissed entries are unchanged. A later lifecycle
    /// advance initializes a missing exit timestamp and completes the exit.
    pub fn dismiss(&self) {
        if self.inner.dismiss_state.get() == DismissState::Visible {
            self.inner.dismiss_state.set(DismissState::Exiting);
        }
    }
}

const MAX_VISIBLE: usize = 5;

/// Owns an ephemeral queue of shared entries and a manager-local ID counter.
///
/// Push admission keeps at most five Pending/Visible entries; Exiting entries
/// remain queued, so total queue length can exceed five. Entry snapshots and
/// handles share ownership through [`Rc`]. Lifecycle time is supplied explicitly
/// by the caller, while structural removal is handled by [`Self::flush_dismissed`].
pub struct ToastManager {
    // SPEC-HAL-269 INV-TM-OWNER (proposed) leaves queue membership with the manager.
    queue:              Vec<Rc<ToastEntry>>,
    next_id:            u64,
    total_pushed:       u64,
    capacity_evictions: u64,
    flushed_dismissed:  u64,
}

impl ToastManager {
    /// Creates an empty queue with its local ID and stored counters starting at zero.
    pub fn new() -> Self {
        Self {
            queue:              Vec::new(),
            next_id:            0,
            total_pushed:       0,
            capacity_evictions: 0,
            flushed_dismissed:  0,
        }
    }

    /// Appends a Pending entry and returns a handle to the same shared entry.
    ///
    /// First removes Dismissed members, then moves the oldest Pending/Visible
    /// entries into Exiting until the new entry fits the five-entry admission bound.
    /// Exiting members remain in the queue. The new entry has no show/exit timestamp
    /// and zero paused time; duration zero disables timer expiry. An action supplies
    /// only its label through [`ToastAction`].
    pub fn push(&mut self, message: impl Into<String>, duration_ms: u64, action: Option<ToastAction>) -> ToastHandle {
        self.flush_dismissed();

        // Bound Pending/Visible admission while retaining exiting members.
        let mut visible_count = self
            .queue
            .iter()
            .filter(|e| matches!(e.dismiss_state.get(), DismissState::Pending | DismissState::Visible))
            .count();

        // SPEC-HAL-269 INV-TM-MAX (proposed) makes room before appending the new entry.
        while visible_count >= MAX_VISIBLE {
            // Transition the oldest admitted member without removing its shared entry.
            if let Some(oldest) = self
                .queue
                .iter()
                .find(|e| matches!(e.dismiss_state.get(), DismissState::Pending | DismissState::Visible))
            {
                oldest.dismiss_state.set(DismissState::Exiting);
                self.capacity_evictions += 1;
                visible_count -= 1;
            } else {
                break;
            }
        }

        let id = ToastId(self.next_id);
        self.next_id += 1;
        self.total_pushed += 1;

        let entry = Rc::new(ToastEntry {
            id,
            message: message.into(),
            duration_ms,
            action,
            show_at_ms: Cell::new(None),
            dismiss_state: Cell::new(DismissState::Pending),
            exit_start_ms: Cell::new(None),
            paused_ms: Cell::new(0),
        });

        let handle = ToastHandle { id, inner: Rc::clone(&entry) };
        self.queue.push(entry);

        handle
    }

    /// Moves this manager's matching Visible entry into Exiting.
    ///
    /// The ID is local to this manager. Pending entries and entries already exiting
    /// or dismissed are unchanged; exit timing is completed by lifecycle advancement.
    pub fn dismiss(&mut self, id: ToastId) {
        for entry in &self.queue {
            if entry.id == id && entry.dismiss_state.get() == DismissState::Visible {
                entry.dismiss_state.set(DismissState::Exiting);
            }
        }
    }

    /// Moves every Pending or Visible member into Exiting.
    ///
    /// Already Exiting or Dismissed entries and their stored timestamps are unchanged.
    pub fn dismiss_all(&mut self) {
        for entry in &self.queue {
            if matches!(entry.dismiss_state.get(), DismissState::Pending | DismissState::Visible) {
                entry.dismiss_state.set(DismissState::Exiting);
            }
        }
    }

    /// Removes only Dismissed members and counts the actual removals.
    ///
    /// Shared snapshots and handles can keep removed entries alive. This method
    /// neither advances lifecycle time nor removes entries still exiting.
    pub fn flush_dismissed(&mut self) {
        let before = self.queue.len();
        self.queue.retain(|e| e.dismiss_state.get() != DismissState::Dismissed);
        self.flushed_dismissed += before.saturating_sub(self.queue.len()) as u64;
    }

    /// Reports whether any retained entry is Pending, Visible or Exiting.
    ///
    /// A Visible entry with duration zero remains active.
    pub fn has_active(&self) -> bool {
        self.queue.iter().any(|e| e.dismiss_state.get() != DismissState::Dismissed)
    }

    /// Allocates a newest-first snapshot of at most five Visible/Exiting entries.
    ///
    /// Each [`Rc`] shares the retained entry. Pending entries are excluded; reading
    /// this snapshot neither removes entries nor proves presentation.
    pub fn visible_entries(&self) -> Vec<Rc<ToastEntry>> {
        self.queue
            .iter()
            .filter(|e| matches!(e.dismiss_state.get(), DismissState::Visible | DismissState::Exiting))
            .cloned()
            .rev() // newest first
            .take(MAX_VISIBLE)
            .collect()
    }

    /// Allocates a newest-first snapshot of at most five active entries.
    ///
    /// Includes Pending, Visible and Exiting entries for layout measurement. The
    /// returned [`Rc`] values share each entry independently of queue membership.
    pub fn active_entries(&self) -> Vec<Rc<ToastEntry>> {
        self.queue
            .iter()
            .filter(|e| matches!(e.dismiss_state.get(), DismissState::Pending | DismissState::Visible | DismissState::Exiting))
            .cloned()
            .rev() // newest first
            .take(MAX_VISIBLE)
            .collect()
    }

    /// Clones the first retained queue entry with this manager-local ID.
    ///
    /// Every lifecycle state is eligible, including Dismissed members awaiting flush.
    /// Returns `None` after the matching member has left the queue.
    pub fn entry_by_id(&self, id: ToastId) -> Option<Rc<ToastEntry>> {
        self.queue.iter().find(|e| e.id == id).cloned()
    }

    /// Advances retained entry cells using the caller's millisecond time values.
    ///
    /// Initializing a missing show time also makes a Pending entry Visible. For
    /// positive-duration Visible entries, a paused sample adds `pause_delta_ms` with
    /// saturation; timer expiry uses saturating elapsed time minus accumulated pause.
    /// Exiting entries receive a missing exit start and become Dismissed after
    /// `exit_duration_ms`. Zero duration disables timer expiry.
    ///
    /// Reads no clock, schedules no frame and does not structurally remove members.
    pub fn advance_lifecycle(&self, now_ms: u64, paused: bool, pause_delta_ms: u64, exit_duration_ms: u64) {
        for entry in &self.queue {
            let state = entry.dismiss_state.get();
            if state == DismissState::Dismissed {
                continue;
            }

            // The first sample establishes show time before timer accounting.
            if entry.show_at_ms.get().is_none() {
                entry.show_at_ms.set(Some(now_ms));
                if state == DismissState::Pending {
                    entry.dismiss_state.set(DismissState::Visible);
                }
            }

            let show_at = entry.show_at_ms.get().unwrap_or(now_ms);
            let current_state = entry.dismiss_state.get();

            // Only positive-duration Visible entries accrue pauses or expire.
            if current_state == DismissState::Visible && entry.duration_ms > 0 {
                if paused {
                    entry.paused_ms.set(entry.paused_ms.get().saturating_add(pause_delta_ms));
                }

                let effective_elapsed = now_ms.saturating_sub(show_at).saturating_sub(entry.paused_ms.get());

                if effective_elapsed >= entry.duration_ms {
                    entry.dismiss_state.set(DismissState::Exiting);
                }
            }

            let current_state = entry.dismiss_state.get();

            // Start an exiting member's clock when it has no exit timestamp.
            if current_state == DismissState::Exiting && entry.exit_start_ms.get().is_none() {
                entry.exit_start_ms.set(Some(now_ms));
            }

            // Finish exit only after the supplied duration has elapsed.
            if current_state == DismissState::Exiting {
                if let Some(exit_start) = entry.exit_start_ms.get() {
                    if now_ms.saturating_sub(exit_start) >= exit_duration_ms {
                        entry.dismiss_state.set(DismissState::Dismissed);
                    }
                }
            }
        }
    }

    /// Copies stored counters and current queue-state counts.
    ///
    /// Active counts Pending/Visible/Exiting members; `render_tracked` caps that count
    /// at five. Neither count reports actual painting or presentation.
    pub fn stats(&self) -> ToastStats {
        let mut stats = ToastStats {
            total_pushed: self.total_pushed,
            next_id: self.next_id,
            queue_len: self.queue.len(),
            capacity_evictions: self.capacity_evictions,
            flushed_dismissed: self.flushed_dismissed,
            ..ToastStats::default()
        };

        for entry in &self.queue {
            match entry.dismiss_state.get() {
                DismissState::Pending => stats.pending += 1,
                DismissState::Visible => stats.visible += 1,
                DismissState::Exiting => stats.exiting += 1,
                DismissState::Dismissed => stats.dismissed += 1,
            }
        }

        stats.active = stats.pending + stats.visible + stats.exiting;
        stats.render_tracked = stats.active.min(MAX_VISIBLE);

        stats
    }
}
