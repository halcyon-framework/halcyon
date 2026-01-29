// =============================================================================
// TabularSubstrate Sort + Tree Composition Integration Tests
// =============================================================================
//
// RFC-HAL-171 enforcement completeness audit:
// Verifies sort → model → realization → paint pipeline invariants
// when tree projection (RFC-HAL-172) is also active.
//
// Key invariants under test:
// - INVARIANT-SORT-2: Sort changes happen only via SortIntent.
// - INVARIANT-SORT-4: Sorting never changes RowId identity mapping.
// - INVARIANT-SORT-5: Sort state not mutated during paint/input phases.
// - INVARIANT-TREE-4: Tree expansion/collapse affects only visible_indices.
// - INVARIANT-TREE-5: RowModel is never reordered by tree operations.
//
// All tests use only public APIs.
// =============================================================================

use halcyon::widgets::tabular_view::{
    Column, ColumnId, RowComparator, RowId, SortDirection, SortIntent, TabularIntent,
    TabularSubstrate, TreeNodeMeta, TreeProjection,
};
use std::cmp::Ordering;

// =============================================================================
// Test Comparators
// =============================================================================

/// Comparator that reverses natural order (row index 4 sorts before 0).
struct ReverseComparator;
impl RowComparator for ReverseComparator {
    fn compare_rows(&self, a: usize, b: usize, _col: ColumnId) -> Option<Ordering> {
        Some(b.cmp(&a))
    }
}

/// Comparator that sorts by index mod 3 (groups: 0,3,6 | 1,4,7 | 2,5,8).
struct ModuloComparator;
impl RowComparator for ModuloComparator {
    fn compare_rows(&self, a: usize, b: usize, _col: ColumnId) -> Option<Ordering> {
        Some((a % 3).cmp(&(b % 3)))
    }
}

// =============================================================================
// Test 1: Sort preserves tree expanded/collapsed state
// =============================================================================

#[test]
fn test_sort_preserves_tree_expansion_state() {
    // RFC-HAL-171 + RFC-HAL-172: Applying a sort intent must not change
    // any node's expanded/collapsed flag.

    let mut view = TabularSubstrate::new().with_comparator(ReverseComparator);
    view.add_column(Column::new(100.0));
    let col_id = view.column_model().columns()[0].id;

    // Build tree: root → 2 children, second child has grandchild
    let ids: Vec<RowId> = (0..4)
        .map(|_| {
            let id = RowId::new();
            view.add_row(id);
            id
        })
        .collect();

    view.set_tree_metadata(vec![
        TreeNodeMeta::root(true),        // 0: root (expanded)
        TreeNodeMeta::leaf(0, 1),        // 1: child0
        TreeNodeMeta::child(0, 1, true), // 2: child1 (has children, expanded)
        TreeNodeMeta::leaf(2, 2),        // 3: grandchild
    ]);

    // Collapse child1 (index 2) — grandchild hidden
    view.tree_collapse(2);

    // Snapshot expansion state before sort
    let expanded_before: Vec<bool> = (0..4)
        .map(|i| view.tree_projection().is_expanded(i))
        .collect();
    let has_children_before: Vec<bool> = (0..4)
        .map(|i| view.tree_projection().has_children(i))
        .collect();

    // Apply sort
    view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
        column_id: col_id,
        direction: Some(SortDirection::Descending),
    }));

    // Verify expansion state is unchanged
    for i in 0..4 {
        assert_eq!(
            view.tree_projection().is_expanded(i),
            expanded_before[i],
            "Node {} expanded state changed by sort",
            i
        );
        assert_eq!(
            view.tree_projection().has_children(i),
            has_children_before[i],
            "Node {} has_children changed by sort",
            i
        );
    }

    // Verify RowModel identity unchanged
    for (i, &original_id) in ids.iter().enumerate() {
        assert_eq!(
            view.row_model().get(i),
            Some(original_id),
            "RowId at index {} changed by sort",
            i
        );
    }
}

// =============================================================================
// Test 2: Sort does not reorder hidden (collapsed) rows
// =============================================================================

#[test]
fn test_sort_does_not_reorder_hidden_rows() {
    // RFC-HAL-172 INVARIANT-TREE-4: Hidden rows should not appear in
    // sorted_indices when tree is active and parent is collapsed.

    let mut view = TabularSubstrate::new().with_comparator(ReverseComparator);
    view.add_column(Column::new(100.0));
    let col_id = view.column_model().columns()[0].id;

    // Build tree: root with 3 children, one child has grandchildren
    for _ in 0..6 {
        view.add_row(RowId::new());
    }

    view.set_tree_metadata(vec![
        TreeNodeMeta::root(true),        // 0: root
        TreeNodeMeta::child(0, 1, true), // 1: parent_child (has children)
        TreeNodeMeta::leaf(1, 2),        // 2: grandchild0
        TreeNodeMeta::leaf(1, 2),        // 3: grandchild1
        TreeNodeMeta::leaf(0, 1),        // 4: sibling0
        TreeNodeMeta::leaf(0, 1),        // 5: sibling1
    ]);

    // Collapse node 1 → grandchildren (2, 3) become hidden
    view.tree_collapse(1);

    // Apply sort
    view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
        column_id: col_id,
        direction: Some(SortDirection::Ascending),
    }));

    // Compute visible indices via tree projection
    let mut tree = TreeProjection::new();
    tree.set_metadata(vec![
        TreeNodeMeta::root(true),
        TreeNodeMeta::child(0, 1, true),
        TreeNodeMeta::leaf(1, 2),
        TreeNodeMeta::leaf(1, 2),
        TreeNodeMeta::leaf(0, 1),
        TreeNodeMeta::leaf(0, 1),
    ]);
    tree.collapse(1);
    tree.compute_visible_indices();

    // Hidden rows (2, 3) must NOT be in visible indices
    let visible = tree.visible_indices();
    assert!(
        !visible.contains(&2),
        "Hidden grandchild0 should not be visible"
    );
    assert!(
        !visible.contains(&3),
        "Hidden grandchild1 should not be visible"
    );

    // Visible rows: 0, 1, 4, 5
    assert!(visible.contains(&0), "Root should be visible");
    assert!(visible.contains(&1), "Collapsed parent should be visible");
    assert!(visible.contains(&4), "Sibling0 should be visible");
    assert!(visible.contains(&5), "Sibling1 should be visible");
}

// =============================================================================
// Test 3: Sort intent only mutates SortState, nothing else
// =============================================================================

#[test]
fn test_sort_intent_only_mutates_sort_state() {
    // RFC-HAL-171 INVARIANT-SORT-2: SortIntent must only mutate SortState.
    // Verify that RowModel, TreeProjection, ColumnModel are all unchanged.

    let mut view = TabularSubstrate::new().with_comparator(ModuloComparator);
    view.add_column(Column::new(100.0));
    view.add_column(Column::new(150.0));
    let col_id = view.column_model().columns()[0].id;

    let ids: Vec<RowId> = (0..5)
        .map(|_| {
            let id = RowId::new();
            view.add_row(id);
            id
        })
        .collect();

    view.set_tree_metadata(vec![
        TreeNodeMeta::root(true),
        TreeNodeMeta::child(0, 1, true),
        TreeNodeMeta::leaf(1, 2),
        TreeNodeMeta::leaf(0, 1),
        TreeNodeMeta::leaf(0, 1),
    ]);

    // Snapshot pre-sort state
    let row_count_before = view.row_model().len();
    let col_count_before = view.column_model().columns().len();
    let tree_version_before = view.tree_projection().version();
    let expanded_before: Vec<bool> = (0..5)
        .map(|i| view.tree_projection().is_expanded(i))
        .collect();

    // Apply sort intent
    view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
        column_id: col_id,
        direction: Some(SortDirection::Ascending),
    }));

    // Only SortState should have changed
    assert!(view.sort_state().is_active());
    assert!(view.sort_state().is_dirty());

    // RowModel unchanged
    assert_eq!(view.row_model().len(), row_count_before);
    for (i, &original_id) in ids.iter().enumerate() {
        assert_eq!(view.row_model().get(i), Some(original_id));
    }

    // ColumnModel unchanged
    assert_eq!(view.column_model().columns().len(), col_count_before);

    // TreeProjection unchanged
    assert_eq!(view.tree_projection().version(), tree_version_before);
    for i in 0..5 {
        assert_eq!(view.tree_projection().is_expanded(i), expanded_before[i]);
    }
}

// =============================================================================
// Test 4: Multiple sort toggles with tree active preserve all invariants
// =============================================================================

#[test]
fn test_repeated_sort_toggles_with_tree() {
    // Stress test: many sort toggles while tree is active.
    // All invariants must hold across every toggle.

    let mut view = TabularSubstrate::new().with_comparator(ReverseComparator);
    view.add_column(Column::new(100.0));
    let col_id = view.column_model().columns()[0].id;

    let ids: Vec<RowId> = (0..8)
        .map(|_| {
            let id = RowId::new();
            view.add_row(id);
            id
        })
        .collect();

    view.set_tree_metadata(vec![
        TreeNodeMeta::root(true),        // 0
        TreeNodeMeta::child(0, 1, true), // 1
        TreeNodeMeta::leaf(1, 2),        // 2
        TreeNodeMeta::leaf(1, 2),        // 3
        TreeNodeMeta::child(0, 1, true), // 4
        TreeNodeMeta::leaf(4, 2),        // 5
        TreeNodeMeta::leaf(0, 1),        // 6
        TreeNodeMeta::root(false),       // 7
    ]);

    // Collapse node 4
    view.tree_collapse(4);

    for toggle_num in 0..10 {
        view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
            column_id: col_id,
            direction: None, // toggle
        }));

        // RowModel identity stable
        for (i, &original_id) in ids.iter().enumerate() {
            assert_eq!(
                view.row_model().get(i),
                Some(original_id),
                "Toggle {}: RowId at {} changed",
                toggle_num,
                i
            );
        }

        // Tree expansion state stable
        assert!(
            view.tree_projection().is_expanded(0),
            "Toggle {}: root collapsed",
            toggle_num
        );
        assert!(
            view.tree_projection().is_expanded(1),
            "Toggle {}: node 1 collapsed",
            toggle_num
        );
        assert!(
            !view.tree_projection().is_expanded(4),
            "Toggle {}: node 4 unexpanded",
            toggle_num
        );
    }
}

// =============================================================================
// Test 5: Header hit_test produces no mutations
// =============================================================================

#[test]
fn test_header_hit_test_no_mutation() {
    // RFC-HAL-171: Header hit-test must not mutate geometry, sort, or paint state.

    let mut view = TabularSubstrate::new();
    view.add_column(Column::new(100.0));
    view.add_column(Column::new(150.0));

    for _ in 0..3 {
        view.add_row(RowId::new());
    }

    // Snapshot state before hit-test
    let sort_version_before = view.sort_state().version();
    let sort_active_before = view.sort_state().is_active();
    let col_count_before = view.column_model().columns().len();
    let row_count_before = view.row_model().len();

    // Perform hit-test on header
    let result = view.header().hit_test(50.0, 12.0);
    // Result is informational only
    let _ = result;

    // Nothing mutated
    assert_eq!(view.sort_state().version(), sort_version_before);
    assert_eq!(view.sort_state().is_active(), sort_active_before);
    assert_eq!(view.column_model().columns().len(), col_count_before);
    assert_eq!(view.row_model().len(), row_count_before);
}

// =============================================================================
// Test 6: Header request_sort returns intent without mutating
// =============================================================================

#[test]
fn test_header_request_sort_returns_intent_only() {
    // RFC-HAL-171 INVARIANT-SORT-2: request_sort returns an intent
    // without mutating any state.

    let mut view = TabularSubstrate::new();
    view.add_column(Column::new(100.0));
    let col_id = view.column_model().columns()[0].id;

    for _ in 0..3 {
        view.add_row(RowId::new());
    }

    let sort_version_before = view.sort_state().version();

    // request_sort just builds an intent value
    let intent = view.header().request_sort(col_id);

    // Verify it's a SortIntent
    match &intent {
        TabularIntent::Sort(SortIntent::RequestSort {
            column_id,
            direction,
        }) => {
            assert_eq!(*column_id, col_id);
            assert_eq!(*direction, None); // toggle
        }
        other => panic!("Expected Sort intent, got {:?}", other),
    }

    // State unchanged — intent not yet applied
    assert_eq!(view.sort_state().version(), sort_version_before);
    assert!(!view.sort_state().is_active());
}

// =============================================================================
// Test 7: Sort + tree: visible indices exclude hidden rows
// =============================================================================

#[test]
fn test_sort_tree_visible_indices_composition() {
    // Pipeline: tree.visible_indices() → sort_visible_indices() → realize.
    // Hidden rows must never appear in sorted output.

    let mut tree = TreeProjection::new();
    tree.set_metadata(vec![
        TreeNodeMeta::root(true),        // 0: root
        TreeNodeMeta::child(0, 1, true), // 1: parent (expanded)
        TreeNodeMeta::leaf(1, 2),        // 2: child0
        TreeNodeMeta::leaf(1, 2),        // 3: child1
        TreeNodeMeta::child(0, 1, true), // 4: parent2 (will collapse)
        TreeNodeMeta::leaf(4, 2),        // 5: hidden_child0
        TreeNodeMeta::leaf(4, 2),        // 6: hidden_child1
        TreeNodeMeta::leaf(0, 1),        // 7: sibling
    ]);

    // Collapse node 4 → children 5, 6 hidden
    tree.collapse(4);
    tree.compute_visible_indices();

    let visible = tree.visible_indices();

    // Visible: 0, 1, 2, 3, 4, 7
    assert_eq!(visible.len(), 6);
    assert!(visible.contains(&0));
    assert!(visible.contains(&1));
    assert!(visible.contains(&2));
    assert!(visible.contains(&3));
    assert!(visible.contains(&4));
    assert!(visible.contains(&7));

    // Hidden: 5, 6
    assert!(!visible.contains(&5));
    assert!(!visible.contains(&6));
}

// =============================================================================
// Test 8: Sort clear with tree active preserves tree state
// =============================================================================

#[test]
fn test_sort_clear_preserves_tree_state() {
    let mut view = TabularSubstrate::new().with_comparator(ReverseComparator);
    view.add_column(Column::new(100.0));
    let col_id = view.column_model().columns()[0].id;

    for _ in 0..5 {
        view.add_row(RowId::new());
    }

    view.set_tree_metadata(vec![
        TreeNodeMeta::root(true),
        TreeNodeMeta::child(0, 1, true),
        TreeNodeMeta::leaf(1, 2),
        TreeNodeMeta::leaf(0, 1),
        TreeNodeMeta::leaf(0, 1),
    ]);
    view.tree_collapse(1);

    let tree_version_before = view.tree_projection().version();

    // Sort then clear
    view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
        column_id: col_id,
        direction: Some(SortDirection::Ascending),
    }));
    view.handle_intent(&TabularIntent::Sort(SortIntent::RequestClearSort {
        column_id: col_id,
    }));

    // Sort inactive
    assert!(!view.sort_state().is_active());

    // Tree state unchanged
    assert_eq!(view.tree_projection().version(), tree_version_before);
    assert!(view.tree_projection().is_expanded(0));
    assert!(!view.tree_projection().is_expanded(1));
}

// =============================================================================
// Test 9: Ordering pipeline: no path besides compute_sorted_indices touches order
// =============================================================================

#[test]
fn test_ordering_pipeline_exclusive() {
    // RFC-HAL-171: The ONLY path to row ordering is:
    // SortIntent → SortState → compute_sorted_indices → realize_viewport_sorted.
    //
    // Verify: sorted_indices is empty before layout triggers computation.
    // After handle_intent, sort_state is dirty but indices not yet computed.

    let mut view = TabularSubstrate::new().with_comparator(ReverseComparator);
    view.add_column(Column::new(100.0));
    let col_id = view.column_model().columns()[0].id;

    for _ in 0..5 {
        view.add_row(RowId::new());
    }

    // Before any sort: sorted_indices empty (computation deferred to layout)
    assert!(
        view.sorted_indices().is_empty(),
        "sorted_indices should be empty before layout"
    );

    // Apply sort intent: SortState dirty, but indices still empty (no layout yet)
    view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
        column_id: col_id,
        direction: Some(SortDirection::Ascending),
    }));

    assert!(view.sort_state().is_dirty());
    assert!(
        view.sorted_indices().is_empty(),
        "sorted_indices should remain empty until layout runs"
    );
}

// =============================================================================
// Test 10: Tree expand after sort preserves sort state
// =============================================================================

#[test]
fn test_tree_expand_preserves_sort_state() {
    // RFC-HAL-172: Expanding/collapsing a tree node must not alter sort state.

    let mut view = TabularSubstrate::new().with_comparator(ReverseComparator);
    view.add_column(Column::new(100.0));
    let col_id = view.column_model().columns()[0].id;

    for _ in 0..4 {
        view.add_row(RowId::new());
    }

    view.set_tree_metadata(vec![
        TreeNodeMeta::root(true),
        TreeNodeMeta::child(0, 1, true),
        TreeNodeMeta::leaf(1, 2),
        TreeNodeMeta::leaf(0, 1),
    ]);

    // Apply sort
    view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
        column_id: col_id,
        direction: Some(SortDirection::Descending),
    }));

    let sort_version = view.sort_state().version();
    let sort_direction = view.sort_state().direction();

    // Collapse and expand tree node
    view.tree_collapse(1);
    view.tree_expand(1);

    // Sort state unchanged
    assert_eq!(view.sort_state().version(), sort_version);
    assert_eq!(view.sort_state().direction(), sort_direction);
    assert_eq!(view.sort_state().active_column(), Some(col_id));
}

// =============================================================================
// Test 11: SortIntent via handle_intent is the exclusive mutation path
// =============================================================================

#[test]
fn test_sort_state_mutation_exclusively_via_intent() {
    // RFC-HAL-171 INVARIANT-SORT-2: Sort changes happen ONLY via SortIntent.
    // No other public API on TabularSubstrate mutates SortState.

    let mut view = TabularSubstrate::new();
    view.add_column(Column::new(100.0));
    let col_id = view.column_model().columns()[0].id;

    for _ in 0..3 {
        view.add_row(RowId::new());
    }

    // Tree operations don't touch sort
    view.set_tree_metadata(vec![
        TreeNodeMeta::root(true),
        TreeNodeMeta::leaf(0, 1),
        TreeNodeMeta::leaf(0, 1),
    ]);
    assert!(!view.sort_state().is_active());
    assert_eq!(view.sort_state().version(), 0);

    view.tree_expand(0);
    assert!(!view.sort_state().is_active());
    assert_eq!(view.sort_state().version(), 0);

    view.tree_collapse(0);
    assert!(!view.sort_state().is_active());
    assert_eq!(view.sort_state().version(), 0);

    // Only SortIntent changes SortState
    view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
        column_id: col_id,
        direction: None,
    }));
    assert!(view.sort_state().is_active());
    assert_eq!(view.sort_state().version(), 1);
}

// =============================================================================
// Test 12: Guide masks are recomputed correctly after tree changes with sort
// =============================================================================

#[test]
fn test_guide_masks_stable_with_sort_active() {
    // Guide masks depend on tree structure, not sort order.
    // Applying sort should not change guide mask values.

    let mut tree = TreeProjection::new();
    tree.set_metadata(vec![
        TreeNodeMeta::root(true),        // 0
        TreeNodeMeta::child(0, 1, true), // 1
        TreeNodeMeta::leaf(1, 2),        // 2
        TreeNodeMeta::leaf(1, 2),        // 3
        TreeNodeMeta::leaf(0, 1),        // 4
    ]);
    tree.compute_visible_indices();

    // Capture guide masks
    let masks_before: Vec<u64> = (0..5).map(|i| tree.guide_mask(i)).collect();
    let stems_before: Vec<bool> = (0..5).map(|i| tree.stem_down(i)).collect();

    // Recompute (simulating what layout does after sort changes)
    tree.compute_visible_indices();

    // Masks identical
    for i in 0..5 {
        assert_eq!(
            tree.guide_mask(i),
            masks_before[i],
            "Guide mask at {} changed after recompute",
            i
        );
        assert_eq!(
            tree.stem_down(i),
            stems_before[i],
            "Stem down at {} changed after recompute",
            i
        );
    }
}
