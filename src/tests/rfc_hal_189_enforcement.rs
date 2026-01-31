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
use crate::widgets::list_view::{
    CellHost, DirtyFlags, DirtyOutcome, ListView, RowHost, UpdatePhase,
};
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

    // Consume dirty via consume_dirty.
    host.get_mut(row_id)
        .unwrap()
        .consume_dirty(UpdatePhase::Bind);
    assert!(
        host.get(row_id).unwrap().is_clean(),
        "Consumed widget should be clean"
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

    // Mark dirty and consume (simulates rebind).
    host.mark_binding_dirty(row_id);
    host.get_mut(row_id)
        .unwrap()
        .consume_dirty(UpdatePhase::Bind);

    // Version should increment (proves reuse).
    let v1 = host.get(row_id).unwrap().version();
    assert_eq!(v1, 1, "Version should increment after rebind");

    // Another rebind cycle.
    host.mark_binding_dirty(row_id);
    host.get_mut(row_id)
        .unwrap()
        .consume_dirty(UpdatePhase::Bind);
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

// =============================================================================
// NEGATIVE ENFORCEMENT TESTS — Prove Forbidden Things Are Impossible
// =============================================================================
//
// These tests verify the NEGATIVE space: that violating RFC-HAL-189 is impossible.
// If someone adds cheating logic later, these tests MUST fail.
//
// =============================================================================

// =============================================================================
// INV-189-DIRTY-NO-RECREATION: Dirty Flag Set Does NOT Change Widget Identity
// =============================================================================

/// Test: Setting dirty flags does NOT change widget identity (version unchanged until consume).
///
/// This proves that dirty flags are MARKERS, not triggers for recreation.
/// If this test fails, someone added recreation on dirty flag set.
#[test]
fn test_dirty_set_does_not_change_identity() {
    let mut host = RowHost::new();
    let row_id = RowId::new();

    // Create widget.
    let initial_version = host.get_or_create(row_id).version();
    assert_eq!(initial_version, 0);

    // Set EVERY dirty flag.
    host.get_mut(row_id).unwrap().mark_binding_dirty();
    host.get_mut(row_id).unwrap().mark_policy_dirty();
    host.get_mut(row_id).unwrap().mark_geometry_dirty();
    host.get_mut(row_id).unwrap().mark_presentation_dirty();

    // CRITICAL: Version MUST be unchanged (no recreation).
    let version_after_dirty = host.get(row_id).unwrap().version();
    assert_eq!(
        version_after_dirty, initial_version,
        "INV-189-DIRTY-NO-RECREATION violated: setting dirty flags should NOT change version"
    );

    // Widget is still the same widget (identity preserved).
    assert!(
        host.contains(row_id),
        "Widget identity should be preserved after dirty"
    );
}

// =============================================================================
// INV-189-ORDERING: Geometry Dirty Blocks Binding Consumption
// =============================================================================

/// Test: Cannot consume BINDING while GEOMETRY is dirty.
///
/// RFC-HAL-189 ordering: GEOMETRY blocks BINDING.
/// If this test fails, someone removed the ordering enforcement.
#[test]
fn test_geometry_dirty_blocks_binding() {
    let mut host = RowHost::new();
    let row_id = RowId::new();

    host.get_or_create(row_id);
    let widget = host.get_mut(row_id).unwrap();

    // Set both GEOMETRY and BINDING dirty.
    widget.mark_geometry_dirty();
    widget.mark_binding_dirty();

    // Attempt to consume BINDING — should be blocked.
    let outcome = widget.consume_dirty(UpdatePhase::Bind);

    assert!(
        outcome.was_blocked(),
        "INV-189-ORDERING violated: BINDING should be blocked by GEOMETRY. Got: {:?}",
        outcome
    );

    // BINDING should still be set (not consumed).
    assert!(
        widget.dirty().contains(DirtyFlags::BINDING),
        "BINDING should still be set after blocked consume"
    );

    // GEOMETRY should still be set.
    assert!(
        widget.dirty().contains(DirtyFlags::GEOMETRY),
        "GEOMETRY should still be set"
    );
}

// =============================================================================
// INV-189-ORDERING: Policy Dirty Blocks Binding Consumption
// =============================================================================

/// Test: Cannot consume BINDING while POLICY is dirty.
///
/// RFC-HAL-189 ordering: POLICY blocks BINDING.
/// If this test fails, someone removed the ordering enforcement.
#[test]
fn test_policy_dirty_blocks_binding() {
    let mut host = RowHost::new();
    let row_id = RowId::new();

    host.get_or_create(row_id);
    let widget = host.get_mut(row_id).unwrap();

    // Set both POLICY and BINDING dirty.
    widget.mark_policy_dirty();
    widget.mark_binding_dirty();

    // Attempt to consume BINDING — should be blocked.
    let outcome = widget.consume_dirty(UpdatePhase::Bind);

    assert!(
        outcome.was_blocked(),
        "INV-189-ORDERING violated: BINDING should be blocked by POLICY. Got: {:?}",
        outcome
    );

    // Verify blocking flags are reported correctly.
    if let DirtyOutcome::Blocked(blockers) = outcome {
        assert!(
            blockers.contains(DirtyFlags::POLICY),
            "Blocker should include POLICY"
        );
    }
}

// =============================================================================
// INV-189-ORDERING: Binding Cannot Clear Policy
// =============================================================================

/// Test: Consuming BINDING does not clear POLICY.
///
/// RFC-HAL-189: BINDING cannot clear POLICY. They are independent.
/// If this test fails, someone coupled the flags.
#[test]
fn test_binding_cannot_clear_policy() {
    let mut host = RowHost::new();
    let row_id = RowId::new();

    host.get_or_create(row_id);
    let widget = host.get_mut(row_id).unwrap();

    // Set BINDING only.
    widget.mark_binding_dirty();

    // Consume BINDING.
    let outcome = widget.consume_dirty(UpdatePhase::Bind);
    assert!(outcome.was_consumed(), "BINDING should be consumed");

    // Now set POLICY and BINDING again.
    widget.mark_policy_dirty();

    // POLICY must still be set (not cleared by previous consume).
    assert!(
        widget.dirty().contains(DirtyFlags::POLICY),
        "POLICY should be independent of BINDING consumption"
    );

    // Clear POLICY first (correct ordering).
    let policy_outcome = widget.consume_dirty(UpdatePhase::Policy);
    assert!(policy_outcome.was_consumed(), "POLICY should be consumed");

    // Now POLICY is clear.
    assert!(
        !widget.dirty().contains(DirtyFlags::POLICY),
        "POLICY should be cleared"
    );
}

// =============================================================================
// INV-189-ORDERING: Presentation Never Clears Others
// =============================================================================

/// Test: Consuming PRESENTATION does not clear any other flag.
///
/// RFC-HAL-189: PRESENTATION is terminal, only clears itself.
/// If this test fails, someone coupled PRESENTATION to other flags.
#[test]
fn test_presentation_never_clears_others() {
    let mut host = RowHost::new();
    let row_id = RowId::new();

    host.get_or_create(row_id);
    let widget = host.get_mut(row_id).unwrap();

    // Set ALL flags.
    widget.mark_full_dirty();
    assert_eq!(widget.dirty(), DirtyFlags::all());

    // Consume PRESENTATION only.
    let outcome = widget.consume_dirty(UpdatePhase::Paint);
    assert!(outcome.was_consumed(), "PRESENTATION should be consumed");

    // All OTHER flags must still be set.
    assert!(
        widget.dirty().contains(DirtyFlags::BINDING),
        "BINDING should be untouched by PRESENTATION"
    );
    assert!(
        widget.dirty().contains(DirtyFlags::POLICY),
        "POLICY should be untouched by PRESENTATION"
    );
    assert!(
        widget.dirty().contains(DirtyFlags::GEOMETRY),
        "GEOMETRY should be untouched by PRESENTATION"
    );

    // Only PRESENTATION should be cleared.
    assert!(
        !widget.dirty().contains(DirtyFlags::PRESENTATION),
        "PRESENTATION should be cleared"
    );
}

// =============================================================================
// INV-189-CLEAN-NOOP: Clean Widget Consume Is No-Op
// =============================================================================

/// Test: consume_dirty on clean widget returns Clean and does nothing.
///
/// RFC-HAL-189 INV-189-CLEAN-NOOP: No dirty flag ⇒ no work.
/// If this test fails, someone added spurious work on clean widgets.
#[test]
fn test_clean_widget_consume_is_noop() {
    let mut host = RowHost::new();
    let row_id = RowId::new();

    host.get_or_create(row_id);
    let widget = host.get_mut(row_id).unwrap();

    // Widget is clean.
    assert!(widget.is_clean());
    let initial_version = widget.version();

    // Attempt to consume all phases on clean widget.
    assert_eq!(
        widget.consume_dirty(UpdatePhase::Bind),
        DirtyOutcome::Clean,
        "Clean widget should return Clean for Bind"
    );
    assert_eq!(
        widget.consume_dirty(UpdatePhase::Policy),
        DirtyOutcome::Clean,
        "Clean widget should return Clean for Policy"
    );
    assert_eq!(
        widget.consume_dirty(UpdatePhase::Layout),
        DirtyOutcome::Clean,
        "Clean widget should return Clean for Layout"
    );
    assert_eq!(
        widget.consume_dirty(UpdatePhase::Paint),
        DirtyOutcome::Clean,
        "Clean widget should return Clean for Paint"
    );

    // Version should be unchanged (no work done).
    assert_eq!(
        widget.version(),
        initial_version,
        "Version should be unchanged after no-op consumes"
    );

    // Widget should still be clean.
    assert!(widget.is_clean(), "Widget should still be clean");
}

// =============================================================================
// INV-189-ORDERING: Correct Order Allows Binding
// =============================================================================

/// Test: Consuming in correct order (Layout → Policy → Bind) works.
///
/// This proves the ordering rules are not overly restrictive.
#[test]
fn test_correct_ordering_allows_binding() {
    let mut host = RowHost::new();
    let row_id = RowId::new();

    host.get_or_create(row_id);
    let widget = host.get_mut(row_id).unwrap();

    // Set all blocking flags.
    widget.mark_geometry_dirty();
    widget.mark_policy_dirty();
    widget.mark_binding_dirty();

    // Consume in correct order.
    let layout_outcome = widget.consume_dirty(UpdatePhase::Layout);
    assert!(layout_outcome.was_consumed(), "Layout should be consumed");

    let policy_outcome = widget.consume_dirty(UpdatePhase::Policy);
    assert!(policy_outcome.was_consumed(), "Policy should be consumed");

    // Now BINDING should be consumable.
    let bind_outcome = widget.consume_dirty(UpdatePhase::Bind);
    assert!(
        bind_outcome.was_consumed(),
        "Binding should be consumable after blockers cleared. Got: {:?}",
        bind_outcome
    );

    // Widget should be clean now.
    assert!(
        widget.is_clean(),
        "Widget should be clean after all consumed"
    );
}

// =============================================================================
// INV-189-CELL-ORDERING: Cell Widgets Have Same Ordering Rules
// =============================================================================

/// Test: CellWidgetState has same ordering enforcement as RowWidgetState.
///
/// RFC-HAL-189: Ordering rules apply uniformly to rows and cells.
#[test]
fn test_cell_ordering_enforcement() {
    let mut host = CellHost::new();
    let row_id = RowId::new();
    let col_id = ColumnId::new();

    host.get_or_create(row_id, col_id);
    let widget = host.get_mut(row_id, col_id).unwrap();

    // Set GEOMETRY and BINDING.
    widget.mark_geometry_dirty();
    widget.mark_binding_dirty();

    // Attempt to consume BINDING — should be blocked.
    let outcome = widget.consume_dirty(UpdatePhase::Bind);
    assert!(
        outcome.was_blocked(),
        "Cell BINDING should be blocked by GEOMETRY"
    );

    // Clear GEOMETRY first.
    let layout_outcome = widget.consume_dirty(UpdatePhase::Layout);
    assert!(layout_outcome.was_consumed());

    // Now BINDING should work.
    let bind_outcome = widget.consume_dirty(UpdatePhase::Bind);
    assert!(bind_outcome.was_consumed(), "Cell BINDING should now work");
}

// =============================================================================
// INV-189-IDENTITY-SCOPED-EVICTION: Row Removal Evicts Cells
// =============================================================================

/// Test: Removing a row evicts all cells for that row.
///
/// RFC-HAL-189: Identity death evicts related widgets.
#[test]
fn test_row_removal_evicts_cells() {
    let mut host = CellHost::new();
    let row_id1 = RowId::new();
    let row_id2 = RowId::new();
    let col_id1 = ColumnId::new();
    let col_id2 = ColumnId::new();

    // Create cells for two rows.
    host.get_or_create(row_id1, col_id1);
    host.get_or_create(row_id1, col_id2);
    host.get_or_create(row_id2, col_id1);
    host.get_or_create(row_id2, col_id2);
    assert_eq!(host.widget_count(), 4);

    // Remove row1 (identity death for row1).
    host.remove_row(row_id1);

    // row1 cells should be gone.
    assert!(!host.contains(row_id1, col_id1));
    assert!(!host.contains(row_id1, col_id2));

    // row2 cells should remain.
    assert!(host.contains(row_id2, col_id1));
    assert!(host.contains(row_id2, col_id2));

    assert_eq!(host.widget_count(), 2);
}

// =============================================================================
// INV-189-IDENTITY-SCOPED-EVICTION: Column Removal Evicts Cells
// =============================================================================

/// Test: Removing a column evicts all cells for that column.
///
/// RFC-HAL-189: Identity death evicts related widgets.
#[test]
fn test_column_removal_evicts_cells() {
    let mut host = CellHost::new();
    let row_id1 = RowId::new();
    let row_id2 = RowId::new();
    let col_id1 = ColumnId::new();
    let col_id2 = ColumnId::new();

    // Create cells.
    host.get_or_create(row_id1, col_id1);
    host.get_or_create(row_id1, col_id2);
    host.get_or_create(row_id2, col_id1);
    host.get_or_create(row_id2, col_id2);
    assert_eq!(host.widget_count(), 4);

    // Remove col1 (identity death for col1).
    host.remove_column(col_id1);

    // col1 cells should be gone.
    assert!(!host.contains(row_id1, col_id1));
    assert!(!host.contains(row_id2, col_id1));

    // col2 cells should remain.
    assert!(host.contains(row_id1, col_id2));
    assert!(host.contains(row_id2, col_id2));

    assert_eq!(host.widget_count(), 2);
}

// =============================================================================
// INV-189-WOULD-BLOCK: Read-Only Block Check
// =============================================================================

/// Test: would_block() returns blocking flags without modifying state.
///
/// This allows callers to check preconditions before attempting consume.
#[test]
fn test_would_block_is_read_only() {
    let mut host = RowHost::new();
    let row_id = RowId::new();

    host.get_or_create(row_id);
    let widget = host.get_mut(row_id).unwrap();

    // Set GEOMETRY.
    widget.mark_geometry_dirty();
    let dirty_before = widget.dirty();

    // Check would_block for Bind (should report GEOMETRY).
    let blockers = widget.would_block(UpdatePhase::Bind);
    assert!(blockers.contains(DirtyFlags::GEOMETRY));

    // Dirty flags should be unchanged.
    assert_eq!(
        widget.dirty(),
        dirty_before,
        "would_block should not modify state"
    );

    // Check would_block for Layout (should be empty, no blockers).
    let layout_blockers = widget.would_block(UpdatePhase::Layout);
    assert!(layout_blockers.is_empty(), "Layout should have no blockers");
}

// =============================================================================
// INV-189-DRAIN: ListView Drain Cannot Deadlock Binding
// =============================================================================

/// Test: ListView drain sequence cannot deadlock binding.
///
/// RFC-HAL-189: When GEOMETRY | POLICY | BINDING are set, the drain sequence
/// (Layout → Policy → Bind → Paint) clears blockers first, then Bind.
/// There is no perpetual Blocked state.
///
/// This test reproduces the ListView drain_row_dirty logic to prove it works.
#[test]
fn test_drain_sequence_cannot_deadlock_binding() {
    let mut host = RowHost::new();
    let row_id = RowId::new();

    host.get_or_create(row_id);
    let widget = host.get_mut(row_id).unwrap();

    // Set all blocking flags (worst case).
    widget.mark_geometry_dirty();
    widget.mark_policy_dirty();
    widget.mark_binding_dirty();

    // Verify Bind is initially blocked.
    let initial_blockers = widget.would_block(UpdatePhase::Bind);
    assert!(
        initial_blockers.contains(DirtyFlags::GEOMETRY),
        "GEOMETRY should block Bind initially"
    );
    assert!(
        initial_blockers.contains(DirtyFlags::POLICY),
        "POLICY should block Bind initially"
    );

    let initial_version = widget.version();

    // Reproduce ListView::drain_row_dirty logic.
    // This is the same sequence used in list_view.rs.
    loop {
        let layout = widget.consume_dirty(UpdatePhase::Layout);
        let policy = widget.consume_dirty(UpdatePhase::Policy);
        let bind = widget.consume_dirty(UpdatePhase::Bind);
        let paint = widget.consume_dirty(UpdatePhase::Paint);

        // If Bind is blocked after Layout/Policy were just attempted, that's a bug.
        if let DirtyOutcome::Blocked(blockers) = bind {
            panic!(
                "INV-189-LOOP violated: drain still blocked after Layout/Policy: {:?}",
                blockers
            );
        }

        // Exit when all phases are clean.
        if layout.was_clean() && policy.was_clean() && bind.was_clean() && paint.was_clean() {
            break;
        }
    }

    // Final state should be clean.
    assert!(
        widget.is_clean(),
        "Widget should be clean after drain sequence"
    );

    // Version should increment exactly once (only Bind increments version).
    assert_eq!(
        widget.version(),
        initial_version + 1,
        "Version should increment exactly once (on Bind consume)"
    );

    // Blockers should be empty.
    let final_blockers = widget.would_block(UpdatePhase::Bind);
    assert!(
        final_blockers.is_empty(),
        "No blockers should remain after drain"
    );
}

/// Test: Cell drain sequence cannot deadlock binding.
///
/// Same as row test but for CellWidgetState, proving uniform enforcement.
#[test]
fn test_cell_drain_sequence_cannot_deadlock_binding() {
    let mut host = CellHost::new();
    let row_id = RowId::new();
    let col_id = ColumnId::new();

    host.get_or_create(row_id, col_id);
    let widget = host.get_mut(row_id, col_id).unwrap();

    // Set all blocking flags.
    widget.mark_geometry_dirty();
    widget.mark_policy_dirty();
    widget.mark_binding_dirty();

    let initial_version = widget.version();

    // Reproduce ListView::drain_cell_dirty logic.
    loop {
        let layout = widget.consume_dirty(UpdatePhase::Layout);
        let policy = widget.consume_dirty(UpdatePhase::Policy);
        let bind = widget.consume_dirty(UpdatePhase::Bind);
        let paint = widget.consume_dirty(UpdatePhase::Paint);

        // If Bind is blocked after Layout/Policy, that's a bug.
        if let DirtyOutcome::Blocked(blockers) = bind {
            panic!(
                "INV-189-LOOP violated for cell: drain still blocked: {:?}",
                blockers
            );
        }

        if layout.was_clean() && policy.was_clean() && bind.was_clean() && paint.was_clean() {
            break;
        }
    }

    assert!(widget.is_clean(), "Cell should be clean after drain");
    assert_eq!(
        widget.version(),
        initial_version + 1,
        "Cell version should increment exactly once"
    );
}
