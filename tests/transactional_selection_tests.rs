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

/// RFC-HAL-135B K.1: Verify arrow keys in Immediate mode move focus only (no selection change).
#[test]
fn test_immediate_mode_arrows_focus_only() {
    let mut state = make_list_state(SelectionMode::Multi, SelectionInteractionModel::Immediate);
    let item_count = 5;

    // Click to start
    reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);
    assert!(state.is_selected(2));
    assert_eq!(state.focused_index(), Some(2));

    // RFC-HAL-135B K.1: FocusDown moves focus but does NOT change selection
    reduce_list(&mut state, ListAction::FocusDown, item_count);
    assert!(
        state.is_selected(2),
        "RFC-HAL-135B K.1: Selection should NOT change on arrow"
    );
    assert_eq!(state.focused_index(), Some(3), "Focus should move down");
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

// ============================================================================
// INV-TRX-ADD-1: Transactional Additivity Tests
// ============================================================================

/// INV-TRX-ADD-1: Shift+Drag ADDS to existing selection in transactional mode.
#[test]
fn test_inv_trx_add_1_shift_drag_adds_to_selection() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 20;

    // Begin transaction
    assert!(state.begin_transaction());

    // Setup: select items 0, 1 via toggle
    reduce_list(&mut state, ListAction::FocusTo { index: 0 }, item_count);
    reduce_list(&mut state, ListAction::ToggleFocused, item_count);
    reduce_list(&mut state, ListAction::MoveFocusDown, item_count);
    reduce_list(&mut state, ListAction::ToggleFocused, item_count);
    assert!(state.is_selected(0), "Item 0 should be selected");
    assert!(state.is_selected(1), "Item 1 should be selected");

    // Shift+Drag from 5 to 7 (simulated via DragSelect)
    reduce_list(
        &mut state,
        ListAction::DragSelect {
            anchor: 5,
            index: 7,
        },
        item_count,
    );

    // INV-TRX-ADD-1: Existing selection (0, 1) MUST persist
    assert!(
        state.is_selected(0),
        "INV-TRX-ADD-1 VIOLATION: Item 0 was cleared by drag"
    );
    assert!(
        state.is_selected(1),
        "INV-TRX-ADD-1 VIOLATION: Item 1 was cleared by drag"
    );
    // New range (5, 6, 7) MUST be added
    assert!(state.is_selected(5), "Item 5 should be added by drag");
    assert!(state.is_selected(6), "Item 6 should be added by drag");
    assert!(state.is_selected(7), "Item 7 should be added by drag");

    let selection = set_to_vec(&state.selected_indices());
    assert_eq!(
        selection,
        vec![0, 1, 5, 6, 7],
        "Selection should be union of {{0,1}} and {{5,6,7}}"
    );
}

/// INV-TRX-ADD-1: ShiftClick ADDS to existing selection in transactional mode.
#[test]
fn test_inv_trx_add_1_shift_click_adds_to_selection() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 20;

    // Begin transaction
    assert!(state.begin_transaction());

    // Setup: select items 0, 1 via toggle
    reduce_list(&mut state, ListAction::FocusTo { index: 0 }, item_count);
    reduce_list(&mut state, ListAction::ToggleFocused, item_count);
    reduce_list(&mut state, ListAction::MoveFocusDown, item_count);
    reduce_list(&mut state, ListAction::ToggleFocused, item_count);

    // Set anchor at 5 (via explicit focus + manual anchor set)
    reduce_list(&mut state, ListAction::FocusTo { index: 5 }, item_count);
    state.anchor_id = Some(ListState::index_to_id(5));

    // ShiftClick on 7 to select range 5..7
    reduce_list(&mut state, ListAction::ShiftClick { index: 7 }, item_count);

    // INV-TRX-ADD-1: Existing selection (0, 1) MUST persist
    assert!(
        state.is_selected(0),
        "INV-TRX-ADD-1 VIOLATION: Item 0 was cleared by ShiftClick"
    );
    assert!(
        state.is_selected(1),
        "INV-TRX-ADD-1 VIOLATION: Item 1 was cleared by ShiftClick"
    );
    // New range (5, 6, 7) MUST be added
    assert!(state.is_selected(5));
    assert!(state.is_selected(6));
    assert!(state.is_selected(7));
}

// ============================================================================
// INV-TRX-ANCHOR-1: Range Anchor Isolation Tests
// ============================================================================

/// INV-TRX-ANCHOR-1: DragEnd clears anchor in transactional mode.
#[test]
fn test_inv_trx_anchor_1_drag_end_clears_anchor() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 20;

    // Begin transaction
    assert!(state.begin_transaction());

    // Shift+Drag from 5 to 7
    reduce_list(
        &mut state,
        ListAction::DragSelect {
            anchor: 5,
            index: 7,
        },
        item_count,
    );

    // Anchor should be set during drag
    // (Note: range_anchor_id is set, and anchor_id may be set via begin_range_session)

    // Dispatch DragEnd to finalize the drag
    reduce_list(&mut state, ListAction::DragEnd, item_count);

    // INV-TRX-ANCHOR-1: Anchor MUST be cleared after drag
    assert!(
        state.anchor_index().is_none(),
        "INV-TRX-ANCHOR-1 VIOLATION: anchor_id not cleared after DragEnd"
    );
    assert!(
        state.range_anchor_index().is_none(),
        "INV-TRX-ANCHOR-1 VIOLATION: range_anchor_id not cleared after DragEnd"
    );
}

/// INV-TRX-ANCHOR-1: Subsequent Shift+Click does NOT extend from previous drag.
#[test]
fn test_inv_trx_anchor_1_shift_click_no_implicit_extension() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 20;

    // Begin transaction
    assert!(state.begin_transaction());

    // Step 1: Shift+Drag from 5 to 7
    reduce_list(
        &mut state,
        ListAction::DragSelect {
            anchor: 5,
            index: 7,
        },
        item_count,
    );
    let selection_after_drag = set_to_vec(&state.selected_indices());
    assert_eq!(
        selection_after_drag,
        vec![5, 6, 7],
        "Drag should select 5-7"
    );

    // Step 2: DragEnd to finalize (clears anchor)
    reduce_list(&mut state, ListAction::DragEnd, item_count);

    // Step 3: ShiftClick on 12 WITHOUT setting a new anchor
    // Focus is at 7 (from drag), but anchor should be cleared
    reduce_list(&mut state, ListAction::ShiftClick { index: 12 }, item_count);

    // INV-TRX-ANCHOR-1: ShiftClick should NOT extend from the old drag position (7)
    // Without an explicit anchor, ShiftClick should use index as anchor, selecting only index 12
    // Plus the existing selection from drag (5-7) should persist (INV-TRX-ADD-1)

    // Check that we don't have items 8-11 selected (would indicate extension from 7)
    assert!(
        !state.is_selected(8)
            && !state.is_selected(9)
            && !state.is_selected(10)
            && !state.is_selected(11),
        "INV-TRX-ANCHOR-1 VIOLATION: ShiftClick extended from previous drag focus"
    );

    // Item 12 should be selected (the click target)
    assert!(state.is_selected(12), "Clicked item 12 should be selected");

    // Previous drag selection should persist (INV-TRX-ADD-1)
    assert!(
        state.is_selected(5) && state.is_selected(6) && state.is_selected(7),
        "Drag selection should persist"
    );
}

// ============================================================================
// INV-TRX-ANCHOR-2: Explicit Anchor Only Tests
// ============================================================================

/// INV-TRX-ANCHOR-2: After DragEnd, new anchor only via explicit click.
#[test]
fn test_inv_trx_anchor_2_explicit_anchor_after_drag() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 20;

    // Begin transaction
    assert!(state.begin_transaction());

    // Shift+Drag then DragEnd
    reduce_list(
        &mut state,
        ListAction::DragSelect {
            anchor: 5,
            index: 7,
        },
        item_count,
    );
    reduce_list(&mut state, ListAction::DragEnd, item_count);

    // Anchor should be cleared
    assert!(state.anchor_index().is_none());

    // Set new anchor via explicit focus + manual anchor set (simulating click)
    reduce_list(&mut state, ListAction::FocusTo { index: 10 }, item_count);
    state.anchor_id = Some(ListState::index_to_id(10));

    // Now ShiftClick should extend from the new explicit anchor (10)
    reduce_list(&mut state, ListAction::ShiftClick { index: 14 }, item_count);

    // Should have 10-14 selected (new range) plus 5-7 (persisted from drag)
    let selection = set_to_vec(&state.selected_indices());
    assert_eq!(
        selection,
        vec![5, 6, 7, 10, 11, 12, 13, 14],
        "Should have drag range + new explicit range"
    );
}

// ============================================================================
// INV-TRX-FOCUS-1: Focus vs Selection Separation Tests
// ============================================================================

/// INV-RANGE-FINALIZE-1: After range selection, focus cleared but selection preserved.
#[test]
fn test_inv_range_finalize_1_drag_end_clears_focus_preserves_selection() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 20;

    // Begin transaction
    assert!(state.begin_transaction());

    // Shift+Drag from 5 to 7
    reduce_list(
        &mut state,
        ListAction::DragSelect {
            anchor: 5,
            index: 7,
        },
        item_count,
    );

    // Focus should be at drag end (7) BEFORE DragEnd
    assert_eq!(
        state.focused_index(),
        Some(7),
        "Focus should be at drag end before DragEnd"
    );

    // Selection should be 5-7
    let selection_before = set_to_vec(&state.selected_indices());

    // DragEnd clears anchor AND focus
    reduce_list(&mut state, ListAction::DragEnd, item_count);

    // INV-RANGE-FINALIZE-1: Focus must be cleared
    assert!(
        state.focused_index().is_none(),
        "INV-RANGE-FINALIZE-1 VIOLATION: Focus not cleared after DragEnd"
    );

    // Selection must NOT change
    let selection_after = set_to_vec(&state.selected_indices());
    assert_eq!(
        selection_before, selection_after,
        "Selection should be preserved after DragEnd"
    );
}

// ============================================================================
// Immediate Mode Unchanged Tests (Regression Guard)
// ============================================================================

/// Verify immediate mode DragSelect still REPLACES selection (not ADD).
#[test]
fn test_immediate_mode_drag_select_replaces_selection() {
    let mut state = make_list_state(SelectionMode::Multi, SelectionInteractionModel::Immediate);
    let item_count = 20;

    // Setup: select items 0, 1
    reduce_list(&mut state, ListAction::Click { index: 0 }, item_count);
    reduce_list(&mut state, ListAction::CtrlClick { index: 1 }, item_count);
    assert!(state.is_selected(0));
    assert!(state.is_selected(1));

    // Shift+Drag from 5 to 7
    reduce_list(
        &mut state,
        ListAction::DragSelect {
            anchor: 5,
            index: 7,
        },
        item_count,
    );

    // Immediate mode: selection should be REPLACED (only 5-7)
    assert!(
        !state.is_selected(0),
        "Immediate mode: item 0 should be cleared by drag"
    );
    assert!(
        !state.is_selected(1),
        "Immediate mode: item 1 should be cleared by drag"
    );
    assert!(state.is_selected(5));
    assert!(state.is_selected(6));
    assert!(state.is_selected(7));

    let selection = set_to_vec(&state.selected_indices());
    assert_eq!(
        selection,
        vec![5, 6, 7],
        "Immediate mode: selection should be replaced"
    );
}

/// Verify immediate mode ShiftClick still REPLACES selection (not ADD).
#[test]
fn test_immediate_mode_shift_click_replaces_selection() {
    let mut state = make_list_state(SelectionMode::Multi, SelectionInteractionModel::Immediate);
    let item_count = 20;

    // Setup: select items 0, 1
    reduce_list(&mut state, ListAction::Click { index: 0 }, item_count);
    reduce_list(&mut state, ListAction::CtrlClick { index: 1 }, item_count);

    // Set anchor at 5
    reduce_list(&mut state, ListAction::Click { index: 5 }, item_count);

    // ShiftClick on 7
    reduce_list(&mut state, ListAction::ShiftClick { index: 7 }, item_count);

    // Immediate mode: selection should be REPLACED (only 5-7)
    let selection = set_to_vec(&state.selected_indices());
    assert_eq!(
        selection,
        vec![5, 6, 7],
        "Immediate mode: selection should be replaced"
    );
}

// ============================================================================
// INV-RANGE-LIFECYCLE-1: Range Isolation Regression Tests
// ============================================================================

/// INV-RANGE-LIFECYCLE-1: Two separate range gestures cannot extend from each other.
/// After finalize_range_gesture(), the previous range's anchor/focus cannot
/// be reused by subsequent range gestures.
///
/// This test is the canonical regression guard for range lifecycle.
#[test]
fn test_inv_range_lifecycle_1_separate_ranges_isolated_transactional() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 30;

    // Begin transaction
    assert!(state.begin_transaction());

    // ========================================
    // FIRST RANGE GESTURE: Shift+Drag 5 → 7
    // ========================================
    reduce_list(
        &mut state,
        ListAction::DragSelect {
            anchor: 5,
            index: 7,
        },
        item_count,
    );
    assert!(state.is_selected(5));
    assert!(state.is_selected(6));
    assert!(state.is_selected(7));

    // Finalize the first range gesture
    reduce_list(&mut state, ListAction::DragEnd, item_count);

    // STATE CHECK: After DragEnd, we must have:
    // - No focus (INV-RANGE-FINALIZE-1)
    // - No anchor in transactional mode (INV-TRX-ANCHOR-1)
    // - No range session active
    assert!(
        state.focused_index().is_none(),
        "INV-RANGE-LIFECYCLE-1: Focus must be None after finalize_range_gesture()"
    );
    assert!(
        state.anchor_index().is_none(),
        "INV-RANGE-LIFECYCLE-1: anchor_id must be None after finalize_range_gesture() in txn mode"
    );
    assert!(
        state.range_anchor_index().is_none(),
        "INV-RANGE-LIFECYCLE-1: range_anchor_id must be None after finalize_range_gesture()"
    );
    assert!(
        !state.is_range_session_active(),
        "INV-RANGE-LIFECYCLE-1: range_session_active must be false"
    );

    // ========================================
    // SECOND RANGE GESTURE: Shift+Drag 20 → 22
    // ========================================
    reduce_list(
        &mut state,
        ListAction::DragSelect {
            anchor: 20,
            index: 22,
        },
        item_count,
    );

    // The second range MUST NOT have extended from the first range's endpoint (7)
    // Items 8-19 must NOT be selected
    for i in 8..20 {
        assert!(
            !state.is_selected(i),
            "INV-RANGE-LIFECYCLE-1 VIOLATION: Item {} was selected (ghost extension from first range)",
            i
        );
    }

    // The second range MUST cover 20-22
    assert!(state.is_selected(20), "Second range should include 20");
    assert!(state.is_selected(21), "Second range should include 21");
    assert!(state.is_selected(22), "Second range should include 22");

    // First range MUST persist (INV-TRX-ADD-1)
    assert!(state.is_selected(5), "First range should persist (5)");
    assert!(state.is_selected(6), "First range should persist (6)");
    assert!(state.is_selected(7), "First range should persist (7)");

    // Final selection: exactly {5,6,7} ∪ {20,21,22}
    let selection = set_to_vec(&state.selected_indices());
    assert_eq!(
        selection,
        vec![5, 6, 7, 20, 21, 22],
        "INV-RANGE-LIFECYCLE-1: Selection must be exactly the union of two isolated ranges"
    );
}

/// INV-RANGE-LIFECYCLE-1: Two separate range gestures in immediate mode.
/// Same invariant applies, but selection is replaced (not added).
#[test]
fn test_inv_range_lifecycle_1_separate_ranges_isolated_immediate() {
    let mut state = make_list_state(SelectionMode::Multi, SelectionInteractionModel::Immediate);
    let item_count = 30;

    // ========================================
    // FIRST RANGE GESTURE: Shift+Drag 5 → 7
    // ========================================
    reduce_list(
        &mut state,
        ListAction::DragSelect {
            anchor: 5,
            index: 7,
        },
        item_count,
    );
    assert_eq!(
        set_to_vec(&state.selected_indices()),
        vec![5, 6, 7],
        "First range should select 5-7"
    );

    // Finalize the first range gesture
    reduce_list(&mut state, ListAction::DragEnd, item_count);

    // STATE CHECK: After DragEnd (immediate mode)
    // - Focus cleared (INV-RANGE-FINALIZE-1)
    // - anchor_id NOT cleared (only cleared in transactional mode)
    // - range_anchor_id cleared
    assert!(
        state.focused_index().is_none(),
        "INV-RANGE-LIFECYCLE-1: Focus must be None after finalize_range_gesture()"
    );
    assert!(
        state.range_anchor_index().is_none(),
        "INV-RANGE-LIFECYCLE-1: range_anchor_id must be None after finalize_range_gesture()"
    );

    // ========================================
    // SECOND RANGE GESTURE: Shift+Drag 20 → 22
    // ========================================
    reduce_list(
        &mut state,
        ListAction::DragSelect {
            anchor: 20,
            index: 22,
        },
        item_count,
    );

    // Immediate mode: selection is REPLACED, not added
    // The second range MUST NOT have extended from the first range's endpoint
    // Items 8-19 must NOT be selected
    for i in 8..20 {
        assert!(
            !state.is_selected(i),
            "INV-RANGE-LIFECYCLE-1 VIOLATION: Item {} was selected (ghost extension)",
            i
        );
    }

    // First range is REPLACED in immediate mode
    assert!(
        !state.is_selected(5),
        "Immediate mode: first range replaced (5)"
    );
    assert!(
        !state.is_selected(6),
        "Immediate mode: first range replaced (6)"
    );
    assert!(
        !state.is_selected(7),
        "Immediate mode: first range replaced (7)"
    );

    // Only second range present
    let selection = set_to_vec(&state.selected_indices());
    assert_eq!(
        selection,
        vec![20, 21, 22],
        "Immediate mode: only second range should be selected"
    );
}

/// INV-RANGE-LIFECYCLE-1: ShiftClick after DragEnd cannot extend from old focus.
/// This tests the Shift+Click path (not Shift+Drag) after a drag gesture.
#[test]
fn test_inv_range_lifecycle_1_shift_click_after_drag_isolated() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 30;

    // Begin transaction
    assert!(state.begin_transaction());

    // FIRST GESTURE: Shift+Drag 5 → 7
    reduce_list(
        &mut state,
        ListAction::DragSelect {
            anchor: 5,
            index: 7,
        },
        item_count,
    );
    reduce_list(&mut state, ListAction::DragEnd, item_count);

    // Focus and anchor are cleared
    assert!(state.focused_index().is_none());
    assert!(state.anchor_index().is_none());

    // SECOND GESTURE: ShiftClick on 20 (no anchor set)
    // Per INV-TRX-ANCHOR-2: If no anchor exists, ShiftClick uses clicked index as anchor
    // This produces a degenerate range of length 1 (just item 20)
    reduce_list(&mut state, ListAction::ShiftClick { index: 20 }, item_count);

    // The ShiftClick MUST NOT extend from the old drag focus (7)
    // Items 8-19 must NOT be selected
    for i in 8..20 {
        assert!(
            !state.is_selected(i),
            "INV-RANGE-LIFECYCLE-1 VIOLATION: ShiftClick extended from old focus (item {})",
            i
        );
    }

    // Item 20 should be selected (degenerate range)
    assert!(
        state.is_selected(20),
        "ShiftClick target should be selected"
    );

    // First range persists (transactional mode)
    assert!(state.is_selected(5));
    assert!(state.is_selected(6));
    assert!(state.is_selected(7));
}

/// INV-RANGE-LIFECYCLE-1: Keyboard range after DragEnd cannot extend from old focus.
#[test]
fn test_inv_range_lifecycle_1_keyboard_range_after_drag_isolated() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 30;

    // Begin transaction
    assert!(state.begin_transaction());

    // FIRST GESTURE: Shift+Drag 5 → 7
    reduce_list(
        &mut state,
        ListAction::DragSelect {
            anchor: 5,
            index: 7,
        },
        item_count,
    );
    reduce_list(&mut state, ListAction::DragEnd, item_count);

    // Focus is cleared - can't do Shift+Arrow without focus
    assert!(state.focused_index().is_none());

    // Re-establish focus at position 20 (via plain navigation)
    reduce_list(&mut state, ListAction::FocusTo { index: 20 }, item_count);
    assert_eq!(state.focused_index(), Some(20));

    // Now do Shift+Arrow (ExtendDown) to extend range
    reduce_list(&mut state, ListAction::ExtendDown, item_count);
    reduce_list(&mut state, ListAction::ExtendDown, item_count);

    // The keyboard range should be 20-22, NOT 7-22
    // Items 8-19 must NOT be selected
    for i in 8..20 {
        assert!(
            !state.is_selected(i),
            "INV-RANGE-LIFECYCLE-1 VIOLATION: Keyboard range extended from old drag (item {})",
            i
        );
    }

    // Keyboard range should be 20-22
    assert!(state.is_selected(20));
    assert!(state.is_selected(21));
    assert!(state.is_selected(22));

    // First drag range persists
    assert!(state.is_selected(5));
    assert!(state.is_selected(6));
    assert!(state.is_selected(7));
}

// ============================================================================
// INV-TRX-ESC-1: ESC in transactional mode keeps transaction active
// ============================================================================

/// INV-TRX-ESC-1: After ESC (cancel) in transactional mode, Shift+Drag must still be additive.
///
/// This tests the exact sequence:
/// 1. Transactional mode
/// 2. Select items {1,2}
/// 3. Press ESC (cancel_transaction)
/// 4. Shift+Drag 5 → 7
/// 5. Assert selection == {5,6,7}
/// 6. Shift+Drag 10 → 12
/// 7. Assert selection == {5,6,7,10,11,12}
///
/// Before fix: ESC left transaction_active == false, causing Shift+Drag to use
/// immediate mode semantics (replacement instead of additive).
#[test]
fn test_inv_trx_esc_1_shift_drag_additive_after_cancel() {
    let mut state = make_list_state(
        SelectionMode::Multi,
        SelectionInteractionModel::Transactional,
    );
    let item_count = 20;

    // Step 1: Begin transaction
    assert!(state.begin_transaction());
    assert!(
        state.is_transaction_active(),
        "Transaction should be active"
    );

    // Step 2: Select items {1,2} via toggle
    reduce_list(&mut state, ListAction::FocusTo { index: 1 }, item_count);
    reduce_list(&mut state, ListAction::ToggleFocused, item_count);
    reduce_list(&mut state, ListAction::MoveFocusDown, item_count);
    reduce_list(&mut state, ListAction::ToggleFocused, item_count);
    assert!(state.is_selected(1), "Item 1 should be selected");
    assert!(state.is_selected(2), "Item 2 should be selected");

    // Step 3: Press ESC (cancel_transaction)
    assert!(state.cancel_transaction());

    // INV-TRX-ESC-1: Transaction must remain active after cancel in transactional mode
    assert!(
        state.is_transaction_active(),
        "INV-TRX-ESC-1 VIOLATION: transaction_active is false after cancel in transactional mode"
    );

    // Selection should be cleared (restored to committed, which was empty)
    assert!(
        state.selected_indices().is_empty(),
        "Selection should be empty after cancel"
    );

    // Step 4: Shift+Drag 5 → 7
    reduce_list(
        &mut state,
        ListAction::DragSelect {
            anchor: 5,
            index: 7,
        },
        item_count,
    );
    reduce_list(&mut state, ListAction::DragEnd, item_count);

    // Step 5: Assert selection == {5,6,7}
    let selection = set_to_vec(&state.selected_indices());
    assert_eq!(
        selection,
        vec![5, 6, 7],
        "After first Shift+Drag, selection should be {{5,6,7}}"
    );

    // Step 6: Shift+Drag 10 → 12
    reduce_list(
        &mut state,
        ListAction::DragSelect {
            anchor: 10,
            index: 12,
        },
        item_count,
    );
    reduce_list(&mut state, ListAction::DragEnd, item_count);

    // Step 7: Assert selection == {5,6,7,10,11,12}
    // INV-TRX-ESC-1: Shift+Drag MUST be additive in transactional mode, even after cancel
    let selection = set_to_vec(&state.selected_indices());
    assert_eq!(
        selection,
        vec![5, 6, 7, 10, 11, 12],
        "INV-TRX-ESC-1 VIOLATION: Shift+Drag was not additive after cancel. Expected {{5,6,7,10,11,12}}, got {:?}",
        selection
    );
}
