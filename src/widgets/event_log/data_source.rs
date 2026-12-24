//! Entry storage, explicit invalidations and shared ListView adaptation.
//!
//! The source owns an unbounded Vec and one pending event queue. Each shared
//! wrapper owns a cached row-order copy, not a separate event subscription.

use std::sync::Arc;

use crate::widgets::tabular_view::{
    column::ColumnId,
    data_adapter::{CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, UniverseMode, ValueState},
    row::RowId,
};

use super::types::{EventLogEntry, EventLogLevel};

/// Column role within EventLogDataSource.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ColumnRole {
    Severity,
    Timestamp,
    Source,
    Message,
}

/// Shared epoch-millisecond to owned-string callback used for display and structured copy.
///
/// The Arc-held callback is `Send + Sync`; callback cost and side effects remain
/// caller-owned. This alias does not make the Rc/RefCell-backed data source
/// thread-safe. [`super::default_timestamp_formatter`] supplies the default.
pub type TimestampFormatter = Arc<dyn Fn(i64) -> String + Send + Sync>;

/// Creates the default UTC time-of-day formatter, `HH:MM:SS.mmm`.
///
/// Uses Euclidean epoch-millisecond arithmetic modulo 24 hours, including negative
/// timestamps. Reads no clock or local timezone and omits the calendar date.
pub fn default_timestamp_formatter() -> TimestampFormatter {
    Arc::new(|ts_ms: i64| {
        let total_seconds = ts_ms.div_euclid(1000);
        let ms = ts_ms.rem_euclid(1000) as u32;
        let seconds = total_seconds.rem_euclid(60) as u32;
        let minutes = total_seconds.div_euclid(60).rem_euclid(60) as u32;
        let hours = total_seconds.div_euclid(3600).rem_euclid(24) as u32;
        format!("{:02}:{:02}:{:02}.{:03}", hours, minutes, seconds, ms)
    })
}

/// Unbounded owned entries adapted to the tabular [`DataSource`] interface.
///
/// Each push generates a separate RowId and queues a RowsAdded invalidation.
/// Entries, insertion order and row lookup stay parallel; caller entry IDs are not
/// validated. EventLog wires the private column-role mapping during construction.
/// A standalone new source has no mapped cell columns until that wiring occurs.
///
/// The source has one pending invalidation vector. Mutation does not mount, wake
/// or directly invalidate a widget tree; a consumer drains those explicit events.
pub struct EventLogDataSource {
    // Entry storage and generated row identity remain parallel.
    entries:   Vec<EventLogEntry>,
    row_ids:   Vec<RowId>,
    row_index: std::collections::HashMap<RowId, usize>,

    // EventLog wires these roles after constructing its real columns.
    severity_column:  Option<ColumnId>,
    timestamp_column: Option<ColumnId>,
    source_column:    Option<ColumnId>,
    message_column:   Option<ColumnId>,

    // One formatter and one consuming invalidation queue are shared by all wrappers.
    timestamp_formatter: TimestampFormatter,
    pending_events:      Vec<DataInvalidationEvent>,
}

impl EventLogDataSource {
    /// Creates empty unbounded storage, no mapped columns and the default UTC formatter.
    pub fn new() -> Self {
        Self {
            entries:             Vec::new(),
            row_ids:             Vec::new(),
            row_index:           std::collections::HashMap::new(),
            severity_column:     None,
            timestamp_column:    None,
            source_column:       None,
            message_column:      None,
            timestamp_formatter: default_timestamp_formatter(),
            pending_events:      Vec::new(),
        }
    }

    /// Stores a shared formatter for timestamp cells and structured copy.
    ///
    /// Does not reformat cached consumer data or enqueue an invalidation by itself.
    pub fn with_timestamp_formatter(mut self, fmt: TimestampFormatter) -> Self {
        self.timestamp_formatter = fmt;
        self
    }

    /// Called by EventLog after creating columns to register the mapping.
    pub(crate) fn set_columns(&mut self, severity: ColumnId, timestamp: ColumnId, source: ColumnId, message: ColumnId) {
        self.severity_column = Some(severity);
        self.timestamp_column = Some(timestamp);
        self.source_column = Some(source);
        self.message_column = Some(message);
    }

    /// Appends an owned entry with a newly generated tabular RowId and queues RowsAdded.
    ///
    /// Duplicate caller entry IDs are accepted. Storage is unbounded, and this method
    /// does not mount, wake or directly invalidate a tree.
    pub fn push(&mut self, entry: EventLogEntry) {
        let row_id = RowId::new();
        let idx = self.entries.len();

        self.entries.push(entry);
        self.row_ids.push(row_id);
        self.row_index.insert(row_id, idx);
        self.pending_events.push(DataInvalidationEvent::RowsAdded { rows: vec![row_id] });
    }

    /// Clears entries, row order and row lookup, then queues BaseOrderReplaced.
    ///
    /// Earlier pending events are retained ahead of that replacement event; the
    /// formatter and column-role mapping remain unchanged.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.row_ids.clear();
        self.row_index.clear();

        // Retain earlier pending events before appending the order replacement.
        self.pending_events.push(DataInvalidationEvent::BaseOrderReplaced);
    }

    /// Borrows an entry by its generated tabular `row_id`, returning `None` when absent.
    ///
    /// The key is a RowId, not the entry's caller-visible EventLogEntryId.
    pub fn get(&self, row_id: RowId) -> Option<&EventLogEntry> {
        self.row_index.get(&row_id).and_then(|&i| self.entries.get(i))
    }

    /// Borrows the shared callback used for timestamp cells and structured copy.
    pub fn timestamp_formatter(&self) -> &TimestampFormatter {
        &self.timestamp_formatter
    }

    /// Determine which column role a `ColumnId` corresponds to.
    fn column_role(&self, column: ColumnId) -> Option<ColumnRole> {
        if Some(column) == self.severity_column {
            Some(ColumnRole::Severity)
        } else if Some(column) == self.timestamp_column {
            Some(ColumnRole::Timestamp)
        } else if Some(column) == self.source_column {
            Some(ColumnRole::Source)
        } else if Some(column) == self.message_column {
            Some(ColumnRole::Message)
        } else {
            None
        }
    }
}

impl Default for EventLogDataSource {
    /// Creates the same empty, default-formatted source as [`Self::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl DataSource for EventLogDataSource {
    /// Borrows generated row IDs in source insertion order.
    fn row_ids(&self) -> &[RowId] {
        &self.row_ids
    }

    /// Reports the exact current number of generated rows.
    fn extent(&self) -> Extent {
        Extent::Exact(self.row_ids.len())
    }

    /// Reports the live universe mode for this mutable source.
    fn mode(&self) -> UniverseMode {
        UniverseMode::Live
    }

    /// Returns an owned string for a mapped column of an existing row.
    ///
    /// Severity uses its tag, time invokes the configured formatter, and source/message
    /// clone their stored strings. Missing rows, entries or unmapped columns return
    /// `ValueState::Missing`.
    fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue> {
        // Cell qualification requires an existing generated row identity.
        let Some(&idx) = self.row_index.get(&row) else {
            return ValueState::Missing;
        };

        // Cell qualification also requires the mapped entry to remain available.
        let Some(entry) = self.entries.get(idx) else {
            return ValueState::Missing;
        };

        match self.column_role(column) {
            Some(ColumnRole::Severity) => ValueState::Ready(CellValue::String(entry.level.tag().to_string())),
            Some(ColumnRole::Timestamp) => ValueState::Ready(CellValue::String((self.timestamp_formatter)(entry.timestamp_ms))),
            Some(ColumnRole::Source) => ValueState::Ready(CellValue::String(entry.source.clone())),
            Some(ColumnRole::Message) => ValueState::Ready(CellValue::String(entry.message.clone())),
            None => ValueState::Missing,
        }
    }

    /// Returns default cell capabilities for every supplied row/column pair.
    fn capabilities(&self, _row: RowId, _column: ColumnId) -> CellCapabilities {
        CellCapabilities::default()
    }

    /// Moves out the single pending invalidation vector, leaving it empty.
    ///
    /// Events are consumed rather than copied or independently broadcast to wrappers.
    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        std::mem::take(&mut self.pending_events)
    }
}

/// Read-only severity query by generated tabular row ID.
pub trait SeverityLookup {
    /// Returns the row's current severity, or `None` when no entry is available.
    fn level_for_row(&self, row_id: RowId) -> Option<EventLogLevel>;
}

impl SeverityLookup for EventLogDataSource {
    /// Looks up the current entry by generated RowId and copies its severity.
    fn level_for_row(&self, row_id: RowId) -> Option<EventLogLevel> {
        self.get(row_id).map(|e| e.level)
    }
}

// Shared ownership lets the facade/painter retain source access after ListView transfer.
// Each adapter still owns its own row-order cache and consumes the common event queue.

use std::{cell::RefCell, rc::Rc};

/// Rc/RefCell-backed adapter with its own cached copy of source row IDs.
///
/// Construction copies current IDs. [`row_ids`](DataSource::row_ids) borrows that
/// cache while extent, cells and capabilities read current inner data. Draining
/// consumes the inner source's shared events and refreshes only this wrapper's
/// cache; it is not an independent subscription or atomic source snapshot.
/// Conflicting caller-held RefCell borrows can panic under ordinary borrowing rules.
pub struct SharedEventLogSource {
    /// Shared mutable source read by the adapter, facade and severity painter.
    ///
    /// Caller access obeys ordinary RefCell borrowing and explicit invalidation rules.
    pub inner: Rc<RefCell<EventLogDataSource>>,

    cached_row_ids: Vec<RowId>,
}

impl SharedEventLogSource {
    /// Stores `inner` and copies its current row IDs into this wrapper's cache.
    ///
    /// Does not establish a separate invalidation queue. Its row-ID cache remains at
    /// this construction snapshot until this wrapper drains events; extent and cell
    /// queries continue reading current inner data.
    pub fn new(inner: Rc<RefCell<EventLogDataSource>>) -> Self {
        let cached_row_ids = inner.borrow().row_ids().to_vec();
        Self { inner, cached_row_ids }
    }
}

impl DataSource for SharedEventLogSource {
    /// Borrows this wrapper's cached row IDs, refreshed at construction and event drain.
    fn row_ids(&self) -> &[RowId] {
        &self.cached_row_ids
    }

    /// Reads the inner source's current extent, which can differ from the cached row IDs.
    fn extent(&self) -> Extent {
        self.inner.borrow().extent()
    }

    /// Forwards the inner source's current universe mode.
    fn mode(&self) -> UniverseMode {
        self.inner.borrow().mode()
    }

    /// Reads the current inner source through a temporary immutable borrow.
    fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue> {
        self.inner.borrow().read_cell(row, column)
    }

    /// Forwards cell capability lookup to the current inner source.
    fn capabilities(&self, row: RowId, column: ColumnId) -> CellCapabilities {
        self.inner.borrow().capabilities(row, column)
    }

    /// Consumes the inner source's pending events and then refreshes this wrapper's row cache.
    ///
    /// Other wrappers receive neither a private event copy nor an automatic cache refresh.
    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        let events = self.inner.borrow_mut().drain_invalidation_events();
        self.cached_row_ids = self.inner.borrow().row_ids().to_vec();
        events
    }
}
