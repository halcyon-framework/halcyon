// =============================================================================
// ListView Adapter Integration Tests (Black-Box)
// =============================================================================
//
// RFC-HAL-179–182: Proves ListView as pure adapter over TabularSubstrate.
// RFC-PM-001: Virtualization Identity Law (BINDING)
//
// These tests verify:
// - ListView wraps TabularSubstrate without owning data/selection/focus
// - Interaction delegation via TabularIntent
// - State access through public TabularSubstrate API
// - Selection survives scroll (PM-001)
//
// HARD CONSTRAINT: Zero substrate diffs. TabularSubstrate tests unchanged.
//
// Selection assertions use ordered_selection() (authoritative).
// =============================================================================

use halcyon::widgets::list_view::ListView;
use halcyon::widgets::tabular_view::TabularSubstrate;
use halcyon::widgets::tabular_view::column::Column;
use halcyon::widgets::tabular_view::intents::{
    FocusIntent, NavigationDirection, SelectionIntent, TabularIntent,
};
use halcyon::widgets::tabular_view::row::RowId;

const ROW_COUNT: usize = 1000;
const COLUMN_WIDTH: f32 = 200.0;

/// Create a ListView with 1000 rows, single column.
fn create_list_view() -> (ListView, Vec<RowId>) {
    let mut tabular = TabularSubstrate::new();
    tabular.add_column(Column::new(COLUMN_WIDTH));

    let row_ids: Vec<RowId> = (0..ROW_COUNT).map(|_| RowId::new()).collect();
    for &id in &row_ids {
        tabular.add_row(id);
    }

    // Initialize sorted_indices for navigation support.
    // TabularSubstrate requires sorted_indices to be set before navigation can work.
    tabular.set_sorted_indices((0..ROW_COUNT).collect());

    let list_view = ListView::new(tabular);
    (list_view, row_ids)
}

// =============================================================================
// ADAPTER-1: ListView wraps TabularSubstrate (RFC-HAL-182)
// =============================================================================

#[test]
fn adapter_wraps_tabular_view() {
    let (list_view, row_ids) = create_list_view();

    // ListView provides access to inner TabularSubstrate
    let tabular = list_view.tabular_view();

    // Row model accessible through TabularSubstrate
    assert_eq!(tabular.row_model().len(), ROW_COUNT);

    // Column model accessible through TabularSubstrate
    assert_eq!(tabular.column_model().columns().len(), 1);

    // Rows are the same
    for i in 0..10 {
        assert_eq!(tabular.row_model().get(i), Some(row_ids[i]));
    }
}

// =============================================================================
// ADAPTER-2: Selection via Intent Delegation (RFC-HAL-180)
// =============================================================================

#[test]
fn adapter_selection_via_intent() {
    let (mut list_view, row_ids) = create_list_view();

    // Initially no selection (PM-001-R1: Use RowId-based API)
    assert!(
        list_view
            .tabular_view()
            .ordered_selection()
            .is_selection_empty()
    );

    // Select row through TabularSubstrate (as adapter would after translating click)
    list_view
        .tabular_view_mut()
        .handle_intent(&TabularIntent::Selection(SelectionIntent::SelectRow {
            row_id: row_ids[50],
        }));

    // Selection visible through authoritative API (PM-001-R1: RowId-based)
    assert!(
        list_view
            .tabular_view()
            .ordered_selection()
            .is_selected(row_ids[50])
    );
    assert_eq!(
        list_view
            .tabular_view()
            .ordered_selection()
            .selection_count(),
        1
    );
}

#[test]
fn adapter_range_selection_via_intent() {
    let (mut list_view, row_ids) = create_list_view();

    // Select anchor
    list_view
        .tabular_view_mut()
        .handle_intent(&TabularIntent::Selection(SelectionIntent::SelectRow {
            row_id: row_ids[100],
        }));

    // Extend selection (as shift+click would)
    list_view
        .tabular_view_mut()
        .handle_intent(&TabularIntent::Selection(SelectionIntent::ExtendToRow {
            row_id: row_ids[110],
        }));

    // 11 rows selected (100-110 inclusive)
    assert_eq!(
        list_view
            .tabular_view()
            .ordered_selection()
            .selection_count(),
        11
    );
    for i in 100..=110 {
        assert!(
            list_view
                .tabular_view()
                .ordered_selection()
                .is_selected(row_ids[i]),
            "Row {} should be selected",
            i
        );
    }
}

// =============================================================================
// ADAPTER-3: Focus via Intent Delegation (RFC-HAL-180)
// =============================================================================

#[test]
fn adapter_focus_via_intent() {
    let (mut list_view, row_ids) = create_list_view();
    let col_id = list_view.tabular_view().column_model().columns()[0].id;

    // Initially no focus
    assert!(list_view.tabular_view().focus_state().focused().is_none());

    // Focus row through intent
    list_view
        .tabular_view_mut()
        .handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
            row_id: row_ids[25],
            column_id: col_id,
        }));

    // Focus visible through public API
    let focused = list_view
        .tabular_view()
        .focus_state()
        .focused()
        .expect("Focus should be set");
    assert_eq!(focused.row_id, row_ids[25]);
}

#[test]
fn adapter_focus_navigation_via_intent() {
    let (mut list_view, row_ids) = create_list_view();
    let col_id = list_view.tabular_view().column_model().columns()[0].id;

    // Focus row 50
    list_view
        .tabular_view_mut()
        .handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
            row_id: row_ids[50],
            column_id: col_id,
        }));

    // Navigate down 10 times (as keyboard down-arrow would)
    for _ in 0..10 {
        let from = list_view
            .tabular_view()
            .focus_state()
            .focused()
            .map(|c| (c.row_id, c.column_id));
        list_view
            .tabular_view_mut()
            .handle_intent(&TabularIntent::Focus(FocusIntent::RequestNavigate {
                from,
                direction: NavigationDirection::Down,
            }));
    }

    // Focus should be at row 60
    let focused = list_view
        .tabular_view()
        .focus_state()
        .focused()
        .expect("Focus should exist");
    let focus_idx = row_ids.iter().position(|&r| r == focused.row_id).unwrap();
    assert_eq!(
        focus_idx, 60,
        "After 10 Down from row 50, should be at row 60"
    );
}

// =============================================================================
// ADAPTER-4: Selection Survives Scroll (PM-001: Virtualization Independence)
// =============================================================================
//
// PM-001-R4: Selection survives invisibility (scroll/collapse/filter/sort).
// This test verifies that selection is keyed by RowId (PM-001-R1) and is not
// affected by visibility changes (PM-001-R2).
// =============================================================================

#[test]
fn adapter_selection_survives_scroll() {
    let (mut list_view, row_ids) = create_list_view();

    // Select row 500 (deep in the list)
    list_view
        .tabular_view_mut()
        .handle_intent(&TabularIntent::Selection(SelectionIntent::SelectRow {
            row_id: row_ids[500],
        }));

    // Scroll to top (row 500 not visible)
    list_view.tabular_view_mut().set_scroll_y(0.0);

    // PM-001: Selection survives scroll (invisibility ≠ deletion)
    assert!(
        list_view
            .tabular_view()
            .ordered_selection()
            .is_selected(row_ids[500]),
        "Selection should survive scroll to top (PM-001-R4)"
    );

    // Scroll to bottom
    let content_height = list_view.tabular_view().content_height();
    list_view
        .tabular_view_mut()
        .set_scroll_y(content_height - 100.0);

    // PM-001: Selection still intact after scroll
    assert!(
        list_view
            .tabular_view()
            .ordered_selection()
            .is_selected(row_ids[500]),
        "Selection should survive scroll to bottom (PM-001-R4)"
    );
}

// =============================================================================
// ADAPTER-5: Focus/Selection Independence (RFC-HAL-175/178)
// =============================================================================

#[test]
fn adapter_focus_selection_independence() {
    let (mut list_view, row_ids) = create_list_view();
    let col_id = list_view.tabular_view().column_model().columns()[0].id;

    // Select row 100
    list_view
        .tabular_view_mut()
        .handle_intent(&TabularIntent::Selection(SelectionIntent::SelectRow {
            row_id: row_ids[100],
        }));

    // Focus row 200 (different from selection)
    list_view
        .tabular_view_mut()
        .handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
            row_id: row_ids[200],
            column_id: col_id,
        }));

    // Both states independent
    assert!(
        list_view
            .tabular_view()
            .ordered_selection()
            .is_selected(row_ids[100]),
        "Selection should remain at row 100"
    );
    assert_eq!(
        list_view
            .tabular_view()
            .focus_state()
            .focused()
            .unwrap()
            .row_id,
        row_ids[200],
        "Focus should be at row 200"
    );

    // Navigate focus without affecting selection
    for _ in 0..20 {
        let from = list_view
            .tabular_view()
            .focus_state()
            .focused()
            .map(|c| (c.row_id, c.column_id));
        list_view
            .tabular_view_mut()
            .handle_intent(&TabularIntent::Focus(FocusIntent::RequestNavigate {
                from,
                direction: NavigationDirection::Down,
            }));
    }

    // Selection unchanged
    assert!(
        list_view
            .tabular_view()
            .ordered_selection()
            .is_selected(row_ids[100]),
        "Selection should not change with focus navigation"
    );
    assert_eq!(
        list_view
            .tabular_view()
            .ordered_selection()
            .selection_count(),
        1
    );

    // Focus moved
    let focused = list_view.tabular_view().focus_state().focused().unwrap();
    let focus_idx = row_ids.iter().position(|&r| r == focused.row_id).unwrap();
    assert_eq!(
        focus_idx, 220,
        "Focus should be at row 220 after navigation"
    );
}

// =============================================================================
// ADAPTER-6: Adapter State Separation
// =============================================================================

#[test]
fn adapter_owns_no_selection_state() {
    let (mut list_view, row_ids) = create_list_view();

    // Select through TabularSubstrate
    list_view
        .tabular_view_mut()
        .handle_intent(&TabularIntent::Selection(SelectionIntent::SelectRow {
            row_id: row_ids[10],
        }));

    // Get reference to TabularSubstrate, check selection
    let tabular_ref = list_view.tabular_view();
    assert!(tabular_ref.ordered_selection().is_selected(row_ids[10]));

    // Clear selection through TabularSubstrate
    list_view
        .tabular_view_mut()
        .handle_intent(&TabularIntent::Selection(SelectionIntent::ClearSelection));

    // Selection cleared - ListView has no shadow state
    assert!(
        list_view
            .tabular_view()
            .ordered_selection()
            .is_selection_empty()
    );
    assert_eq!(
        list_view
            .tabular_view()
            .ordered_selection()
            .selection_count(),
        0
    );
}
