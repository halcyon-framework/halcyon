//! Structured event entries presented through the existing ListView family.
//!
//! [`EventLog`] configures real ListView columns, a shared [`EventLogDataSource`],
//! severity painting and a selectable TextBlock detail factory. SPEC-HAL-313's
//! generic expansion owner retains row membership, intent and child lifecycle;
//! SPEC-HAL-312 supplies the structured-log design context.
//!
//! Caller [`EventLogEntryId`] values and generated tabular row IDs are distinct.
//! Source changes queue explicit invalidations; shared adapters refresh their own
//! cached row order when draining that common queue. [`EventLog::format_rows_for_copy`]
//! formats selected rows in source insertion order without writing the clipboard.

mod data_source;
mod event_log;
mod severity_painter;
mod types;

pub use data_source::{EventLogDataSource, SeverityLookup, SharedEventLogSource, TimestampFormatter, default_timestamp_formatter};
pub use event_log::{EventLog, EventLogConfig, EventLogPolicy};
pub use severity_painter::EventLogCellPainter;
pub use types::{EventLogEntry, EventLogEntryId, EventLogLevel};
