// =============================================================================
// SPEC-HAL-187/188/189: ListView — Pure TabularSubstrate Consumer
// =============================================================================
//
// STRUCTURALLY COMPLETE — NO NEW FEATURES
//
// ListView is the gold reference consumer of TabularSubstrate. It demonstrates
// that a list view can exist WITHOUT owning any semantics. This implementation
// is frozen; only bug fixes are permitted. New features must be added to new
// consumers (TreeView, Grid, etc.) that layer on top of the same substrate.
//
// ## What ListView OWNS
//
// - A TabularSubstrate instance (for column geometry, focus, selection, navigation)
// - Row widget hosting (creation/rebind keyed by RowId)
// - Cell widget hosting (creation/rebind keyed by (RowId, ColumnId))
// - Viewport wiring to substrate
//
// ## What ListView does NOT OWN (SPEC-HAL-187/188 contracts)
//
// - Row identity (owned by data layer via RowId)
// - Row order (owned by data layer, projected through adapter)
// - Selection (owned by TabularSubstrate)
// - Focus (owned by TabularSubstrate)
// - Navigation (owned by TabularSubstrate)
// - Data (owned by DataSource via adapter)
// - Permissions (owned by data layer via CellCapabilities)
//
// ## Forbidden Patterns (SPEC-HAL-187/189 Laws)
//
// - INV-ROW-BASE-REPLACE: No index-based row identity across epochs
// - INV-ROW-INDEX-EPHEMERAL: No persisted RowId↔index mappings
// - INV-189-RECREATION: No widget recreation outside identity death
// - INV-189-FORBIDDEN: No recreation on scroll, reorder, visibility, value/policy change
// - No `selected_index()`, `row_at_index()`, `scroll_to_index()` helpers
// - No caching of "visible rows" across frames
// - No assumption of contiguous, finite, or in-memory data
//
// =============================================================================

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
pub use row_host::{DirtyFlags, DirtyOutcome, RowHost, RowWidgetState, UpdatePhase};
