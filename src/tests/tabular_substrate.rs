// =============================================================================
// TabularSubstrate Substrate Invariant Tests (White-Box)
// =============================================================================
//
// RFC-HAL-164 substrate verification: 10k-row scroll/hit-test/navigation/selection.
//
// These are ENGINE-INTERNAL tests requiring pub(crate) access.
// For black-box API tests, see tests/tabular_substrate.rs
//
// Invariants verified:
// - [A] Coordinate & Scroll: hit-testing consistent across scroll positions
// - [B] Virtualization: selection/focus on RowId, not realized index
// - [C] Focus & Navigation: deterministic, no drift
// - [D] Selection: independent of focus, survives scroll
//
// LEGACY READ — selection assertions use selection_state() (deprecated mirror).
// Will migrate to ordered_selection_state accessors when available.
// =============================================================================

use crate::core::math::RectF;
use crate::widgets::tabular_view::TabularSubstrate;
use crate::widgets::tabular_view::body::BodyHitResult;
use crate::widgets::tabular_view::column::Column;
use crate::widgets::tabular_view::intents::{
    FocusIntent, NavigationDirection, SelectionIntent, TabularIntent,
};
use crate::widgets::tabular_view::row::RowId;

const ROW_COUNT: usize = 10_000;
const ROW_HEIGHT: f32 = 24.0;
const VIEWPORT_HEIGHT: f32 = 480.0; // 20 rows visible
const HEADER_HEIGHT: f32 = 30.0;
const COLUMN_WIDTH: f32 = 200.0;

/// Create a TabularSubstrate with 10,000 rows, single column, fixed height.
fn create_substrate() -> (TabularSubstrate, Vec<RowId>) {
    let mut view = TabularSubstrate::new();

    // Single column
    view.add_column(Column::new(COLUMN_WIDTH));

    // 10,000 rows with fixed height (default 24px)
    let row_ids: Vec<RowId> = (0..ROW_COUNT).map(|_| RowId::new()).collect();
    for &id in &row_ids {
        view.add_row(id);
    }

    // Set viewport (header + body area)
    view.body_mut().set_viewport(RectF::new(
        0.0,
        HEADER_HEIGHT,
        COLUMN_WIDTH,
        VIEWPORT_HEIGHT,
    ));

    // Initialize sorted indices (natural order)
    view.set_sorted_indices((0..ROW_COUNT).collect());

    (view, row_ids)
}

/// Realize the viewport for the current scroll position.
fn realize(view: &mut TabularSubstrate) {
    view.test_begin_evaluation();
    view.test_resolve_geometry(COLUMN_WIDTH);
    view.test_mark_geometry_resolved();
    view.test_realize_viewport();
}

// =============================================================================
// INV-A: Coordinate & Scroll Invariants
// =============================================================================

#[test]
fn inv_a1_substrate_setup() {
    let (view, row_ids) = create_substrate();

    assert_eq!(view.body_ref().row_model().len(), ROW_COUNT);
    assert_eq!(row_ids.len(), ROW_COUNT);
    assert_eq!(view.column_model().columns().len(), 1);

    let expected_height = ROW_COUNT as f32 * ROW_HEIGHT;
    assert_eq!(view.body_ref().content_height(), expected_height);
}

#[test]
fn inv_a2_scroll_hit_test_consistency() {
    let (mut view, row_ids) = create_substrate();

    let scroll_positions: [f32; 5] = [0.0, 1000.0, 5000.0, 100_000.0, 239_000.0];

    for &scroll_y in &scroll_positions {
        let max_scroll = (ROW_COUNT as f32 * ROW_HEIGHT - VIEWPORT_HEIGHT).max(0.0);
        let scroll_y: f32 = scroll_y.min(max_scroll);

        view.body_mut().set_scroll_y(scroll_y);
        realize(&mut view);

        let expected_first_row = (scroll_y / ROW_HEIGHT).floor() as usize;
        let test_y = HEADER_HEIGHT + 12.0;
        let hit_result = view.body_ref().hit_test(COLUMN_WIDTH / 2.0, test_y);

        assert!(
            hit_result.is_some(),
            "No hit at scroll_y={}, test_y={}",
            scroll_y,
            test_y
        );

        let cell_id = hit_result.unwrap();
        let hit_row_index = row_ids
            .iter()
            .position(|&r| r == cell_id.row_id)
            .expect("Hit row not in row_ids");

        assert!(
            hit_row_index >= expected_first_row && hit_row_index <= expected_first_row + 1,
            "scroll_y={}, expected row ~{}, got row {}",
            scroll_y,
            expected_first_row,
            hit_row_index
        );
    }
}

#[test]
fn inv_a3_hit_test_tree_consistency() {
    let (mut view, row_ids) = create_substrate();
    let col_id = view.column_model().columns()[0].id;

    let scroll_positions: [f32; 4] = [0.0, 2400.0, 12000.0, 50000.0];

    for scroll_y in scroll_positions {
        view.body_mut().set_scroll_y(scroll_y);
        realize(&mut view);

        let test_y = HEADER_HEIGHT + 12.0;
        let test_x = COLUMN_WIDTH / 2.0;

        let hit_result = view.body_ref().hit_test(test_x, test_y);
        let hit_tree_result = view.body_ref().hit_test_with_tree(
            test_x,
            test_y,
            view.tree_projection_ref(),
            col_id,
            16.0,
        );

        assert!(
            hit_result.is_some(),
            "hit_test returned None at scroll_y={}",
            scroll_y
        );
        assert!(
            hit_tree_result.is_some(),
            "hit_test_with_tree returned None at scroll_y={}",
            scroll_y
        );

        let cell_id = hit_result.unwrap();
        let tree_row_id = match hit_tree_result.unwrap() {
            BodyHitResult::Cell(c) => c.row_id,
            BodyHitResult::TreeControl { row_index } => {
                view.body_ref().row_model().get(row_index).unwrap()
            }
        };

        assert_eq!(
            cell_id.row_id, tree_row_id,
            "hit_test and hit_test_with_tree disagree at scroll_y={}",
            scroll_y
        );
    }
}

// =============================================================================
// INV-C: Focus & Navigation Invariants
// =============================================================================

#[test]
fn inv_c1_navigation_no_drift() {
    let (mut view, row_ids) = create_substrate();

    realize(&mut view);

    // Navigate down 100 times from no focus
    for i in 0..100 {
        let nav_intent = TabularIntent::Focus(FocusIntent::RequestNavigate {
            from: view
                .focus_state()
                .focused()
                .map(|c| (c.row_id, c.column_id)),
            direction: NavigationDirection::Down,
        });
        view.handle_intent(&nav_intent);

        let focused = view
            .focus_state()
            .focused()
            .expect("Focus lost after navigation");
        let focus_row_index = row_ids.iter().position(|&r| r == focused.row_id).unwrap();

        // First Down from None goes to row 1. After (i+1) navigations, focus at row (i+1).
        let expected_row = i + 1;
        assert_eq!(
            focus_row_index,
            expected_row,
            "After {} navigations, at row {} (expected {})",
            i + 1,
            focus_row_index,
            expected_row
        );
    }

    // Navigate up 50 times
    for _ in 0..50 {
        let nav_intent = TabularIntent::Focus(FocusIntent::RequestNavigate {
            from: view
                .focus_state()
                .focused()
                .map(|c| (c.row_id, c.column_id)),
            direction: NavigationDirection::Up,
        });
        view.handle_intent(&nav_intent);
    }

    let after_up = view.focus_state().focused().unwrap();
    let after_up_row = row_ids.iter().position(|&r| r == after_up.row_id).unwrap();
    assert_eq!(
        after_up_row, 50,
        "Expected row 50, got row {}",
        after_up_row
    );
}

#[test]
fn inv_c2_navigation_boundaries() {
    let (mut view, row_ids) = create_substrate();
    let col_id = view.column_model().columns()[0].id;

    realize(&mut view);

    // Focus first row, try Up
    view.handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
        row_id: row_ids[0],
        column_id: col_id,
    }));
    view.handle_intent(&TabularIntent::Focus(FocusIntent::RequestNavigate {
        from: view
            .focus_state()
            .focused()
            .map(|c| (c.row_id, c.column_id)),
        direction: NavigationDirection::Up,
    }));
    assert_eq!(
        view.focus_state().focused().unwrap().row_id,
        row_ids[0],
        "Focus should clamp at first row"
    );

    // Focus last row, try Down
    let last_idx = ROW_COUNT - 1;
    view.handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
        row_id: row_ids[last_idx],
        column_id: col_id,
    }));
    view.handle_intent(&TabularIntent::Focus(FocusIntent::RequestNavigate {
        from: view
            .focus_state()
            .focused()
            .map(|c| (c.row_id, c.column_id)),
        direction: NavigationDirection::Down,
    }));
    assert_eq!(
        view.focus_state().focused().unwrap().row_id,
        row_ids[last_idx],
        "Focus should clamp at last row"
    );
}

#[test]
fn inv_c3_page_navigation() {
    let (mut view, row_ids) = create_substrate();
    let col_id = view.column_model().columns()[0].id;

    realize(&mut view);

    // Focus row 500
    view.handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
        row_id: row_ids[500],
        column_id: col_id,
    }));

    let page_size = view.page_size();

    // PageDown
    view.handle_intent(&TabularIntent::Focus(FocusIntent::RequestNavigate {
        from: view
            .focus_state()
            .focused()
            .map(|c| (c.row_id, c.column_id)),
        direction: NavigationDirection::PageDown,
    }));

    let after_pagedown = view.focus_state().focused().unwrap().row_id;
    let after_pagedown_idx = row_ids.iter().position(|&r| r == after_pagedown).unwrap();
    assert_eq!(
        after_pagedown_idx,
        500 + page_size,
        "PageDown should move {} rows",
        page_size
    );

    // PageUp
    view.handle_intent(&TabularIntent::Focus(FocusIntent::RequestNavigate {
        from: view
            .focus_state()
            .focused()
            .map(|c| (c.row_id, c.column_id)),
        direction: NavigationDirection::PageUp,
    }));

    let after_pageup = view.focus_state().focused().unwrap().row_id;
    let after_pageup_idx = row_ids.iter().position(|&r| r == after_pageup).unwrap();
    assert_eq!(after_pageup_idx, 500, "PageUp should return to row 500");
}

// =============================================================================
// INV-D: Selection Invariants
// =============================================================================

#[test]
fn inv_d1_click_to_select() {
    let (mut view, row_ids) = create_substrate();

    let scroll_y = 5000.0 * ROW_HEIGHT;
    view.body_mut().set_scroll_y(scroll_y);
    realize(&mut view);

    let test_y = HEADER_HEIGHT + 12.0;
    let hit_result = view
        .body_ref()
        .hit_test(COLUMN_WIDTH / 2.0, test_y)
        .expect("No hit");
    let hit_row_id = hit_result.row_id;

    view.handle_intent(&TabularIntent::Selection(SelectionIntent::SelectRow {
        row_id: hit_row_id,
    }));

    assert!(
        view.legacy_selection_state().is_selected(hit_row_id),
        "Row not selected after SelectRow intent"
    );
    assert_eq!(
        view.legacy_selection_state().selected_rows().len(),
        1,
        "Expected 1 selected row"
    );

    // Selection survives scroll
    view.body_mut().set_scroll_y(0.0);
    realize(&mut view);
    assert!(
        view.legacy_selection_state().is_selected(hit_row_id),
        "Selection lost after scroll"
    );
}

#[test]
fn inv_d2_selection_focus_independence() {
    let (mut view, row_ids) = create_substrate();
    let col_id = view.column_model().columns()[0].id;

    realize(&mut view);

    // Select row 100
    view.handle_intent(&TabularIntent::Selection(SelectionIntent::SelectRow {
        row_id: row_ids[100],
    }));

    // Focus row 200
    view.handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
        row_id: row_ids[200],
        column_id: col_id,
    }));

    assert!(
        view.legacy_selection_state().is_selected(row_ids[100]),
        "Selection lost"
    );
    assert_eq!(
        view.focus_state().focused().unwrap().row_id,
        row_ids[200],
        "Focus wrong"
    );

    // Navigate focus 10 times
    for _ in 0..10 {
        view.handle_intent(&TabularIntent::Focus(FocusIntent::RequestNavigate {
            from: view
                .focus_state()
                .focused()
                .map(|c| (c.row_id, c.column_id)),
            direction: NavigationDirection::Down,
        }));
    }

    // Selection still at row 100
    assert!(
        view.legacy_selection_state().is_selected(row_ids[100]),
        "Selection changed after focus navigation"
    );

    let focus_row = view.focus_state().focused().unwrap().row_id;
    let focus_idx = row_ids.iter().position(|&r| r == focus_row).unwrap();
    assert!(
        focus_idx >= 205 && focus_idx <= 215,
        "Focus at wrong row {} (expected ~210)",
        focus_idx
    );
}

#[test]
fn inv_d3_range_selection() {
    let (mut view, row_ids) = create_substrate();

    realize(&mut view);

    // Select row 50 (sets anchor)
    view.handle_intent(&TabularIntent::Selection(SelectionIntent::SelectRow {
        row_id: row_ids[50],
    }));

    // Extend to row 60
    view.handle_intent(&TabularIntent::Selection(SelectionIntent::ExtendToRow {
        row_id: row_ids[60],
    }));

    // Should have rows 50-60 selected (11 rows)
    let selected = view.legacy_selection_state().selected_rows();
    assert_eq!(
        selected.len(),
        11,
        "Expected 11 selected rows, got {}",
        selected.len()
    );

    for i in 50..=60 {
        assert!(
            view.legacy_selection_state().is_selected(row_ids[i]),
            "Row {} not selected in range",
            i
        );
    }
}
