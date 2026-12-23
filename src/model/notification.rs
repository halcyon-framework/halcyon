//! Persistent in-process notification data and storage under HAL270.
//!
//! [`NotificationManager`] retains entries until explicit removal, clearing or
//! capacity eviction. Callers supply all data and timestamps. Storage follows
//! insertion order and is independent of the ephemeral toast queue: pushing a
//! notification neither shows a toast nor starts an expiry clock.

use crate::core::series::Series;

/// Numeric key interpreted within the manager that assigned it.
///
/// Each manager starts its own counter at zero; this is not a process-global or
/// opaque identity. Raw values may be constructed without registering an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NotificationId(
    /// Raw manager-local counter value; pair it with the issuing manager when removing an entry.
    pub u64,
);

/// Semantic severity stored with a notification.
/// The ordinary log widget maps these levels to its fixed glyphs and colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationLevel {
    /// Informational entry, shown with the log's hollow-circle indicator.
    Info,

    /// Warning entry, shown with the log's triangle indicator.
    Warning,

    /// Error entry, shown with the log's filled-circle indicator.
    Error,
}

/// Passive action metadata retained with an entry.
/// The current log widget neither displays nor invokes it; callers own any
/// action UI and dispatch they choose to provide.
#[derive(Debug, Clone)]
pub struct NotificationAction {
    /// Caller-provided action caption; this value registers no callback.
    pub label: String,
}

/// Owned notification data, exposed by the manager through shared iterator references.
///
/// Fields and standalone instances remain public. Constructing an instance does
/// not insert it into a manager. The ordinary log displays severity and message;
/// title, timestamp and action remain stored metadata.
#[derive(Debug, Clone)]
pub struct NotificationEntry {
    /// Key assigned by the storing manager's local counter.
    pub id: NotificationId,

    /// Semantic severity used by the ordinary log's indicator.
    pub level: NotificationLevel,

    /// Optional caller-supplied heading retained with the entry.
    pub title: Option<String>,

    /// Owned message displayed by the ordinary log.
    pub message: String,

    /// Caller-supplied milliseconds; the manager reads no clock and does not validate or sort by this value.
    pub timestamp_ms: u64,

    /// Optional passive action description, without an installed callback.
    pub action: Option<NotificationAction>,
}

/// ID-only result of pushing an entry.
///
/// Cloning copies the key. A handle retains neither an entry nor a manager and
/// does not observe eviction or removal; its presence is not proof of a live entry.
#[derive(Clone)]
pub struct NotificationHandle {
    /// Key to use with the issuing manager's remove operation.
    pub id: NotificationId,
}

/// Default maximum entry count used by [`NotificationManager::new`] and Default.
pub const DEFAULT_CAPACITY: usize = 256;

/// Fixed-capacity, newest-first in-process notification log backed by Series.
///
/// Each instance starts its own ID counter at zero. Removal and clearing retain
/// that counter's progress. Entries have no automatic expiry, persistence across
/// process restarts or automatic mirroring into the toast queue. Capacity is an
/// entry count, not a byte or memory bound.
pub struct NotificationManager {
    /// Owned ring whose iterator exposes the most recently pushed entry first.
    log: Series<NotificationEntry>,

    /// Next manager-local key; incremented with ordinary u64 arithmetic, without exhaustion recovery.
    next_id: u64,
}

impl NotificationManager {
    /// Creates an empty log with [`DEFAULT_CAPACITY`] entries of capacity and the next ID at zero.
    pub fn new() -> Self {
        Self::with_capacity(DEFAULT_CAPACITY)
    }

    /// Creates an empty log with the requested raw entry capacity and the next ID at zero.
    ///
    /// Capacity is not validated here. Zero constructs successfully, but its first
    /// push panics in the underlying ring's modulo arithmetic; use a positive value
    /// for a usable log.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            log:     Series::new(capacity),
            next_id: 0,
        }
    }

    /// Assigns a local ID, stores the owned data and returns an ID-only handle.
    ///
    /// At positive capacity, a full log silently evicts its oldest entry. The
    /// timestamp is stored as supplied, without a clock read or validation;
    /// iteration follows push order rather than timestamp order. Optional title
    /// and action data do not install UI or callbacks.
    ///
    /// # Panics
    ///
    /// Panics at zero capacity. The ID counter uses ordinary u64 addition:
    /// exhaustion follows the active overflow-checking policy, without a typed
    /// refusal or recovery path.
    pub fn push(
        &mut self,
        level: NotificationLevel,
        message: impl Into<String>,
        title: Option<impl Into<String>>,
        action: Option<NotificationAction>,
        timestamp_ms: u64,
    ) -> NotificationHandle {
        let id = NotificationId(self.next_id);
        self.next_id += 1;

        let entry = NotificationEntry {
            id,
            level,
            title: title.map(|t| t.into()),
            message: message.into(),
            timestamp_ms,
            action,
        };

        self.log.push(entry);
        NotificationHandle { id }
    }

    /// Removes entries matching the supplied manager-local key.
    ///
    /// Clones the survivors and rebuilds the ring even if the key is absent.
    /// An absent key leaves logical contents unchanged but still performs this rebuild.
    /// Retained insertion order, capacity and next-ID progress are preserved.
    pub fn remove(&mut self, id: NotificationId) {
        // Clone survivors before replacing the ring, including when no ID matches.
        let mut retained: Vec<NotificationEntry> = self.log.iter().filter(|e| e.id != id).cloned().collect();

        // Series iterates newest-first; rebuild from oldest-first to retain insertion order.
        retained.reverse();
        let cap = self.log.capacity();
        self.log = Series::new(cap);

        for entry in retained {
            self.log.push(entry);
        }
    }

    /// Recreates empty storage with the same capacity, retaining the next-ID counter.
    pub fn clear(&mut self) {
        self.log = Series::new(self.log.capacity());
    }

    /// Borrows stored entries newest-push-first, without sorting by timestamps or changing the log.
    pub fn iter(&self) -> impl Iterator<Item = &NotificationEntry> {
        self.log.iter()
    }

    /// Returns the number of entries currently retained, not the number ever assigned an ID.
    pub fn len(&self) -> usize {
        self.log.len()
    }

    /// Reports whether the log currently retains no entries.
    pub fn is_empty(&self) -> bool {
        self.log.is_empty()
    }

    /// Returns the configured raw maximum entry count, including zero when constructed that way.
    pub fn capacity(&self) -> usize {
        self.log.capacity()
    }
}

impl Default for NotificationManager {
    /// Creates an independent empty log at the default capacity of 256, with its local counter at zero.
    fn default() -> Self {
        Self::new()
    }
}
