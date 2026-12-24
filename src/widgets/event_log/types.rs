//! Owned structured entry values and the process-local entry-ID allocator.
//!
//! These values carry caller metadata. DataSource row identity and generic
//! expansion ownership remain separate from this model.

use std::sync::atomic::{AtomicU64, Ordering};

/// Public numeric entry identifier, distinct from a tabular row ID.
///
/// [`Self::new`] uses a process-local atomic counter. The tuple value remains
/// caller-constructible and unchecked; the data source does not reject duplicate
/// entry IDs or use them as its generated RowIds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EventLogEntryId(
    /// Caller-visible numeric value; construction does not validate uniqueness.
    pub u64,
);

impl EventLogEntryId {
    /// Fetches the next value from a process-local relaxed atomic counter starting at 1.
    ///
    /// Does not coordinate with caller-supplied values or the data source's RowId allocator.
    pub fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        EventLogEntryId(COUNTER.fetch_add(1, Ordering::Relaxed))
    }
}

/// Severity value ordered Trace < Debug < Info < Warning < Error < Critical.
///
/// [`Self::tag`] supplies the exact four-character text label; the cell painter
/// resolves this value through its fixed severity palette and indicator sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EventLogLevel {
    /// Lowest severity; tag `TRCE`.
    Trace,

    /// Debug severity; tag `DBUG`.
    Debug,

    /// Information severity; tag `INFO`.
    Info,

    /// Warning severity; tag `WARN`.
    Warning,

    /// Error severity; tag `ERR `, including its trailing space.
    Error,

    /// Highest severity; tag `CRIT`.
    Critical,
}

impl EventLogLevel {
    /// Returns exactly `TRCE`, `DBUG`, `INFO`, `WARN`, `ERR ` or `CRIT`.
    ///
    /// Each tag is four characters; Error includes a trailing space.
    pub fn tag(self) -> &'static str {
        match self {
            EventLogLevel::Trace => "TRCE",
            EventLogLevel::Debug => "DBUG",
            EventLogLevel::Info => "INFO",
            EventLogLevel::Warning => "WARN",
            EventLogLevel::Error => "ERR ",
            EventLogLevel::Critical => "CRIT",
        }
    }
}

/// Owned structured log entry consumed by [`super::EventLogDataSource`].
///
/// The entry ID is caller data, not the source's row identity. Detail text feeds
/// the mounted expansion child; category and acknowledgement are stored metadata
/// without built-in filters or acknowledgement actions.
#[derive(Debug, Clone)]
pub struct EventLogEntry {
    /// Caller-visible entry identifier; duplicates are not rejected by the source.
    pub id: EventLogEntryId,

    /// Severity used for the text tag and fixed painter lookup.
    pub level: EventLogLevel,

    /// Caller-supplied epoch milliseconds passed to the configured timestamp formatter.
    pub timestamp_ms: i64,

    /// Owned source label; included in structured copy even when its column is hidden.
    pub source: String,

    /// Owned primary message and fallback expansion text when `detail` is `None`.
    pub message: String,

    /// Optional expansion text; `Some` is used even when empty, otherwise message is used.
    pub detail: Option<String>,

    /// Optional stored category metadata; does not install a filter.
    pub category: Option<String>,

    /// Stored acknowledgement metadata, initially false; does not install an acknowledgement UI.
    pub acknowledged: bool,
}

impl EventLogEntry {
    /// Owns the supplied values and allocates an entry ID with [`EventLogEntryId::new`].
    ///
    /// Starts with `detail = None`, `category = None` and `acknowledged = false`.
    pub fn new(level: EventLogLevel, timestamp_ms: i64, source: String, message: String) -> Self {
        Self {
            id: EventLogEntryId::new(),
            level,
            timestamp_ms,
            source,
            message,
            detail: None,
            category: None,
            acknowledged: false,
        }
    }

    /// Stores `detail` for the real expansion TextBlock; leaves all other entry values unchanged.
    pub fn with_detail(mut self, detail: String) -> Self {
        self.detail = Some(detail);
        self
    }

    /// Stores category metadata without adding filter behavior.
    pub fn with_category(mut self, category: String) -> Self {
        self.category = Some(category);
        self
    }
}
