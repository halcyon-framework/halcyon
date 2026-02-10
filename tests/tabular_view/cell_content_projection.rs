// =============================================================================
// RFC-HAL-173: Cell Content Projection Integration Tests
// =============================================================================
//
// Tests for cell content projection contract.
// All tests use only public APIs.
//
// INV-173-2: content_rect copied directly from CellProjection.rect.
// INV-173-3: Content projections exist IFF row realized AND column visible.
// INV-173-4: Idempotent — same inputs produce same output.
// INV-173-5: No geometry mutation.
// INV-173-6: Tree indentation lockstep with realized_cells.
// =============================================================================

use halcyon::core::math::RectF;
use halcyon::widgets::tabular_view::{
    BodyDomain, Column, ColumnGeometryTable, ColumnModel, GeometryView, RowId, RowModel,
    TreeNodeMeta, TreeProjection,
};

fn setup_geometry() -> (ColumnModel, ColumnGeometryTable) {
    let mut model = ColumnModel::new();
    model.push(Column::new(100.0));
    model.push(Column::new(150.0));

    let mut table = ColumnGeometryTable::new();
    table.resolve(&model, 250.0, 1);
    (model, table)
}

fn setup_body(row_count: usize) -> BodyDomain {
    let mut row_model = RowModel::with_fixed_height(30.0);
    for _ in 0..row_count {
        row_model.push(RowId::new());
    }

    let mut body = BodyDomain::with_row_model(row_model);
    body.set_viewport(RectF::new(0.0, 24.0, 300.0, 100.0));
    body
}

// =============================================================================
// INV-173-2: content_rect == realized_cells[i].rect
// =============================================================================

#[test]
fn test_content_rect_matches_realized_cells() {
    let (_model, table) = setup_geometry();
    let view = GeometryView::new(&table, 1);
    let mut body = setup_body(10);

    let indices: Vec<usize> = (0..10).collect();
    body.realize_viewport_sorted(view, &indices);

    let cells = body.realized_cells();
    let projections = body.content_projections();

    assert!(!cells.is_empty());
    for (i, (cell, proj)) in cells.iter().zip(projections.iter()).enumerate() {
        assert_eq!(
            proj.content_rect, cell.rect,
            "content_rect mismatch at index {}",
            i
        );
        assert_eq!(
            proj.cell_id, cell.cell_id,
            "cell_id mismatch at index {}",
            i
        );
    }
}

// =============================================================================
// INV-173-2: Count equality
// =============================================================================

#[test]
fn test_content_projection_count() {
    let (_model, table) = setup_geometry();
    let view = GeometryView::new(&table, 1);
    let mut body = setup_body(10);

    let indices: Vec<usize> = (0..10).collect();
    body.realize_viewport_sorted(view, &indices);

    assert_eq!(
        body.content_projections().len(),
        body.realized_cells().len(),
        "content_projections count must equal realized_cells count"
    );
}

// =============================================================================
// INV-173-4: Identity stability across scroll
// =============================================================================

#[test]
fn test_identity_stability_across_scroll() {
    let (_model, table) = setup_geometry();
    let mut body = setup_body(20);

    // Realize at scroll=0
    let indices: Vec<usize> = (0..20).collect();
    let view = GeometryView::new(&table, 1);
    body.realize_viewport_sorted(view, &indices);

    // Capture cell_ids for first realized row
    let first_row_id = body.realized_rows()[0].row_id;
    let first_projections: Vec<_> = body
        .content_projections()
        .iter()
        .filter(|p| p.cell_id.row_id == first_row_id)
        .copied()
        .collect();

    // Scroll down then back
    body.set_scroll_y(90.0);
    let view2 = GeometryView::new(&table, 1);
    body.realize_viewport_sorted(view2, &indices);

    body.set_scroll_y(0.0);
    let view3 = GeometryView::new(&table, 1);
    body.realize_viewport_sorted(view3, &indices);

    // Same row should produce same cell_ids
    let restored: Vec<_> = body
        .content_projections()
        .iter()
        .filter(|p| p.cell_id.row_id == first_row_id)
        .copied()
        .collect();

    assert_eq!(first_projections.len(), restored.len());
    for (a, b) in first_projections.iter().zip(restored.iter()) {
        assert_eq!(a.cell_id, b.cell_id);
    }
}

// =============================================================================
// INV-173-3: Teardown on scroll out
// =============================================================================

#[test]
fn test_teardown_on_scroll_out() {
    let (_model, table) = setup_geometry();
    let mut body = setup_body(20);

    let indices: Vec<usize> = (0..20).collect();
    let view = GeometryView::new(&table, 1);
    body.realize_viewport_sorted(view, &indices);

    let count_before = body.content_projections().len();
    assert!(count_before > 0);

    // Scroll far past all rows (all rows unrealized)
    body.set_scroll_y(10000.0);
    let view2 = GeometryView::new(&table, 1);
    body.realize_viewport_sorted(view2, &indices);

    assert_eq!(
        body.content_projections().len(),
        0,
        "scrolled-out rows must produce no projections"
    );
}

// =============================================================================
// INV-173-3: Teardown on column hide
// =============================================================================

#[test]
fn test_teardown_on_column_hide() {
    let mut model = ColumnModel::new();
    let col_a = Column::new(100.0);
    model.push(col_a);
    let col_b = Column::new(150.0);
    let col_b_id = col_b.id;
    model.push(col_b);

    let mut table = ColumnGeometryTable::new();
    table.resolve(&model, 250.0, 1);

    let mut body = setup_body(5);
    let indices: Vec<usize> = (0..5).collect();

    let view = GeometryView::new(&table, 1);
    body.realize_viewport_sorted(view, &indices);

    let count_2col = body.content_projections().len();
    // 2 columns × realized_rows
    assert_eq!(count_2col, body.realized_rows().len() * 2);

    // Hide column B, re-resolve geometry
    model.set_visible(col_b_id, false);
    let mut table2 = ColumnGeometryTable::new();
    table2.resolve(&model, 100.0, 2); // visible: col_a only = 100

    let view2 = GeometryView::new(&table2, 2);
    body.realize_viewport_sorted(view2, &indices);

    let count_1col = body.content_projections().len();
    // 1 column × realized_rows
    assert_eq!(count_1col, body.realized_rows().len() * 1);
    assert!(count_1col < count_2col);
}

// =============================================================================
// INV-173-3: Teardown on tree collapse
// =============================================================================

#[test]
fn test_teardown_on_tree_collapse() {
    let (_model, table) = setup_geometry();

    let mut row_model = RowModel::with_fixed_height(30.0);
    for _ in 0..6 {
        row_model.push(RowId::new());
    }

    let mut body = BodyDomain::with_row_model(row_model);
    body.set_viewport(RectF::new(0.0, 24.0, 300.0, 300.0)); // Large viewport

    // Tree: root(expanded) → 3 children, then root(expanded) → 1 child
    let mut tree = TreeProjection::new();
    tree.set_metadata(vec![
        TreeNodeMeta::root(true),         // 0: expanded
        TreeNodeMeta::child(0, 1, false), // 1: leaf child of 0
        TreeNodeMeta::child(0, 1, false), // 2: leaf child of 0
        TreeNodeMeta::child(0, 1, false), // 3: leaf child of 0
        TreeNodeMeta::root(true),         // 4: expanded
        TreeNodeMeta::child(4, 1, false), // 5: leaf child of 4
    ]);
    tree.compute_visible_indices();

    // All 6 visible
    let view = GeometryView::new(&table, 1);
    body.realize_viewport_sorted(view, tree.visible_indices());
    let count_expanded = body.content_projections().len();
    assert_eq!(count_expanded, 6 * 2); // 6 rows × 2 columns

    // Collapse row 0 — rows 1,2,3 become hidden
    tree.collapse(0);
    tree.compute_visible_indices();
    assert_eq!(tree.visible_indices().len(), 3); // rows 0, 4, 5

    let view2 = GeometryView::new(&table, 1);
    body.realize_viewport_sorted(view2, tree.visible_indices());
    let count_collapsed = body.content_projections().len();
    assert_eq!(count_collapsed, 3 * 2); // 3 rows × 2 columns
}

// =============================================================================
// INV-173-5: No geometry mutation
// =============================================================================

#[test]
fn test_no_geometry_mutation() {
    let mut model = ColumnModel::new();
    model.push(Column::new(100.0));
    model.push(Column::new(150.0));

    let mut table = ColumnGeometryTable::new();
    table.resolve(&model, 250.0, 1);

    // Snapshot geometry before
    let columns_before: Vec<_> = table.columns().to_vec();

    let view = GeometryView::new(&table, 1);
    let mut body = setup_body(10);
    let indices: Vec<usize> = (0..10).collect();
    body.realize_viewport_sorted(view, &indices);

    // Verify content projections exist
    assert!(!body.content_projections().is_empty());

    // Geometry unchanged
    let columns_after = table.columns();
    assert_eq!(columns_before.len(), columns_after.len());
    for (before, after) in columns_before.iter().zip(columns_after.iter()) {
        assert_eq!(before.column_id, after.column_id);
        assert_eq!(before.x_offset, after.x_offset);
        assert_eq!(before.width, after.width);
    }
}

// =============================================================================
// INV-173-6: Tree indentation lockstep
// =============================================================================

#[test]
fn test_tree_indentation_applied() {
    let mut model = ColumnModel::new();
    let col_a = Column::new(200.0);
    let col_a_id = col_a.id;
    model.push(col_a);

    let mut table = ColumnGeometryTable::new();
    table.resolve(&model, 200.0, 1);

    let mut row_model = RowModel::with_fixed_height(30.0);
    for _ in 0..3 {
        row_model.push(RowId::new());
    }

    let mut body = BodyDomain::with_row_model(row_model);
    body.set_viewport(RectF::new(0.0, 24.0, 200.0, 200.0));

    let mut tree = TreeProjection::new();
    tree.set_metadata(vec![
        TreeNodeMeta::root(true),         // depth 0
        TreeNodeMeta::child(0, 1, false), // depth 1
        TreeNodeMeta::leaf(0, 1),         // depth 1
    ]);
    tree.compute_visible_indices();

    let view = GeometryView::new(&table, 1);
    body.realize_viewport_sorted(view, tree.visible_indices());

    // Apply tree indentation
    let indent_step = 20.0;
    body.apply_tree_indentation(&tree, col_a_id, indent_step);

    // After indentation, content_projections must still match realized_cells
    let cells = body.realized_cells();
    let projections = body.content_projections();

    assert_eq!(cells.len(), projections.len());
    for (cell, proj) in cells.iter().zip(projections.iter()) {
        assert_eq!(
            proj.content_rect, cell.rect,
            "lockstep violated after tree indentation"
        );
    }
}

// =============================================================================
// INV-173-4: Idempotent realization
// =============================================================================

#[test]
fn test_idempotent_realization() {
    let (_model, table) = setup_geometry();
    let mut body = setup_body(10);
    let indices: Vec<usize> = (0..10).collect();

    // Realize once
    let view = GeometryView::new(&table, 1);
    body.realize_viewport_sorted(view, &indices);
    let first: Vec<_> = body.content_projections().to_vec();

    // Realize again with same state
    let view2 = GeometryView::new(&table, 1);
    body.realize_viewport_sorted(view2, &indices);
    let second: Vec<_> = body.content_projections().to_vec();

    assert_eq!(first.len(), second.len());
    for (a, b) in first.iter().zip(second.iter()) {
        assert_eq!(a.cell_id, b.cell_id);
        assert_eq!(a.content_rect, b.content_rect);
    }
}

// =============================================================================
// INV-173-3: Empty model produces no projections
// =============================================================================

#[test]
fn test_empty_model() {
    let (_model, table) = setup_geometry();

    // Empty row model
    let row_model = RowModel::with_fixed_height(30.0);
    let mut body = BodyDomain::with_row_model(row_model);
    body.set_viewport(RectF::new(0.0, 24.0, 300.0, 100.0));

    let view = GeometryView::new(&table, 1);
    body.realize_viewport_sorted(view, &[]);

    assert_eq!(body.content_projections().len(), 0);
    assert_eq!(body.realized_cells().len(), 0);
}

#[test]
fn test_empty_column_model() {
    let model = ColumnModel::new();
    let mut table = ColumnGeometryTable::new();
    table.resolve(&model, 300.0, 1);

    let mut body = setup_body(5);
    let indices: Vec<usize> = (0..5).collect();

    let view = GeometryView::new(&table, 1);
    body.realize_viewport_sorted(view, &indices);

    assert_eq!(body.content_projections().len(), 0);
    assert_eq!(body.realized_cells().len(), 0);
}
