// SPEC-HAL-269: Toast Notification System — Model Layer
//
// ToastManager is the sole owner of the toast queue (INV-TM-OWNER).
// All timing uses cx.frame_time_ms() (INV-ANIM-TIMER).
// Queue mutations only in Phase 2 (INV-DEFERRED-MUT).

use std::cell::Cell;
use std::rc::Rc;

// ============================================================================
// Types
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ToastId(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DismissState {
    Pending,
    Visible,
    Exiting,
    Dismissed,
}

pub struct ToastAction {
    pub label: String,
}

pub struct ToastEntry {
    pub id: ToastId,
    pub message: String,
    pub duration_ms: u64,
    pub action: Option<ToastAction>,
    pub show_at_ms: Cell<Option<u64>>,
    pub dismiss_state: Cell<DismissState>,
    pub exit_start_ms: Cell<Option<u64>>,
    pub paused_ms: Cell<u64>,
}

// ============================================================================
// ToastHandle
// ============================================================================

#[derive(Clone)]
pub struct ToastHandle {
    pub id: ToastId,
    inner: Rc<ToastEntry>,
}

impl ToastHandle {
    pub fn is_dismissed(&self) -> bool {
        self.inner.dismiss_state.get() == DismissState::Dismissed
    }

    pub fn dismiss(&self) {
        if self.inner.dismiss_state.get() == DismissState::Visible {
            self.inner.dismiss_state.set(DismissState::Exiting);
        }
    }
}

// ============================================================================
// ToastManager
// ============================================================================

const MAX_VISIBLE: usize = 5;

pub struct ToastManager {
    queue: Vec<Rc<ToastEntry>>,
    next_id: u64,
}

impl ToastManager {
    pub fn new() -> Self {
        Self {
            queue: Vec::new(),
            next_id: 0,
        }
    }

    /// Push a new toast. Enforces INV-TM-MAX: if 5 visible entries exist,
    /// transitions the oldest visible entry to Exiting before appending.
    pub fn push(
        &mut self,
        message: impl Into<String>,
        duration_ms: u64,
        action: Option<ToastAction>,
    ) -> ToastHandle {
        // INV-TM-MAX: evict oldest visible if at capacity
        let visible_count = self
            .queue
            .iter()
            .filter(|e| {
                matches!(
                    e.dismiss_state.get(),
                    DismissState::Pending | DismissState::Visible
                )
            })
            .count();
        if visible_count >= MAX_VISIBLE {
            // Find oldest visible entry and transition to Exiting
            if let Some(oldest) = self.queue.iter().find(|e| {
                matches!(
                    e.dismiss_state.get(),
                    DismissState::Pending | DismissState::Visible
                )
            }) {
                oldest.dismiss_state.set(DismissState::Exiting);
            }
        }

        let id = ToastId(self.next_id);
        self.next_id += 1;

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

        let handle = ToastHandle {
            id,
            inner: Rc::clone(&entry),
        };
        self.queue.push(entry);
        handle
    }

    pub fn dismiss(&mut self, id: ToastId) {
        for entry in &self.queue {
            if entry.id == id && entry.dismiss_state.get() == DismissState::Visible {
                entry.dismiss_state.set(DismissState::Exiting);
            }
        }
    }

    pub fn dismiss_all(&mut self) {
        for entry in &self.queue {
            if entry.dismiss_state.get() == DismissState::Visible {
                entry.dismiss_state.set(DismissState::Exiting);
            }
        }
    }

    /// Remove all Dismissed entries from the queue.
    /// MUST only be called during Phase 2 (Deferred Mutations).
    pub fn flush_dismissed(&mut self) {
        self.queue
            .retain(|e| e.dismiss_state.get() != DismissState::Dismissed);
    }

    /// True if any entry is Pending, Visible, or Exiting (drives needs_animation).
    pub fn has_active(&self) -> bool {
        self.queue
            .iter()
            .any(|e| e.dismiss_state.get() != DismissState::Dismissed)
    }

    /// Entries in render order: newest-first (LIFO visual, capped at 3 for paint).
    pub fn visible_entries(&self) -> Vec<Rc<ToastEntry>> {
        self.queue
            .iter()
            .filter(|e| {
                matches!(
                    e.dismiss_state.get(),
                    DismissState::Visible | DismissState::Exiting
                )
            })
            .cloned()
            .rev() // newest first
            .take(3)
            .collect()
    }

    /// All active entries (including Pending) for layout measurement.
    pub fn active_entries(&self) -> Vec<Rc<ToastEntry>> {
        self.queue
            .iter()
            .filter(|e| {
                matches!(
                    e.dismiss_state.get(),
                    DismissState::Pending | DismissState::Visible | DismissState::Exiting
                )
            })
            .cloned()
            .rev() // newest first
            .take(3)
            .collect()
    }

    /// Look up an entry by id.
    pub fn entry_by_id(&self, id: ToastId) -> Option<Rc<ToastEntry>> {
        self.queue.iter().find(|e| e.id == id).cloned()
    }
}
