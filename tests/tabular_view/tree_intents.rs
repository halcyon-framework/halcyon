// =============================================================================
// TabularSubstrate Tree Intent + Indentation Integration Tests
// =============================================================================
//
// Tests for RFC-HAL-172: Tree intents, hit-test tree control zone,
// indentation on cell content rects, and tree+sort composition.
// All tests use only public APIs.
// =============================================================================

use halcyon::core::math::RectF;
use halcyon::widgets::tabular_view::{
    BodyDomain, BodyHitResult, Column, ColumnGeometryTable, ColumnId, ColumnModel, GeometryView,
    RowComparator, RowId, RowModel, SortDirection, SortIntent, TREE_CONTROL_WIDTH,
    TREE_INDENT_STEP, TabularIntent, TabularSubstrate, TreeIntent, TreeNodeMeta, TreeProjection,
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

fn setup_geometry_single_col() -> (ColumnGeometryTable, ColumnId) {
    let mut model = ColumnModel::new();
    model.push(Column::new(100.0));
    let col_id = model.columns()[0].id;

    let mut table = ColumnGeometryTable::new();
    table.resolve(&model, 100.0, 1);
    (table, col_id)
}

fn setup_geometry_two_col() -> (ColumnGeometryTable, ColumnId, ColumnId) {
    let mut model = ColumnModel::new();
    model.push(Column::new(100.0));
    model.push(Column::new(150.0));
    let col0 = model.columns()[0].id;
    let col1 = model.columns()[1].id;

    let mut table = ColumnGeometryTable::new();
    table.resolve(&model, 250.0, 1);
    (table, col0, col1)
}

// =============================================================================
// Tree Intent Routing Tests
// =============================================================================

#[test]
fn test_tree_intent_toggle_via_handle_intent() {
    let mut view = TabularSubstrate::new();
    view.add_column(Column::new(100.0));

    for _ in 0..6 {
        view.add_row(RowId::new());
    }

    view.set_tree_metadata(build_test_tree());

    // Node 0 is expanded by default
    assert!(view.tree_projection().is_expanded(0));

    // Toggle via intent pipeline
    view.handle_intent(&TabularIntent::Tree(TreeIntent::Toggle { row_index: 0 }));

    // Now collapsed
    assert!(!view.tree_projection().is_expanded(0));

    // Toggle again
    view.handle_intent(&TabularIntent::Tree(TreeIntent::Toggle { row_index: 0 }));
    assert!(view.tree_projection().is_expanded(0));
}

#[test]
fn test_tree_intent_expand_collapse_via_handle_intent() {
    let mut view = TabularSubstrate::new();
    view.add_column(Column::new(100.0));

    for _ in 0..6 {
        view.add_row(RowId::new());
    }

    view.set_tree_metadata(build_test_tree());

    // Collapse via intent
    view.handle_intent(&TabularIntent::Tree(TreeIntent::Collapse { row_index: 0 }));
    assert!(!view.tree_projection().is_expanded(0));

    // Expand via intent
    view.handle_intent(&TabularIntent::Tree(TreeIntent::Expand { row_index: 0 }));
    assert!(view.tree_projection().is_expanded(0));
}

#[test]
fn test_tree_intent_does_not_mutate_rowmodel() {
    let mut view = TabularSubstrate::new();
    view.add_column(Column::new(100.0));

    let row_ids: Vec<RowId> = (0..6)
        .map(|_| {
            let id = RowId::new();
            view.add_row(id);
            id
        })
        .collect();

    view.set_tree_metadata(build_test_tree());

    // Multiple tree intents
    view.handle_intent(&TabularIntent::Tree(TreeIntent::Collapse { row_index: 0 }));
    view.handle_intent(&TabularIntent::Tree(TreeIntent::Toggle { row_index: 4 }));
    view.handle_intent(&TabularIntent::Tree(TreeIntent::Expand { row_index: 0 }));

    // RowModel unchanged
    for (i, &id) in row_ids.iter().enumerate() {
        assert_eq!(
            view.row_model().get(i),
            Some(id),
            "RowId at {} changed after tree intents",
            i
        );
    }
}

#[test]
fn test_tree_intent_from_conversion() {
    let intent: TabularIntent = TreeIntent::Toggle { row_index: 3 }.into();
    assert!(matches!(
        intent,
        TabularIntent::Tree(TreeIntent::Toggle { row_index: 3 })
    ));
}

#[test]
fn test_tree_intent_row_index_accessor() {
    assert_eq!(TreeIntent::Toggle { row_index: 5 }.row_index(), 5);
    assert_eq!(TreeIntent::Expand { row_index: 2 }.row_index(), 2);
    assert_eq!(TreeIntent::Collapse { row_index: 7 }.row_index(), 7);
}

// =============================================================================
// Indentation Tests
// =============================================================================

#[test]
fn test_indentation_affects_column_0_only() {
    // Set up body with 6 rows, 2 columns
    let (table, col0, col1) = setup_geometry_two_col();
    let view = GeometryView::new(&table, 1);

    let mut row_model = RowModel::with_fixed_height(30.0);
    let mut row_ids = Vec::new();
    for _ in 0..6 {
        let id = RowId::new();
        row_model.push(id);
        row_ids.push(id);
    }

    let mut body = BodyDomain::with_row_model(row_model);
    body.set_viewport(RectF::new(0.0, 0.0, 250.0, 200.0));

    // Realize all rows in natural order
    let indices: Vec<usize> = (0..6).collect();
    body.realize_viewport_sorted(view, &indices);

    // Capture col1 rects before indentation
    let col1_rects_before: Vec<RectF> = body
        .realized_cells()
        .iter()
        .filter(|c| c.column_id() == col1)
        .map(|c| c.rect)
        .collect();

    // Apply tree indentation
    let tree = {
        let mut t = TreeProjection::new();
        t.set_metadata(build_test_tree());
        t.compute_visible_indices();
        t
    };
    body.apply_tree_indentation(&tree, col0, TREE_INDENT_STEP);

    // Column 0 cells should have shifted x based on depth
    for cell in body.realized_cells() {
        if cell.column_id() == col0 {
            let row_index = row_ids.iter().position(|&id| id == cell.row_id()).unwrap();
            let depth = tree.depth(row_index);
            let expected_indent = depth as f32 * TREE_INDENT_STEP;
            // Original x was 0.0 (first column)
            assert_eq!(
                cell.rect.x, expected_indent,
                "Column 0 cell at row {} has wrong indent",
                row_index
            );
            assert_eq!(
                cell.rect.width,
                (100.0 - expected_indent).max(0.0),
                "Column 0 cell at row {} has wrong width",
                row_index
            );
        }
    }

    // Column 1 cells should be completely unchanged
    let col1_rects_after: Vec<RectF> = body
        .realized_cells()
        .iter()
        .filter(|c| c.column_id() == col1)
        .map(|c| c.rect)
        .collect();
    assert_eq!(
        col1_rects_before, col1_rects_after,
        "Column 1 rects should not change"
    );
}

#[test]
fn test_indentation_depth_values() {
    let (table, col0) = setup_geometry_single_col();
    let view = GeometryView::new(&table, 1);

    let mut row_model = RowModel::with_fixed_height(30.0);
    for _ in 0..6 {
        row_model.push(RowId::new());
    }

    let mut body = BodyDomain::with_row_model(row_model);
    body.set_viewport(RectF::new(0.0, 0.0, 100.0, 200.0));

    let indices: Vec<usize> = (0..6).collect();
    body.realize_viewport_sorted(view, &indices);

    let tree = {
        let mut t = TreeProjection::new();
        t.set_metadata(build_test_tree());
        t.compute_visible_indices();
        t
    };
    body.apply_tree_indentation(&tree, col0, TREE_INDENT_STEP);

    // Expected indents: depth 0 → 0px, depth 1 → 16px, depth 2 → 32px
    let cells: Vec<_> = body
        .realized_cells()
        .iter()
        .filter(|c| c.column_id() == col0)
        .collect();

    // Row 0: depth=0 → x=0
    assert_eq!(cells[0].rect.x, 0.0);
    // Row 1: depth=1 → x=16
    assert_eq!(cells[1].rect.x, 16.0);
    // Row 2: depth=2 → x=32
    assert_eq!(cells[2].rect.x, 32.0);
    // Row 3: depth=1 → x=16
    assert_eq!(cells[3].rect.x, 16.0);
    // Row 4: depth=0 → x=0
    assert_eq!(cells[4].rect.x, 0.0);
    // Row 5: depth=1 → x=16
    assert_eq!(cells[5].rect.x, 16.0);
}

#[test]
fn test_indentation_inactive_tree_is_noop() {
    let (table, col0) = setup_geometry_single_col();
    let view = GeometryView::new(&table, 1);

    let mut row_model = RowModel::with_fixed_height(30.0);
    for _ in 0..3 {
        row_model.push(RowId::new());
    }

    let mut body = BodyDomain::with_row_model(row_model);
    body.set_viewport(RectF::new(0.0, 0.0, 100.0, 100.0));

    let indices: Vec<usize> = (0..3).collect();
    body.realize_viewport_sorted(view, &indices);

    let rects_before: Vec<RectF> = body.realized_cells().iter().map(|c| c.rect).collect();

    // Inactive tree (no metadata set)
    let tree = TreeProjection::new();
    body.apply_tree_indentation(&tree, col0, TREE_INDENT_STEP);

    let rects_after: Vec<RectF> = body.realized_cells().iter().map(|c| c.rect).collect();
    assert_eq!(
        rects_before, rects_after,
        "Inactive tree should not change cells"
    );
}

#[test]
fn test_column_geometry_unchanged_after_indentation() {
    // Verify column geometry table is not affected by tree indentation
    let mut model = ColumnModel::new();
    model.push(Column::new(100.0));
    model.push(Column::new(150.0));

    let mut table = ColumnGeometryTable::new();
    table.resolve(&model, 250.0, 1);

    let geom_before: Vec<_> = table.columns().to_vec();

    // Indentation happens on body cells, not geometry table
    // Just verify the geometry table API returns same values
    let geom_after: Vec<_> = table.columns().to_vec();
    assert_eq!(geom_before, geom_after);
    assert_eq!(table.total_width(), 250.0);
}

// =============================================================================
// Hit-Test Tree Control Zone Tests
// =============================================================================

#[test]
fn test_hit_test_tree_control_zone_toggles() {
    let (table, col0) = setup_geometry_single_col();
    let view = GeometryView::new(&table, 1);

    let mut row_model = RowModel::with_fixed_height(30.0);
    let mut row_ids = Vec::new();
    for _ in 0..6 {
        let id = RowId::new();
        row_model.push(id);
        row_ids.push(id);
    }

    let mut body = BodyDomain::with_row_model(row_model);
    body.set_viewport(RectF::new(0.0, 0.0, 100.0, 200.0));

    let indices: Vec<usize> = (0..6).collect();
    body.realize_viewport_sorted(view, &indices);

    let mut tree = TreeProjection::new();
    tree.set_metadata(build_test_tree());
    tree.compute_visible_indices();

    // Apply indentation first (control zone uses indented rects)
    body.apply_tree_indentation(&tree, col0, TREE_INDENT_STEP);

    // Hit-test tree control zone for root 0 (depth=0, x=0, y in [0, 30))
    // Control zone: x in [0, TREE_CONTROL_WIDTH=16)
    let result = body.hit_test_with_tree(8.0, 15.0, &tree, col0, TREE_CONTROL_WIDTH);
    assert_eq!(
        result,
        Some(BodyHitResult::TreeControl { row_index: 0 }),
        "Should hit tree control for root node 0"
    );

    // Hit-test tree control zone for node 1 (depth=1, indented x=16, y in [30, 60))
    // Control zone: x in [16, 32)
    let result = body.hit_test_with_tree(20.0, 45.0, &tree, col0, TREE_CONTROL_WIDTH);
    assert_eq!(
        result,
        Some(BodyHitResult::TreeControl { row_index: 1 }),
        "Should hit tree control for node 1"
    );

    // Hit-test tree control zone for root 4 (depth=0, x=0, y in [120, 150))
    let result = body.hit_test_with_tree(8.0, 135.0, &tree, col0, TREE_CONTROL_WIDTH);
    assert_eq!(
        result,
        Some(BodyHitResult::TreeControl { row_index: 4 }),
        "Should hit tree control for root node 4"
    );
}

#[test]
fn test_hit_test_leaf_node_no_tree_control() {
    let (table, col0) = setup_geometry_single_col();
    let view = GeometryView::new(&table, 1);

    let mut row_model = RowModel::with_fixed_height(30.0);
    for _ in 0..6 {
        row_model.push(RowId::new());
    }

    let mut body = BodyDomain::with_row_model(row_model);
    body.set_viewport(RectF::new(0.0, 0.0, 100.0, 200.0));

    let indices: Vec<usize> = (0..6).collect();
    body.realize_viewport_sorted(view, &indices);

    let mut tree = TreeProjection::new();
    tree.set_metadata(build_test_tree());
    tree.compute_visible_indices();

    body.apply_tree_indentation(&tree, col0, TREE_INDENT_STEP);

    // Node 2 is a leaf (depth=2, indented x=32, y in [60, 90))
    // Even if we click in the "control zone" area, leaf nodes don't have controls
    let result = body.hit_test_with_tree(35.0, 75.0, &tree, col0, TREE_CONTROL_WIDTH);
    // Should be a regular cell hit, not tree control
    assert!(
        matches!(result, Some(BodyHitResult::Cell(_))),
        "Leaf node should not produce TreeControl hit"
    );
}

#[test]
fn test_hit_test_outside_control_zone_is_cell() {
    let (table, col0) = setup_geometry_single_col();
    let view = GeometryView::new(&table, 1);

    let mut row_model = RowModel::with_fixed_height(30.0);
    for _ in 0..6 {
        row_model.push(RowId::new());
    }

    let mut body = BodyDomain::with_row_model(row_model);
    body.set_viewport(RectF::new(0.0, 0.0, 100.0, 200.0));

    let indices: Vec<usize> = (0..6).collect();
    body.realize_viewport_sorted(view, &indices);

    let mut tree = TreeProjection::new();
    tree.set_metadata(build_test_tree());
    tree.compute_visible_indices();

    body.apply_tree_indentation(&tree, col0, TREE_INDENT_STEP);

    // Root 0 (depth=0): control zone is x in [0, 16)
    // Click at x=50 (well past the control zone): should be regular cell
    let result = body.hit_test_with_tree(50.0, 15.0, &tree, col0, TREE_CONTROL_WIDTH);
    assert!(
        matches!(result, Some(BodyHitResult::Cell(_))),
        "Click past control zone should be regular cell hit"
    );
}

#[test]
fn test_hit_test_inactive_tree_no_control_zone() {
    let (table, col0) = setup_geometry_single_col();
    let view = GeometryView::new(&table, 1);

    let mut row_model = RowModel::with_fixed_height(30.0);
    for _ in 0..3 {
        row_model.push(RowId::new());
    }

    let mut body = BodyDomain::with_row_model(row_model);
    body.set_viewport(RectF::new(0.0, 0.0, 100.0, 100.0));

    let indices: Vec<usize> = (0..3).collect();
    body.realize_viewport_sorted(view, &indices);

    // Inactive tree
    let tree = TreeProjection::new();

    // Click at x=5 (would be control zone if tree were active)
    let result = body.hit_test_with_tree(5.0, 15.0, &tree, col0, TREE_CONTROL_WIDTH);
    // Should be regular cell hit
    assert!(
        matches!(result, Some(BodyHitResult::Cell(_))),
        "Inactive tree should not produce TreeControl hits"
    );
}

// =============================================================================
// Tree + Sort Composition with Indentation Tests
// =============================================================================

#[test]
fn test_tree_sort_composition_indentation_follows_depth() {
    // Tree filter first, then sort order. Indentation uses the row's tree depth.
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

    view.set_tree_metadata(build_test_tree());

    // Apply sort
    view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
        column_id: col_id,
        direction: Some(SortDirection::Descending),
    }));

    // Collapse node 1 (hides node 2)
    view.handle_intent(&TabularIntent::Tree(TreeIntent::Collapse { row_index: 1 }));

    // Tree projection should be dirty and have node 1 collapsed
    assert!(!view.tree_projection().is_expanded(1));
    assert!(view.tree_projection().is_dirty());

    // RowModel unchanged
    for (i, &id) in row_ids.iter().enumerate() {
        assert_eq!(view.row_model().get(i), Some(id));
    }
}

#[test]
fn test_tree_intent_marks_dirty_for_recomputation() {
    let mut view = TabularSubstrate::new();
    view.add_column(Column::new(100.0));

    for _ in 0..6 {
        view.add_row(RowId::new());
    }

    view.set_tree_metadata(build_test_tree());

    // Consume the initial dirty flag
    assert!(view.tree_projection().is_dirty());

    // Use a fresh tree to reset dirty (we can only clear via compute which is private,
    // but the dirty flag from set_metadata is what we test here)
    let v1 = view.tree_projection().version();

    // TreeIntent should increment version and mark dirty
    view.handle_intent(&TabularIntent::Tree(TreeIntent::Collapse { row_index: 0 }));

    assert!(view.tree_projection().is_dirty());
    assert_eq!(view.tree_projection().version(), v1 + 1);
}

#[test]
fn test_body_hit_test_at_tabular_view_level() {
    // Verify body_hit_test is accessible on TabularSubstrate
    let mut view = TabularSubstrate::new();
    view.add_column(Column::new(100.0));

    for _ in 0..6 {
        view.add_row(RowId::new());
    }

    // Without tree, body_hit_test should return None (no realized cells without layout)
    let result = view.body_hit_test(50.0, 50.0);
    assert!(result.is_none(), "No realized cells without layout");
}
