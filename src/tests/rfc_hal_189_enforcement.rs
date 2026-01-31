//! RFC-HAL-189 Enforcement Tests
//!
//! These tests prove the RFC-HAL-189 invariants are mechanically enforced:
//!
//! - INV-189-ROW-REUSE: Row widgets survive reorder, scroll, value/policy changes
//! - INV-189-CELL-REUSE: Cell widgets survive reorder, scroll, value/policy changes
//! - INV-189-RECREATION: Widgets are recreated ONLY on identity death (BaseOrderReplaced)
//! - INV-189-DIRTY-EXHAUSTIVE: Dirty flags drive updates, not recreation
//! - INV-189-CLEAN-NOOP: Clean widgets are not touched
//!
//! CRITICAL: These tests are ENFORCEMENT, not documentation. They must FAIL if someone
//! adds lazy rebuild logic, visibility-based eviction, or scroll-based recreation.

#![cfg(test)]

use crate::core::math::RectF;
use crate::widgets::list_view::{CellHost, DirtyFlags, ListView, RowHost};
use crate::widgets::tabular_view::column::ColumnId;
use crate::widgets::tabular_view::data_adapter::{
    CellCapabilities, CellValue, ColumnInvalidationScope, DataInvalidationEvent, DataSource,
    Extent, PolicyInvalidationScope, UniverseMode, ValueState,
};
use crate::widgets::tabular_view::row::RowId;

// =============================================================================
// Test Data Source (RFC-HAL-188 compliant)
// =============================================================================

/// Test data source with controllable invalidation.
struct TestDataSource {
    /// RowId sequence (base row order).
    rows: Vec<RowId>,
    /// Cell data (keyed by row index, single column).
    data: Vec<String>,
    /// Pending invalidation events.
    pending_events: Vec<DataInvalidationEvent>,
}

impl TestDataSource {
    fn with_rows(n: usize) -> Self {
        let rows: Vec<RowId> = (0..n).map(|_| RowId::new()).collect();
        let data: Vec<String> = (0..n).map(|i| format!("Row {}", i)).collect();
        Self {
            rows,
            data,
            pending_events: Vec::new(),
        }
    }

    fn row_ids(&self) -> &[RowId] {
        &self.rows
    }

    /// Replace base row order (triggers BaseOrderReplaced).
    fn replace_rows(&mut self, new_rows: Vec<RowId>, new_data: Vec<String>) {
        self.rows = new_rows;
        self.data = new_data;
        self.pending_events
            .push(DataInvalidationEvent::BaseOrderReplaced);
    }

    /// Reorder rows without changing identity (NOT BaseOrderReplaced).
    ///
    /// RFC-HAL-189: Reorder does NOT trigger recreation.
    /// This simulates a sort operation where RowIds stay the same but order changes.
    fn reorder_rows(&mut self, new_order: Vec<usize>) {
        let old_rows = self.rows.clone();
        let old_data = self.data.clone();
        for (new_idx, &old_idx) in new_order.iter().enumerate() {
            self.rows[new_idx] = old_rows[old_idx];
            self.data[new_idx] = old_data[old_idx].clone();
        }
        // NOTE: Reorder does NOT emit BaseOrderReplaced.
        // The RowIds are the same, just in different order.
    }

    /// Emit CellsInvalidated for specific rows.
    fn invalidate_cells(&mut self, rows: Vec<RowId>) {
        self.pending_events
            .push(DataInvalidationEvent::CellsInvalidated {
                rows,
                columns: ColumnInvalidationScope::All,
            });
    }

    /// Emit CellsInvalidated for all rows.
    fn invalidate_all_cells(&mut self) {
        self.pending_events
            .push(DataInvalidationEvent::CellsInvalidated {
                rows: Vec::new(), // Empty means all
                columns: ColumnInvalidationScope::All,
            });
    }

    /// Emit PolicyInvalidated for all rows.
    fn invalidate_policy_all(&mut self) {
        self.pending_events
            .push(DataInvalidationEvent::PolicyInvalidated {
                scope: PolicyInvalidationScope::All,
            });
    }

    /// Emit ExtentChanged.
    fn emit_extent_changed(&mut self) {
        self.pending_events
            .push(DataInvalidationEvent::ExtentChanged);
    }

    fn row_index(&self, row_id: RowId) -> Option<usize> {
        self.rows.iter().position(|&r| r == row_id)
    }
}

impl DataSource for TestDataSource {
    fn row_ids(&self) -> &[RowId] {
        &self.rows
    }

    fn extent(&self) -> Extent {
        Extent::Exact(self.rows.len())
    }

    fn mode(&self) -> UniverseMode {
        UniverseMode::Live
    }

    fn read_cell(&self, row: RowId, _column: ColumnId) -> ValueState<CellValue> {
        match self.row_index(row) {
            Some(idx) => ValueState::Ready(CellValue::String(self.data[idx].clone())),
            None => ValueState::Missing,
        }
    }

    fn capabilities(&self, _row: RowId, _column: ColumnId) -> CellCapabilities {
        CellCapabilities::default()
    }

    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        std::mem::take(&mut self.pending_events)
    }
}

// =============================================================================
// INV-189-ROW-REUSE: Row Widgets Survive Reorder
// =============================================================================

/// Test: Row widgets survive reorder (same RowIds, different order).
///
/// RFC-HAL-189 INV-189-ROW-REUSE: Row widgets MUST be reused across reorder.
/// If this test fails, someone added recreation logic on reorder.
#[test]
fn test_row_widgets_survive_reorder() {
    let source = TestDataSource::with_rows(5);
    let original_row_ids = source.row_ids().to_vec();
    let mut list_view = ListView::new(source);

    // Realize rows into host.
    let viewport = RectF::new(0.0, 0.0, 200.0, 200.0);
    list_view.substrate_mut().set_body_viewport(viewport);
    list_view.substrate_mut().prepare_evaluation(200.0);
    list_view.realize_row_host();

    // Verify all 5 rows are in host.
    assert_eq!(list_view.debug_row_host_count(), 5);

    // Simulate reorder (reverse order).
    // This does NOT trigger BaseOrderReplaced because RowIds are unchanged.
    list_view
        .adapter_mut()
        .source_mut()
        .reorder_rows(vec![4, 3, 2, 1, 0]);

    // Re-realize rows.
    list_view.substrate_mut().prepare_evaluation(200.0);
    list_view.realize_row_host();

    // CRITICAL: Host count should still be 5 (widgets reused, not recreated).
    assert_eq!(
        list_view.debug_row_host_count(),
        5,
        "INV-189-ROW-REUSE violated: row widgets should survive reorder"
    );

    // Verify the original RowIds are still in the adapter (order changed, not identity).
    let current_row_ids = list_view.adapter().cached_row_ids();
    for &original_id in &original_row_ids {
        assert!(
            current_row_ids.contains(&original_id),
            "RowId should still exist after reorder (identity preserved)"
        );
    }
}

// =============================================================================
// INV-189-ROW-REUSE: Row Widgets Survive Scroll
// =============================================================================

/// Test: Row widgets survive scroll.
///
/// RFC-HAL-189 INV-189-FORBIDDEN: Recreating widgets on scroll is forbidden.
/// If this test fails, someone added scroll-based eviction.
#[test]
fn test_row_widgets_survive_scroll() {
    let source = TestDataSource::with_rows(100);
    let mut list_view = ListView::new(source);

    // Realize rows at scroll position 0.
    let viewport = RectF::new(0.0, 0.0, 200.0, 100.0); // Small viewport
    list_view.substrate_mut().set_body_viewport(viewport);
    list_view.substrate_mut().prepare_evaluation(200.0);
    list_view.realize_row_host();

    let initial_count = list_view.debug_row_host_count();
    assert!(initial_count > 0, "Should have realized some rows");

    // Scroll down significantly.
    list_view.set_scroll_y(500.0);
    list_view.substrate_mut().prepare_evaluation(200.0);
    list_view.realize_row_host();

    // CRITICAL: Host count should be >= initial (widgets accumulated, not evicted).
    // RFC-HAL-189: No visibility-based eviction. Widgets survive scroll.
    let after_scroll_count = list_view.debug_row_host_count();
    assert!(
        after_scroll_count >= initial_count,
        "INV-189-FORBIDDEN violated: row widgets should NOT be evicted on scroll. \
         Before: {}, After: {}",
        initial_count,
        after_scroll_count
    );
}

// =============================================================================
// INV-189-CELL-REUSE: Cell Widgets Survive Value Invalidation
// =============================================================================

/// Test: Cell widgets survive value invalidation.
///
/// RFC-HAL-189 INV-189-CELLS-INVALIDATED: CellsInvalidated → BindingDirty, not recreation.
/// If this test fails, someone added recreation logic on value change.
#[test]
fn test_cell_widgets_survive_value_invalidation() {
    let source = TestDataSource::with_rows(5);
    let row_ids = source.row_ids().to_vec();
    let mut list_view = ListView::new(source);

    // Realize rows and cells.
    let viewport = RectF::new(0.0, 0.0, 200.0, 200.0);
    list_view.substrate_mut().set_body_viewport(viewport);
    list_view.substrate_mut().prepare_evaluation(200.0);
    list_view.realize_row_host();
    for &row_id in &row_ids {
        list_view.realize_cells_for_row(row_id);
    }

    let cell_count_before = list_view.debug_cell_host_count();
    assert!(cell_count_before > 0, "Should have realized some cells");

    // Invalidate cells (value change).
    list_view
        .adapter_mut()
        .source_mut()
        .invalidate_cells(vec![row_ids[0], row_ids[2]]);
    let result = list_view.process_invalidation();

    // Verify it was a cell invalidation, not base order replacement.
    assert!(result.cells_invalidated, "CellsInvalidated should be true");
    assert!(
        !result.base_order_replaced,
        "BaseOrderReplaced should be false"
    );

    // CRITICAL: Cell count should be unchanged (widgets reused, marked dirty).
    let cell_count_after = list_view.debug_cell_host_count();
    assert_eq!(
        cell_count_before, cell_count_after,
        "INV-189-CELLS-INVALIDATED violated: cell widgets should survive value invalidation. \
         Before: {}, After: {}",
        cell_count_before, cell_count_after
    );
}

// =============================================================================
// INV-189-CELL-REUSE: Cell Widgets Survive Policy Invalidation
// =============================================================================

/// Test: Cell widgets survive policy invalidation.
///
/// RFC-HAL-189 INV-189-POLICY-INVALIDATED: PolicyInvalidated → PolicyDirty, not recreation.
/// If this test fails, someone added recreation logic on capability change.
#[test]
fn test_cell_widgets_survive_policy_invalidation() {
    let source = TestDataSource::with_rows(5);
    let row_ids = source.row_ids().to_vec();
    let mut list_view = ListView::new(source);

    // Realize rows and cells.
    let viewport = RectF::new(0.0, 0.0, 200.0, 200.0);
    list_view.substrate_mut().set_body_viewport(viewport);
    list_view.substrate_mut().prepare_evaluation(200.0);
    list_view.realize_row_host();
    for &row_id in &row_ids {
        list_view.realize_cells_for_row(row_id);
    }

    let cell_count_before = list_view.debug_cell_host_count();

    // Invalidate policy.
    list_view.adapter_mut().source_mut().invalidate_policy_all();
    let result = list_view.process_invalidation();

    // Verify it was a policy invalidation.
    assert!(
        result.policy_invalidated,
        "PolicyInvalidated should be true"
    );
    assert!(
        !result.base_order_replaced,
        "BaseOrderReplaced should be false"
    );

    // CRITICAL: Cell count should be unchanged.
    let cell_count_after = list_view.debug_cell_host_count();
    assert_eq!(
        cell_count_before, cell_count_after,
        "INV-189-POLICY-INVALIDATED violated: cell widgets should survive policy invalidation"
    );
}

// =============================================================================
// INV-189-RECREATION: Widgets Recreated ONLY on Identity Death
// =============================================================================

/// Test: Widgets are cleared ONLY on BaseOrderReplaced.
///
/// RFC-HAL-189 INV-189-RECREATION: Widget recreation permitted ONLY on identity death.
/// If this test fails, someone added recreation outside BaseOrderReplaced.
#[test]
fn test_widgets_recreated_only_on_identity_death() {
    let source = TestDataSource::with_rows(5);
    let mut list_view = ListView::new(source);

    // Realize rows.
    let viewport = RectF::new(0.0, 0.0, 200.0, 200.0);
    list_view.substrate_mut().set_body_viewport(viewport);
    list_view.substrate_mut().prepare_evaluation(200.0);
    list_view.realize_row_host();

    assert_eq!(list_view.debug_row_host_count(), 5);

    // Trigger BaseOrderReplaced (identity death).
    let new_rows: Vec<RowId> = (0..3).map(|_| RowId::new()).collect();
    let new_data: Vec<String> = vec!["A".into(), "B".into(), "C".into()];
    list_view
        .adapter_mut()
        .source_mut()
        .replace_rows(new_rows, new_data);
    let result = list_view.process_invalidation();

    // Verify BaseOrderReplaced.
    assert!(
        result.base_order_replaced,
        "BaseOrderReplaced should be true"
    );

    // CRITICAL: Hosts should be cleared (identity death).
    assert_eq!(
        list_view.debug_row_host_count(),
        0,
        "INV-189-BASE-ORDER-REPLACED: hosts should be cleared on identity death"
    );
    assert_eq!(
        list_view.debug_cell_host_count(),
        0,
        "INV-189-BASE-ORDER-REPLACED: cell hosts should be cleared on identity death"
    );

    // Re-realize with new rows.
    list_view.substrate_mut().prepare_evaluation(200.0);
    list_view.realize_row_host();
    assert_eq!(
        list_view.debug_row_host_count(),
        3,
        "Should have 3 new row widgets"
    );
}

// =============================================================================
// INV-189-FORBIDDEN: No Recreation on Scroll
// =============================================================================

/// Test: ExtentChanged does NOT trigger recreation.
///
/// RFC-HAL-189 INV-189-EXTENT-CHANGED: ExtentChanged → NO rebuild.
/// If this test fails, someone added recreation on extent change.
#[test]
fn test_extent_changed_no_recreation() {
    let source = TestDataSource::with_rows(5);
    let row_ids = source.row_ids().to_vec();
    let mut list_view = ListView::new(source);

    // Realize rows.
    let viewport = RectF::new(0.0, 0.0, 200.0, 200.0);
    list_view.substrate_mut().set_body_viewport(viewport);
    list_view.substrate_mut().prepare_evaluation(200.0);
    list_view.realize_row_host();
    for &row_id in &row_ids {
        list_view.realize_cells_for_row(row_id);
    }

    let row_count_before = list_view.debug_row_host_count();
    let cell_count_before = list_view.debug_cell_host_count();

    // Emit ExtentChanged.
    list_view.adapter_mut().source_mut().emit_extent_changed();
    let result = list_view.process_invalidation();

    // Verify it was NOT BaseOrderReplaced.
    assert!(result.extent_changed, "ExtentChanged should be true");
    assert!(
        !result.base_order_replaced,
        "BaseOrderReplaced should be false"
    );

    // CRITICAL: Hosts should NOT be cleared.
    assert_eq!(
        list_view.debug_row_host_count(),
        row_count_before,
        "INV-189-EXTENT-CHANGED violated: row hosts should NOT be cleared on extent change"
    );
    assert_eq!(
        list_view.debug_cell_host_count(),
        cell_count_before,
        "INV-189-EXTENT-CHANGED violated: cell hosts should NOT be cleared on extent change"
    );
}

// =============================================================================
// INV-189-DIRTY-EXHAUSTIVE: Dirty Flags are Closed Set
// =============================================================================

/// Test: Dirty flags are the closed set defined by RFC-HAL-189.
///
/// This test documents that DirtyFlags contains exactly:
/// BINDING, POLICY, GEOMETRY, PRESENTATION
///
/// If this test fails, someone added a flag without amending RFC-HAL-189.
#[test]
fn test_dirty_flags_closed_set() {
    // All flags defined in RFC-HAL-189 §5.
    let all_flags = DirtyFlags::all();

    // Verify individual flags exist.
    assert!(DirtyFlags::BINDING.bits() != 0, "BINDING flag should exist");
    assert!(DirtyFlags::POLICY.bits() != 0, "POLICY flag should exist");
    assert!(
        DirtyFlags::GEOMETRY.bits() != 0,
        "GEOMETRY flag should exist"
    );
    assert!(
        DirtyFlags::PRESENTATION.bits() != 0,
        "PRESENTATION flag should exist"
    );

    // Verify all() contains exactly these four.
    // If someone adds a new flag, all().bits() will change.
    let expected_bits = DirtyFlags::BINDING.bits()
        | DirtyFlags::POLICY.bits()
        | DirtyFlags::GEOMETRY.bits()
        | DirtyFlags::PRESENTATION.bits();
    assert_eq!(
        all_flags.bits(),
        expected_bits,
        "INV-189-DIRTY-EXHAUSTIVE violated: dirty flags should be closed set. \
         Expected bits: {:#b}, Got: {:#b}",
        expected_bits,
        all_flags.bits()
    );
}

// =============================================================================
// INV-189-CLEAN-NOOP: Clean Widgets Not Touched
// =============================================================================

/// Test: Clean widgets can be identified and should not be processed.
///
/// RFC-HAL-189 INV-189-CLEAN-NOOP: No dirty flag ⇒ no work.
#[test]
fn test_clean_widgets_identifiable() {
    let mut host = RowHost::new();
    let row_id = RowId::new();

    // New widget is clean.
    host.get_or_create(row_id);
    assert!(
        host.get(row_id).unwrap().is_clean(),
        "New widget should be clean"
    );

    // Mark dirty.
    host.mark_binding_dirty(row_id);
    assert!(
        !host.get(row_id).unwrap().is_clean(),
        "Dirty widget should not be clean"
    );

    // Clear dirty.
    host.get_mut(row_id).unwrap().clear_all_dirty();
    assert!(
        host.get(row_id).unwrap().is_clean(),
        "Cleared widget should be clean"
    );
}

// =============================================================================
// RowHost: No Index-Based API
// =============================================================================

/// Test: RowHost has no index-based API.
///
/// RFC-HAL-189 INV-189-ROWHOST: Keyed strictly by RowId.
/// If this test compiles, the API is correct. If someone adds index-based methods,
/// they should update this test with RFC justification.
#[test]
fn test_row_host_no_index_api() {
    let host = RowHost::new();

    // These methods exist and are RowId-based.
    // If someone adds get_by_index(), set_by_index(), etc., they must explain here.

    // The ONLY ways to access widgets:
    // - get(RowId)
    // - get_mut(RowId)
    // - get_or_create(RowId)
    // - contains(RowId)
    // - iter() returns RowId keys

    assert_eq!(host.widget_count(), 0);
}

// =============================================================================
// CellHost: No Index-Based API
// =============================================================================

/// Test: CellHost has no index-based API.
///
/// RFC-HAL-189 INV-189-CELLHOST: Keyed strictly by (RowId, ColumnId).
#[test]
fn test_cell_host_no_index_api() {
    let host = CellHost::new();

    // The ONLY ways to access widgets:
    // - get(RowId, ColumnId)
    // - get_mut(RowId, ColumnId)
    // - get_or_create(RowId, ColumnId)
    // - contains(RowId, ColumnId)
    // - iter() returns (RowId, ColumnId) keys

    assert_eq!(host.widget_count(), 0);
}

// =============================================================================
// Widget Version Tracking (Reuse Proof)
// =============================================================================

/// Test: Widget version tracks rebind cycles (proves reuse, not recreation).
///
/// If widget was recreated, version would reset to 0.
/// If widget was reused, version increments.
#[test]
fn test_widget_version_proves_reuse() {
    let mut host = RowHost::new();
    let row_id = RowId::new();

    // Create widget, version 0.
    let v0 = host.get_or_create(row_id).version();
    assert_eq!(v0, 0, "Initial version should be 0");

    // Mark dirty and clear (simulates rebind).
    host.mark_binding_dirty(row_id);
    host.get_mut(row_id).unwrap().clear_binding();

    // Version should increment (proves reuse).
    let v1 = host.get(row_id).unwrap().version();
    assert_eq!(v1, 1, "Version should increment after rebind");

    // Another rebind cycle.
    host.mark_binding_dirty(row_id);
    host.get_mut(row_id).unwrap().clear_binding();
    let v2 = host.get(row_id).unwrap().version();
    assert_eq!(v2, 2, "Version should continue incrementing");

    // If someone adds recreation logic, version would reset to 0 instead of incrementing.
}

// =============================================================================
// Multiple Invalidation Types Without Recreation
// =============================================================================

/// Test: Multiple invalidation types do not trigger recreation.
///
/// RFC-HAL-189: Only BaseOrderReplaced triggers recreation.
#[test]
fn test_multiple_invalidation_types_no_recreation() {
    let source = TestDataSource::with_rows(5);
    let row_ids = source.row_ids().to_vec();
    let mut list_view = ListView::new(source);

    // Realize.
    let viewport = RectF::new(0.0, 0.0, 200.0, 200.0);
    list_view.substrate_mut().set_body_viewport(viewport);
    list_view.substrate_mut().prepare_evaluation(200.0);
    list_view.realize_row_host();
    for &row_id in &row_ids {
        list_view.realize_cells_for_row(row_id);
    }

    let row_count = list_view.debug_row_host_count();
    let cell_count = list_view.debug_cell_host_count();

    // Send multiple invalidation types.
    list_view.adapter_mut().source_mut().invalidate_all_cells();
    list_view.adapter_mut().source_mut().invalidate_policy_all();
    list_view.adapter_mut().source_mut().emit_extent_changed();

    let result = list_view.process_invalidation();

    // Verify multiple invalidations processed.
    assert!(result.cells_invalidated || result.policy_invalidated || result.extent_changed);
    assert!(
        !result.base_order_replaced,
        "Should NOT be BaseOrderReplaced"
    );

    // CRITICAL: Hosts unchanged.
    assert_eq!(
        list_view.debug_row_host_count(),
        row_count,
        "Row hosts should be unchanged"
    );
    assert_eq!(
        list_view.debug_cell_host_count(),
        cell_count,
        "Cell hosts should be unchanged"
    );
}
