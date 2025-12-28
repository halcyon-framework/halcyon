// RFC-HAL-114 List Selection Model — Stage 1 Tests
// RFC-HAL-131D: Updated to use LogicalItemId-based state.
// Exhaustive tests for all invariants.

use halcyon::core::input_projection::LogicalItemId;
use halcyon::widgets::list_state::{ListAction, ListState, SelectionMode, reduce_list};
use std::collections::HashSet;

// ============================================================================
// Helper Functions
// ============================================================================

fn set_of(indices: &[usize]) -> HashSet<usize> {
    indices.iter().copied().collect()
}

/// RFC-HAL-131D: Convert LogicalItemId set to index set for comparison.
fn selected_indices(state: &ListState) -> HashSet<usize> {
    state.selected_indices()
}

/// RFC-HAL-131D: Get focused index from state.
fn focused_index(state: &ListState) -> Option<usize> {
    state.focused_index()
}

/// RFC-HAL-131D: Get anchor index from state.
fn anchor_index(state: &ListState) -> Option<usize> {
    state.anchor_id.map(|id| id.0 as usize)
}

// ============================================================================
// Selection Mode Tests
// ============================================================================

#[test]
fn test_selection_mode_none_ignores_all_selection() {
    let mut state = ListState::new(SelectionMode::None);
    let item_count = 5;

    // Click should not select
    let result = reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);
    assert!(
        selected_indices(&state).is_empty(),
        "None mode: click should not select"
    );
    assert!(!result.selection_changed);

    // Focus should move
    assert_eq!(focused_index(&state), Some(2));
}

#[test]
fn test_selection_mode_none_allows_focus() {
    let mut state = ListState::new(SelectionMode::None);
    let item_count = 5;

    reduce_list(&mut state, ListAction::FocusDown, item_count);
    assert_eq!(focused_index(&state), Some(0));
    assert!(selected_indices(&state).is_empty());

    reduce_list(&mut state, ListAction::FocusDown, item_count);
    assert_eq!(focused_index(&state), Some(1));
    assert!(selected_indices(&state).is_empty());
}

#[test]
fn test_selection_mode_single_selects_one() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 5;

    let result = reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);
    assert_eq!(selected_indices(&state), set_of(&[2]));
    assert!(result.selection_changed);

    // Clicking another clears previous
    let result = reduce_list(&mut state, ListAction::Click { index: 4 }, item_count);
    assert_eq!(selected_indices(&state), set_of(&[4]));
    assert!(result.selection_changed);
}

#[test]
fn test_selection_mode_multi_allows_multiple() {
    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 5;

    reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);
    assert_eq!(selected_indices(&state), set_of(&[2]));

    // Ctrl+Click adds to selection
    reduce_list(&mut state, ListAction::CtrlClick { index: 4 }, item_count);
    assert_eq!(selected_indices(&state), set_of(&[2, 4]));
}

// ============================================================================
// Anchor Tests (INV-A1)
// ============================================================================

#[test]
fn test_anchor_set_on_click() {
    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 5;

    reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);
    assert_eq!(anchor_index(&state), Some(2));
}

#[test]
fn test_anchor_persists_for_range_selection() {
    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 5;

    reduce_list(&mut state, ListAction::Click { index: 1 }, item_count);
    assert_eq!(anchor_index(&state), Some(1));

    // Shift+Click extends from anchor
    reduce_list(&mut state, ListAction::ShiftClick { index: 4 }, item_count);
    assert_eq!(selected_indices(&state), set_of(&[1, 2, 3, 4]));
    // Anchor should remain at original position
    assert_eq!(anchor_index(&state), Some(1));
}

#[test]
fn test_anchor_reused_for_multiple_range_extensions() {
    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 10;

    reduce_list(&mut state, ListAction::Click { index: 5 }, item_count);
    assert_eq!(anchor_index(&state), Some(5));

    // Extend to 8
    reduce_list(&mut state, ListAction::ShiftClick { index: 8 }, item_count);
    assert_eq!(selected_indices(&state), set_of(&[5, 6, 7, 8]));
    assert_eq!(anchor_index(&state), Some(5));

    // Extend to 2 (should select 2-5, anchor unchanged)
    reduce_list(&mut state, ListAction::ShiftClick { index: 2 }, item_count);
    assert_eq!(selected_indices(&state), set_of(&[2, 3, 4, 5]));
    assert_eq!(anchor_index(&state), Some(5));
}

// ============================================================================
// Range Selection Tests
// ============================================================================

#[test]
fn test_range_selection_up() {
    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 5;

    state.focused_id = Some(LogicalItemId::new(3));
    state.anchor_id = Some(LogicalItemId::new(3));
    state.selected_ids.insert(LogicalItemId::new(3));

    reduce_list(&mut state, ListAction::ExtendUp, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(2));
    assert_eq!(selected_indices(&state), set_of(&[2, 3]));
}

#[test]
fn test_range_selection_down() {
    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 5;

    state.focused_id = Some(LogicalItemId::new(1));
    state.anchor_id = Some(LogicalItemId::new(1));
    state.selected_ids.insert(LogicalItemId::new(1));

    reduce_list(&mut state, ListAction::ExtendDown, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(2));
    assert_eq!(selected_indices(&state), set_of(&[1, 2]));
}

#[test]
fn test_range_selection_home() {
    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 5;

    reduce_list(&mut state, ListAction::Click { index: 3 }, item_count);
    reduce_list(&mut state, ListAction::ExtendHome, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(0));
    assert_eq!(selected_indices(&state), set_of(&[0, 1, 2, 3]));
}

#[test]
fn test_range_selection_end() {
    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 5;

    reduce_list(&mut state, ListAction::Click { index: 1 }, item_count);
    reduce_list(&mut state, ListAction::ExtendEnd, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(4));
    assert_eq!(selected_indices(&state), set_of(&[1, 2, 3, 4]));
}

#[test]
fn test_range_selection_single_mode_falls_back_to_single() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 5;

    reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);
    reduce_list(&mut state, ListAction::ShiftClick { index: 4 }, item_count);

    // Single mode: Shift has no effect, just selects index
    assert_eq!(selected_indices(&state), set_of(&[4]));
}

// ============================================================================
// Focus Movement Tests (INV-K1, INV-K3)
// ============================================================================

#[test]
fn test_focus_movement_clears_and_selects() {
    // RFC-HAL-135B K.1: Arrow navigation moves focus only, selection unchanged.
    // Renamed semantically but keeping test name for history.
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 5;

    // Start with no focus
    reduce_list(&mut state, ListAction::FocusDown, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(0));
    // RFC-HAL-135B K.10: No selection mutation when arrow from no-focus
    assert!(selected_indices(&state).is_empty());

    // Move down - selection still unchanged (RFC-HAL-135B K.1)
    reduce_list(&mut state, ListAction::FocusDown, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(1));
    assert!(selected_indices(&state).is_empty());
}

#[test]
fn test_focus_up_from_top_stays_at_top() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 5;
    state.focused_id = Some(LogicalItemId::new(0));

    reduce_list(&mut state, ListAction::FocusUp, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(0));
}

#[test]
fn test_focus_down_from_bottom_stays_at_bottom() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 5;
    state.focused_id = Some(LogicalItemId::new(4));

    reduce_list(&mut state, ListAction::FocusDown, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(4));
}

#[test]
fn test_focus_home() {
    // RFC-HAL-135B K.2: Home moves focus only, selection unchanged.
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 5;
    state.focused_id = Some(LogicalItemId::new(3));

    reduce_list(&mut state, ListAction::FocusHome, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(0));
    // Selection unchanged per RFC-HAL-135B K.2
    assert!(selected_indices(&state).is_empty());
}

#[test]
fn test_focus_end() {
    // RFC-HAL-135B K.2: End moves focus only, selection unchanged.
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 5;
    state.focused_id = Some(LogicalItemId::new(1));

    reduce_list(&mut state, ListAction::FocusEnd, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(4));
    // Selection unchanged per RFC-HAL-135B K.2
    assert!(selected_indices(&state).is_empty());
}

#[test]
fn test_focus_up_no_initial_focus_goes_to_last() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 5;

    reduce_list(&mut state, ListAction::FocusUp, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(4));
}

#[test]
fn test_focus_down_no_initial_focus_goes_to_first() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 5;

    reduce_list(&mut state, ListAction::FocusDown, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(0));
}

// ============================================================================
// Focus vs Selection Independence (INV-STATE1, INV-F1, INV-F2)
// ============================================================================

#[test]
fn test_focus_and_selection_are_independent() {
    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 5;

    // Click to select and focus item 2
    reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(2));
    assert_eq!(selected_indices(&state), set_of(&[2]));

    // Ctrl+Click item 4: adds to selection, moves focus
    reduce_list(&mut state, ListAction::CtrlClick { index: 4 }, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(4));
    assert_eq!(selected_indices(&state), set_of(&[2, 4]));

    // Focus and selection are now different sets
}

// ============================================================================
// Activate (Enter) Tests (INV-K2a)
// ============================================================================

#[test]
fn test_activate_does_not_change_selection() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 5;

    // Select item 2
    reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);
    let selection_before = selected_indices(&state).clone();

    // Activate
    let result = reduce_list(&mut state, ListAction::Activate, item_count);

    // Selection unchanged
    assert_eq!(selected_indices(&state), selection_before);
    assert!(!result.selection_changed);
    assert!(result.activated);
    assert_eq!(result.activated_index, Some(2));
}

#[test]
fn test_activate_with_different_selection_and_focus() {
    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 5;

    // Select items 1 and 3
    reduce_list(&mut state, ListAction::Click { index: 1 }, item_count);
    reduce_list(&mut state, ListAction::CtrlClick { index: 3 }, item_count);

    // Focus moves to 3, but both remain selected
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(3));
    assert_eq!(selected_indices(&state), set_of(&[1, 3]));

    // Activate: focus is 3, selection is {1, 3}
    let result = reduce_list(&mut state, ListAction::Activate, item_count);

    // Selection unchanged, activated index is focused index
    assert_eq!(selected_indices(&state), set_of(&[1, 3]));
    assert!(!result.selection_changed);
    assert!(result.activated);
    assert_eq!(result.activated_index, Some(3));
}

#[test]
fn test_activate_no_focus_does_nothing() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 5;

    let result = reduce_list(&mut state, ListAction::Activate, item_count);

    assert!(!result.activated);
    assert_eq!(result.activated_index, None);
}

// ============================================================================
// Toggle Selection (Space) Tests
// ============================================================================

#[test]
fn test_toggle_focused_multi_mode() {
    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 5;

    // Click to select item 2
    reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);
    assert_eq!(selected_indices(&state), set_of(&[2]));

    // Toggle focused (Space): should deselect
    let result = reduce_list(&mut state, ListAction::ToggleFocused, item_count);
    assert!(selected_indices(&state).is_empty());
    assert!(result.selection_changed);

    // Toggle again: should select
    let result = reduce_list(&mut state, ListAction::ToggleFocused, item_count);
    assert_eq!(selected_indices(&state), set_of(&[2]));
    assert!(result.selection_changed);
}

#[test]
fn test_toggle_focused_single_mode() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 5;

    reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);
    assert_eq!(selected_indices(&state), set_of(&[2]));

    // Toggle: deselects
    reduce_list(&mut state, ListAction::ToggleFocused, item_count);
    assert!(selected_indices(&state).is_empty());

    // Toggle again: selects
    reduce_list(&mut state, ListAction::ToggleFocused, item_count);
    assert_eq!(selected_indices(&state), set_of(&[2]));
}

#[test]
fn test_toggle_focused_none_mode_does_nothing() {
    let mut state = ListState::new(SelectionMode::None);
    let item_count = 5;

    state.focused_id = Some(LogicalItemId::new(2));

    let result = reduce_list(&mut state, ListAction::ToggleFocused, item_count);
    assert!(selected_indices(&state).is_empty());
    assert!(!result.selection_changed);
}

// ============================================================================
// Ctrl+Click Toggle Tests
// ============================================================================

#[test]
fn test_ctrl_click_toggles_in_multi_mode() {
    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 5;

    // Select item 2
    reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);

    // Ctrl+Click 2: deselects
    reduce_list(&mut state, ListAction::CtrlClick { index: 2 }, item_count);
    assert!(selected_indices(&state).is_empty());

    // Ctrl+Click 2: selects again
    reduce_list(&mut state, ListAction::CtrlClick { index: 2 }, item_count);
    assert_eq!(selected_indices(&state), set_of(&[2]));

    // Ctrl+Click 4: adds
    reduce_list(&mut state, ListAction::CtrlClick { index: 4 }, item_count);
    assert_eq!(selected_indices(&state), set_of(&[2, 4]));
}

#[test]
fn test_ctrl_click_in_single_mode_toggles() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 5;

    reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);

    // Ctrl+Click same item: deselects
    reduce_list(&mut state, ListAction::CtrlClick { index: 2 }, item_count);
    assert!(selected_indices(&state).is_empty());

    // Ctrl+Click different item: selects it
    reduce_list(&mut state, ListAction::CtrlClick { index: 4 }, item_count);
    assert_eq!(selected_indices(&state), set_of(&[4]));
}

// ============================================================================
// Disabled State Tests (INV-D1)
// ============================================================================

#[test]
fn test_disabled_ignores_click() {
    let mut state = ListState::new(SelectionMode::Single);
    state.disabled = true;
    let item_count = 5;

    let result = reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);

    assert!(selected_indices(&state).is_empty());
    assert_eq!(state.focused_id.map(|id| id.0 as usize), None);
    assert!(!result.selection_changed);
}

#[test]
fn test_disabled_ignores_focus_movement() {
    let mut state = ListState::new(SelectionMode::Single);
    state.disabled = true;
    let item_count = 5;

    reduce_list(&mut state, ListAction::FocusDown, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), None);
}

#[test]
fn test_disabled_ignores_activate() {
    let mut state = ListState::new(SelectionMode::Single);
    state.focused_id = Some(LogicalItemId::new(2));
    state.disabled = true;
    let item_count = 5;

    let result = reduce_list(&mut state, ListAction::Activate, item_count);

    assert!(!result.activated);
}

#[test]
fn test_disabled_ignores_all_actions() {
    let mut state = ListState::new(SelectionMode::Multi);
    state.focused_id = Some(LogicalItemId::new(2));
    state.selected_ids.insert(LogicalItemId::new(2));
    state.disabled = true;
    let item_count = 5;

    // All these should be no-ops
    reduce_list(&mut state, ListAction::FocusUp, item_count);
    reduce_list(&mut state, ListAction::FocusDown, item_count);
    reduce_list(&mut state, ListAction::FocusHome, item_count);
    reduce_list(&mut state, ListAction::FocusEnd, item_count);
    reduce_list(&mut state, ListAction::Click { index: 0 }, item_count);
    reduce_list(&mut state, ListAction::ShiftClick { index: 4 }, item_count);
    reduce_list(&mut state, ListAction::CtrlClick { index: 3 }, item_count);
    reduce_list(&mut state, ListAction::ToggleFocused, item_count);
    reduce_list(&mut state, ListAction::ClearSelection, item_count);

    // State unchanged
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(2));
    assert_eq!(selected_indices(&state), set_of(&[2]));
}

// ============================================================================
// Empty Space Click Tests (INV-E1, INV-E2, INV-E3, INV-E4)
// ============================================================================

#[test]
fn test_empty_space_click_clears_selection() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 5;

    reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);
    assert_eq!(selected_indices(&state), set_of(&[2]));
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(2));

    // Click empty space
    let result = reduce_list(&mut state, ListAction::ClickEmptySpace, item_count);

    // Selection cleared, focus unchanged (INV-E2)
    assert!(selected_indices(&state).is_empty());
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(2));
    assert!(result.selection_changed);
}

#[test]
fn test_empty_space_click_clears_in_multi_mode() {
    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 5;

    reduce_list(&mut state, ListAction::Click { index: 1 }, item_count);
    reduce_list(&mut state, ListAction::CtrlClick { index: 3 }, item_count);
    assert_eq!(selected_indices(&state), set_of(&[1, 3]));

    reduce_list(&mut state, ListAction::ClickEmptySpace, item_count);
    assert!(selected_indices(&state).is_empty());
}

#[test]
fn test_empty_space_click_does_not_change_focus() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 5;

    reduce_list(&mut state, ListAction::Click { index: 3 }, item_count);
    reduce_list(&mut state, ListAction::ClickEmptySpace, item_count);

    // INV-E2: focus unchanged
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(3));
}

// ============================================================================
// Clear Selection Tests
// ============================================================================

#[test]
fn test_clear_selection() {
    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 5;

    reduce_list(&mut state, ListAction::Click { index: 1 }, item_count);
    reduce_list(&mut state, ListAction::CtrlClick { index: 3 }, item_count);

    let result = reduce_list(&mut state, ListAction::ClearSelection, item_count);

    assert!(selected_indices(&state).is_empty());
    assert!(result.selection_changed);
    // Anchor is also cleared
    assert_eq!(anchor_index(&state), None);
}

#[test]
fn test_clear_selection_when_already_empty() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 5;

    let result = reduce_list(&mut state, ListAction::ClearSelection, item_count);

    assert!(!result.selection_changed);
}

// ============================================================================
// Empty List Tests (INV-K1c)
// ============================================================================

#[test]
fn test_empty_list_focus_movement_noop() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 0;

    reduce_list(&mut state, ListAction::FocusDown, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), None);

    reduce_list(&mut state, ListAction::FocusUp, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), None);

    reduce_list(&mut state, ListAction::FocusHome, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), None);

    reduce_list(&mut state, ListAction::FocusEnd, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), None);
}

#[test]
fn test_empty_list_click_noop() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 0;

    // Clicking index 0 on empty list should be noop
    reduce_list(&mut state, ListAction::Click { index: 0 }, item_count);
    assert!(selected_indices(&state).is_empty());
    assert_eq!(state.focused_id.map(|id| id.0 as usize), None);
}

#[test]
fn test_empty_list_clear_selection_works() {
    let mut state = ListState::new(SelectionMode::Single);
    // Manually set some invalid state
    state.selected_ids.insert(LogicalItemId::new(5));
    let item_count = 0;

    let result = reduce_list(&mut state, ListAction::ClearSelection, item_count);

    assert!(selected_indices(&state).is_empty());
    assert!(result.selection_changed);
}

// ============================================================================
// Out of Bounds Index Tests
// ============================================================================

#[test]
fn test_click_out_of_bounds_ignored() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 5;

    reduce_list(&mut state, ListAction::Click { index: 10 }, item_count);
    assert!(selected_indices(&state).is_empty());
    assert_eq!(state.focused_id.map(|id| id.0 as usize), None);
}

#[test]
fn test_shift_click_out_of_bounds_ignored() {
    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 5;

    reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);
    reduce_list(&mut state, ListAction::ShiftClick { index: 10 }, item_count);

    // Selection unchanged
    assert_eq!(selected_indices(&state), set_of(&[2]));
}

// ============================================================================
// Selection Change Emission Tests (only on actual delta)
// ============================================================================

#[test]
fn test_selection_change_emits_only_on_delta() {
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 5;

    // First click: selection changes
    let result = reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);
    assert!(result.selection_changed);

    // Click same item: selection unchanged
    let result = reduce_list(&mut state, ListAction::Click { index: 2 }, item_count);
    assert!(!result.selection_changed);
}

#[test]
fn test_focus_movement_to_same_item_does_not_change_selection() {
    // RFC-HAL-135B K.1: Arrow navigation does NOT change selection.
    let mut state = ListState::new(SelectionMode::Single);
    let item_count = 5;

    state.focused_id = Some(LogicalItemId::new(0));

    // FocusUp at top stays at 0, selection stays empty (RFC-HAL-135B K.1)
    let result = reduce_list(&mut state, ListAction::FocusUp, item_count);
    assert!(!result.selection_changed); // No selection change per RFC
    assert!(selected_indices(&state).is_empty());

    // FocusUp again: stays at 0, still no selection change
    let result = reduce_list(&mut state, ListAction::FocusUp, item_count);
    assert!(!result.selection_changed);
}

// ============================================================================
// Regression: Anchor Initialization
// ============================================================================

#[test]
fn test_shift_click_without_prior_anchor_uses_clicked_index() {
    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 5;

    // No prior click, just shift+click
    reduce_list(&mut state, ListAction::ShiftClick { index: 3 }, item_count);

    // Should select just index 3, anchor is 3
    assert_eq!(selected_indices(&state), set_of(&[3]));
    assert_eq!(anchor_index(&state), Some(3));
}

#[test]
fn test_extend_up_without_prior_anchor() {
    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 5;

    // No prior focus/anchor, ExtendUp
    reduce_list(&mut state, ListAction::ExtendUp, item_count);

    // Focus goes to last (4), anchor is 4, selection is {4}
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(4));
    assert_eq!(anchor_index(&state), Some(4));
    assert_eq!(selected_indices(&state), set_of(&[4]));
}

// ============================================================================
// Comprehensive Multi-Step Scenario Tests
// ============================================================================

#[test]
fn scenario_keyboard_navigation_with_range_selection() {
    // RFC-HAL-135B: Tests Shift+Arrow range extension then plain arrow navigation.
    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 10;

    // Click item 5
    reduce_list(&mut state, ListAction::Click { index: 5 }, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(5));
    assert_eq!(selected_indices(&state), set_of(&[5]));
    assert_eq!(anchor_index(&state), Some(5));

    // Shift+Down twice (K.5: extends range)
    reduce_list(&mut state, ListAction::ExtendDown, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(6));
    assert_eq!(selected_indices(&state), set_of(&[5, 6]));

    reduce_list(&mut state, ListAction::ExtendDown, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(7));
    assert_eq!(selected_indices(&state), set_of(&[5, 6, 7]));

    // Anchor unchanged during range extension
    assert_eq!(anchor_index(&state), Some(5));

    // Plain Down: moves focus only, selection/anchor unchanged (RFC-HAL-135B K.1)
    reduce_list(&mut state, ListAction::FocusDown, item_count);
    assert_eq!(state.focused_id.map(|id| id.0 as usize), Some(8));
    // Selection unchanged per RFC-HAL-135B K.1
    assert_eq!(selected_indices(&state), set_of(&[5, 6, 7]));
    // Anchor unchanged per FORBID-LIST-KBD-2
    assert_eq!(anchor_index(&state), Some(5));
}

#[test]
fn scenario_ctrl_click_build_selection_then_clear() {
    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 10;

    reduce_list(&mut state, ListAction::Click { index: 1 }, item_count);
    reduce_list(&mut state, ListAction::CtrlClick { index: 3 }, item_count);
    reduce_list(&mut state, ListAction::CtrlClick { index: 5 }, item_count);
    reduce_list(&mut state, ListAction::CtrlClick { index: 7 }, item_count);

    assert_eq!(selected_indices(&state), set_of(&[1, 3, 5, 7]));

    // Click empty space clears all
    reduce_list(&mut state, ListAction::ClickEmptySpace, item_count);
    assert!(selected_indices(&state).is_empty());
}

#[test]
fn scenario_activate_does_not_interfere_with_selection() {
    let mut state = ListState::new(SelectionMode::Multi);
    let item_count = 5;

    // Build selection
    reduce_list(&mut state, ListAction::Click { index: 0 }, item_count);
    reduce_list(&mut state, ListAction::CtrlClick { index: 2 }, item_count);
    reduce_list(&mut state, ListAction::CtrlClick { index: 4 }, item_count);

    let selection_before = selected_indices(&state).clone();

    // Activate multiple times
    for _ in 0..5 {
        let result = reduce_list(&mut state, ListAction::Activate, item_count);
        assert!(result.activated);
        assert!(!result.selection_changed);
    }

    // Selection unchanged
    assert_eq!(selected_indices(&state), selection_before);
}
