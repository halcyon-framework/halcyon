//! Retained ListView composite and its existing cell/row support.
//!
//! [`ListView`] is the application-facing facade for column configuration,
//! provider-backed row presentation, selection, focus and explicit activation.
//! It shares its core with [`ListViewBody`] and [`ListViewFooter`]; a ScrollArea
//! owns body scrolling while the header and footer remain fixed.
//!
//! The closed-composite and extension boundaries are described by HAL-192 and
//! HAL-193; HAL-347 covers row-focus/context observation, HAL-348 the optional
//! header and HAL-353 provider-owned sorting. These roles keep data ordering
//! separate from widget geometry and input interpretation.
//!
//! Configure an unassembled list and pass it to
//! [`list_view`](crate::core::composition::list_view) for ordinary mounting.
//! Direct part construction remains available for existing composition paths.
//! Setters do not implicitly schedule tree work, and consumer callbacks queue
//! application effects for a lawful deferred boundary.

mod actions;
mod body;
mod cell_host;
pub mod cell_painter;
mod column_config_overlay;
mod core;
mod footer;
mod list_view;
mod row_host;

pub use actions::ListViewAction;
pub use body::ListViewBody;
pub use cell_host::{CellHost, CellKey, CellWidgetState};
pub use cell_painter::{CellPainter, DefaultCellPainter};
pub use core::{ListViewCore, ResizeState, RowId};
pub use footer::ListViewFooter;
pub use list_view::ListView;
#[cfg(test)]
pub(crate) use list_view::{ListViewColumnProbeEntry, ListViewRealizedCellProbeEntry, ListViewStructuralProbeEntry};
pub use row_host::{DirtyFlags, DirtyOutcome, RowHost, RowWidgetState, UpdatePhase};
