// =============================================================================
// TreeView — Second TabularSubstrate Consumer (Skeleton)
// =============================================================================
//
// TreeView is the second consumer of TabularSubstrate, validating that the
// substrate and data contracts are truly consumer-agnostic.
//
// STATUS: SKELETON ONLY
//
// This module currently provides:
// - Generic over DataSource trait
// - Owns DataAdapter<S>
// - Fetches and caches RowIds
//
// This module does NOT yet provide:
// - Rendering or layout
// - Tree expansion or hierarchy
// - Node hosting (TreeView will NOT reuse ListView's RowHost/CellHost)
// - Selection or focus
// - Any behavior whatsoever
//
// =============================================================================

mod tree_view;

pub use tree_view::TreeView;
