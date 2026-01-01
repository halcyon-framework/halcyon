// ListView Tests (extracted from list_view.rs)
//
// All Stage 1-11 tests for ListView column geometry, hit-testing, resize state machine,
// interaction routing, and column interaction intents.
//
// These tests require internal access to:
// - `resize_pointer_x` field
// - `columns` field
// - `layout_performed` field
// - `prepare_test_geometry()` (pub(crate) #[cfg(test)] method)

use crate::core::math::{Point, RectF};
use crate::model::{ColumnId, ColumnIndex, ColumnStructureDirective};
use crate::widgets::list_view::*;

/// Test: Column geometry computation produces correct results.
#[test]
fn test_column_geometry_basic() {
    let columns = vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
        ColumnDef::new(3, 200.0, ""),
    ];

    let geom = ComputedColumnGeometry::compute(&columns, 0.0, 800.0);

    // Verify visible column count.
    assert_eq!(
        geom.visible_columns.len(),
        3,
        "Should have 3 visible columns"
    );

    // Verify column positions are monotonically increasing.
    for i in 1..geom.visible_columns.len() {
        assert!(
            geom.visible_columns[i].x > geom.visible_columns[i - 1].x,
            "Column positions must be monotonically increasing"
        );
    }

    // Verify separator count = visible_columns.len() - 1.
    assert_eq!(
        geom.separators.len(),
        geom.visible_columns.len() - 1,
        "Separators count must equal visible_columns - 1"
    );

    // Verify separators are at trailing edges.
    for (i, sep) in geom.separators.iter().enumerate() {
        let col = &geom.visible_columns[i];
        let expected_x = col.x + col.w;
        assert!(
            (sep.x - expected_x).abs() < 0.01,
            "Separator {} x ({}) should match column {} trailing edge ({})",
            i,
            sep.x,
            i,
            expected_x
        );
    }

    // Verify total width.
    assert!(
        (geom.total_width - 450.0).abs() < 0.01,
        "Total width should be 450"
    );
}

/// Test: Hidden columns are excluded from geometry.
#[test]
fn test_column_geometry_hidden() {
    let columns = vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::hidden(2, 150.0, ""), // Hidden
        ColumnDef::new(3, 200.0, ""),
    ];

    let geom = ComputedColumnGeometry::compute(&columns, 0.0, 800.0);

    // Only 2 visible columns.
    assert_eq!(geom.visible_columns.len(), 2);

    // Hidden column ID should not appear.
    assert!(!geom.visible_columns.iter().any(|c| c.col_id == ColumnId(2)));

    // Separators = visible - 1 = 1.
    assert_eq!(geom.separators.len(), 1);
}

/// Test: Horizontal scroll offset is applied correctly.
#[test]
fn test_column_geometry_h_scroll() {
    let columns = vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")];

    let geom_no_scroll = ComputedColumnGeometry::compute(&columns, 0.0, 800.0);
    let geom_scrolled = ComputedColumnGeometry::compute(&columns, 50.0, 800.0);

    // Scrolled geometry should have columns shifted left by 50px.
    assert!(
        (geom_scrolled.visible_columns[0].x - (geom_no_scroll.visible_columns[0].x - 50.0)).abs()
            < 0.01,
        "H-scroll should shift columns left"
    );
}

/// Test: Layout rects partition height correctly.
#[test]
fn test_layout_rect_partitioning() {
    // Given a ListView size and band heights:
    let total_height = 600.0;
    let header_h = 40.0;
    let footer_h = 30.0;

    // Body height = remaining.
    let body_h = total_height - header_h - footer_h;

    // Header rect: y=0..header_h
    let header_rect = RectF::new(0.0, 0.0, 800.0, header_h);
    assert!((header_rect.y - 0.0).abs() < 0.01);
    assert!((header_rect.height - header_h).abs() < 0.01);

    // Body rect: y=header_h..(h-footer_h)
    let body_rect = RectF::new(0.0, header_h, 800.0, body_h);
    assert!((body_rect.y - header_h).abs() < 0.01);
    assert!((body_rect.height - body_h).abs() < 0.01);

    // Footer rect: y=(h-footer_h)..h
    let footer_rect = RectF::new(0.0, header_h + body_h, 800.0, footer_h);
    assert!((footer_rect.y - (total_height - footer_h)).abs() < 0.01);
    assert!((footer_rect.height - footer_h).abs() < 0.01);

    // Verify non-overlapping: each rect's y range doesn't overlap.
    assert!(header_rect.y + header_rect.height <= body_rect.y + 0.01);
    assert!(body_rect.y + body_rect.height <= footer_rect.y + 0.01);

    // Verify exact partition: header + body + footer = total.
    let sum = header_rect.height + body_rect.height + footer_rect.height;
    assert!(
        (sum - total_height).abs() < 0.01,
        "Rects must exactly partition height"
    );
}

/// Test: Empty columns produce valid (empty) geometry.
#[test]
fn test_column_geometry_empty() {
    let columns: Vec<ColumnDef> = vec![];
    let geom = ComputedColumnGeometry::compute(&columns, 0.0, 800.0);

    assert_eq!(geom.visible_columns.len(), 0);
    assert_eq!(geom.separators.len(), 0);
    assert!((geom.total_width - 0.0).abs() < 0.01);
}

// ========================================================================
// Column Hit-Testing Tests (Stage 1 + Stage 1.5)
// ========================================================================

/// Default test layout width for geometry computation.
const TEST_LAYOUT_WIDTH: f32 = 800.0;

/// Helper: Create a ListView for hit-testing with geometry prepared.
///
/// Stage 1.5: Tests must go through the layout path. This helper:
/// 1. Creates ListView with columns
/// 2. Calls prepare_test_geometry() to compute frame-local geometry
/// 3. Returns ListView ready for hit_test_column() calls
///
/// This ensures tests use the same geometry computation as layout().
fn make_test_listview(columns: Vec<ColumnDef>, header_height: f32) -> ListView {
    let mut lv = ListView::new(header_height, 30.0);
    lv.set_columns(columns);
    // Stage 1.5: Prepare geometry so hit_test_column() works.
    // Stage 42D: Pass layout_width for geometry invalidation tracking.
    lv.prepare_test_geometry(header_height, TEST_LAYOUT_WIDTH);
    lv
}

/// Helper: Create a ListView with h_scroll_offset for hit-testing.
fn make_test_listview_scrolled(
    columns: Vec<ColumnDef>,
    header_height: f32,
    h_scroll_offset: f32,
) -> ListView {
    let mut lv = ListView::new(header_height, 30.0);
    lv.set_columns(columns);
    lv.set_h_scroll_offset(h_scroll_offset);
    // Stage 1.5: Prepare geometry so hit_test_column() works.
    // Stage 42D: Pass layout_width for geometry invalidation tracking.
    lv.prepare_test_geometry(header_height, TEST_LAYOUT_WIDTH);
    lv
}

/// Test: Hit in cell zone returns Cell.
#[test]
fn test_hit_test_cell_zone() {
    let lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 100.0, "")],
        40.0,
    );

    // Center of first column, within header height.
    let hit = lv.hit_test_column(Point::new(50.0, 20.0));
    assert!(hit.is_some());
    let hit = hit.unwrap();
    match hit {
        ListViewHit::ColumnHeader {
            column_id,
            column_index,
            zone,
        } => {
            assert_eq!(column_id, ColumnId(1));
            assert_eq!(column_index, ColumnIndex(0));
            assert_eq!(zone, ColumnHeaderZone::Cell);
        }
    }
}

/// Test: Hit in resize-right zone returns ResizeRight.
#[test]
fn test_hit_test_resize_right_zone() {
    let lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 100.0, "")],
        40.0,
    );

    // Near right edge of first column (within margin).
    let hit = lv.hit_test_column(Point::new(98.0, 20.0));
    assert!(hit.is_some());
    let hit = hit.unwrap();
    match hit {
        ListViewHit::ColumnHeader {
            column_id, zone, ..
        } => {
            assert_eq!(column_id, ColumnId(1));
            assert_eq!(zone, ColumnHeaderZone::ResizeRight);
        }
    }
}

/// Test: Hit in resize-left zone returns ResizeLeft (not first column).
#[test]
fn test_hit_test_resize_left_zone() {
    let lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 100.0, "")],
        40.0,
    );

    // Near left edge of second column (within margin).
    let hit = lv.hit_test_column(Point::new(102.0, 20.0));
    assert!(hit.is_some());
    let hit = hit.unwrap();
    match hit {
        ListViewHit::ColumnHeader {
            column_id, zone, ..
        } => {
            assert_eq!(column_id, ColumnId(2));
            assert_eq!(zone, ColumnHeaderZone::ResizeLeft);
        }
    }
}

/// Test: First column has no ResizeLeft zone.
#[test]
fn test_hit_test_first_column_no_resize_left() {
    let lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 100.0, "")],
        40.0,
    );

    // Near left edge of first column - should be Cell, not ResizeLeft.
    let hit = lv.hit_test_column(Point::new(2.0, 20.0));
    assert!(hit.is_some());
    let hit = hit.unwrap();
    match hit {
        ListViewHit::ColumnHeader {
            column_id, zone, ..
        } => {
            assert_eq!(column_id, ColumnId(1));
            assert_eq!(zone, ColumnHeaderZone::Cell);
        }
    }
}

/// Test: Last column has no ResizeRight zone.
#[test]
fn test_hit_test_last_column_no_resize_right() {
    let lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 100.0, "")],
        40.0,
    );

    // Near right edge of last column - should be Cell, not ResizeRight.
    let hit = lv.hit_test_column(Point::new(198.0, 20.0));
    assert!(hit.is_some());
    let hit = hit.unwrap();
    match hit {
        ListViewHit::ColumnHeader {
            column_id, zone, ..
        } => {
            assert_eq!(column_id, ColumnId(2));
            assert_eq!(zone, ColumnHeaderZone::Cell);
        }
    }
}

/// Test: Hit outside header height returns None.
#[test]
fn test_hit_test_outside_header() {
    let lv = make_test_listview(vec![ColumnDef::new(1, 100.0, "")], 40.0);

    // Below header (in body region).
    assert!(lv.hit_test_column(Point::new(50.0, 45.0)).is_none());

    // Above header (negative y).
    assert!(lv.hit_test_column(Point::new(50.0, -5.0)).is_none());
}

/// Test: Hit outside column bounds returns None.
#[test]
fn test_hit_test_outside_columns() {
    let lv = make_test_listview(vec![ColumnDef::new(1, 100.0, "")], 40.0);

    // Past trailing edge of last column.
    assert!(lv.hit_test_column(Point::new(150.0, 20.0)).is_none());

    // Before leading edge (when scrolled).
    // Stage 1.5: Use make_test_listview_scrolled to properly prepare geometry.
    let lv_scrolled = make_test_listview_scrolled(vec![ColumnDef::new(1, 100.0, "")], 40.0, 50.0);
    assert!(
        lv_scrolled
            .hit_test_column(Point::new(-60.0, 20.0))
            .is_none()
    );
}

/// Test: Empty columns returns None.
#[test]
fn test_hit_test_empty_columns() {
    let lv = make_test_listview(vec![], 40.0);
    assert!(lv.hit_test_column(Point::new(50.0, 20.0)).is_none());
}

/// Test: H-scroll offset affects hit zones correctly.
#[test]
fn test_hit_test_with_h_scroll() {
    // Stage 1.5: Use make_test_listview_scrolled to properly prepare geometry.
    let lv = make_test_listview_scrolled(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 100.0, "")],
        40.0,
        50.0,
    );

    // Column 1 now starts at x=-50, ends at x=50.
    // Column 2 now starts at x=50, ends at x=150.

    // Hit at x=25 should be in column 1.
    let hit = lv.hit_test_column(Point::new(25.0, 20.0));
    assert!(hit.is_some());
    match hit.unwrap() {
        ListViewHit::ColumnHeader { column_id, .. } => {
            assert_eq!(column_id, ColumnId(1));
        }
    }

    // Hit at x=75 should be in column 2.
    let hit = lv.hit_test_column(Point::new(75.0, 20.0));
    assert!(hit.is_some());
    match hit.unwrap() {
        ListViewHit::ColumnHeader { column_id, .. } => {
            assert_eq!(column_id, ColumnId(2));
        }
    }
}

/// Test: ColumnIndex is visual position, not ColumnId.
#[test]
fn test_hit_test_column_index_is_visual() {
    // Column IDs are 5, 3, 7 - but indices should be 0, 1, 2.
    let lv = make_test_listview(
        vec![
            ColumnDef::new(5, 100.0, ""),
            ColumnDef::new(3, 100.0, ""),
            ColumnDef::new(7, 100.0, ""),
        ],
        40.0,
    );

    // Hit middle column.
    let hit = lv.hit_test_column(Point::new(150.0, 20.0));
    assert!(hit.is_some());
    match hit.unwrap() {
        ListViewHit::ColumnHeader {
            column_id,
            column_index,
            ..
        } => {
            assert_eq!(column_id, ColumnId(3)); // ID=3
            assert_eq!(column_index, ColumnIndex(1)); // Visual index=1
        }
    }
}

// ========================================================================
// Column Resize State Machine Tests (Stage 2)
// ========================================================================

/// Test: begin_resize captures initial state correctly.
#[test]
fn test_resize_begin_captures_state() {
    let mut lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    assert!(!lv.is_resizing());

    // Begin resize on column 0, right edge.
    let started = lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
    assert!(started);
    assert!(lv.is_resizing());

    // Verify captured state.
    let state = lv.active_resize().unwrap();
    assert_eq!(state.target_column_index, ColumnIndex(0));
    assert_eq!(state.edge, ResizeEdge::Right);
    assert_eq!(state.initial_pointer_x, 95.0);
    assert_eq!(state.initial_widths.len(), 2);
    assert_eq!(state.initial_widths.get(0), Some(100.0));
    assert_eq!(state.initial_widths.get(1), Some(150.0));
}

/// Test: begin_resize fails when already resizing.
#[test]
fn test_resize_begin_fails_when_active() {
    let mut lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    // Start first resize.
    assert!(lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0));

    // Try to start second resize - should fail.
    assert!(!lv.begin_resize(ColumnIndex(1), ResizeEdge::Right, 245.0));
}

/// Test: begin_resize fails with invalid column index.
#[test]
fn test_resize_begin_fails_invalid_column() {
    let mut lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    // Column index 5 doesn't exist.
    assert!(!lv.begin_resize(ColumnIndex(5), ResizeEdge::Right, 100.0));
}

/// Test: begin_resize fails for left edge of first column.
#[test]
fn test_resize_begin_fails_first_column_left_edge() {
    let mut lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    // Left edge of first column has no separator.
    assert!(!lv.begin_resize(ColumnIndex(0), ResizeEdge::Left, 5.0));
}

/// Test: compute_proposed_widths returns None when not resizing.
#[test]
fn test_resize_compute_none_when_inactive() {
    let lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    assert!(lv.compute_proposed_widths(200.0).is_none());
}

/// Test: compute_proposed_widths with positive delta (right edge).
#[test]
fn test_resize_compute_positive_delta_right_edge() {
    let mut lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    // Begin resize at x=95, right edge of column 0.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);

    // Move pointer right by 20px.
    let proposal = lv.compute_proposed_widths(115.0).unwrap();

    // Column 0 should be wider by 20px.
    assert_eq!(proposal.resized_index, ColumnIndex(0));
    assert!((proposal.delta - 20.0).abs() < 0.01);
    assert!((proposal.widths[0] - 120.0).abs() < 0.01);
    assert!((proposal.widths[1] - 150.0).abs() < 0.01); // Unchanged
    assert!(!proposal.was_clamped);
}

/// Test: compute_proposed_widths with negative delta (right edge).
#[test]
fn test_resize_compute_negative_delta_right_edge() {
    let mut lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    // Begin resize at x=95, right edge of column 0.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);

    // Move pointer left by 30px.
    let proposal = lv.compute_proposed_widths(65.0).unwrap();

    // Column 0 should be narrower by 30px.
    assert_eq!(proposal.resized_index, ColumnIndex(0));
    assert!((proposal.delta - (-30.0)).abs() < 0.01);
    assert!((proposal.widths[0] - 70.0).abs() < 0.01);
    assert!(!proposal.was_clamped);
}

/// Test: compute_proposed_widths clamps to minimum width.
#[test]
fn test_resize_compute_clamps_to_minimum() {
    let mut lv = make_test_listview(
        vec![ColumnDef::new(1, 50.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    // Begin resize at x=45, right edge of column 0.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 45.0);

    // Move pointer left by 100px - would make column negative.
    let proposal = lv.compute_proposed_widths(-55.0).unwrap();

    // Should clamp to MIN_COLUMN_WIDTH_PX.
    assert!((proposal.widths[0] - MIN_COLUMN_WIDTH_PX).abs() < 0.01);
    assert!(proposal.was_clamped);
}

/// Test: compute_proposed_widths with left edge (resizes previous column).
#[test]
fn test_resize_compute_left_edge() {
    let mut lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    // Begin resize at x=105, left edge of column 1.
    // This resizes column 0 (the column to the left of the separator).
    lv.begin_resize(ColumnIndex(1), ResizeEdge::Left, 105.0);

    // Move pointer right by 20px (shrinks column 0).
    let proposal = lv.compute_proposed_widths(125.0).unwrap();

    // Column 0 should be narrower by 20px.
    assert_eq!(proposal.resized_index, ColumnIndex(0));
    assert!((proposal.widths[0] - 80.0).abs() < 0.01);
    assert!((proposal.widths[1] - 150.0).abs() < 0.01); // Unchanged
}

/// Test: cancel_resize clears state without side effects.
#[test]
fn test_resize_cancel_clears_state() {
    let mut lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    // Begin resize.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
    assert!(lv.is_resizing());

    // Cancel.
    lv.cancel_resize();
    assert!(!lv.is_resizing());
    assert!(lv.compute_proposed_widths(200.0).is_none());
}

/// Test: resize state captures only visible columns.
#[test]
fn test_resize_snapshot_visible_only() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::hidden(2, 150.0, ""), // Hidden
        ColumnDef::new(3, 200.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Begin resize on visible column 1 (which is column ID 3, index 1 in visible).
    lv.begin_resize(ColumnIndex(1), ResizeEdge::Right, 295.0);

    let state = lv.active_resize().unwrap();
    // Snapshot should have 2 visible columns only.
    assert_eq!(state.initial_widths.len(), 2);
    assert_eq!(state.initial_widths.get(0), Some(100.0));
    assert_eq!(state.initial_widths.get(1), Some(200.0));
}

/// Test: same inputs produce same outputs (pure function).
#[test]
fn test_resize_compute_is_pure() {
    let mut lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);

    // Call twice with same input.
    let proposal1 = lv.compute_proposed_widths(115.0).unwrap();
    let proposal2 = lv.compute_proposed_widths(115.0).unwrap();

    // Results should be identical.
    assert_eq!(proposal1.widths, proposal2.widths);
    assert_eq!(proposal1.resized_index, proposal2.resized_index);
    assert!((proposal1.delta - proposal2.delta).abs() < 0.01);
    assert_eq!(proposal1.was_clamped, proposal2.was_clamped);
}

/// Test: ResizeInteractionState.resized_column_index() returns correct index.
#[test]
fn test_resize_state_resized_column_index() {
    let columns = vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")];

    // Right edge of column 0 resizes column 0.
    let state = ResizeInteractionState::new(ColumnIndex(0), ResizeEdge::Right, 95.0, &columns);
    assert_eq!(state.resized_column_index(), Some(ColumnIndex(0)));

    // Left edge of column 1 resizes column 0.
    let state = ResizeInteractionState::new(ColumnIndex(1), ResizeEdge::Left, 105.0, &columns);
    assert_eq!(state.resized_column_index(), Some(ColumnIndex(0)));

    // Left edge of column 0 returns None (invalid).
    let state = ResizeInteractionState::new(ColumnIndex(0), ResizeEdge::Left, 5.0, &columns);
    assert_eq!(state.resized_column_index(), None);
}

// ========================================================================
// Column Resize Commit Tests (Stage 3)
// ========================================================================

/// Test: commit_resize applies width to column model.
#[test]
fn test_commit_resize_applies_width() {
    let mut lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    // Begin resize on column 0, right edge at x=95.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);

    // Move pointer right by 20px.
    lv.update_resize_position(115.0);

    // Commit.
    let committed = lv.commit_resize();
    assert!(committed);

    // Column 0 should now be 120px (100 + 20).
    assert!((lv.columns[0].width - 120.0).abs() < 0.01);
    // Column 1 unchanged.
    assert!((lv.columns[1].width - 150.0).abs() < 0.01);
}

/// Test: commit_resize clears resize state.
#[test]
fn test_commit_resize_clears_state() {
    let mut lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
    assert!(lv.is_resizing());

    lv.update_resize_position(115.0);
    lv.commit_resize();

    // Resize state should be cleared.
    assert!(!lv.is_resizing());
    assert!(lv.active_resize().is_none());
}

/// Test: commit_resize returns false when no resize active.
#[test]
fn test_commit_resize_returns_false_when_inactive() {
    let mut lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    // No resize started.
    let committed = lv.commit_resize();
    assert!(!committed);
}

/// Test: commit_resize leaves hidden columns unchanged.
#[test]
fn test_commit_resize_hidden_unchanged() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::hidden(2, 999.0, ""), // Hidden column with distinctive width
        ColumnDef::new(3, 200.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Resize visible column 0 (model index 0).
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
    lv.update_resize_position(115.0);
    lv.commit_resize();

    // Hidden column should be completely unchanged.
    assert!((lv.columns[1].width - 999.0).abs() < 0.01);
    assert!(!lv.columns[1].visible);
}

/// Test: commit_resize invalidates layout (layout_performed = false).
#[test]
fn test_commit_resize_invalidates_layout() {
    let mut lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    // Geometry was prepared by make_test_listview.
    assert!(lv.layout_performed);

    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
    lv.update_resize_position(115.0);
    lv.commit_resize();

    // Layout should be invalidated.
    assert!(!lv.layout_performed);
}

/// Test: commit_resize after clamped resize applies clamped value.
#[test]
fn test_commit_resize_applies_clamped_value() {
    let mut lv = make_test_listview(
        vec![ColumnDef::new(1, 50.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    // Begin resize at x=45, right edge of column 0.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 45.0);

    // Move pointer left by 100px - would make column negative.
    lv.update_resize_position(-55.0);

    // Commit.
    lv.commit_resize();

    // Column 0 should be clamped to MIN_COLUMN_WIDTH_PX.
    assert!((lv.columns[0].width - MIN_COLUMN_WIDTH_PX).abs() < 0.01);
}

/// Test: commit_resize with left edge resizes correct column.
#[test]
fn test_commit_resize_left_edge() {
    let mut lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    // Begin resize at left edge of column 1 (resizes column 0).
    lv.begin_resize(ColumnIndex(1), ResizeEdge::Left, 105.0);

    // Move pointer right by 20px (shrinks column 0).
    lv.update_resize_position(125.0);

    lv.commit_resize();

    // Column 0 should be 80px (100 - 20).
    assert!((lv.columns[0].width - 80.0).abs() < 0.01);
    // Column 1 unchanged.
    assert!((lv.columns[1].width - 150.0).abs() < 0.01);
}

/// Test: visual_to_model_index maps correctly with hidden columns.
#[test]
fn test_visual_to_model_index() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),    // Model 0, Visual 0
        ColumnDef::hidden(2, 150.0, ""), // Model 1, not visible
        ColumnDef::new(3, 200.0, ""),    // Model 2, Visual 1
        ColumnDef::hidden(4, 50.0, ""),  // Model 3, not visible
        ColumnDef::new(5, 175.0, ""),    // Model 4, Visual 2
    ]);

    // Visual 0 → Model 0
    assert_eq!(lv.visual_to_model_index(0), Some(0));
    // Visual 1 → Model 2 (skipped hidden at model 1)
    assert_eq!(lv.visual_to_model_index(1), Some(2));
    // Visual 2 → Model 4 (skipped hidden at model 1 and 3)
    assert_eq!(lv.visual_to_model_index(2), Some(4));
    // Visual 3 → None (out of bounds)
    assert_eq!(lv.visual_to_model_index(3), None);
}

/// Test: commit_resize with hidden columns maps to correct model index.
#[test]
fn test_commit_resize_with_hidden_columns_correct_mapping() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),    // Model 0, Visual 0
        ColumnDef::hidden(2, 150.0, ""), // Model 1, not visible
        ColumnDef::new(3, 200.0, ""),    // Model 2, Visual 1
    ]);
    lv.prepare_test_geometry(40.0);

    // Resize visual column 1 (which is model index 2).
    lv.begin_resize(ColumnIndex(1), ResizeEdge::Right, 295.0);
    lv.update_resize_position(315.0); // +20px

    lv.commit_resize();

    // Model 0 (visual 0) unchanged.
    assert!((lv.columns[0].width - 100.0).abs() < 0.01);
    // Model 1 (hidden) unchanged.
    assert!((lv.columns[1].width - 150.0).abs() < 0.01);
    // Model 2 (visual 1) resized to 220px.
    assert!((lv.columns[2].width - 220.0).abs() < 0.01);
}

/// Test: second commit after first commit returns false.
#[test]
fn test_commit_resize_twice_returns_false() {
    let mut lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
    lv.update_resize_position(115.0);

    // First commit succeeds.
    assert!(lv.commit_resize());
    // Second commit fails (no active resize).
    assert!(!lv.commit_resize());
}

// ========================================================================
// Resize → Layout → Geometry Reconciliation Tests (Stage 4)
// ========================================================================
//
// These tests verify the closed, deterministic pipeline:
// resize → commit → layout → paint
//
// INV-LV-RESIZE-LAYOUT-1: Layout recomputes geometry exactly once.
// INV-LV-RESIZE-LAYOUT-2: No stale or partially-updated geometry observed.
// INV-LV-RESIZE-SCROLL-1: Scroll state is untouched by resize.

/// Test: resize → commit → layout updates geometry everywhere.
///
/// INV-LV-RESIZE-LAYOUT-1: After commit, the simulated layout (prepare_test_geometry)
/// recomputes geometry and stores it in frame_column_geometry.
#[test]
fn test_stage4_resize_commit_layout_updates_geometry() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
        ColumnDef::new(3, 200.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Initial geometry: col widths = 100, 150, 200.
    let geom = lv.column_geometry();
    assert_eq!(geom.visible_columns.len(), 3);
    assert!((geom.visible_columns[0].w - 100.0).abs() < 0.01);
    assert!((geom.visible_columns[1].w - 150.0).abs() < 0.01);
    assert!((geom.visible_columns[2].w - 200.0).abs() < 0.01);

    // Resize column 0 from 100 to 130.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
    lv.update_resize_position(125.0); // +30px delta
    lv.commit_resize();

    // Layout invalidated by commit.
    assert!(!lv.is_layout_performed());

    // Simulate layout (recomputes geometry).
    lv.prepare_test_geometry(40.0);

    // Geometry should now reflect new width.
    let geom = lv.column_geometry();
    assert!((geom.visible_columns[0].w - 130.0).abs() < 0.01);
    assert!((geom.visible_columns[1].w - 150.0).abs() < 0.01);
    assert!((geom.visible_columns[2].w - 200.0).abs() < 0.01);
}

/// Test: geometry matches column model widths exactly after layout.
///
/// INV-LV-RESIZE-LAYOUT-1: Geometry is computed from column model.
/// FORBID-LV-RESIZE-LAYOUT-1: No other source of geometry.
#[test]
fn test_stage4_geometry_matches_column_model() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 80.0, ""),
        ColumnDef::new(2, 120.0, ""),
        ColumnDef::new(3, 175.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Resize column 1 from 120 to 90.
    lv.begin_resize(ColumnIndex(1), ResizeEdge::Right, 195.0);
    lv.update_resize_position(165.0); // -30px delta
    lv.commit_resize();

    // Model should be updated.
    assert!((lv.columns[1].width - 90.0).abs() < 0.01);

    // Simulate layout.
    lv.prepare_test_geometry(40.0);

    // Geometry should exactly match model.
    let geom = lv.column_geometry();
    for (i, col_geom) in geom.visible_columns.iter().enumerate() {
        let model_width = lv.columns[i].width;
        assert!(
            (col_geom.w - model_width).abs() < 0.01,
            "Geometry column {} width {} should match model width {}",
            i,
            col_geom.w,
            model_width
        );
    }
}

/// Test: scroll offsets before and after resize are identical.
///
/// INV-LV-RESIZE-SCROLL-1: Resize does NOT mutate h_scroll_offset.
#[test]
fn test_stage4_scroll_offset_unchanged_after_resize() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.set_h_scroll_offset(50.0);
    lv.prepare_test_geometry(40.0);

    let scroll_before = lv.h_scroll_offset();
    assert!((scroll_before - 50.0).abs() < 0.01);

    // Perform resize.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
    lv.update_resize_position(115.0);
    lv.commit_resize();

    // Scroll offset must be unchanged.
    let scroll_after_commit = lv.h_scroll_offset();
    assert!(
        (scroll_after_commit - scroll_before).abs() < 0.01,
        "Scroll offset should not change after commit"
    );

    // Simulate layout.
    lv.prepare_test_geometry(40.0);

    // Scroll offset still unchanged after layout.
    let scroll_after_layout = lv.h_scroll_offset();
    assert!(
        (scroll_after_layout - scroll_before).abs() < 0.01,
        "Scroll offset should not change after layout"
    );
}

/// Test: header/body/footer see identical column widths.
///
/// This test verifies that prepare_test_geometry (simulating layout) produces
/// geometry that would be propagated identically to all zones.
/// Since we don't have the full widget tree in tests, we verify that:
/// 1. frame_column_geometry is the single source of truth
/// 2. Geometry total_width matches sum of column widths
///
/// INV-LV-RESIZE-LAYOUT-2: All consumers see same geometry.
#[test]
fn test_stage4_all_zones_see_identical_geometry() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
        ColumnDef::new(3, 200.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Resize column 0.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
    lv.update_resize_position(145.0); // +50px
    lv.commit_resize();
    lv.prepare_test_geometry(40.0);

    // Get the single geometry that would be propagated to all zones.
    let geom = lv.column_geometry();

    // Verify total_width equals sum of individual widths.
    let sum: f32 = geom.visible_columns.iter().map(|c| c.w).sum();
    assert!(
        (geom.total_width - sum).abs() < 0.01,
        "total_width {} should equal sum of widths {}",
        geom.total_width,
        sum
    );

    // Verify column X positions are monotonically increasing and contiguous.
    for i in 1..geom.visible_columns.len() {
        let prev = &geom.visible_columns[i - 1];
        let curr = &geom.visible_columns[i];
        let expected_x = prev.x + prev.w;
        assert!(
            (curr.x - expected_x).abs() < 0.01,
            "Column {} x ({}) should equal prev column trailing edge ({})",
            i,
            curr.x,
            expected_x
        );
    }
}

/// Test: column_geometry() panics in debug if layout not performed.
///
/// INV-LV-RESIZE-LAYOUT-2: Guard against stale geometry access.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "column_geometry() called before layout()")]
fn test_stage4_geometry_access_before_layout_panics() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![ColumnDef::new(1, 100.0, "")]);
    // Do NOT call prepare_test_geometry.
    let _ = lv.column_geometry();
}

/// Test: is_layout_performed() reflects state correctly.
#[test]
fn test_stage4_is_layout_performed_flag() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![ColumnDef::new(1, 100.0, "")]);

    // Initially false.
    assert!(!lv.is_layout_performed());

    // After prepare_test_geometry (simulating layout), true.
    lv.prepare_test_geometry(40.0);
    assert!(lv.is_layout_performed());

    // After commit_resize, false again.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
    lv.update_resize_position(115.0);
    lv.commit_resize();
    assert!(!lv.is_layout_performed());

    // After layout again, true.
    lv.prepare_test_geometry(40.0);
    assert!(lv.is_layout_performed());
}

/// Test: separators are correctly positioned after resize.
///
/// Separators are derived from column geometry; they must update after resize.
/// INV-LV-COLS-2: Separators derived only from column geometry.
#[test]
fn test_stage4_separators_updated_after_resize() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Initial separator at x = 100 (trailing edge of col 0).
    let geom = lv.column_geometry();
    assert_eq!(geom.separators.len(), 1);
    assert!((geom.separators[0].x - 100.0).abs() < 0.01);

    // Resize column 0 to 120.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
    lv.update_resize_position(115.0); // +20px
    lv.commit_resize();
    lv.prepare_test_geometry(40.0);

    // Separator should now be at x = 120.
    let geom = lv.column_geometry();
    assert!((geom.separators[0].x - 120.0).abs() < 0.01);
}

// ========================================================================
// Stage 5 Tests: Interaction Routing & Cursor Semantics
// ========================================================================

/// Test: Hover intent is resolved correctly from cell zone.
///
/// INV-LV-INTERACT-1: Hit-testing is descriptive; intent is decided centrally.
#[test]
fn test_stage5_hover_intent_from_cell_zone() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Point in center of first column cell (away from resize margins).
    let point = Point::new(50.0, 20.0);
    let interaction = lv.resolve_interaction(point);

    match interaction {
        ListViewInteraction::HoverColumnHeader {
            column_id,
            column_index,
        } => {
            assert_eq!(column_id, ColumnId(1));
            assert_eq!(column_index, ColumnIndex(0));
        }
        _ => panic!("Expected HoverColumnHeader, got {:?}", interaction),
    }
}

/// Test: Resize intent is resolved correctly from resize zones.
///
/// INV-LV-INTERACT-1: Hit-testing is descriptive; intent is decided centrally.
#[test]
fn test_stage5_resize_intent_from_resize_zone() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Point near right edge of first column (within resize margin).
    // First column right edge is at x=100, so x=98 is in ResizeRight zone.
    let point = Point::new(98.0, 20.0);
    let interaction = lv.resolve_interaction(point);

    match interaction {
        ListViewInteraction::Resize { column_id, edge } => {
            assert_eq!(column_id, ColumnId(1)); // Column 1 being resized
            assert_eq!(edge, ResizeEdge::Right);
        }
        _ => panic!("Expected Resize, got {:?}", interaction),
    }
}

/// Test: Resize intent for left edge zone.
///
/// Left edge of column N resizes column N-1.
#[test]
fn test_stage5_resize_intent_left_edge() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Point near left edge of second column.
    // Second column starts at x=100, so x=101 is in ResizeLeft zone.
    let point = Point::new(101.0, 20.0);
    let interaction = lv.resolve_interaction(point);

    match interaction {
        ListViewInteraction::Resize { column_id, edge } => {
            assert_eq!(column_id, ColumnId(2)); // Hit column 2
            assert_eq!(edge, ResizeEdge::Left);
        }
        _ => panic!("Expected Resize with Left edge, got {:?}", interaction),
    }
}

/// Test: During active resize, hover intents are suppressed.
///
/// INV-LV-INTERACT-2: While resize is active, only resize interactions allowed.
#[test]
fn test_stage5_resize_suppresses_hover() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Start resize on column 0.
    assert!(lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0));
    assert!(lv.is_resizing());

    // Point that would normally be HoverColumnHeader (center of column 1).
    let hover_point = Point::new(175.0, 20.0);

    // During resize, this should return Resize, not Hover.
    let interaction = lv.resolve_interaction(hover_point);

    match interaction {
        ListViewInteraction::Resize { column_id, edge } => {
            // The resize is on column 0 (ColumnId 1).
            assert_eq!(column_id, ColumnId(1));
            assert_eq!(edge, ResizeEdge::Right);
        }
        _ => panic!(
            "INV-LV-INTERACT-2 violation: expected Resize during active resize, got {:?}",
            interaction
        ),
    }
}

/// Test: During active resize, only resize intent is returned regardless of point.
///
/// INV-LV-INTERACT-2: Point is irrelevant during active resize.
#[test]
fn test_stage5_resize_exclusivity_any_point() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Start resize.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);

    // Test various points - all should return Resize.
    let points = vec![
        Point::new(50.0, 20.0),  // Cell center
        Point::new(175.0, 20.0), // Another cell
        Point::new(98.0, 20.0),  // Resize zone
        Point::new(-10.0, 20.0), // Outside columns
    ];

    for point in points {
        let interaction = lv.resolve_interaction(point);
        assert!(
            matches!(interaction, ListViewInteraction::Resize { .. }),
            "INV-LV-INTERACT-2: all points should return Resize during active resize, got {:?} for {:?}",
            interaction,
            point
        );
    }
}

/// Test: Cursor mapping - resize gets resize cursor.
///
/// INV-LV-INTERACT-3: Cursor from interaction intent, not ad-hoc.
#[test]
fn test_stage5_cursor_for_resize() {
    let lv = ListView::new(40.0, 30.0);

    let interaction = ListViewInteraction::Resize {
        column_id: ColumnId(1),
        edge: ResizeEdge::Right,
    };

    let cursor = lv.cursor_for_interaction(&interaction);
    assert_eq!(cursor, ListViewCursor::ColResize);
}

/// Test: Cursor mapping - hover gets default cursor.
///
/// INV-LV-INTERACT-3: Cursor from interaction intent, not ad-hoc.
#[test]
fn test_stage5_cursor_for_hover() {
    let lv = ListView::new(40.0, 30.0);

    let interaction = ListViewInteraction::HoverColumnHeader {
        column_id: ColumnId(1),
        column_index: ColumnIndex(0),
    };

    let cursor = lv.cursor_for_interaction(&interaction);
    assert_eq!(cursor, ListViewCursor::Default);
}

/// Test: Cursor mapping - none gets default cursor.
///
/// INV-LV-INTERACT-3: Cursor from interaction intent, not ad-hoc.
#[test]
fn test_stage5_cursor_for_none() {
    let lv = ListView::new(40.0, 30.0);

    let interaction = ListViewInteraction::None;

    let cursor = lv.cursor_for_interaction(&interaction);
    assert_eq!(cursor, ListViewCursor::Default);
}

/// Test: No interaction is returned outside header region.
///
/// Points below header should return None.
#[test]
fn test_stage5_no_interaction_outside_header() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Point below header (y >= header_height).
    let point = Point::new(50.0, 50.0);
    let interaction = lv.resolve_interaction(point);

    assert_eq!(interaction, ListViewInteraction::None);
}

/// Test: No interaction is returned outside column bounds.
///
/// Points past trailing edge of columns should return None.
#[test]
fn test_stage5_no_interaction_outside_columns() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Point past all columns (total width = 250, so x=300 is outside).
    let point = Point::new(300.0, 20.0);
    let interaction = lv.resolve_interaction(point);

    assert_eq!(interaction, ListViewInteraction::None);
}

/// Test: Interaction resolution uses layout geometry.
///
/// INV-LV-HIT-LAYOUT-1: resolve_interaction() relies on hit_test_column()
/// which consumes layout-produced geometry.
#[test]
fn test_stage5_uses_layout_geometry() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![ColumnDef::new(1, 100.0, "")]);

    // Apply h_scroll offset.
    lv.set_h_scroll_offset(30.0);
    lv.prepare_test_geometry(40.0);

    // Column 0 starts at x=-30 after scroll, ends at x=70.
    // Point at x=50 should hit column cell.
    let point = Point::new(50.0, 20.0);
    let interaction = lv.resolve_interaction(point);

    match interaction {
        ListViewInteraction::HoverColumnHeader { column_id, .. } => {
            assert_eq!(column_id, ColumnId(1));
        }
        _ => panic!(
            "Expected HoverColumnHeader with scroll offset, got {:?}",
            interaction
        ),
    }
}

// ========================================================================
// Stage 6 Tests: Interaction Phase & Capture Boundary
// ========================================================================

/// Test: Hover phase + Resize zone → Resize intent, Hover phase.
///
/// FORBID-LV-PHASE-1: Phase is passed in, not inferred from geometry.
#[test]
fn test_stage6_hover_phase_resize_zone() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Point in resize zone (near right edge of first column).
    let point = Point::new(98.0, 20.0);
    let resolved = lv.resolve_interaction_with_phase(point, InteractionPhase::Hover);

    // Intent should be Resize (from geometry).
    assert!(
        matches!(resolved.intent, ListViewInteraction::Resize { .. }),
        "Expected Resize intent, got {:?}",
        resolved.intent
    );

    // Phase should be Hover (passed in).
    assert_eq!(resolved.phase, InteractionPhase::Hover);
}

/// Test: Active phase + Resize active → Resize intent preserved regardless of point.
///
/// INV-LV-PHASE-1: Resize in Active phase suppresses all non-resize intents.
#[test]
fn test_stage6_active_phase_resize_preserved() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Start resize.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
    assert!(lv.is_resizing());

    // Point in cell zone (center of column 1) — would normally be HoverColumnHeader.
    let point = Point::new(175.0, 20.0);
    let resolved = lv.resolve_interaction_with_phase(point, InteractionPhase::Active);

    // Intent should still be Resize (suppression).
    match resolved.intent {
        ListViewInteraction::Resize { column_id, edge } => {
            assert_eq!(column_id, ColumnId(1)); // Column being resized
            assert_eq!(edge, ResizeEdge::Right);
        }
        _ => panic!(
            "INV-LV-PHASE-1 violation: Expected Resize intent during active resize, got {:?}",
            resolved.intent
        ),
    }

    // Phase should be Active.
    assert_eq!(resolved.phase, InteractionPhase::Active);
}

/// Test: Hover phase + Cell zone → HoverColumnHeader intent, Hover phase.
///
/// INV-LV-PHASE-2: Hover phase is informational only.
#[test]
fn test_stage6_hover_phase_cell_zone() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Point in cell zone (center of first column).
    let point = Point::new(50.0, 20.0);
    let resolved = lv.resolve_interaction_with_phase(point, InteractionPhase::Hover);

    // Intent should be HoverColumnHeader.
    match resolved.intent {
        ListViewInteraction::HoverColumnHeader {
            column_id,
            column_index,
        } => {
            assert_eq!(column_id, ColumnId(1));
            assert_eq!(column_index, ColumnIndex(0));
        }
        _ => panic!(
            "Expected HoverColumnHeader intent, got {:?}",
            resolved.intent
        ),
    }

    // Phase should be Hover.
    assert_eq!(resolved.phase, InteractionPhase::Hover);
}

/// Test: Active phase + Cell zone with resize active → Resize intent, Active phase.
///
/// INV-LV-PHASE-1: During active resize, cell zone hits are suppressed to Resize.
#[test]
fn test_stage6_active_phase_cell_zone_during_resize() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Start resize on column 0.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);

    // Point in cell zone.
    let point = Point::new(50.0, 20.0);
    let resolved = lv.resolve_interaction_with_phase(point, InteractionPhase::Active);

    // Intent should be Resize (suppression active).
    assert!(
        matches!(resolved.intent, ListViewInteraction::Resize { .. }),
        "INV-LV-PHASE-1: Expected Resize intent during active resize, got {:?}",
        resolved.intent
    );

    // Phase should be Active.
    assert_eq!(resolved.phase, InteractionPhase::Active);
}

/// Test: Phase does not change intent classification rules.
///
/// FORBID-LV-PHASE-1: Phase must NOT be inferred from geometry alone.
/// The same point should yield the same base intent regardless of phase
/// (unless resize suppression kicks in).
#[test]
fn test_stage6_phase_does_not_change_intent_classification() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Point in cell zone.
    let cell_point = Point::new(50.0, 20.0);

    // Test all phases with same point (no resize active).
    let phases = [
        InteractionPhase::Hover,
        InteractionPhase::Press,
        InteractionPhase::Drag,
        InteractionPhase::Active,
    ];

    for phase in phases {
        let resolved = lv.resolve_interaction_with_phase(cell_point, phase);

        // Intent should be HoverColumnHeader in all cases (no resize suppression).
        match resolved.intent {
            ListViewInteraction::HoverColumnHeader { column_id, .. } => {
                assert_eq!(column_id, ColumnId(1));
            }
            _ => panic!(
                "Phase {:?} changed intent classification: expected HoverColumnHeader, got {:?}",
                phase, resolved.intent
            ),
        }

        // Phase should match what was passed in.
        assert_eq!(resolved.phase, phase);
    }

    // Point in resize zone.
    let resize_point = Point::new(98.0, 20.0);

    for phase in phases {
        let resolved = lv.resolve_interaction_with_phase(resize_point, phase);

        // Intent should be Resize in all cases (no resize suppression, geometry-based).
        assert!(
            matches!(resolved.intent, ListViewInteraction::Resize { .. }),
            "Phase {:?} changed intent classification: expected Resize, got {:?}",
            phase,
            resolved.intent
        );

        // Phase should match what was passed in.
        assert_eq!(resolved.phase, phase);
    }
}

// ==================== Stage 7 Tests ====================
// Capture authority exposure tests.
// These verify wants_pointer_capture() returns correct values for all phase/intent combinations.

/// Stage 7: Active + Resize ⇒ wants_pointer_capture == true
/// INV-LV-CAPTURE-1: ListView requests pointer capture ONLY during active resize.
#[test]
fn test_stage7_active_resize_wants_capture() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    let interaction = ResolvedInteraction {
        intent: ListViewInteraction::Resize {
            column_id: ColumnId(1),
            edge: ResizeEdge::Right,
        },
        phase: InteractionPhase::Active,
    };

    assert!(
        lv.wants_pointer_capture(&interaction),
        "Active + Resize must request capture"
    );
}

/// Stage 7: Active + HoverColumnHeader ⇒ wants_pointer_capture == false
/// INV-LV-CAPTURE-1: Only resize intent qualifies for capture.
#[test]
fn test_stage7_active_hover_column_no_capture() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    let interaction = ResolvedInteraction {
        intent: ListViewInteraction::HoverColumnHeader {
            column_id: ColumnId(1),
            column_index: ColumnIndex(0),
        },
        phase: InteractionPhase::Active,
    };

    assert!(
        !lv.wants_pointer_capture(&interaction),
        "Active + HoverColumnHeader must NOT request capture"
    );
}

/// Stage 7: Drag + Resize ⇒ wants_pointer_capture == false
/// INV-LV-CAPTURE-2: Drag phase never requests capture.
#[test]
fn test_stage7_drag_resize_no_capture() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    let interaction = ResolvedInteraction {
        intent: ListViewInteraction::Resize {
            column_id: ColumnId(1),
            edge: ResizeEdge::Right,
        },
        phase: InteractionPhase::Drag,
    };

    assert!(
        !lv.wants_pointer_capture(&interaction),
        "Drag + Resize must NOT request capture (INV-LV-CAPTURE-2)"
    );
}

/// Stage 7: Hover + Resize ⇒ wants_pointer_capture == false
/// INV-LV-CAPTURE-2: Hover phase never requests capture.
#[test]
fn test_stage7_hover_resize_no_capture() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    let interaction = ResolvedInteraction {
        intent: ListViewInteraction::Resize {
            column_id: ColumnId(1),
            edge: ResizeEdge::Right,
        },
        phase: InteractionPhase::Hover,
    };

    assert!(
        !lv.wants_pointer_capture(&interaction),
        "Hover + Resize must NOT request capture (INV-LV-CAPTURE-2)"
    );
}

/// Stage 7: Press + Resize ⇒ wants_pointer_capture == false
/// INV-LV-CAPTURE-2: Press phase never requests capture.
#[test]
fn test_stage7_press_resize_no_capture() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    let interaction = ResolvedInteraction {
        intent: ListViewInteraction::Resize {
            column_id: ColumnId(1),
            edge: ResizeEdge::Right,
        },
        phase: InteractionPhase::Press,
    };

    assert!(
        !lv.wants_pointer_capture(&interaction),
        "Press + Resize must NOT request capture (INV-LV-CAPTURE-2)"
    );
}

/// Stage 7: No geometry hit implies no capture, regardless of phase.
/// FORBID-LV-CAPTURE-1: Capture authority must NOT be inferred from geometry.
#[test]
fn test_stage7_none_intent_no_capture_any_phase() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    let phases = [
        InteractionPhase::Hover,
        InteractionPhase::Press,
        InteractionPhase::Drag,
        InteractionPhase::Active,
    ];

    for phase in phases {
        let interaction = ResolvedInteraction {
            intent: ListViewInteraction::None,
            phase,
        };

        assert!(
            !lv.wants_pointer_capture(&interaction),
            "None intent must NOT request capture regardless of phase ({:?})",
            phase
        );
    }
}

// ========================================================================
// Stage 8: Pointer Directive Tests (Event Routing Contract)
// ========================================================================
//
// These verify pointer_directive() returns correct directives for phase transitions.
// The directive tells the router what action to take regarding pointer capture.

/// Stage 8: None → Active + Resize ⇒ RequestCapture
#[test]
fn test_stage8_none_to_active_resize_requests_capture() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    let interaction = ResolvedInteraction {
        intent: ListViewInteraction::Resize {
            column_id: ColumnId(1),
            edge: ResizeEdge::Right,
        },
        phase: InteractionPhase::Active,
    };

    let directive = lv.pointer_directive(&interaction, None);
    assert_eq!(
        directive,
        ListViewPointerDirective::RequestCapture,
        "None → Active + Resize must emit RequestCapture"
    );
}

/// Stage 8: Active + Resize → Active + Resize ⇒ Ignore
#[test]
fn test_stage8_active_resize_to_active_resize_ignores() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    let interaction = ResolvedInteraction {
        intent: ListViewInteraction::Resize {
            column_id: ColumnId(1),
            edge: ResizeEdge::Right,
        },
        phase: InteractionPhase::Active,
    };

    let directive = lv.pointer_directive(&interaction, Some(InteractionPhase::Active));
    assert_eq!(
        directive,
        ListViewPointerDirective::Ignore,
        "Active + Resize → Active + Resize must emit Ignore (capture already held)"
    );
}

/// Stage 8: Active + Resize → Drag ⇒ ReleaseCapture
#[test]
fn test_stage8_active_resize_to_drag_releases_capture() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    let interaction = ResolvedInteraction {
        intent: ListViewInteraction::Resize {
            column_id: ColumnId(1),
            edge: ResizeEdge::Right,
        },
        phase: InteractionPhase::Drag,
    };

    let directive = lv.pointer_directive(&interaction, Some(InteractionPhase::Active));
    assert_eq!(
        directive,
        ListViewPointerDirective::ReleaseCapture,
        "Active + Resize → Drag must emit ReleaseCapture"
    );
}

/// Stage 8: Active + Resize → Hover ⇒ ReleaseCapture
#[test]
fn test_stage8_active_resize_to_hover_releases_capture() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    let interaction = ResolvedInteraction {
        intent: ListViewInteraction::Resize {
            column_id: ColumnId(1),
            edge: ResizeEdge::Right,
        },
        phase: InteractionPhase::Hover,
    };

    let directive = lv.pointer_directive(&interaction, Some(InteractionPhase::Active));
    assert_eq!(
        directive,
        ListViewPointerDirective::ReleaseCapture,
        "Active + Resize → Hover must emit ReleaseCapture"
    );
}

/// Stage 8: Hover → Hover ⇒ Ignore
#[test]
fn test_stage8_hover_to_hover_ignores() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    let interaction = ResolvedInteraction {
        intent: ListViewInteraction::HoverColumnHeader {
            column_id: ColumnId(1),
            column_index: ColumnIndex(0),
        },
        phase: InteractionPhase::Hover,
    };

    let directive = lv.pointer_directive(&interaction, Some(InteractionPhase::Hover));
    assert_eq!(
        directive,
        ListViewPointerDirective::Ignore,
        "Hover → Hover must emit Ignore"
    );
}

/// Stage 8: Press → Drag without resize ⇒ Ignore
#[test]
fn test_stage8_press_to_drag_no_resize_ignores() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    let interaction = ResolvedInteraction {
        intent: ListViewInteraction::HoverColumnHeader {
            column_id: ColumnId(1),
            column_index: ColumnIndex(0),
        },
        phase: InteractionPhase::Drag,
    };

    let directive = lv.pointer_directive(&interaction, Some(InteractionPhase::Press));
    assert_eq!(
        directive,
        ListViewPointerDirective::Ignore,
        "Press → Drag without resize must emit Ignore"
    );
}

// ========================================================================
// Stage 10: Resize State Boundary Enforcement Tests
// ========================================================================
//
// These tests prove that query methods NEVER mutate resize state.
// INV-LV-RESIZE-BOUNDARY-2: Query functions are pure.

/// Helper: Capture resize state snapshot for comparison.
fn capture_resize_state(lv: &ListView) -> (bool, f32) {
    (lv.is_resizing(), lv.resize_pointer_x)
}

/// Stage 10: hit_test_column() does not mutate resize state (idle).
/// INV-LV-RESIZE-BOUNDARY-2
#[test]
fn test_stage10_hit_test_column_pure_idle() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    let before = capture_resize_state(&lv);

    // Call hit_test_column at various positions.
    let _ = lv.hit_test_column(Point::new(50.0, 20.0));
    let _ = lv.hit_test_column(Point::new(98.0, 20.0));
    let _ = lv.hit_test_column(Point::new(105.0, 20.0));
    let _ = lv.hit_test_column(Point::new(-10.0, 20.0));

    let after = capture_resize_state(&lv);
    assert_eq!(
        before, after,
        "hit_test_column must not mutate resize state (idle)"
    );
}

/// Stage 10: hit_test_column() does not mutate resize state (during resize).
/// INV-LV-RESIZE-BOUNDARY-2
#[test]
fn test_stage10_hit_test_column_pure_during_resize() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Start resize.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
    let before = capture_resize_state(&lv);

    // Call hit_test_column at various positions.
    let _ = lv.hit_test_column(Point::new(50.0, 20.0));
    let _ = lv.hit_test_column(Point::new(150.0, 20.0));
    let _ = lv.hit_test_column(Point::new(200.0, 20.0));

    let after = capture_resize_state(&lv);
    assert_eq!(
        before, after,
        "hit_test_column must not mutate resize state (during resize)"
    );
}

/// Stage 10: resolve_interaction() does not mutate resize state (idle).
/// INV-LV-RESIZE-BOUNDARY-2
#[test]
fn test_stage10_resolve_interaction_pure_idle() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    let before = capture_resize_state(&lv);

    // Call resolve_interaction at various positions.
    let _ = lv.resolve_interaction(Point::new(50.0, 20.0));
    let _ = lv.resolve_interaction(Point::new(98.0, 20.0));
    let _ = lv.resolve_interaction(Point::new(105.0, 20.0));

    let after = capture_resize_state(&lv);
    assert_eq!(
        before, after,
        "resolve_interaction must not mutate resize state (idle)"
    );
}

/// Stage 10: resolve_interaction() does not mutate resize state (during resize).
/// INV-LV-RESIZE-BOUNDARY-2
#[test]
fn test_stage10_resolve_interaction_pure_during_resize() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
    let before = capture_resize_state(&lv);

    // Call resolve_interaction at various positions (simulating pointer movement).
    let _ = lv.resolve_interaction(Point::new(50.0, 20.0));
    let _ = lv.resolve_interaction(Point::new(150.0, 20.0));
    let _ = lv.resolve_interaction(Point::new(-50.0, 20.0));

    let after = capture_resize_state(&lv);
    assert_eq!(
        before, after,
        "resolve_interaction must not mutate resize state (during resize)"
    );
}

/// Stage 10: resolve_interaction_with_phase() does not mutate resize state.
/// INV-LV-RESIZE-BOUNDARY-2
#[test]
fn test_stage10_resolve_interaction_with_phase_pure() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Test idle state.
    let before = capture_resize_state(&lv);

    for phase in [
        InteractionPhase::Hover,
        InteractionPhase::Press,
        InteractionPhase::Drag,
        InteractionPhase::Active,
    ] {
        let _ = lv.resolve_interaction_with_phase(Point::new(50.0, 20.0), phase);
        let _ = lv.resolve_interaction_with_phase(Point::new(98.0, 20.0), phase);
    }

    let after = capture_resize_state(&lv);
    assert_eq!(
        before, after,
        "resolve_interaction_with_phase must not mutate resize state (idle)"
    );

    // Test during resize.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
    let before_resize = capture_resize_state(&lv);

    for phase in [
        InteractionPhase::Hover,
        InteractionPhase::Press,
        InteractionPhase::Drag,
        InteractionPhase::Active,
    ] {
        let _ = lv.resolve_interaction_with_phase(Point::new(50.0, 20.0), phase);
        let _ = lv.resolve_interaction_with_phase(Point::new(150.0, 20.0), phase);
    }

    let after_resize = capture_resize_state(&lv);
    assert_eq!(
        before_resize, after_resize,
        "resolve_interaction_with_phase must not mutate resize state (during resize)"
    );
}

/// Stage 10: cursor_for_interaction() does not mutate resize state.
/// INV-LV-RESIZE-BOUNDARY-2
#[test]
fn test_stage10_cursor_for_interaction_pure() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Test idle.
    let before = capture_resize_state(&lv);

    let _ = lv.cursor_for_interaction(&ListViewInteraction::None);
    let _ = lv.cursor_for_interaction(&ListViewInteraction::HoverColumnHeader {
        column_id: ColumnId(1),
        column_index: ColumnIndex(0),
    });
    let _ = lv.cursor_for_interaction(&ListViewInteraction::Resize {
        column_id: ColumnId(1),
        edge: ResizeEdge::Right,
    });

    let after = capture_resize_state(&lv);
    assert_eq!(
        before, after,
        "cursor_for_interaction must not mutate resize state (idle)"
    );

    // Test during resize.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
    let before_resize = capture_resize_state(&lv);

    let _ = lv.cursor_for_interaction(&ListViewInteraction::None);
    let _ = lv.cursor_for_interaction(&ListViewInteraction::Resize {
        column_id: ColumnId(1),
        edge: ResizeEdge::Right,
    });

    let after_resize = capture_resize_state(&lv);
    assert_eq!(
        before_resize, after_resize,
        "cursor_for_interaction must not mutate resize state (during resize)"
    );
}

/// Stage 10: wants_pointer_capture() does not mutate resize state.
/// INV-LV-RESIZE-BOUNDARY-2
#[test]
fn test_stage10_wants_pointer_capture_pure() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    let before = capture_resize_state(&lv);

    for phase in [
        InteractionPhase::Hover,
        InteractionPhase::Press,
        InteractionPhase::Drag,
        InteractionPhase::Active,
    ] {
        let interaction = ResolvedInteraction {
            intent: ListViewInteraction::Resize {
                column_id: ColumnId(1),
                edge: ResizeEdge::Right,
            },
            phase,
        };
        let _ = lv.wants_pointer_capture(&interaction);
    }

    let after = capture_resize_state(&lv);
    assert_eq!(
        before, after,
        "wants_pointer_capture must not mutate resize state (idle)"
    );

    // During resize.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
    let before_resize = capture_resize_state(&lv);

    for phase in [
        InteractionPhase::Hover,
        InteractionPhase::Press,
        InteractionPhase::Drag,
        InteractionPhase::Active,
    ] {
        let interaction = ResolvedInteraction {
            intent: ListViewInteraction::Resize {
                column_id: ColumnId(1),
                edge: ResizeEdge::Right,
            },
            phase,
        };
        let _ = lv.wants_pointer_capture(&interaction);
    }

    let after_resize = capture_resize_state(&lv);
    assert_eq!(
        before_resize, after_resize,
        "wants_pointer_capture must not mutate resize state (during resize)"
    );
}

/// Stage 10: pointer_directive() does not mutate resize state.
/// INV-LV-RESIZE-BOUNDARY-2
#[test]
fn test_stage10_pointer_directive_pure() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    let before = capture_resize_state(&lv);

    // Test various phase transitions.
    let interaction = ResolvedInteraction {
        intent: ListViewInteraction::Resize {
            column_id: ColumnId(1),
            edge: ResizeEdge::Right,
        },
        phase: InteractionPhase::Active,
    };

    let _ = lv.pointer_directive(&interaction, None);
    let _ = lv.pointer_directive(&interaction, Some(InteractionPhase::Hover));
    let _ = lv.pointer_directive(&interaction, Some(InteractionPhase::Press));
    let _ = lv.pointer_directive(&interaction, Some(InteractionPhase::Active));

    let after = capture_resize_state(&lv);
    assert_eq!(
        before, after,
        "pointer_directive must not mutate resize state (idle)"
    );

    // During resize.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
    let before_resize = capture_resize_state(&lv);

    let _ = lv.pointer_directive(&interaction, None);
    let _ = lv.pointer_directive(&interaction, Some(InteractionPhase::Active));

    let after_resize = capture_resize_state(&lv);
    assert_eq!(
        before_resize, after_resize,
        "pointer_directive must not mutate resize state (during resize)"
    );
}

/// Stage 10: Resize state changes ONLY via explicit mutation methods.
/// INV-LV-RESIZE-BOUNDARY-1
#[test]
fn test_stage10_resize_only_changes_via_explicit_methods() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Initially idle.
    assert!(!lv.is_resizing(), "Should start idle");

    // Query methods do not start resize.
    let _ = lv.resolve_interaction(Point::new(98.0, 20.0)); // Resize zone
    assert!(
        !lv.is_resizing(),
        "resolve_interaction must not start resize"
    );

    // begin_resize() is the ONLY way to start.
    assert!(lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0));
    assert!(lv.is_resizing(), "begin_resize starts resize");

    // Query methods do not cancel resize.
    let _ = lv.resolve_interaction(Point::new(50.0, 20.0));
    let _ = lv.resolve_interaction_with_phase(Point::new(50.0, 20.0), InteractionPhase::Hover);
    assert!(lv.is_resizing(), "Query methods must not cancel resize");

    // cancel_resize() is an explicit way to end.
    lv.cancel_resize();
    assert!(!lv.is_resizing(), "cancel_resize ends resize");

    // Start again to test commit.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
    assert!(lv.is_resizing());

    lv.update_resize_position(120.0);
    assert!(
        lv.is_resizing(),
        "update_resize_position does not end resize"
    );

    // commit_resize() is an explicit way to end.
    assert!(lv.commit_resize());
    assert!(!lv.is_resizing(), "commit_resize ends resize");
}

/// Stage 10: Router-driven flow simulation.
/// Verifies that resize lifecycle works correctly when driven by router directives.
#[test]
fn test_stage10_router_driven_resize_flow() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Phase 1: Hover over resize zone (no state change).
    let point = Point::new(98.0, 20.0);
    let resolved = lv.resolve_interaction_with_phase(point, InteractionPhase::Hover);
    assert!(matches!(
        resolved.intent,
        ListViewInteraction::Resize { .. }
    ));
    assert!(!lv.is_resizing(), "Hover does not start resize");

    // Phase 2: Press in resize zone (router decides to begin resize).
    let resolved = lv.resolve_interaction_with_phase(point, InteractionPhase::Press);
    assert!(matches!(
        resolved.intent,
        ListViewInteraction::Resize { .. }
    ));

    // Router calls begin_resize based on directive logic.
    assert!(lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 98.0));
    assert!(lv.is_resizing(), "Router-initiated resize is active");

    // Phase 3: Active phase (resize is happening).
    let resolved =
        lv.resolve_interaction_with_phase(Point::new(120.0, 20.0), InteractionPhase::Active);
    assert!(matches!(
        resolved.intent,
        ListViewInteraction::Resize { .. }
    ));
    assert!(lv.is_resizing());

    // Router updates position.
    lv.update_resize_position(120.0);

    // Phase 4: Transition out of Active (router releases capture and commits).
    let resolved =
        lv.resolve_interaction_with_phase(Point::new(120.0, 20.0), InteractionPhase::Hover);
    let directive = lv.pointer_directive(&resolved, Some(InteractionPhase::Active));
    assert_eq!(directive, ListViewPointerDirective::ReleaseCapture);

    // Router commits.
    assert!(lv.commit_resize());
    assert!(!lv.is_resizing(), "Resize ended after commit");

    // Verify column width changed.
    let col0_width = lv
        .columns
        .iter()
        .find(|c| c.id == ColumnId(1))
        .unwrap()
        .width;
    assert!(
        (col0_width - 122.0).abs() < 1.0,
        "Column width should be ~122 (original 100 + delta 22)"
    );
}

// ========================================================================
// Stage 11: Column Interaction Intent Tests
// ========================================================================
//
// These tests prove that resolve_column_interaction() is pure,
// returns correct intents, and respects resize zone boundaries.
//
// INV-LV-COL-INTENT-1: Resolution is side-effect free.
// INV-LV-COL-INTENT-2: No column mutation.

/// Stage 11: Hover on header body → HoverHeader.
#[test]
fn test_stage11_hover_header_body_returns_hover_intent() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Point in middle of first column header (Cell zone).
    let point = Point::new(50.0, 20.0);
    let intent = lv.resolve_column_interaction(point, InteractionPhase::Hover);

    match intent {
        ColumnInteractionIntent::HoverHeader {
            column_id,
            column_index,
        } => {
            assert_eq!(column_id, ColumnId(1));
            assert_eq!(column_index, ColumnIndex(0));
        }
        other => panic!("Expected HoverHeader, got {:?}", other),
    }
}

/// Stage 11: Press on header body → PressHeader.
#[test]
fn test_stage11_press_header_body_returns_press_intent() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Point in middle of second column header (Cell zone).
    let point = Point::new(170.0, 20.0);
    let intent = lv.resolve_column_interaction(point, InteractionPhase::Press);

    match intent {
        ColumnInteractionIntent::PressHeader {
            column_id,
            column_index,
        } => {
            assert_eq!(column_id, ColumnId(2));
            assert_eq!(column_index, ColumnIndex(1));
        }
        other => panic!("Expected PressHeader, got {:?}", other),
    }
}

/// Stage 11: Drag phase on header body → DragHeader.
#[test]
fn test_stage11_drag_header_body_returns_drag_intent() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Point in middle of first column header (Cell zone).
    let point = Point::new(50.0, 20.0);
    let intent = lv.resolve_column_interaction(point, InteractionPhase::Drag);

    match intent {
        ColumnInteractionIntent::DragHeader {
            column_id,
            column_index,
            delta_x,
        } => {
            assert_eq!(column_id, ColumnId(1));
            assert_eq!(column_index, ColumnIndex(0));
            assert_eq!(delta_x, 0.0, "Stage 11 emits delta_x=0.0 (intent only)");
        }
        other => panic!("Expected DragHeader, got {:?}", other),
    }
}

/// Stage 11: Active phase on header body → DragHeader.
#[test]
fn test_stage11_active_header_body_returns_drag_intent() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Point in middle of second column header (Cell zone).
    let point = Point::new(170.0, 20.0);
    let intent = lv.resolve_column_interaction(point, InteractionPhase::Active);

    match intent {
        ColumnInteractionIntent::DragHeader {
            column_id,
            column_index,
            delta_x,
        } => {
            assert_eq!(column_id, ColumnId(2));
            assert_eq!(column_index, ColumnIndex(1));
            assert_eq!(delta_x, 0.0, "Stage 11 emits delta_x=0.0 (intent only)");
        }
        other => panic!("Expected DragHeader, got {:?}", other),
    }
}

/// Stage 11: Resize edge never emits column header intents.
#[test]
fn test_stage11_resize_edge_returns_none() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Point in resize zone (right edge of first column).
    let resize_point = Point::new(98.0, 20.0);

    for phase in [
        InteractionPhase::Hover,
        InteractionPhase::Press,
        InteractionPhase::Drag,
        InteractionPhase::Active,
    ] {
        let intent = lv.resolve_column_interaction(resize_point, phase);
        assert_eq!(
            intent,
            ColumnInteractionIntent::None,
            "Resize zone must return None for phase {:?}",
            phase
        );
    }

    // Point in resize zone (left edge of second column).
    let resize_left_point = Point::new(101.0, 20.0);

    for phase in [
        InteractionPhase::Hover,
        InteractionPhase::Press,
        InteractionPhase::Drag,
        InteractionPhase::Active,
    ] {
        let intent = lv.resolve_column_interaction(resize_left_point, phase);
        assert_eq!(
            intent,
            ColumnInteractionIntent::None,
            "Resize zone (left) must return None for phase {:?}",
            phase
        );
    }
}

/// Stage 11: During active resize → no column intents emitted.
#[test]
fn test_stage11_during_resize_returns_none() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Start resize.
    assert!(lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0));
    assert!(lv.is_resizing());

    // Point in middle of header body (Cell zone) — should still return None.
    let point = Point::new(50.0, 20.0);

    for phase in [
        InteractionPhase::Hover,
        InteractionPhase::Press,
        InteractionPhase::Drag,
        InteractionPhase::Active,
    ] {
        let intent = lv.resolve_column_interaction(point, phase);
        assert_eq!(
            intent,
            ColumnInteractionIntent::None,
            "During active resize, column intent must be None for phase {:?}",
            phase
        );
    }
}

/// Stage 11: Query purity — resolve_column_interaction does not mutate state.
/// INV-LV-COL-INTENT-1
#[test]
fn test_stage11_resolve_column_interaction_pure() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    let before = capture_resize_state(&lv);
    let columns_before: Vec<f32> = lv.columns.iter().map(|c| c.width).collect();

    // Call resolve_column_interaction many times with various inputs.
    let point = Point::new(50.0, 20.0);
    for phase in [
        InteractionPhase::Hover,
        InteractionPhase::Press,
        InteractionPhase::Drag,
        InteractionPhase::Active,
    ] {
        let _ = lv.resolve_column_interaction(point, phase);
    }

    let after = capture_resize_state(&lv);
    let columns_after: Vec<f32> = lv.columns.iter().map(|c| c.width).collect();

    assert_eq!(
        before, after,
        "resolve_column_interaction must not mutate resize state"
    );
    assert_eq!(
        columns_before, columns_after,
        "resolve_column_interaction must not mutate column widths"
    );
}

/// Stage 11: Query purity during resize — resolve_column_interaction does not mutate state.
/// INV-LV-COL-INTENT-1
#[test]
fn test_stage11_resolve_column_interaction_pure_during_resize() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Start resize.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);
    lv.update_resize_position(110.0);

    let before = capture_resize_state(&lv);
    let columns_before: Vec<f32> = lv.columns.iter().map(|c| c.width).collect();

    // Call resolve_column_interaction many times.
    let point = Point::new(50.0, 20.0);
    for phase in [
        InteractionPhase::Hover,
        InteractionPhase::Press,
        InteractionPhase::Drag,
        InteractionPhase::Active,
    ] {
        let _ = lv.resolve_column_interaction(point, phase);
    }

    let after = capture_resize_state(&lv);
    let columns_after: Vec<f32> = lv.columns.iter().map(|c| c.width).collect();

    assert_eq!(
        before, after,
        "resolve_column_interaction must not mutate resize state during resize"
    );
    assert_eq!(
        columns_before, columns_after,
        "resolve_column_interaction must not mutate column widths during resize"
    );
}

/// Stage 11: Point outside header returns None.
#[test]
fn test_stage11_point_outside_header_returns_none() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Point below header (in body area).
    let point_body = Point::new(50.0, 50.0);
    let intent = lv.resolve_column_interaction(point_body, InteractionPhase::Hover);
    assert_eq!(
        intent,
        ColumnInteractionIntent::None,
        "Point below header must return None"
    );

    // Point above header (negative Y).
    let point_above = Point::new(50.0, -5.0);
    let intent = lv.resolve_column_interaction(point_above, InteractionPhase::Hover);
    assert_eq!(
        intent,
        ColumnInteractionIntent::None,
        "Point above header must return None"
    );

    // Point to the right of all columns.
    let point_right = Point::new(300.0, 20.0);
    let intent = lv.resolve_column_interaction(point_right, InteractionPhase::Hover);
    assert_eq!(
        intent,
        ColumnInteractionIntent::None,
        "Point right of columns must return None"
    );
}

/// Stage 11: Column order is not mutated (FORBID-LV-COL-INTENT-1).
#[test]
fn test_stage11_column_order_not_mutated() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
        ColumnDef::new(3, 80.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    let order_before: Vec<ColumnId> = lv.columns.iter().map(|c| c.id).collect();

    // Simulate drag gestures on all columns.
    for x in [50.0, 170.0, 280.0] {
        let point = Point::new(x, 20.0);
        let _ = lv.resolve_column_interaction(point, InteractionPhase::Hover);
        let _ = lv.resolve_column_interaction(point, InteractionPhase::Press);
        let _ = lv.resolve_column_interaction(point, InteractionPhase::Drag);
        let _ = lv.resolve_column_interaction(point, InteractionPhase::Active);
    }

    let order_after: Vec<ColumnId> = lv.columns.iter().map(|c| c.id).collect();
    assert_eq!(
        order_before, order_after,
        "FORBID-LV-COL-INTENT-1: Column order must not change in Stage 11"
    );
}

// ========================================================================
// Stage 12: Column Reorder Intent + Directive Tests
// ========================================================================
//
// These tests verify:
// - Press on header produces DragCandidate
// - Horizontal drag crossing column boundary produces Dragging
// - Drop produces WantsReorder directive
// - Resize edge never produces reorder intent
// - During resize → always None
// - Column order unchanged after all calls
// - Resolver purity (before/after snapshot identical)

/// Stage 12: Press on header Cell zone produces DragCandidate.
#[test]
fn test_stage12_press_header_produces_drag_candidate() {
    let lv = make_test_listview(
        vec![
            ColumnDef::new(1, 100.0, ""),
            ColumnDef::new(2, 150.0, ""),
            ColumnDef::new(3, 80.0, ""),
        ],
        40.0,
    );

    // Press on center of first column header.
    let point = Point::new(50.0, 20.0);
    let intent = lv.resolve_column_reorder_intent(point, InteractionPhase::Press, None);

    match intent {
        ColumnReorderIntent::DragCandidate {
            column_id,
            column_index,
        } => {
            assert_eq!(column_id, ColumnId(1), "Should be column 1");
            assert_eq!(column_index, ColumnIndex(0), "Should be visual index 0");
        }
        other => panic!("Expected DragCandidate, got {:?}", other),
    }
}

/// Stage 12: Drag across column boundary produces Dragging with hover_index.
#[test]
fn test_stage12_drag_crossing_column_produces_dragging() {
    let lv = make_test_listview(
        vec![
            ColumnDef::new(1, 100.0, ""),
            ColumnDef::new(2, 150.0, ""),
            ColumnDef::new(3, 80.0, ""),
        ],
        40.0,
    );

    // Drag from column 1, now hovering over column 2.
    let drag_origin = Some((ColumnId(1), ColumnIndex(0)));
    let point_over_col2 = Point::new(170.0, 20.0); // Center of column 2
    let intent =
        lv.resolve_column_reorder_intent(point_over_col2, InteractionPhase::Drag, drag_origin);

    match intent {
        ColumnReorderIntent::Dragging {
            column_id,
            from_index,
            hover_index,
        } => {
            assert_eq!(column_id, ColumnId(1), "Dragging column 1");
            assert_eq!(from_index, ColumnIndex(0), "From index 0");
            assert_eq!(hover_index, ColumnIndex(1), "Hovering over index 1");
        }
        other => panic!("Expected Dragging, got {:?}", other),
    }
}

/// Stage 12: Active phase produces DropCandidate.
#[test]
fn test_stage12_drop_produces_drop_candidate() {
    let lv = make_test_listview(
        vec![
            ColumnDef::new(1, 100.0, ""),
            ColumnDef::new(2, 150.0, ""),
            ColumnDef::new(3, 80.0, ""),
        ],
        40.0,
    );

    // Drop column 1 onto column 3's position.
    let drag_origin = Some((ColumnId(1), ColumnIndex(0)));
    let point_over_col3 = Point::new(280.0, 20.0); // Column 3 starts at 250, ends at 330
    let intent =
        lv.resolve_column_reorder_intent(point_over_col3, InteractionPhase::Active, drag_origin);

    match intent {
        ColumnReorderIntent::DropCandidate {
            column_id,
            from_index,
            to_index,
        } => {
            assert_eq!(column_id, ColumnId(1), "Dropping column 1");
            assert_eq!(from_index, ColumnIndex(0), "From index 0");
            assert_eq!(to_index, ColumnIndex(2), "To index 2");
        }
        other => panic!("Expected DropCandidate, got {:?}", other),
    }
}

/// Stage 12: DropCandidate maps to WantsReorder directive.
#[test]
fn test_stage12_drop_candidate_produces_wants_reorder() {
    let lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    let intent = ColumnReorderIntent::DropCandidate {
        column_id: ColumnId(1),
        from_index: ColumnIndex(0),
        to_index: ColumnIndex(1),
    };

    let directive = lv.map_reorder_intent_to_directive(intent);

    match directive {
        ColumnReorderDirective::WantsReorder {
            column_id,
            from,
            to,
        } => {
            assert_eq!(column_id, ColumnId(1));
            assert_eq!(from, ColumnIndex(0));
            assert_eq!(to, ColumnIndex(1));
        }
        other => panic!("Expected WantsReorder, got {:?}", other),
    }
}

/// Stage 12: Drop on same position produces None directive.
#[test]
fn test_stage12_drop_same_position_produces_none_directive() {
    let lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    let intent = ColumnReorderIntent::DropCandidate {
        column_id: ColumnId(1),
        from_index: ColumnIndex(0),
        to_index: ColumnIndex(0), // Same position
    };

    let directive = lv.map_reorder_intent_to_directive(intent);
    assert_eq!(
        directive,
        ColumnReorderDirective::None,
        "Drop on same position must produce None directive"
    );
}

/// Stage 12: Resize edge never produces reorder intent.
#[test]
fn test_stage12_resize_edge_produces_none() {
    let lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    // Point near right edge of column 1 (resize zone).
    let point_resize_right = Point::new(98.0, 20.0);
    // Point near left edge of column 2 (resize zone).
    let point_resize_left = Point::new(102.0, 20.0);

    // Stage 37: Phase authority requires valid phase/origin pairs.
    // Hover/Press use None; Drag/Active require Some origin.
    let origin = Some((ColumnId(1), ColumnIndex(0)));

    for (phase, drag_origin) in [
        (InteractionPhase::Hover, None),
        (InteractionPhase::Press, None),
        (InteractionPhase::Drag, origin),
        (InteractionPhase::Active, origin),
    ] {
        let intent1 = lv.resolve_column_reorder_intent(point_resize_right, phase, drag_origin);
        assert_eq!(
            intent1,
            ColumnReorderIntent::None,
            "Resize edge (right) must produce None for phase {:?}",
            phase
        );

        let intent2 = lv.resolve_column_reorder_intent(point_resize_left, phase, drag_origin);
        assert_eq!(
            intent2,
            ColumnReorderIntent::None,
            "Resize edge (left) must produce None for phase {:?}",
            phase
        );
    }
}

/// Stage 12: During resize, reorder intent is always None.
/// Stage 38: Non-hover phases are forbidden during resize (tripwire enforces).
#[test]
fn test_stage12_during_resize_returns_none() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Start resize.
    lv.begin_resize(ColumnIndex(0), ResizeEdge::Right, 95.0);

    // Stage 38: Only Hover is allowed during resize; Press/Drag/Active are forbidden.
    let point = Point::new(50.0, 20.0);
    let intent = lv.resolve_column_reorder_intent(point, InteractionPhase::Hover, None);
    assert_eq!(
        intent,
        ColumnReorderIntent::None,
        "During resize, reorder intent must be None for Hover"
    );
}

/// Stage 12: Column order unchanged after all resolve calls (FORBID-LV-REORDER-1).
#[test]
fn test_stage12_column_order_unchanged() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
        ColumnDef::new(3, 80.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    let order_before: Vec<ColumnId> = lv.columns.iter().map(|c| c.id).collect();
    let widths_before: Vec<f32> = lv.columns.iter().map(|c| c.width).collect();

    // Simulate full reorder flow on all columns.
    for x in [50.0, 170.0, 280.0] {
        let point = Point::new(x, 20.0);

        // Resolve all phases.
        let _ = lv.resolve_column_reorder_intent(point, InteractionPhase::Hover, None);
        let _ = lv.resolve_column_reorder_intent(point, InteractionPhase::Press, None);

        // Simulate drag with origin.
        let drag_origin = Some((ColumnId(1), ColumnIndex(0)));
        let _ = lv.resolve_column_reorder_intent(point, InteractionPhase::Drag, drag_origin);
        let _ = lv.resolve_column_reorder_intent(point, InteractionPhase::Active, drag_origin);

        // Map to directive.
        let intent = ColumnReorderIntent::DropCandidate {
            column_id: ColumnId(1),
            from_index: ColumnIndex(0),
            to_index: ColumnIndex(2),
        };
        let _ = lv.map_reorder_intent_to_directive(intent);
    }

    let order_after: Vec<ColumnId> = lv.columns.iter().map(|c| c.id).collect();
    let widths_after: Vec<f32> = lv.columns.iter().map(|c| c.width).collect();

    assert_eq!(
        order_before, order_after,
        "FORBID-LV-REORDER-1: Column order must not change"
    );
    assert_eq!(widths_before, widths_after, "Column widths must not change");
}

/// Stage 12: Resolver is pure (before/after snapshot identical).
#[test]
fn test_stage12_resolver_pure() {
    let mut lv = ListView::new(40.0, 30.0);
    lv.set_columns(vec![
        ColumnDef::new(1, 100.0, ""),
        ColumnDef::new(2, 150.0, ""),
        ColumnDef::new(3, 80.0, ""),
    ]);
    lv.prepare_test_geometry(40.0);

    // Capture full state before.
    let columns_before: Vec<(ColumnId, f32, bool)> = lv
        .columns
        .iter()
        .map(|c| (c.id, c.width, c.visible))
        .collect();
    let layout_performed_before = lv.layout_performed;
    let resize_active_before = lv.is_resizing();

    // Call resolve_column_reorder_intent many times with various inputs.
    // Stage 37: Phase authority requires valid phase/origin pairs.
    let origin = Some((ColumnId(1), ColumnIndex(0)));
    for x in [10.0, 50.0, 100.0, 150.0, 200.0, 250.0, 300.0] {
        let point = Point::new(x, 20.0);
        // Hover/Press require None origin; Drag/Active require Some origin.
        let _ = lv.resolve_column_reorder_intent(point, InteractionPhase::Hover, None);
        let _ = lv.resolve_column_reorder_intent(point, InteractionPhase::Press, None);
        let _ = lv.resolve_column_reorder_intent(point, InteractionPhase::Drag, origin);
        let _ = lv.resolve_column_reorder_intent(point, InteractionPhase::Active, origin);
    }

    // Call map_reorder_intent_to_directive many times.
    for from in 0..3 {
        for to in 0..3 {
            let intent = ColumnReorderIntent::DropCandidate {
                column_id: ColumnId(1),
                from_index: ColumnIndex(from),
                to_index: ColumnIndex(to),
            };
            let _ = lv.map_reorder_intent_to_directive(intent);
        }
    }

    // Capture full state after.
    let columns_after: Vec<(ColumnId, f32, bool)> = lv
        .columns
        .iter()
        .map(|c| (c.id, c.width, c.visible))
        .collect();
    let layout_performed_after = lv.layout_performed;
    let resize_active_after = lv.is_resizing();

    assert_eq!(columns_before, columns_after, "Columns must not change");
    assert_eq!(
        layout_performed_before, layout_performed_after,
        "layout_performed must not change"
    );
    assert_eq!(
        resize_active_before, resize_active_after,
        "Resize state must not change"
    );
}

/// Stage 12: Hover phase produces None reorder intent.
#[test]
fn test_stage12_hover_produces_none() {
    let lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    let point = Point::new(50.0, 20.0);
    let intent = lv.resolve_column_reorder_intent(point, InteractionPhase::Hover, None);

    assert_eq!(
        intent,
        ColumnReorderIntent::None,
        "Hover phase must not produce reorder intent"
    );
}

// Stage 12 test removed: test_stage12_drag_without_origin_produces_none
// Stage 37 tripwire now enforces this invariant via debug_assert!.
// Calling Drag/Active without drag_origin panics immediately in debug.

/// Stage 12: DragCandidate and Dragging produce None directive.
#[test]
fn test_stage12_non_drop_intents_produce_none_directive() {
    let lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    // Test None intent.
    assert_eq!(
        lv.map_reorder_intent_to_directive(ColumnReorderIntent::None),
        ColumnReorderDirective::None
    );

    // Test DragCandidate intent.
    let drag_candidate = ColumnReorderIntent::DragCandidate {
        column_id: ColumnId(1),
        column_index: ColumnIndex(0),
    };
    assert_eq!(
        lv.map_reorder_intent_to_directive(drag_candidate),
        ColumnReorderDirective::None
    );

    // Test Dragging intent.
    let dragging = ColumnReorderIntent::Dragging {
        column_id: ColumnId(1),
        from_index: ColumnIndex(0),
        hover_index: ColumnIndex(1),
    };
    assert_eq!(
        lv.map_reorder_intent_to_directive(dragging),
        ColumnReorderDirective::None
    );
}

// ============================================================================
// Stage 13: Column Structure Directive Emission (No Mutation)
// ============================================================================
//
// Stage 13 tests verify:
// - DropCandidate → WantsReorder → ColumnStructureDirective::Move
// - Identical from == to produces None
// - Column list before == after (no mutation)
// - Resolver + mapper chain is pure

/// Stage 13: DropCandidate → WantsReorder → Move.
///
/// Full pipeline test: Intent → Reorder Directive → Structure Directive.
#[test]
fn test_stage13_drop_candidate_to_move_directive() {
    let lv = make_test_listview(
        vec![
            ColumnDef::new(1, 100.0, ""),
            ColumnDef::new(2, 150.0, ""),
            ColumnDef::new(3, 200.0, ""),
        ],
        40.0,
    );

    // Build DropCandidate intent (column 1 dropped onto column 2's position).
    let intent = ColumnReorderIntent::DropCandidate {
        column_id: ColumnId(1),
        from_index: ColumnIndex(0),
        to_index: ColumnIndex(1),
    };

    // Stage 12: Intent → Reorder Directive.
    let reorder_directive = lv.map_reorder_intent_to_directive(intent);
    assert_eq!(
        reorder_directive,
        ColumnReorderDirective::WantsReorder {
            column_id: ColumnId(1),
            from: ColumnIndex(0),
            to: ColumnIndex(1),
        }
    );

    // Stage 13: Reorder Directive → Structure Directive.
    let structure_directive = lv.map_reorder_directive_to_structure_directive(reorder_directive);
    assert_eq!(
        structure_directive,
        ColumnStructureDirective::Move {
            column_id: ColumnId(1),
            from: ColumnIndex(0),
            to: ColumnIndex(1),
        }
    );
}

/// Stage 13: Same position drop produces None structure directive.
///
/// When from == to, the entire pipeline produces None.
#[test]
fn test_stage13_same_position_produces_none() {
    let lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    // Build DropCandidate intent with same from/to.
    let intent = ColumnReorderIntent::DropCandidate {
        column_id: ColumnId(1),
        from_index: ColumnIndex(0),
        to_index: ColumnIndex(0), // Same position.
    };

    // Stage 12: Intent → None directive (from == to).
    let reorder_directive = lv.map_reorder_intent_to_directive(intent);
    assert_eq!(reorder_directive, ColumnReorderDirective::None);

    // Stage 13: None → None.
    let structure_directive = lv.map_reorder_directive_to_structure_directive(reorder_directive);
    assert_eq!(structure_directive, ColumnStructureDirective::None);
}

/// Stage 13: Column list unchanged after full pipeline.
///
/// No mutation: column IDs, widths, and visibility are identical before/after.
#[test]
fn test_stage13_column_list_unchanged() {
    let lv = make_test_listview(
        vec![
            ColumnDef::new(1, 100.0, ""),
            ColumnDef::new(2, 150.0, ""),
            ColumnDef::new(3, 200.0, ""),
        ],
        40.0,
    );

    // Capture column state before.
    let columns_before: Vec<(ColumnId, f32, bool)> = lv
        .columns
        .iter()
        .map(|c| (c.id, c.width, c.visible))
        .collect();

    // Run full pipeline: DropCandidate → WantsReorder → Move.
    let intent = ColumnReorderIntent::DropCandidate {
        column_id: ColumnId(1),
        from_index: ColumnIndex(0),
        to_index: ColumnIndex(2),
    };
    let reorder_directive = lv.map_reorder_intent_to_directive(intent);
    let _structure_directive = lv.map_reorder_directive_to_structure_directive(reorder_directive);

    // Capture column state after.
    let columns_after: Vec<(ColumnId, f32, bool)> = lv
        .columns
        .iter()
        .map(|c| (c.id, c.width, c.visible))
        .collect();

    // Assert no mutation.
    assert_eq!(
        columns_before, columns_after,
        "Column state must not mutate"
    );
}

/// Stage 13: Resolver + mapper chain is pure.
///
/// Multiple invocations produce identical results; no state leakage.
#[test]
fn test_stage13_full_pipeline_pure() {
    let lv = make_test_listview(
        vec![
            ColumnDef::new(1, 100.0, ""),
            ColumnDef::new(2, 150.0, ""),
            ColumnDef::new(3, 200.0, ""),
        ],
        40.0,
    );

    // First invocation: full pipeline.
    let point = Point::new(170.0, 20.0); // Over column 2.
    let drag_origin = Some((ColumnId(1), ColumnIndex(0)));
    let intent1 = lv.resolve_column_reorder_intent(point, InteractionPhase::Active, drag_origin);
    let reorder1 = lv.map_reorder_intent_to_directive(intent1);
    let struct1 = lv.map_reorder_directive_to_structure_directive(reorder1);

    // Second invocation: identical inputs.
    let intent2 = lv.resolve_column_reorder_intent(point, InteractionPhase::Active, drag_origin);
    let reorder2 = lv.map_reorder_intent_to_directive(intent2);
    let struct2 = lv.map_reorder_directive_to_structure_directive(reorder2);

    // Assert identical outputs.
    assert_eq!(intent1, intent2, "Intent must be pure");
    assert_eq!(reorder1, reorder2, "Reorder directive must be pure");
    assert_eq!(struct1, struct2, "Structure directive must be pure");
}

/// Stage 13: None reorder directive maps to None structure directive.
#[test]
fn test_stage13_none_directive_maps_to_none() {
    let lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    let structure_directive =
        lv.map_reorder_directive_to_structure_directive(ColumnReorderDirective::None);

    assert_eq!(structure_directive, ColumnStructureDirective::None);
}

/// Stage 13: WantsReorder maps directly to Move.
#[test]
fn test_stage13_wants_reorder_maps_to_move() {
    let lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 150.0, "")],
        40.0,
    );

    let reorder_directive = ColumnReorderDirective::WantsReorder {
        column_id: ColumnId(1),
        from: ColumnIndex(0),
        to: ColumnIndex(1),
    };

    let structure_directive = lv.map_reorder_directive_to_structure_directive(reorder_directive);

    assert_eq!(
        structure_directive,
        ColumnStructureDirective::Move {
            column_id: ColumnId(1),
            from: ColumnIndex(0),
            to: ColumnIndex(1),
        }
    );
}

// =============================================================================
// Stage 34/35: Tripwire Coverage Tests
// =============================================================================

/// Stage 35: Verify tripwire panics when DropCandidate with differing indices
/// would produce None directive (this should be impossible in correct code,
/// but the tripwire catches regressions).
///
/// This test is debug-only because the tripwire itself is `#[cfg(debug_assertions)]`.
#[cfg(debug_assertions)]
#[test]
fn test_stage34_tripwire_coverage() {
    // We cannot directly test that the tripwire fires because in correct code
    // it never fires. Instead, we verify the invariant the tripwire protects:
    // DropCandidate with from != to MUST produce WantsReorder, not None.
    //
    // If someone breaks the mapping logic in map_reorder_intent_to_directive(),
    // the tripwire will catch it in debug builds before any test can even run.
    //
    // This test documents the tripwire's existence and verifies the happy path.
    let lv = make_test_listview(
        vec![
            ColumnDef::new(1, 100.0, ""),
            ColumnDef::new(2, 100.0, ""),
            ColumnDef::new(3, 100.0, ""),
        ],
        40.0,
    );

    let intent = ColumnReorderIntent::DropCandidate {
        column_id: ColumnId(1),
        from_index: ColumnIndex(0),
        to_index: ColumnIndex(2),
    };

    let directive = lv.map_reorder_intent_to_directive(intent);

    // This MUST produce WantsReorder. If it produced None, the tripwire would
    // have already panicked before we reach this assertion.
    assert!(
        matches!(directive, ColumnReorderDirective::WantsReorder { .. }),
        "DropCandidate with from != to must produce WantsReorder, got {:?}",
        directive
    );
}

/// Stage 35: No-op drop (from == to) must not panic and must return None.
///
/// This test runs in both debug and release builds. The tripwire must NOT fire
/// when from == to because that's a valid no-op case.
#[test]
fn test_stage34_no_panic_on_same_position_drop() {
    let lv = make_test_listview(
        vec![ColumnDef::new(1, 100.0, ""), ColumnDef::new(2, 100.0, "")],
        40.0,
    );

    let intent = ColumnReorderIntent::DropCandidate {
        column_id: ColumnId(1),
        from_index: ColumnIndex(0),
        to_index: ColumnIndex(0), // Same position = no-op
    };

    // This must not panic in any build mode.
    let directive = lv.map_reorder_intent_to_directive(intent);

    assert_eq!(
        directive,
        ColumnReorderDirective::None,
        "DropCandidate with from == to must produce None"
    );
}
