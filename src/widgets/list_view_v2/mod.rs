// =============================================================================
// RFC-HAL-187/188: ListView v2 — Pure TabularSubstrate Consumer
// =============================================================================
//
// ListView v2 is the first real consumer of TabularSubstrate. It demonstrates
// that a list view can exist WITHOUT owning any semantics.
//
// ## What ListView v2 OWNS
//
// - A TabularSubstrate instance (for column geometry, focus, selection, navigation)
// - Row widget hosting (creation/rebind keyed by RowId)
// - Viewport wiring to substrate
//
// ## What ListView v2 does NOT OWN (RFC-HAL-187/188 contracts)
//
// - Row identity (owned by data layer via RowId)
// - Row order (owned by data layer, projected through adapter)
// - Selection (owned by TabularSubstrate)
// - Focus (owned by TabularSubstrate)
// - Navigation (owned by TabularSubstrate)
// - Data (owned by DataSource via adapter)
// - Permissions (owned by data layer via CellCapabilities)
//
// ## Forbidden Patterns (RFC-HAL-187 Laws)
//
// - INV-ROW-BASE-REPLACE: No index-based row identity across epochs
// - INV-ROW-INDEX-EPHEMERAL: No persisted RowId↔index mappings
// - No `selected_index()`, `row_at_index()`, `scroll_to_index()` helpers
// - No caching of "visible rows" across frames
// - No assumption of contiguous, finite, or in-memory data
//
// =============================================================================

mod list_view;
mod row_host;

pub use list_view::ListView;
pub use row_host::RowHost;
