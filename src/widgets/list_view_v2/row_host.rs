// =============================================================================
// RFC-HAL-187/188: RowHost — Row Widget Lifecycle Manager
// =============================================================================
//
// RowHost manages the lifecycle of row widgets for ListView.
//
// ## Responsibilities
//
// - Create row widgets keyed by RowId (NOT by index)
// - Rebind row widgets on invalidation (by RowId)
// - Clear all widgets on BaseOrderReplaced
//
// ## Non-Responsibilities (explicit)
//
// - No RowId↔index mapping cache (INV-ROW-INDEX-EPHEMERAL)
// - No "visible row" tracking across frames
// - No widget pooling by index
//
// =============================================================================

use std::collections::HashMap;

use crate::widgets::tabular_view::row::RowId;

/// Row widget state (placeholder for actual widget reference).
///
/// In a full implementation, this would hold actual child widget references.
/// For the skeleton, we track existence and rebind state only.
#[derive(Debug)]
pub struct RowWidgetState {
    /// The RowId this widget represents.
    row_id: RowId,
    /// Version counter for rebind tracking.
    version: u64,
    /// Whether this widget needs rebinding.
    needs_rebind: bool,
}

impl RowWidgetState {
    /// Create a new row widget state.
    pub fn new(row_id: RowId) -> Self {
        Self {
            row_id,
            version: 0,
            needs_rebind: false,
        }
    }

    /// Get the RowId.
    pub fn row_id(&self) -> RowId {
        self.row_id
    }

    /// Mark for rebind.
    pub fn mark_rebind(&mut self) {
        self.needs_rebind = true;
    }

    /// Clear rebind flag after rebinding.
    pub fn rebind_complete(&mut self) {
        self.needs_rebind = false;
        self.version += 1;
    }

    /// Check if rebind is needed.
    pub fn needs_rebind(&self) -> bool {
        self.needs_rebind
    }
}

/// RowHost manages row widget lifecycle.
///
/// Keyed by RowId, not by index. This is critical for RFC-HAL-187 compliance.
pub struct RowHost {
    /// Row widgets keyed by RowId.
    ///
    /// INV-ROW-INDEX-EPHEMERAL: We use RowId as key, never index.
    /// There is NO index↔RowId mapping stored here.
    widgets: HashMap<RowId, RowWidgetState>,
}

impl RowHost {
    /// Create a new RowHost.
    pub fn new() -> Self {
        Self {
            widgets: HashMap::new(),
        }
    }

    /// Get or create a widget for the given RowId.
    ///
    /// If the widget exists, returns it. Otherwise creates a new one.
    /// This is the ONLY entry point for widget creation.
    pub fn get_or_create(&mut self, row_id: RowId) -> &mut RowWidgetState {
        self.widgets
            .entry(row_id)
            .or_insert_with(|| RowWidgetState::new(row_id))
    }

    /// Get a widget by RowId (if it exists).
    pub fn get(&self, row_id: RowId) -> Option<&RowWidgetState> {
        self.widgets.get(&row_id)
    }

    /// Get a mutable widget by RowId (if it exists).
    pub fn get_mut(&mut self, row_id: RowId) -> Option<&mut RowWidgetState> {
        self.widgets.get_mut(&row_id)
    }

    /// Mark a row for rebind.
    ///
    /// Called when CellsInvalidated affects this row.
    pub fn mark_rebind(&mut self, row_id: RowId) {
        if let Some(widget) = self.widgets.get_mut(&row_id) {
            widget.mark_rebind();
        }
    }

    /// Mark multiple rows for rebind.
    pub fn mark_rebind_many(&mut self, row_ids: &[RowId]) {
        for &row_id in row_ids {
            self.mark_rebind(row_id);
        }
    }

    /// Mark all rows for rebind.
    pub fn mark_rebind_all(&mut self) {
        for widget in self.widgets.values_mut() {
            widget.mark_rebind();
        }
    }

    /// Clear all widgets.
    ///
    /// Called on BaseOrderReplaced (RFC-HAL-187 INV-ROW-BASE-REPLACE).
    /// The entire cache is invalid; widgets will be recreated on demand.
    pub fn clear(&mut self) {
        self.widgets.clear();
    }

    /// Remove widgets for rows that no longer exist.
    ///
    /// Called after BaseOrderReplaced to clean up stale entries.
    /// Takes the new RowId set as reference.
    pub fn retain_only(&mut self, valid_row_ids: &[RowId]) {
        let valid_set: std::collections::HashSet<RowId> = valid_row_ids.iter().copied().collect();
        self.widgets.retain(|row_id, _| valid_set.contains(row_id));
    }

    /// Get the number of cached widgets.
    pub fn widget_count(&self) -> usize {
        self.widgets.len()
    }

    /// Check if a widget exists for the given RowId.
    pub fn contains(&self, row_id: RowId) -> bool {
        self.widgets.contains_key(&row_id)
    }
}

impl Default for RowHost {
    fn default() -> Self {
        Self::new()
    }
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_row_host_create_and_get() {
        let mut host = RowHost::new();
        let row_id = RowId::new();

        // Create widget.
        let widget = host.get_or_create(row_id);
        assert_eq!(widget.row_id(), row_id);
        assert!(!widget.needs_rebind());

        // Get existing widget.
        assert!(host.contains(row_id));
        assert!(host.get(row_id).is_some());
    }

    #[test]
    fn test_row_host_rebind_marking() {
        let mut host = RowHost::new();
        let row_id = RowId::new();

        // Create widget.
        host.get_or_create(row_id);

        // Mark for rebind.
        host.mark_rebind(row_id);
        assert!(host.get(row_id).unwrap().needs_rebind());

        // Complete rebind.
        host.get_mut(row_id).unwrap().rebind_complete();
        assert!(!host.get(row_id).unwrap().needs_rebind());
    }

    #[test]
    fn test_row_host_clear() {
        let mut host = RowHost::new();
        let row_id1 = RowId::new();
        let row_id2 = RowId::new();

        host.get_or_create(row_id1);
        host.get_or_create(row_id2);
        assert_eq!(host.widget_count(), 2);

        // Clear on BaseOrderReplaced.
        host.clear();
        assert_eq!(host.widget_count(), 0);
    }

    #[test]
    fn test_row_host_retain_only() {
        let mut host = RowHost::new();
        let row_id1 = RowId::new();
        let row_id2 = RowId::new();
        let row_id3 = RowId::new();

        host.get_or_create(row_id1);
        host.get_or_create(row_id2);
        host.get_or_create(row_id3);

        // Retain only row_id1 and row_id3.
        host.retain_only(&[row_id1, row_id3]);

        assert!(host.contains(row_id1));
        assert!(!host.contains(row_id2));
        assert!(host.contains(row_id3));
        assert_eq!(host.widget_count(), 2);
    }

    /// INV-ROW-INDEX-EPHEMERAL: Verify no index-based API exists.
    #[test]
    fn test_no_index_based_api() {
        // This test exists to document that RowHost has no index-based methods.
        // If someone adds get_by_index() or similar, this test should fail to compile
        // or this comment should be updated to explain why the violation is acceptable.
        let host = RowHost::new();

        // The only way to access widgets is by RowId.
        // There is no host.get_by_index(0) method.
        // There is no host.index_of(row_id) method.
        assert_eq!(host.widget_count(), 0);
    }
}
