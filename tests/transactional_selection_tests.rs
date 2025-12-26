// ============================================================================
// RFC-HAL-136: Transactional Selection Tests
// ============================================================================
//
// Table-driven tests covering:
// - Incremental build without loss
// - Click navigation preserving working selection
// - Space toggling
// - Commit snapshot correctness
// - Cancel restoring committed state
// - Immediate mode untouched

use std::collections::HashSet;

use halcyon::widgets::list_state::{
    ListAction, ListState, SelectionInteractionModel, SelectionMode, reduce_list,
};

// ============================================================================
// Test Utilities
// ============================================================================

fn make_list_state(mode: SelectionMode, interaction_model: SelectionInteractionModel) -> ListState {
    let mut state = ListState::new(mode);
    state.set_interaction_model(interaction_model);
    state
}

fn set_to_vec(set: &HashSet<usize>) -> Vec<usize> {
    let mut v: Vec<_> = set.iter().copied().collect();
    v.sort();
    v
}

// ============================================================================
// Test Case Structures
// ============================================================================

/// Test case for transactional selection behavior
struct TransactionalTestCase {
    name: &'static str,
    selection_mode: SelectionMode,
    item_count: usize,
    /// Actions to perform before beginning transaction
    setup_actions: Vec<ListAction>,
    /// Expected working selection after setup
    expected_setup_selection: Vec<usize>,
    /// Actions to perform after beginning transaction
    transaction_actions: Vec<ListAction>,
    /// Expected working selection after transaction actions
    expected_working_selection: Vec<usize>,
    /// If true, commit the transaction; otherwise, cancel it
    commit: bool,
    /// Expected final selection after commit/cancel
    expected_final_selection: Vec<usize>,
}

// ============================================================================
// RFC-HAL-136 Invariant Tests
// ============================================================================

/// INV-SEL-TXN-STATE-1: Working and committed selection are distinct containers.
#[test]
fn test_working_and_committed_are_distinct() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 5;

    // Setup: select items 0, 1 in immediate mode before switching
    reduce_list(&mut state, ListAction::Click { index: 0 }, item_count);

    // Begin transaction
    assert!(state.begin_transaction());

    // Working and committed should be distinct after begin
    assert_eq!(state.working_selection(), state.committed_selection());

    // Modify working selection
    reduce_list(&mut state, ListAction::ToggleFocused, item_count);
    reduce_list(&mut state, ListAction::MoveFocusDown, item_count);
    reduce_list(&mut state, ListAction::ToggleFocused, item_count);

    // Working selection should differ from committed
    assert_ne!(state.working_selection(), state.committed_selection());

    // Committed should still have original
    let committed: Vec<_> = state
        .committed_selection()
        .iter()
        .map(|id| ListState::id_to_index(*id))
        .collect();
    assert!(committed.contains(&0));
}

/// INV-SEL-TXN-STATE-2: Committed selection immutable during active transaction.
#[test]
fn test_committed_immutable_during_transaction() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 5;

    // Setup
    reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);

    // Begin transaction
    assert!(state.begin_transaction());
    let committed_before = state.committed_selection().clone();

    // Many working selection changes
    reduce_list(&mut state, ListAction::ToggleFocused, item_count);
    reduce_list(&mut state, ListAction::MoveFocusDown, item_count);
    reduce_list(&mut state, ListAction::ToggleFocused, item_count);
    reduce_list(&mut state, ListAction::ExtendDown, item_count);

    // Committed unchanged
    assert_eq!(state.committed_selection(), &committed_before);
}

/// INV-SEL-TXN-STATE-3: Commit atomically replaces committed selection.
#[test]
fn test_commit_atomically_replaces_committed() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 5;

    // Setup: select item 0
    reduce_list(&mut state, ListAction::Click { index: 0 }, item_count);

    // Begin transaction
    assert!(state.begin_transaction());

    // Change working selection to items 1, 2, 3
    state.selected_ids.clear();
    state.selected_ids.insert(ListState::index_to_id(1));
    state.selected_ids.insert(ListState::index_to_id(2));
    state.selected_ids.insert(ListState::index_to_id(3));

    // Commit
    let committed = state.commit_transaction().unwrap();
    let committed_indices: Vec<usize> = committed
        .iter()
        .map(|id| ListState::id_to_index(*id))
        .collect();

    // Committed should now match working (1, 2, 3)
    assert!(committed_indices.contains(&1));
    assert!(committed_indices.contains(&2));
    assert!(committed_indices.contains(&3));
    assert!(!committed_indices.contains(&0));
}

/// INV-SEL-TXN-STATE-4: Cancel restores working selection to committed.
#[test]
fn test_cancel_restores_committed() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 5;

    // Setup: select item 2
    reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);

    // Begin transaction
    assert!(state.begin_transaction());
    let committed_before = state.committed_selection().clone();

    // Change working selection completely
    state.selected_ids.clear();
    state.selected_ids.insert(ListState::index_to_id(4));

    // Verify working differs from committed
    assert_ne!(state.working_selection(), &committed_before);

    // Cancel
    assert!(state.cancel_transaction());

    // Working should be restored to committed
    assert_eq!(state.working_selection(), &committed_before);
}

/// INV-SEL-TXN-LIFE-1: Entry into transactional mode MUST be explicit.
#[test]
fn test_transaction_entry_is_explicit() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );

    // Transaction should not be active by default
    assert!(!state.is_transaction_active());

    // Only explicit begin starts transaction
    assert!(state.begin_transaction());
    assert!(state.is_transaction_active());
}

/// INV-SEL-TXN-LIFE-4: Nested transactions are forbidden.
#[test]
fn test_nested_transactions_forbidden() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );

    // First transaction starts
    assert!(state.begin_transaction());

    // Second transaction fails
    assert!(!state.begin_transaction());

    // Still only one active
    assert!(state.is_transaction_active());
}

/// INV-SEL-TXN-LIFE-5: At most one active transaction per widget instance.
#[test]
fn test_single_transaction_per_instance() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );

    // Begin first transaction
    assert!(state.begin_transaction());
    assert!(state.is_transaction_active());

    // Commit
    state.commit_transaction();
    assert!(!state.is_transaction_active());

    // Can begin new transaction after commit
    assert!(state.begin_transaction());
    assert!(state.is_transaction_active());

    // Cancel
    state.cancel_transaction();
    assert!(!state.is_transaction_active());

    // Can begin new transaction after cancel
    assert!(state.begin_transaction());
    assert!(state.is_transaction_active());
}

// ============================================================================
// Keyboard Semantics Tests (RFC-HAL-136)
// ============================================================================

/// INV-SEL-TXN-KBD-1: Arrow keys move focus only (in transactional mode).
#[test]
fn test_transactional_arrows_move_focus_only() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 5;

    // Setup: select items 0, 1
    reduce_list(&mut state, ListAction::Click { index: 0 }, item_count);
    state.selected_ids.insert(ListState::index_to_id(1));

    // Begin transaction
    assert!(state.begin_transaction());
    let selection_before = state.selected_ids.clone();

    // Move focus down (should use MoveFocusDown in transactional mode)
    reduce_list(&mut state, ListAction::MoveFocusDown, item_count);
    reduce_list(&mut state, ListAction::MoveFocusDown, item_count);

    // Selection should be unchanged
    assert_eq!(state.selected_ids, selection_before);

    // But focus should have moved
    assert_eq!(state.focused_index(), Some(2));
}

/// INV-SEL-TXN-KBD-2: Space toggles focused item in working selection.
#[test]
fn test_transactional_space_toggles_working_selection() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 5;

    // Setup: focus on item 0, no selection
    state.focused_id = Some(ListState::index_to_id(0));

    // Begin transaction
    assert!(state.begin_transaction());
    assert!(state.selected_ids.is_empty());

    // Toggle focused item on
    reduce_list(&mut state, ListAction::ToggleFocused, item_count);
    assert!(state.is_selected(0));

    // Move focus and toggle another
    reduce_list(&mut state, ListAction::MoveFocusDown, item_count);
    reduce_list(&mut state, ListAction::ToggleFocused, item_count);
    assert!(state.is_selected(0));
    assert!(state.is_selected(1));

    // Toggle first item off
    reduce_list(&mut state, ListAction::MoveFocusUp, item_count);
    reduce_list(&mut state, ListAction::ToggleFocused, item_count);
    assert!(!state.is_selected(0));
    assert!(state.is_selected(1));
}

/// INV-SEL-TXN-KBD-3: Shift + arrows extends working selection range.
#[test]
fn test_transactional_shift_arrows_extends_working_selection() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 5;

    // Setup: focus on item 2, establish anchor
    reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);

    // Begin transaction
    assert!(state.begin_transaction());

    // Extend selection down
    reduce_list(&mut state, ListAction::ExtendDown, item_count);
    reduce_list(&mut state, ListAction::ExtendDown, item_count);

    // Working selection should include 2, 3, 4
    assert!(state.is_selected(2));
    assert!(state.is_selected(3));
    assert!(state.is_selected(4));
}

// ============================================================================
// Pointer Semantics Tests (RFC-HAL-136)
// ============================================================================

/// INV-SEL-TXN-POINTER-1: Plain click MUST NOT mutate working selection.
/// (Tested at ListState level using FocusTo action)
#[test]
fn test_transactional_plain_click_uses_focus_only() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 5;

    // Setup: select items 0, 1
    reduce_list(&mut state, ListAction::Click { index: 0 }, item_count);
    state.selected_ids.insert(ListState::index_to_id(1));

    // Begin transaction
    assert!(state.begin_transaction());
    let selection_before = state.selected_ids.clone();

    // Plain click (via FocusTo) on item 3
    reduce_list(&mut state, ListAction::FocusTo { index: 3 }, item_count);

    // Selection unchanged
    assert_eq!(state.selected_ids, selection_before);

    // Focus moved
    assert_eq!(state.focused_index(), Some(3));
}

/// FORBID-SEL-TXN-DESTRUCTIVE-CLICK: Click MUST NOT clear working selection.
#[test]
fn test_transactional_click_does_not_clear_selection() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 5;

    // Setup: select multiple items
    reduce_list(&mut state, ListAction::Click { index: 0 }, item_count);
    state.selected_ids.insert(ListState::index_to_id(1));
    state.selected_ids.insert(ListState::index_to_id(2));

    // Begin transaction
    assert!(state.begin_transaction());

    // Simulate plain click (FocusTo) on item 4
    reduce_list(&mut state, ListAction::FocusTo { index: 4 }, item_count);

    // Selection still has original items
    assert!(state.is_selected(0));
    assert!(state.is_selected(1));
    assert!(state.is_selected(2));
}

// ============================================================================
// Immediate Mode Unchanged Tests
// ============================================================================

/// Verify RFC-HAL-135 behavior is unchanged in Immediate mode.
#[test]
fn test_immediate_mode_click_still_selects() {
    let mut state = make_list_state(SelectionMode::Multi, SelectionInteractionModel::Immediate);
    let item_count = 5;

    // Plain click should select and clear others (RFC-HAL-135 D.1)
    reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);
    assert!(state.is_selected(2));
    assert_eq!(state.selected_ids.len(), 1);

    // Click on different item clears previous
    reduce_list(&mut state, ListAction::Click { index: 4 }, item_count);
    assert!(!state.is_selected(2));
    assert!(state.is_selected(4));
    assert_eq!(state.selected_ids.len(), 1);
}

/// Verify arrow keys in Immediate mode still update selection.
#[test]
fn test_immediate_mode_arrows_update_selection() {
    let mut state = make_list_state(SelectionMode::Multi, SelectionInteractionModel::Immediate);
    let item_count = 5;

    // Click to start
    reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);
    assert!(state.is_selected(2));

    // FocusDown (not MoveFocusDown) should change selection
    reduce_list(&mut state, ListAction::FocusDown, item_count);
    assert!(!state.is_selected(2));
    assert!(state.is_selected(3));
}

/// Verify Immediate mode doesn't use transactions.
#[test]
fn test_immediate_mode_no_transactions() {
    let mut state = make_list_state(SelectionMode::Multi, SelectionInteractionModel::Immediate);

    // Transaction should not start in Immediate mode
    assert!(!state.begin_transaction());
    assert!(!state.is_transaction_active());
}

// ============================================================================
// Table-Driven Test Suite
// ============================================================================

#[test]
fn test_transactional_selection_table_driven() {
    let test_cases = vec![
        // Test 1: Incremental build without loss
        TransactionalTestCase {
            name: "incremental_build_without_loss",
            selection_mode: SelectionMode::Multi,
            item_count: 5,
            setup_actions: vec![ListAction::Click { index: 0 }],
            expected_setup_selection: vec![0],
            transaction_actions: vec![
                ListAction::MoveFocusDown,
                ListAction::ToggleFocused, // Add 1
                ListAction::MoveFocusDown,
                ListAction::ToggleFocused, // Add 2
                ListAction::MoveFocusDown,
                ListAction::ToggleFocused, // Add 3
            ],
            expected_working_selection: vec![0, 1, 2, 3],
            commit: true,
            expected_final_selection: vec![0, 1, 2, 3],
        },
        // Test 2: Click navigation preserving working selection
        TransactionalTestCase {
            name: "click_navigation_preserves_selection",
            selection_mode: SelectionMode::Multi,
            item_count: 5,
            setup_actions: vec![
                ListAction::Click { index: 1 },
                ListAction::CtrlClick { index: 2 },
            ],
            expected_setup_selection: vec![1, 2],
            transaction_actions: vec![
                ListAction::FocusTo { index: 4 }, // Navigate via click (uses FocusTo in transactional)
                ListAction::FocusTo { index: 0 }, // Navigate again
            ],
            expected_working_selection: vec![1, 2], // Selection unchanged
            commit: true,
            expected_final_selection: vec![1, 2],
        },
        // Test 3: Cancel restores committed state
        TransactionalTestCase {
            name: "cancel_restores_committed",
            selection_mode: SelectionMode::Multi,
            item_count: 5,
            setup_actions: vec![ListAction::Click { index: 2 }],
            expected_setup_selection: vec![2],
            transaction_actions: vec![
                ListAction::MoveFocusDown,
                ListAction::ToggleFocused, // Add 3
                ListAction::MoveFocusDown,
                ListAction::ToggleFocused, // Add 4
            ],
            expected_working_selection: vec![2, 3, 4],
            commit: false,                     // Cancel instead
            expected_final_selection: vec![2], // Restored to original
        },
        // Test 4: Space toggles in working selection
        TransactionalTestCase {
            name: "space_toggles_working_selection",
            selection_mode: SelectionMode::Multi,
            item_count: 3,
            setup_actions: vec![], // No initial selection
            expected_setup_selection: vec![],
            transaction_actions: vec![
                ListAction::FocusTo { index: 0 },
                ListAction::ToggleFocused, // Add 0
                ListAction::MoveFocusDown,
                ListAction::ToggleFocused, // Add 1
                ListAction::MoveFocusUp,
                ListAction::ToggleFocused, // Remove 0
            ],
            expected_working_selection: vec![1], // Only 1 remains
            commit: true,
            expected_final_selection: vec![1],
        },
    ];

    for tc in test_cases {
        // Setup state
        let mut state = ListState::new(tc.selection_mode);
        state.set_interaction_model(SelectionInteractionModel::Transactional);

        // Run setup actions
        for action in tc.setup_actions {
            reduce_list(&mut state, action, tc.item_count);
        }

        // Verify setup
        let setup_selection = set_to_vec(&state.selected_indices());
        assert_eq!(
            setup_selection, tc.expected_setup_selection,
            "[{}] Setup selection mismatch",
            tc.name
        );

        // Begin transaction
        assert!(
            state.begin_transaction(),
            "[{}] Failed to begin transaction",
            tc.name
        );

        // Run transaction actions
        for action in tc.transaction_actions {
            reduce_list(&mut state, action, tc.item_count);
        }

        // Verify working selection
        let working_selection = set_to_vec(&state.selected_indices());
        assert_eq!(
            working_selection, tc.expected_working_selection,
            "[{}] Working selection mismatch",
            tc.name
        );

        // Commit or cancel
        if tc.commit {
            state.commit_transaction();
        } else {
            state.cancel_transaction();
        }

        // Verify final selection
        let final_selection = set_to_vec(&state.selected_indices());
        assert_eq!(
            final_selection,
            tc.expected_final_selection,
            "[{}] Final selection mismatch (after {})",
            tc.name,
            if tc.commit { "commit" } else { "cancel" }
        );
    }
}

// ============================================================================
// Shift-Drag Persistence Test
// ============================================================================

/// Transactional mode: Shift-drag ADDS to selection across separate sessions.
/// Selection = base ∪ range, where base is the current working selection.
#[test]
fn test_transactional_shift_drag_persists_across_sessions() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 15;

    // Begin transaction
    assert!(state.begin_transaction());

    // Step 1: Ctrl+Click to select item 2
    reduce_list(&mut state, ListAction::CtrlClick { index: 2 }, item_count);
    assert!(state.is_selected(2), "CtrlClick should select item 2");
    assert_eq!(state.selected_ids.len(), 1);

    // Step 2: First Shift-drag session: drag from 5 to 7
    // This should ADD range 5..7 to existing selection {2}
    reduce_list(
        &mut state,
        ListAction::DragSelect {
            anchor: 5,
            index: 7,
        },
        item_count,
    );

    // Verify: selection should be {2, 5, 6, 7}
    assert!(state.is_selected(2), "Item 2 should persist from CtrlClick");
    assert!(state.is_selected(5), "Item 5 should be in first drag range");
    assert!(state.is_selected(6), "Item 6 should be in first drag range");
    assert!(state.is_selected(7), "Item 7 should be in first drag range");
    assert_eq!(
        state.selected_ids.len(),
        4,
        "Selection should be {{2,5,6,7}}, got {:?}",
        set_to_vec(&state.selected_indices())
    );

    // End the first drag session by doing a non-Shift action
    reduce_list(&mut state, ListAction::MoveFocusDown, item_count);

    // Step 3: Second Shift-drag session: drag from 10 to 12
    // This should ADD range 10..12 to existing selection {2, 5, 6, 7}
    reduce_list(
        &mut state,
        ListAction::DragSelect {
            anchor: 10,
            index: 12,
        },
        item_count,
    );

    // Verify: selection should be {2, 5, 6, 7, 10, 11, 12}
    let final_selection = set_to_vec(&state.selected_indices());
    assert_eq!(
        final_selection,
        vec![2, 5, 6, 7, 10, 11, 12],
        "Selection should persist across drag sessions"
    );
}

/// Transactional mode: ShiftClick ADDS to selection across separate sessions.
#[test]
fn test_transactional_shift_click_persists_across_sessions() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 15;

    // Begin transaction
    assert!(state.begin_transaction());

    // Step 1: Ctrl+Click to select item 2
    reduce_list(&mut state, ListAction::CtrlClick { index: 2 }, item_count);
    assert!(state.is_selected(2));

    // Step 2: Click on 5 to set anchor (without changing selection via FocusTo)
    reduce_list(&mut state, ListAction::FocusTo { index: 5 }, item_count);
    // Manually set anchor for the click
    state.anchor_id = Some(ListState::index_to_id(5));

    // Step 3: ShiftClick on 7 to select range 5..7
    reduce_list(&mut state, ListAction::ShiftClick { index: 7 }, item_count);

    // Verify: selection should be {2, 5, 6, 7}
    assert!(state.is_selected(2), "Item 2 should persist");
    assert!(state.is_selected(5));
    assert!(state.is_selected(6));
    assert!(state.is_selected(7));
    assert_eq!(state.selected_ids.len(), 4);

    // End session by moving focus
    reduce_list(&mut state, ListAction::MoveFocusDown, item_count);

    // Set new anchor at 10
    reduce_list(&mut state, ListAction::FocusTo { index: 10 }, item_count);
    state.anchor_id = Some(ListState::index_to_id(10));

    // Step 4: ShiftClick on 12 to add range 10..12
    reduce_list(&mut state, ListAction::ShiftClick { index: 12 }, item_count);

    // Verify: selection should be {2, 5, 6, 7, 10, 11, 12}
    let final_selection = set_to_vec(&state.selected_indices());
    assert_eq!(
        final_selection,
        vec![2, 5, 6, 7, 10, 11, 12],
        "Selection should persist across ShiftClick sessions"
    );
}

// ============================================================================
// Performance Guard Test
// ============================================================================

/// INV-SEL-TXN-PERF-1: Transactional selection MUST NOT trigger layout/paint/rebuild.
/// This test verifies that selection operations are data-only.
#[test]
fn test_performance_guard_data_only_operations() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 100;

    // Begin transaction
    assert!(state.begin_transaction());

    // Many selection operations
    for i in 0..item_count {
        reduce_list(&mut state, ListAction::FocusTo { index: i }, item_count);
        if i % 2 == 0 {
            reduce_list(&mut state, ListAction::ToggleFocused, item_count);
        }
    }

    // Commit (should be fast, data-only)
    let committed = state.commit_transaction().unwrap();
    assert_eq!(committed.len(), 50); // Every other item

    // Start another transaction and cancel (also data-only)
    assert!(state.begin_transaction());
    for _ in 0..50 {
        reduce_list(&mut state, ListAction::ToggleFocused, item_count);
        reduce_list(&mut state, ListAction::MoveFocusDown, item_count);
    }
    assert!(state.cancel_transaction());

    // Selection should be restored
    assert_eq!(state.selected_ids.len(), 50);
}
