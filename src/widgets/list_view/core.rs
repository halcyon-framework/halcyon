// =============================================================================
// ListViewCore: Shared state between ListView and ListViewBody
// =============================================================================
//
// This struct holds state that both ListView (header/footer) and ListViewBody
// (rows inside ScrollArea) need access to.
//
// Shared via Rc<RefCell<ListViewCore<S>>>.
// =============================================================================

use std::collections::HashMap;

use crate::widgets::tabular_view::TabularSubstrate;
use crate::widgets::tabular_view::column::{Column, ColumnId};
use crate::widgets::tabular_view::data_adapter::{DataAdapter, DataSource};

/// Core state shared between ListView and ListViewBody.
pub struct ListViewCore<S: DataSource> {
    /// Embedded TabularSubstrate (selection/focus/navigation authority).
    pub substrate: TabularSubstrate,

    /// Data adapter (RFC-HAL-188 integration seam).
    pub adapter: DataAdapter<S>,

    /// Column titles (presentation layer, keyed by ColumnId).
    pub column_titles: HashMap<ColumnId, String>,

    /// Item height (uniform for this implementation).
    pub item_height: f32,
}

impl<S: DataSource> ListViewCore<S> {
    pub fn new(source: S) -> Self {
        let mut adapter = DataAdapter::new(source);

        // Fetch initial RowIds from data source.
        let row_ids = adapter.fetch_row_ids().to_vec();

        // Create substrate WITHOUT columns - consumer must configure via add_column().
        let mut substrate = TabularSubstrate::new();

        // Set fixed row height BEFORE adding rows.
        let item_height = 24.0;
        substrate.set_fixed_row_height(item_height);

        // Populate substrate row model from data source.
        for &row_id in &row_ids {
            substrate.add_row_with_height(row_id, item_height);
        }

        // Set identity ordering (data source owns order).
        substrate.set_sorted_indices((0..row_ids.len()).collect());

        Self {
            substrate,
            adapter,
            column_titles: HashMap::new(),
            item_height,
        }
    }

    /// Add a column and return its ID.
    pub fn add_column(&mut self, title: &str, width: f32) -> ColumnId {
        let column = Column::new(width);
        let column_id = column.id;
        self.substrate.add_column(column);
        self.column_titles.insert(column_id, title.to_string());
        column_id
    }

    /// Get total row count.
    pub fn row_count(&self) -> usize {
        self.substrate.row_model().len()
    }
}
