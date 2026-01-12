// RFC-HAL-131D: Selection & Focus Projection Tests
//
// Tests for selection and focus ownership via LogicalItemId.
//
// Key invariants tested:
// - INV-STATE-IDENTITY-1: Selection and focus bind to LogicalItemId, never widget identity.
// - INV-STATE-SURVIVAL-1: Selection/focus survive realization and unrealization cycles.
// - INV-REALIZATION-VIEW-1: Realized widgets reflect state; they never store it.
// - INV-NO-IMPLICIT-REALIZE-1: Selection/focus changes must NOT trigger realization.

use halcyon::core::input_projection::LogicalItemId;
use halcyon::widgets::list::List;
use halcyon::widgets::list_state::{ListAction, ListState, SelectionMode, reduce_list};
use std::collections::HashSet;

// ============================================================================
// Test: Select unrealized item - state binds to LogicalItemId
// ============================================================================

#[test]
fn test_select_unrealized_item() {
    // INV-STATE-IDENTITY-1: Selection binds to LogicalItemId, not widget identity.
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 100; // Many items, most will be unrealized

    // Select item 50 - which would typically be unrealized in a virtualized list
    reduce_list(&mut state, ListAction::Click { index: 50 }, item_count);

    // Verify selection is stored as LogicalItemId
    assert!(state.selected_ids.contains(&LogicalItemId::new(50)));
    assert_eq!(state.focused_id, Some(LogicalItemId::new(50)));

    // Verify index-based queries work
    assert!(state.is_selected(50));
    assert!(state.is_focused(50));
    assert!(!state.is_selected(0));
    assert!(!state.is_focused(0));
}

// ============================================================================
// Test: Scroll away and back - state preserved (simulated)
// ============================================================================

#[test]
fn test_state_survives_visible_range_change() {
    // INV-STATE-SURVIVAL-1: Selection/focus survive realization cycles.
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(300.0);

    // Initially show items 0-7
    list.set_visible_range(0..8);

    // Select item 5 (realized)
    list.handle_item_click(5, halcyon::core::event::Modifiers::default());

    // Verify selection
    assert!(list.is_selected(5));
    assert!(list.is_focused(5));

    // "Scroll away" - change visible range to items 50-58
    // This simulates unrealizing item 5
    list.set_visible_range(50..58);

    // INV-STATE-SURVIVAL-1: Selection should still be at item 5
    assert!(list.is_selected(5));
    assert!(list.is_focused(5));
    assert_eq!(list.focused_index(), Some(5));

    // "Scroll back" - change visible range to include item 5 again
    list.set_visible_range(0..8);

    // INV-STATE-SURVIVAL-1: Selection still at item 5
    assert!(list.is_selected(5));
    assert!(list.is_focused(5));
}

// ============================================================================
// Test: Focus survives realization churn
// ============================================================================

#[test]
fn test_focus_survives_realization_churn() {
    // INV-STATE-SURVIVAL-1: Focus survives realization and unrealization cycles.
    let mut list = List::new(SelectionMode::Multi);
    list.set_item_count_for_test(1000);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(300.0);

    // Select and focus item 100
    list.handle_item_click(100, halcyon::core::event::Modifiers::default());

    // Verify initial state
    assert!(list.is_selected(100));
    assert!(list.is_focused(100));

    // Simulate multiple scroll operations (realization churn)
    for i in 0..10 {
        let start = i * 50;
        let end = start + 8;
        list.set_visible_range(start..end);

        // Focus should always be at 100, regardless of visible range
        assert_eq!(list.focused_index(), Some(100));
        assert!(list.is_focused(100));
    }

    // After all the churn, selection/focus should still be valid
    assert!(list.is_selected(100));
    assert!(list.is_focused(100));
}

// ============================================================================
// Test: Multi-selection survives realization churn
// ============================================================================

#[test]
fn test_multi_selection_survives_realization_churn() {
    // INV-STATE-SURVIVAL-1: Multiple selected items survive realization cycles.
    let mut list = List::new(SelectionMode::Multi);
    list.set_item_count_for_test(500);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(300.0);

    // Select multiple items across different regions
    list.handle_item_click(10, halcyon::core::event::Modifiers::default());
    list.handle_item_click(
        50,
        halcyon::core::event::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );
    list.handle_item_click(
        100,
        halcyon::core::event::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );
    list.handle_item_click(
        200,
        halcyon::core::event::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );

    // Verify all are selected
    let selection = list.selection();
    assert!(selection.contains(&10));
    assert!(selection.contains(&50));
    assert!(selection.contains(&100));
    assert!(selection.contains(&200));

    // Scroll through the entire list
    for i in 0..50 {
        let start = i * 10;
        let end = (start + 8).min(500);
        list.set_visible_range(start..end);
    }

    // All selections should still be present
    let selection = list.selection();
    assert!(selection.contains(&10));
    assert!(selection.contains(&50));
    assert!(selection.contains(&100));
    assert!(selection.contains(&200));
    assert_eq!(selection.len(), 4);
}

// ============================================================================
// Test: State changes do not trigger realization
// ============================================================================

#[test]
fn test_state_changes_do_not_trigger_realization() {
    // INV-NO-IMPLICIT-REALIZE-1: Selection/focus changes must NOT trigger realization.

    let mut list = List::new(SelectionMode::Multi);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(40.0);
    list.set_viewport_height(300.0);

    // Set visible range to 0-7
    list.set_visible_range(0..8);
    let initial_range = list.visible_range();

    // Select an item outside the visible range (would be unrealized)
    list.handle_item_click(50, halcyon::core::event::Modifiers::default());

    // INV-NO-IMPLICIT-REALIZE-1: Visible range should NOT change
    assert_eq!(list.visible_range(), initial_range);

    // Perform more selections outside visible range
    list.handle_item_click(
        60,
        halcyon::core::event::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );
    list.handle_item_click(
        70,
        halcyon::core::event::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );

    // Visible range should still be unchanged
    assert_eq!(list.visible_range(), initial_range);
}

// ============================================================================
// Test: LogicalItemId is stable identity
// ============================================================================

#[test]
fn test_logical_item_id_stable_identity() {
    // INV-STATE-IDENTITY-1: LogicalItemId is stable.

    let id1 = LogicalItemId::new(42);
    let id2 = LogicalItemId::new(42);
    let id3 = LogicalItemId::new(100);

    assert_eq!(id1, id2);
    assert_ne!(id1, id3);

    // Can be used in HashSet
    let mut set = HashSet::new();
    set.insert(id1);
    assert!(set.contains(&id2)); // Same ID
    assert!(!set.contains(&id3)); // Different ID
}

// ============================================================================
// Test: List visual state queries by index
// ============================================================================

#[test]
fn test_list_visual_state_queries() {
    // INV-REALIZATION-VIEW-1: Visual state is derived from authoritative state.

    let mut list = List::new(SelectionMode::Multi);
    list.set_item_count_for_test(100);

    // Select items 5 and 10
    list.handle_item_click(5, halcyon::core::event::Modifiers::default());
    list.handle_item_click(
        10,
        halcyon::core::event::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );

    // Query visual state - should reflect authoritative state
    let state5 = list.item_visual_state(5);
    let state10 = list.item_visual_state(10);
    let state7 = list.item_visual_state(7);

    assert!(state5.selected);
    assert!(state10.selected);
    assert!(!state7.selected);
    assert!(!state7.focused);

    // Note: item_visual_state().focused requires BOTH:
    // 1. The list widget itself having focus (via on_focus event)
    // 2. The item being the focused item
    // In unit tests without the event system, the list doesn't have focus,
    // so focused will be false. We verify the focused_index directly instead.
    assert!(list.is_focused(10)); // Item 10 is the focused item
    assert!(!list.is_focused(5)); // Item 5 is not focused (but is selected)
}

// ============================================================================
// Test: Selection indices -> LogicalItemId -> indices round-trip
// ============================================================================

#[test]
fn test_index_logical_id_roundtrip() {
    // Verify index <-> LogicalItemId conversion is lossless.

    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 100;

    // Select multiple items
    reduce_list(&mut state, ListAction::Click { index: 10 }, item_count);
    reduce_list(&mut state, ListAction::CtrlClick { index: 25 }, item_count);
    reduce_list(&mut state, ListAction::CtrlClick { index: 50 }, item_count);

    // Get indices back
    let indices = state.selected_indices();
    assert!(indices.contains(&10));
    assert!(indices.contains(&25));
    assert!(indices.contains(&50));
    assert_eq!(indices.len(), 3);

    // Verify focus round-trip
    assert_eq!(state.focused_index(), Some(50));
    assert_eq!(state.focused_id, Some(LogicalItemId::new(50)));
}

// ============================================================================
// Test: Empty selection state
// ============================================================================

#[test]
fn test_empty_selection_state() {
    let state = ListState::new(SelectionMode::Single);

    assert!(state.selected_ids.is_empty());
    assert!(state.selected_indices().is_empty());
    assert_eq!(state.focused_id, None);
    assert_eq!(state.focused_index(), None);
}

// ============================================================================
// Test: Range selection uses LogicalItemId internally
// ============================================================================

#[test]
fn test_range_selection_uses_logical_id() {
    // INV-STATE-IDENTITY-1: Range selection stores as LogicalItemId.

    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 100;

    // Click item 10, then shift-click item 20
    reduce_list(&mut state, ListAction::Click { index: 10 }, item_count);
    reduce_list(&mut state, ListAction::ShiftClick { index: 20 }, item_count);

    // All items 10-20 should be selected
    let indices = state.selected_indices();
    assert_eq!(indices.len(), 11); // 10, 11, 12, ..., 20

    for i in 10..=20 {
        assert!(state.is_selected(i));
        assert!(state.selected_ids.contains(&LogicalItemId::new(i as u64)));
    }
}
