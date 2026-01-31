//! TreeView skeleton — second TabularSubstrate consumer.
//!
//! This is a minimal skeleton proving that:
//! 1. A new consumer can use DataSource + DataAdapter without touching ListView.
//! 2. The frozen contracts are sufficient for a second consumer.
//! 3. TreeView owns its own adapter instance (no shared state with ListView).

use crate::widgets::tabular_view::data_adapter::{DataAdapter, DataSource};
use crate::widgets::tabular_view::row::RowId;

/// TreeView skeleton.
///
/// STATUS: SKELETON ONLY — no features, no behavior.
///
/// Generic over `S: DataSource`, proving the contract is consumer-agnostic.
pub struct TreeView<S: DataSource> {
    /// Data adapter (owned, not shared with ListView).
    adapter: DataAdapter<S>,

    /// Cached RowIds from last fetch.
    /// TreeView will eventually interpret these as root nodes.
    cached_row_ids: Vec<RowId>,
}

impl<S: DataSource> TreeView<S> {
    /// Create a new TreeView with the given data source.
    ///
    /// Immediately fetches RowIds to validate the data layer is wired.
    pub fn new(source: S) -> Self {
        let mut adapter = DataAdapter::new(source);
        let row_ids = adapter.fetch_row_ids().to_vec();

        Self {
            adapter,
            cached_row_ids: row_ids,
        }
    }

    /// Get the number of root-level rows.
    ///
    /// In the future, this will be the number of root nodes.
    /// For now, it's just the total row count from the data source.
    pub fn row_count(&self) -> usize {
        self.cached_row_ids.len()
    }

    /// Get immutable access to the adapter.
    pub fn adapter(&self) -> &DataAdapter<S> {
        &self.adapter
    }

    /// Get the cached RowIds.
    pub fn cached_row_ids(&self) -> &[RowId] {
        &self.cached_row_ids
    }
}
