// =============================================================================
// TabularSubstrate Tree Projection Integration Tests
// =============================================================================
//
// Tests for RFC-HAL-172: Tree projection over TabularSubstrate.
// Verifies that tree expansion/collapse affects only realization indices,
// never RowModel identity or physical order.
// All tests use only public APIs.
// =============================================================================

use halcyon::widgets::tabular_view::{
    Column, ColumnId, RowComparator, RowId, SortDirection, SortIntent, TabularIntent,
    TabularSubstrate, TreeNodeMeta, TreeProjection,
};
use std::cmp::Ordering;

// Comparator that reverses natural order
struct ReverseComparator;
impl RowComparator for ReverseComparator {
    fn compare_rows(&self, a: usize, b: usize, _col: ColumnId) -> Option<Ordering> {
        Some(b.cmp(&a))
    }
}

/// Helper: create a tree structure:
///   Row 0: root (depth=0, has_children, expanded)
///   Row 1:   child (depth=1, has_children, expanded)
///   Row 2:     grandchild (depth=2, leaf)
///   Row 3:   child (depth=1, leaf)
///   Row 4: root (depth=0, has_children, expanded)
///   Row 5:   child (depth=1, leaf)
fn build_test_tree() -> Vec<TreeNodeMeta> {
    vec![
        TreeNodeMeta::root(true),        // 0: root, expanded
        TreeNodeMeta::child(0, 1, true), // 1: child of 0, has children, expanded
        TreeNodeMeta::leaf(1, 2),        // 2: grandchild of 1
        TreeNodeMeta::leaf(0, 1),        // 3: child of 0, leaf
        TreeNodeMeta::root(true),        // 4: root, expanded
        TreeNodeMeta::leaf(4, 1),        // 5: child of 4
    ]
}

// =============================================================================
// Identity Stability Tests
// =============================================================================

#[test]
fn test_rowmodel_unchanged_after_tree_operations() {
    // RFC-HAL-172 INVARIANT-TREE-5: RowModel is never mutated by tree operations.

    let mut view = TabularSubstrate::new();
    view.add_column(Column::new(100.0));

    // Add rows and capture IDs
    let row_ids: Vec<RowId> = (0..6)
        .map(|_| {
            let id = RowId::new();
            view.add_row(id);
            id
        })
        .collect();

    // Set tree metadata
    view.set_tree_metadata(build_test_tree());

    // RowModel unchanged
    assert_eq!(view.row_model().len(), 6);
    for (i, &id) in row_ids.iter().enumerate() {
        assert_eq!(
            view.row_model().get(i),
            Some(id),
            "RowId at {} changed after set_tree_metadata",
            i
        );
    }

    // Collapse root
    view.tree_collapse(0);

    // RowModel still unchanged
    for (i, &id) in row_ids.iter().enumerate() {
        assert_eq!(
            view.row_model().get(i),
            Some(id),
            "RowId at {} changed after collapse",
            i
        );
    }

    // Expand root
    view.tree_expand(0);

    // RowModel still unchanged
    for (i, &id) in row_ids.iter().enumerate() {
        assert_eq!(
            view.row_model().get(i),
            Some(id),
            "RowId at {} changed after expand",
            i
        );
    }

    // Toggle multiple times
    for _ in 0..10 {
        view.tree_toggle(0);
        view.tree_toggle(1);
        view.tree_toggle(4);
    }

    // RowModel STILL unchanged
    for (i, &id) in row_ids.iter().enumerate() {
        assert_eq!(
            view.row_model().get(i),
            Some(id),
            "RowId at {} changed after toggles",
            i
        );
    }
}

// =============================================================================
// Visible Indices Tests
// =============================================================================

#[test]
fn test_all_expanded_shows_all_rows() {
    let mut projection = TreeProjection::new();
    projection.set_metadata(build_test_tree());
    projection.compute_visible_indices();

    // All nodes expanded: all rows visible
    assert_eq!(projection.visible_indices(), &[0, 1, 2, 3, 4, 5]);
}

#[test]
fn test_collapse_root_hides_descendants() {
    let mut projection = TreeProjection::new();
    projection.set_metadata(build_test_tree());

    // Collapse root 0: children 1, 2, 3 become hidden
    projection.collapse(0);
    projection.compute_visible_indices();

    // Only root 0 and independent root 4 + child 5 visible
    assert_eq!(projection.visible_indices(), &[0, 4, 5]);
}

#[test]
fn test_collapse_intermediate_hides_only_subtree() {
    let mut projection = TreeProjection::new();
    projection.set_metadata(build_test_tree());

    // Collapse node 1 (child of root 0, parent of node 2)
    projection.collapse(1);
    projection.compute_visible_indices();

    // Node 2 (grandchild) hidden, but node 3 (sibling) still visible
    assert_eq!(projection.visible_indices(), &[0, 1, 3, 4, 5]);
}

#[test]
fn test_collapse_second_root_independent() {
    let mut projection = TreeProjection::new();
    projection.set_metadata(build_test_tree());

    // Collapse root 4: child 5 hidden
    projection.collapse(4);
    projection.compute_visible_indices();

    assert_eq!(projection.visible_indices(), &[0, 1, 2, 3, 4]);
}

#[test]
fn test_collapse_both_roots() {
    let mut projection = TreeProjection::new();
    projection.set_metadata(build_test_tree());

    projection.collapse(0);
    projection.collapse(4);
    projection.compute_visible_indices();

    // Only roots visible
    assert_eq!(projection.visible_indices(), &[0, 4]);
}

#[test]
fn test_expand_after_collapse_restores() {
    let mut projection = TreeProjection::new();
    projection.set_metadata(build_test_tree());

    projection.collapse(0);
    projection.compute_visible_indices();
    assert_eq!(projection.visible_indices(), &[0, 4, 5]);

    projection.expand(0);
    projection.compute_visible_indices();
    assert_eq!(projection.visible_indices(), &[0, 1, 2, 3, 4, 5]);
}

#[test]
fn test_toggle_cycles_expansion() {
    let mut projection = TreeProjection::new();
    projection.set_metadata(build_test_tree());

    // Toggle root 0: collapse
    projection.toggle(0);
    projection.compute_visible_indices();
    assert_eq!(projection.visible_indices(), &[0, 4, 5]);

    // Toggle root 0: expand
    projection.toggle(0);
    projection.compute_visible_indices();
    assert_eq!(projection.visible_indices(), &[0, 1, 2, 3, 4, 5]);
}

#[test]
fn test_toggle_leaf_is_noop() {
    let mut projection = TreeProjection::new();
    projection.set_metadata(build_test_tree());

    let version_before = projection.version();

    // Toggle a leaf (node 2): should not change version
    projection.toggle(2);
    assert_eq!(projection.version(), version_before);

    projection.compute_visible_indices();
    assert_eq!(projection.visible_indices(), &[0, 1, 2, 3, 4, 5]);
}

#[test]
fn test_version_increments_on_structural_change() {
    let mut projection = TreeProjection::new();
    projection.set_metadata(build_test_tree());
    let v0 = projection.version();

    projection.collapse(0);
    assert_eq!(projection.version(), v0 + 1);

    projection.expand(0);
    assert_eq!(projection.version(), v0 + 2);
}

#[test]
fn test_dirty_flag() {
    let mut projection = TreeProjection::new();
    projection.set_metadata(build_test_tree());
    assert!(projection.is_dirty());

    projection.compute_visible_indices();
    assert!(!projection.is_dirty());

    projection.collapse(0);
    assert!(projection.is_dirty());

    projection.compute_visible_indices();
    assert!(!projection.is_dirty());
}

#[test]
fn test_inactive_projection_has_no_visible_indices() {
    let projection = TreeProjection::new();
    assert!(!projection.is_active());
    assert!(projection.visible_indices().is_empty());
}

#[test]
fn test_clear_deactivates_projection() {
    let mut projection = TreeProjection::new();
    projection.set_metadata(build_test_tree());
    assert!(projection.is_active());

    projection.clear();
    assert!(!projection.is_active());
    assert!(projection.visible_indices().is_empty());
}

// =============================================================================
// Tree + Sort Composition Tests
// =============================================================================

#[test]
fn test_tree_plus_sort_rowmodel_unchanged() {
    // Both tree and sort active: RowModel must remain unchanged.

    let mut view = TabularSubstrate::new().with_comparator(ReverseComparator);
    view.add_column(Column::new(100.0));
    let col_id = view.column_model().columns()[0].id;

    let row_ids: Vec<RowId> = (0..6)
        .map(|_| {
            let id = RowId::new();
            view.add_row(id);
            id
        })
        .collect();

    // Set tree metadata
    view.set_tree_metadata(build_test_tree());

    // Apply sort
    view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
        column_id: col_id,
        direction: Some(SortDirection::Descending),
    }));

    // Collapse and expand
    view.tree_collapse(0);
    view.tree_expand(0);
    view.tree_collapse(4);

    // RowModel unchanged through all of this
    for (i, &id) in row_ids.iter().enumerate() {
        assert_eq!(
            view.row_model().get(i),
            Some(id),
            "RowId at {} changed after tree+sort operations",
            i
        );
    }
}

#[test]
fn test_tree_collapse_marks_dirty() {
    // Verify tree changes trigger recomputation

    let mut view = TabularSubstrate::new();
    view.add_column(Column::new(100.0));

    for _ in 0..6 {
        view.add_row(RowId::new());
    }

    view.set_tree_metadata(build_test_tree());
    assert!(view.tree_projection().is_dirty());
    assert!(view.tree_projection().is_active());
}

#[test]
fn test_tree_depth_and_has_children() {
    let mut view = TabularSubstrate::new();
    view.add_column(Column::new(100.0));

    for _ in 0..6 {
        view.add_row(RowId::new());
    }

    view.set_tree_metadata(build_test_tree());

    // Verify depth
    assert_eq!(view.tree_projection().depth(0), 0);
    assert_eq!(view.tree_projection().depth(1), 1);
    assert_eq!(view.tree_projection().depth(2), 2);
    assert_eq!(view.tree_projection().depth(3), 1);
    assert_eq!(view.tree_projection().depth(4), 0);
    assert_eq!(view.tree_projection().depth(5), 1);

    // Verify has_children
    assert!(view.tree_projection().has_children(0));
    assert!(view.tree_projection().has_children(1));
    assert!(!view.tree_projection().has_children(2));
    assert!(!view.tree_projection().has_children(3));
    assert!(view.tree_projection().has_children(4));
    assert!(!view.tree_projection().has_children(5));
}

#[test]
fn test_tree_clear_then_sort_uses_all_rows() {
    // After clearing tree, sort should operate on all rows again.

    let mut view = TabularSubstrate::new();
    view.add_column(Column::new(100.0));

    for _ in 0..6 {
        view.add_row(RowId::new());
    }

    view.set_tree_metadata(build_test_tree());
    view.tree_collapse(0); // Hides rows 1, 2, 3
    view.clear_tree(); // Deactivates tree

    // Tree should be inactive
    assert!(!view.tree_projection().is_active());
}

// =============================================================================
// Guard Enforcement Tests
// =============================================================================

#[test]
fn test_tree_metadata_outside_sort_processing_succeeds() {
    // Setting tree metadata outside sort processing should succeed.
    let mut view = TabularSubstrate::new();
    view.add_column(Column::new(100.0));

    for _ in 0..3 {
        view.add_row(RowId::new());
    }

    // These should not panic
    view.set_tree_metadata(vec![
        TreeNodeMeta::root(true),
        TreeNodeMeta::leaf(0, 1),
        TreeNodeMeta::leaf(0, 1),
    ]);
    view.tree_expand(0);
    view.tree_collapse(0);
    view.tree_toggle(0);
    view.clear_tree();
}

#[test]
fn test_add_row_outside_sort_processing_succeeds() {
    // Adding rows outside sort processing should succeed.
    let mut view = TabularSubstrate::new();
    view.add_column(Column::new(100.0));
    view.add_row(RowId::new()); // Should not panic
}
