// =============================================================================
// RFC-HAL-174: Edit vs Focus Separation Tests
// =============================================================================
//
// Verifies that:
// - All Focus/Sort/Tree intents are rejected during active edit.
// - Cancel restores pre-edit focus.
// - Commit preserves focus on edited cell.
// - Nested begin edit is forbidden.
// - Mismatched commit/cancel targets are rejected.
// - EditIntent never leaks into sort/tree state.
//
// All tests use only public APIs.
// =============================================================================

#[allow(unused_imports)]
use halcyon::widgets::tabular_view::{
    Column, ColumnId, EditIntent, EditPayload, FocusIntent, NavigationDirection, RowComparator,
    RowId, SortDirection, SortIntent, TabularIntent, TabularView, TreeIntent, TreeNodeMeta,
};
use std::cmp::Ordering;

fn setup_view() -> (TabularView, Vec<ColumnId>, Vec<RowId>) {
    let mut view = TabularView::new();
    view.add_column(Column::new(100.0));
    view.add_column(Column::new(100.0));
    let col_a = view.column_model().columns()[0].id;
    let col_b = view.column_model().columns()[1].id;

    let r0 = RowId::new();
    let r1 = RowId::new();
    let r2 = RowId::new();
    view.add_row(r0);
    view.add_row(r1);
    view.add_row(r2);

    (view, vec![col_a, col_b], vec![r0, r1, r2])
}

// =============================================================================
// Session lifecycle
// =============================================================================

#[test]
fn test_no_edit_session_initially() {
    let (view, _, _) = setup_view();
    assert!(!view.is_editing());
    assert!(view.edit_session().is_none());
}

#[test]
fn test_begin_edit_creates_session() {
    let (mut view, cols, rows) = setup_view();

    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[1],
        column_id: cols[0],
    }));

    assert!(view.is_editing());
    let session = view.edit_session().unwrap();
    assert_eq!(session.editing_cell().row_id, rows[1]);
    assert_eq!(session.editing_cell().column_id, cols[0]);
}

#[test]
fn test_begin_edit_records_pre_edit_focus() {
    let (mut view, cols, rows) = setup_view();

    // Set focus on row[0], col[1]
    view.handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
        row_id: rows[0],
        column_id: cols[1],
    }));
    assert_eq!(view.focus_state().focused().unwrap().row_id, rows[0]);
    assert_eq!(view.focus_state().focused().unwrap().column_id, cols[1]);

    // Begin edit on row[1], col[0]
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[1],
        column_id: cols[0],
    }));

    let session = view.edit_session().unwrap();
    // Pre-edit focus was row[0], col[1]
    let pre = session.pre_edit_focus().unwrap();
    assert_eq!(pre.row_id, rows[0]);
    assert_eq!(pre.column_id, cols[1]);
    // Current focus moved to edited cell
    assert_eq!(view.focus_state().focused().unwrap().row_id, rows[1]);
    assert_eq!(view.focus_state().focused().unwrap().column_id, cols[0]);
}

#[test]
fn test_begin_edit_with_no_prior_focus() {
    let (mut view, cols, rows) = setup_view();
    assert!(view.focus_state().focused().is_none());

    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[2],
        column_id: cols[1],
    }));

    let session = view.edit_session().unwrap();
    assert!(session.pre_edit_focus().is_none());
    // Focus moved to the edited cell
    assert_eq!(view.focus_state().focused().unwrap().row_id, rows[2]);
    assert_eq!(view.focus_state().focused().unwrap().column_id, cols[1]);
}

// =============================================================================
// Commit
// =============================================================================

#[test]
fn test_commit_preserves_focus_on_edited_cell() {
    let (mut view, cols, rows) = setup_view();

    // Focus row[0]
    view.handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
        row_id: rows[0],
        column_id: cols[0],
    }));

    // Begin edit on row[1]
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[1],
        column_id: cols[1],
    }));

    // Commit
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestCommitEdit {
        row_id: rows[1],
        column_id: cols[1],
        payload: EditPayload::String("value".into()),
    }));

    assert!(!view.is_editing());
    // Focus stays on the committed cell
    let focused = view.focus_state().focused().unwrap();
    assert_eq!(focused.row_id, rows[1]);
    assert_eq!(focused.column_id, cols[1]);
}

#[test]
fn test_commit_without_active_session_is_noop() {
    let (mut view, cols, rows) = setup_view();
    let v_before = view.focus_state().version();

    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestCommitEdit {
        row_id: rows[0],
        column_id: cols[0],
        payload: EditPayload::None,
    }));

    assert!(!view.is_editing());
    assert_eq!(view.focus_state().version(), v_before);
}

#[test]
fn test_commit_does_not_bump_version_when_focus_unchanged() {
    let (mut view, cols, rows) = setup_view();

    // Begin edit — focus moves to edited cell
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));
    // Focus is now on (rows[0], cols[0]) — same as editing_cell
    let v_before = view.focus_state().version();

    // Commit — focus stays on editing_cell, which is already focused
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestCommitEdit {
        row_id: rows[0],
        column_id: cols[0],
        payload: EditPayload::None,
    }));

    // Version should NOT have bumped (focus didn't actually change)
    assert_eq!(view.focus_state().version(), v_before);
}

// =============================================================================
// Cancel
// =============================================================================

#[test]
fn test_cancel_restores_pre_edit_focus() {
    let (mut view, cols, rows) = setup_view();

    // Focus row[0], col[0]
    view.handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
        row_id: rows[0],
        column_id: cols[0],
    }));

    // Begin edit on row[2], col[1]
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[2],
        column_id: cols[1],
    }));
    assert_eq!(view.focus_state().focused().unwrap().row_id, rows[2]);

    // Cancel
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestCancelEdit {
        row_id: rows[2],
        column_id: cols[1],
    }));

    assert!(!view.is_editing());
    // Focus restored to pre-edit: row[0], col[0]
    let focused = view.focus_state().focused().unwrap();
    assert_eq!(focused.row_id, rows[0]);
    assert_eq!(focused.column_id, cols[0]);
}

#[test]
fn test_cancel_with_no_pre_edit_focus_clears_focus() {
    let (mut view, cols, rows) = setup_view();
    assert!(view.focus_state().focused().is_none());

    // Begin edit (no prior focus)
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[1],
        column_id: cols[0],
    }));

    // Cancel
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestCancelEdit {
        row_id: rows[1],
        column_id: cols[0],
    }));

    assert!(!view.is_editing());
    assert!(view.focus_state().focused().is_none());
}

#[test]
fn test_cancel_without_active_session_is_noop() {
    let (mut view, cols, rows) = setup_view();

    // Set focus
    view.handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
        row_id: rows[0],
        column_id: cols[0],
    }));
    let v_before = view.focus_state().version();

    // Cancel with no session
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestCancelEdit {
        row_id: rows[1],
        column_id: cols[1],
    }));

    assert!(!view.is_editing());
    // Focus unchanged
    assert_eq!(view.focus_state().focused().unwrap().row_id, rows[0]);
    assert_eq!(view.focus_state().version(), v_before);
}

// =============================================================================
// Focus blocked during edit (all variants)
// =============================================================================

#[cfg(not(debug_assertions))]
#[test]
fn test_navigate_during_edit_rejected() {
    let (mut view, cols, rows) = setup_view();

    // Focus row[1], col[0]
    view.handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
        row_id: rows[1],
        column_id: cols[0],
    }));

    // Begin edit
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[1],
        column_id: cols[0],
    }));
    let v_before = view.focus_state().version();

    // All navigation directions rejected
    for dir in [
        NavigationDirection::Up,
        NavigationDirection::Down,
        NavigationDirection::Left,
        NavigationDirection::Right,
        NavigationDirection::Home,
        NavigationDirection::End,
        NavigationDirection::PageUp,
        NavigationDirection::PageDown,
    ] {
        view.handle_intent(&TabularIntent::Focus(FocusIntent::RequestNavigate {
            from: view
                .focus_state()
                .focused()
                .map(|c| (c.row_id, c.column_id)),
            direction: dir,
        }));
    }

    // Focus unchanged
    assert_eq!(view.focus_state().focused().unwrap().row_id, rows[1]);
    assert_eq!(view.focus_state().focused().unwrap().column_id, cols[0]);
    assert_eq!(view.focus_state().version(), v_before);
}

#[cfg(not(debug_assertions))]
#[test]
fn test_request_focus_during_edit_rejected() {
    let (mut view, cols, rows) = setup_view();

    // Begin edit on row[0], col[0]
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));
    let v_before = view.focus_state().version();

    // RequestFocus is blocked during edit
    view.handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
        row_id: rows[2],
        column_id: cols[1],
    }));

    // Focus unchanged — still on edited cell
    assert_eq!(view.focus_state().focused().unwrap().row_id, rows[0]);
    assert_eq!(view.focus_state().focused().unwrap().column_id, cols[0]);
    assert_eq!(view.focus_state().version(), v_before);
}

#[cfg(not(debug_assertions))]
#[test]
fn test_clear_focus_during_edit_rejected() {
    let (mut view, cols, rows) = setup_view();

    // Begin edit
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));
    let v_before = view.focus_state().version();

    // ClearFocus is blocked during edit
    view.handle_intent(&TabularIntent::Focus(FocusIntent::RequestClearFocus));

    // Focus unchanged
    assert!(view.focus_state().focused().is_some());
    assert_eq!(view.focus_state().version(), v_before);
}

// =============================================================================
// Sort blocked during edit
// =============================================================================

#[cfg(not(debug_assertions))]
#[test]
fn test_sort_during_edit_is_rejected() {
    let (mut view, cols, rows) = setup_view();

    // Begin edit
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));

    // Sort silently rejected
    view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
        column_id: cols[0],
        direction: Some(SortDirection::Ascending),
    }));

    // Sort state remains inactive
    assert!(!view.sort_state().is_active());
}

#[test]
fn test_sort_after_commit_works() {
    let (mut view, cols, rows) = setup_view();

    // Begin + commit edit
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestCommitEdit {
        row_id: rows[0],
        column_id: cols[0],
        payload: EditPayload::None,
    }));

    // Sort should work now
    view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
        column_id: cols[0],
        direction: Some(SortDirection::Ascending),
    }));

    assert!(view.sort_state().is_active());
}

#[test]
fn test_sort_after_cancel_works() {
    let (mut view, cols, rows) = setup_view();

    // Begin + cancel edit
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestCancelEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));

    // Sort should work now
    view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
        column_id: cols[1],
        direction: Some(SortDirection::Descending),
    }));

    assert!(view.sort_state().is_active());
}

// =============================================================================
// Tree blocked during edit
// =============================================================================

#[cfg(not(debug_assertions))]
#[test]
fn test_tree_during_edit_is_rejected() {
    let (mut view, cols, rows) = setup_view();

    // Set up tree
    view.set_tree_metadata(vec![
        TreeNodeMeta::root(true),
        TreeNodeMeta::leaf(0, 1),
        TreeNodeMeta::leaf(0, 1),
    ]);
    view.tree_expand(0);
    assert!(view.tree_projection().is_expanded(0));

    // Begin edit
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[1],
        column_id: cols[0],
    }));

    // Tree collapse silently rejected
    view.handle_intent(&TabularIntent::Tree(TreeIntent::Collapse { row_index: 0 }));

    // Node still expanded (collapse was rejected)
    assert!(view.tree_projection().is_expanded(0));
}

#[test]
fn test_tree_after_edit_ends_works() {
    let (mut view, cols, rows) = setup_view();

    // Set up tree
    view.set_tree_metadata(vec![
        TreeNodeMeta::root(true),
        TreeNodeMeta::leaf(0, 1),
        TreeNodeMeta::leaf(0, 1),
    ]);
    view.tree_expand(0);
    assert!(view.tree_projection().is_expanded(0));

    // Begin + cancel edit
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestCancelEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));

    // Tree collapse should now work (intent accepted, not rejected)
    view.handle_intent(&TabularIntent::Tree(TreeIntent::Collapse { row_index: 0 }));

    // Node 0 is no longer expanded
    assert!(!view.tree_projection().is_expanded(0));
}

// =============================================================================
// Version semantics
// =============================================================================

#[test]
fn test_begin_edit_bumps_version() {
    let (mut view, cols, rows) = setup_view();
    let v0 = view.focus_state().version();

    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));

    assert!(view.focus_state().version() > v0);
}

#[test]
fn test_cancel_bumps_version_when_focus_changes() {
    let (mut view, cols, rows) = setup_view();

    // Set focus first so cancel restores to a different cell
    view.handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
        row_id: rows[0],
        column_id: cols[0],
    }));

    // Begin edit on a different cell
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[1],
        column_id: cols[1],
    }));
    let v1 = view.focus_state().version();

    // Cancel — focus changes back to row[0]
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestCancelEdit {
        row_id: rows[1],
        column_id: cols[1],
    }));

    assert!(view.focus_state().version() > v1);
}

// =============================================================================
// Edit does not leak into sort/tree state
// =============================================================================

#[test]
fn test_edit_lifecycle_does_not_mutate_sort() {
    let (mut view, cols, rows) = setup_view();

    // Activate sort first
    view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
        column_id: cols[0],
        direction: Some(SortDirection::Ascending),
    }));
    assert!(view.sort_state().is_active());
    let sort_col = view.sort_state().active_column();
    let sort_dir = view.sort_state().direction();

    // Full edit lifecycle
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[1],
        column_id: cols[1],
    }));
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestCommitEdit {
        row_id: rows[1],
        column_id: cols[1],
        payload: EditPayload::String("x".into()),
    }));

    // Sort state unchanged
    assert!(view.sort_state().is_active());
    assert_eq!(view.sort_state().active_column(), sort_col);
    assert_eq!(view.sort_state().direction(), sort_dir);
}

#[test]
fn test_edit_lifecycle_does_not_mutate_tree() {
    let (mut view, cols, rows) = setup_view();

    // Set up tree
    view.set_tree_metadata(vec![
        TreeNodeMeta::root(true),
        TreeNodeMeta::leaf(0, 1),
        TreeNodeMeta::leaf(0, 1),
    ]);
    view.tree_expand(0);
    let version_before = view.tree_projection().version();

    // Full edit lifecycle
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestCancelEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));

    // Tree state unchanged: still expanded, version didn't increment
    assert!(view.tree_projection().is_expanded(0));
    assert_eq!(view.tree_projection().version(), version_before);
}

// =============================================================================
// Mismatched commit/cancel targets
// =============================================================================

#[cfg(not(debug_assertions))]
#[test]
fn test_commit_mismatched_target_ignored() {
    let (mut view, cols, rows) = setup_view();

    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));

    // Commit with wrong target — ignored in release
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestCommitEdit {
        row_id: rows[1],
        column_id: cols[1],
        payload: EditPayload::None,
    }));

    // Still editing
    assert!(view.is_editing());
    assert_eq!(view.edit_session().unwrap().editing_cell().row_id, rows[0]);
}

#[cfg(not(debug_assertions))]
#[test]
fn test_cancel_mismatched_target_ignored() {
    let (mut view, cols, rows) = setup_view();

    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));

    // Cancel with wrong target — ignored in release
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestCancelEdit {
        row_id: rows[2],
        column_id: cols[1],
    }));

    // Still editing
    assert!(view.is_editing());
}

// =============================================================================
// Nested begin edit
// =============================================================================

#[cfg(not(debug_assertions))]
#[test]
fn test_nested_begin_edit_ignored() {
    let (mut view, cols, rows) = setup_view();

    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));

    // Second begin — ignored in release
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[1],
        column_id: cols[1],
    }));

    // Original session intact
    assert_eq!(view.edit_session().unwrap().editing_cell().row_id, rows[0]);
    assert_eq!(
        view.edit_session().unwrap().editing_cell().column_id,
        cols[0]
    );
}

// =============================================================================
// Debug panic guards
// =============================================================================

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "RFC-HAL-174: SortIntent rejected during active edit session")]
fn test_sort_during_edit_debug_panics() {
    let (mut view, cols, rows) = setup_view();

    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));

    view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
        column_id: cols[0],
        direction: Some(SortDirection::Ascending),
    }));
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "RFC-HAL-174: TreeIntent rejected during active edit session")]
fn test_tree_during_edit_debug_panics() {
    let (mut view, cols, rows) = setup_view();

    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));

    view.handle_intent(&TabularIntent::Tree(TreeIntent::Toggle { row_index: 0 }));
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "RFC-HAL-174: FocusIntent rejected during active edit session")]
fn test_focus_during_edit_debug_panics() {
    let (mut view, cols, rows) = setup_view();

    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));

    view.handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
        row_id: rows[1],
        column_id: cols[1],
    }));
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "RFC-HAL-174: nested RequestBeginEdit forbidden")]
fn test_nested_begin_edit_debug_panics() {
    let (mut view, cols, rows) = setup_view();

    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));

    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[1],
        column_id: cols[1],
    }));
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "RFC-HAL-174: commit target mismatch")]
fn test_commit_mismatch_debug_panics() {
    let (mut view, cols, rows) = setup_view();

    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));

    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestCommitEdit {
        row_id: rows[1],
        column_id: cols[1],
        payload: EditPayload::None,
    }));
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "RFC-HAL-174: cancel target mismatch")]
fn test_cancel_mismatch_debug_panics() {
    let (mut view, cols, rows) = setup_view();

    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));

    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestCancelEdit {
        row_id: rows[2],
        column_id: cols[1],
    }));
}

// =============================================================================
// INV-EDIT-ORDER: set_comparator deferred during edit
// =============================================================================

#[allow(dead_code)]
struct ReverseComparator;
impl RowComparator for ReverseComparator {
    fn compare_rows(&self, a: usize, b: usize, _col: ColumnId) -> Option<Ordering> {
        Some(b.cmp(&a))
    }
}

#[allow(dead_code)]
struct ForwardComparator;
impl RowComparator for ForwardComparator {
    fn compare_rows(&self, a: usize, b: usize, _col: ColumnId) -> Option<Ordering> {
        Some(a.cmp(&b))
    }
}

#[cfg(not(debug_assertions))]
#[test]
fn test_set_comparator_during_edit_is_deferred() {
    let (mut view, cols, rows) = setup_view();

    // Activate sort with initial comparator
    view.set_comparator(ReverseComparator);
    view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
        column_id: cols[0],
        direction: Some(SortDirection::Ascending),
    }));
    let version_after_sort = view.sort_state().version();
    let dirty_after_sort = view.sort_state().is_dirty();

    // Begin edit
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));
    assert!(view.is_editing());

    // set_comparator during edit: deferred, sort state unchanged
    view.set_comparator(ForwardComparator);
    assert_eq!(view.sort_state().version(), version_after_sort);
    assert_eq!(view.sort_state().is_dirty(), dirty_after_sort);
}

#[cfg(not(debug_assertions))]
#[test]
fn test_set_comparator_after_edit_commit_applies() {
    let (mut view, cols, rows) = setup_view();

    // Activate sort
    view.set_comparator(ReverseComparator);
    view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
        column_id: cols[0],
        direction: Some(SortDirection::Ascending),
    }));
    let version_after_sort = view.sort_state().version();

    // Begin edit
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));

    // Defer comparator change — version unchanged during edit
    view.set_comparator(ForwardComparator);
    assert_eq!(view.sort_state().version(), version_after_sort);

    // Commit edit: deferred comparator applied, version bumps
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestCommitEdit {
        row_id: rows[0],
        column_id: cols[0],
        payload: EditPayload::None,
    }));

    assert!(!view.is_editing());
    assert!(view.sort_state().version() > version_after_sort);
    assert!(view.sort_state().is_dirty());
}

#[cfg(not(debug_assertions))]
#[test]
fn test_set_comparator_after_edit_cancel_applies() {
    let (mut view, cols, rows) = setup_view();

    // Activate sort
    view.set_comparator(ReverseComparator);
    view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
        column_id: cols[0],
        direction: Some(SortDirection::Ascending),
    }));
    let version_after_sort = view.sort_state().version();

    // Begin edit
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));

    // Defer comparator change — version unchanged during edit
    view.set_comparator(ForwardComparator);
    assert_eq!(view.sort_state().version(), version_after_sort);

    // Cancel edit: deferred comparator applied, version bumps
    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestCancelEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));

    assert!(!view.is_editing());
    assert!(view.sort_state().version() > version_after_sort);
    assert!(view.sort_state().is_dirty());
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "RFC-HAL-174: set_comparator forbidden during active edit session")]
fn test_set_comparator_during_edit_debug_panics() {
    let (mut view, cols, rows) = setup_view();

    view.handle_intent(&TabularIntent::Edit(EditIntent::RequestBeginEdit {
        row_id: rows[0],
        column_id: cols[0],
    }));

    view.set_comparator(ForwardComparator);
}
