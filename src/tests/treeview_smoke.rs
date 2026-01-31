//! TreeView smoke test
//!
//! Validates that TreeView is a valid second TabularSubstrate consumer.
//! This single test proves the substrate and data contracts are consumer-agnostic.

#![cfg(test)]

use crate::widgets::tabular_view::column::ColumnId;
use crate::widgets::tabular_view::data_adapter::{
    CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, UniverseMode,
    ValueState,
};
use crate::widgets::tabular_view::row::RowId;
use crate::widgets::tree_view::TreeView;

// =============================================================================
// Test DataSource (Minimal Implementation)
// =============================================================================

/// Minimal DataSource for TreeView smoke test.
struct TreeTestSource {
    rows: Vec<RowId>,
}

impl TreeTestSource {
    fn with_rows(n: usize) -> Self {
        Self {
            rows: (0..n).map(|_| RowId::new()).collect(),
        }
    }
}

impl DataSource for TreeTestSource {
    fn row_ids(&self) -> &[RowId] {
        &self.rows
    }

    fn extent(&self) -> Extent {
        Extent::Exact(self.rows.len())
    }

    fn mode(&self) -> UniverseMode {
        UniverseMode::Snapshot
    }

    fn read_cell(&self, _row: RowId, _column: ColumnId) -> ValueState<CellValue> {
        ValueState::Missing
    }

    fn capabilities(&self, _row: RowId, _column: ColumnId) -> CellCapabilities {
        CellCapabilities::default()
    }

    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        Vec::new()
    }
}

// =============================================================================
// Smoke Test
// =============================================================================

/// Test: TreeView can be constructed and reads row ids.
///
/// This single test validates that:
/// 1. TreeView compiles as a second TabularSubstrate consumer.
/// 2. TreeView uses DataSource + DataAdapter without modifying ListView.
/// 3. The frozen contracts are sufficient.
#[test]
fn test_treeview_construction_and_row_ids() {
    let source = TreeTestSource::with_rows(7);
    let tree_view = TreeView::new(source);

    // Verify row count.
    assert_eq!(tree_view.row_count(), 7);

    // Verify cached RowIds.
    assert_eq!(tree_view.cached_row_ids().len(), 7);

    // Verify adapter is accessible.
    assert_eq!(tree_view.adapter().extent(), Extent::Exact(7));
}
