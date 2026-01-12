// RFC-HAL-114 Stage 7: Scroll Intent Tests
//
// Tests for the scroll intent pipeline:
// - Focus change → pending_scroll_intent is set with RevealIndex
// - take_pending_scroll_intent() returns and clears the intent
// - item_bounds() returns correct rects for given indices

use halcyon::core::event::{KeyCode, KeyEvent, Modifiers, ScrollAlign, ScrollIntent};
use halcyon::core::math::RectF;
use halcyon::widgets::list::List;
use halcyon::widgets::list_state::SelectionMode;

// ============================================================================
// Test Helpers
// ============================================================================

fn create_list_with_viewport(item_count: usize, item_height: f32, viewport_height: f32) -> List {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(item_count);
    list.set_item_height_for_test(item_height);
    list.set_viewport_height(viewport_height);
    list
}

// ============================================================================
// Focus Change Produces ScrollIntent
// ============================================================================

#[test]
fn test_focus_change_produces_scroll_intent() {
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(0..5);

    // Initially no intent
    assert!(list.take_pending_scroll_intent().is_none());

    // INV-CLICK-NO-FOCUS-REPOSITION: Pointer clicks do NOT produce scroll intent.
    // Use keyboard navigation to produce focus change with scroll intent.
    let down_event = KeyEvent {
        key_code: KeyCode::Down,
        modifiers: Modifiers::default(),
        is_down: true,
        is_repeat: false,
        text: None,
    };
    list.handle_keyboard(&down_event); // Focus moves to index 0

    // Should have intent with index 0 and Nearest alignment
    let intent = list.take_pending_scroll_intent();
    assert!(intent.is_some());
    match intent.unwrap() {
        ScrollIntent::RevealIndex {
            logical_index,
            align,
        } => {
            assert_eq!(logical_index, 0);
            assert_eq!(align, ScrollAlign::Nearest);
        }
        _ => panic!("Expected RevealIndex intent"),
    }

    // Intent should be consumed
    assert!(list.take_pending_scroll_intent().is_none());
}

#[test]
fn test_no_focus_change_no_intent() {
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(0..5);

    // First click to set focus
    list.handle_item_click(3, Default::default());
    let _ = list.take_pending_scroll_intent(); // consume

    // Click same item again - no focus change
    list.handle_item_click(3, Default::default());

    // No new intent (focus didn't change)
    assert!(list.take_pending_scroll_intent().is_none());
}

#[test]
fn test_keyboard_navigation_produces_scroll_intent() {
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(0..5);

    // First click to set initial focus
    list.handle_item_click(4, Default::default());
    let _ = list.take_pending_scroll_intent(); // consume

    // Arrow down
    let down_event = KeyEvent {
        key_code: KeyCode::Down,
        modifiers: Modifiers::default(),
        is_down: true,
        is_repeat: false,
        text: None,
    };
    list.handle_keyboard(&down_event);

    // Should produce intent for index 5
    let intent = list.take_pending_scroll_intent();
    assert!(intent.is_some());
    match intent.unwrap() {
        ScrollIntent::RevealIndex {
            logical_index,
            align,
        } => {
            assert_eq!(logical_index, 5);
            assert_eq!(align, ScrollAlign::Nearest);
        }
        _ => panic!("Expected RevealIndex intent"),
    }
}

#[test]
fn test_end_key_produces_scroll_intent_for_last_item() {
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(0..5);

    // First click to set initial focus
    list.handle_item_click(0, Default::default());
    let _ = list.take_pending_scroll_intent(); // consume

    // End key
    let end_event = KeyEvent {
        key_code: KeyCode::End,
        modifiers: Modifiers::default(),
        is_down: true,
        is_repeat: false,
        text: None,
    };
    list.handle_keyboard(&end_event);

    // Should produce intent for last item (index 99)
    let intent = list.take_pending_scroll_intent();
    assert!(intent.is_some());
    match intent.unwrap() {
        ScrollIntent::RevealIndex {
            logical_index,
            align,
        } => {
            assert_eq!(logical_index, 99);
            assert_eq!(align, ScrollAlign::Nearest);
        }
        _ => panic!("Expected RevealIndex intent"),
    }
}

// ============================================================================
// item_bounds() Tests
// ============================================================================

#[test]
fn test_item_bounds_fixed_height() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(10);
    list.set_item_height_for_test(24.0);

    // Item 0
    let bounds = list.item_bounds(0);
    assert!(bounds.is_some());
    let rect = bounds.unwrap();
    assert_eq!(rect.y, 0.0);
    assert_eq!(rect.height, 24.0);

    // Item 5
    let bounds = list.item_bounds(5);
    assert!(bounds.is_some());
    let rect = bounds.unwrap();
    assert_eq!(rect.y, 120.0); // 5 * 24
    assert_eq!(rect.height, 24.0);

    // Item 9 (last)
    let bounds = list.item_bounds(9);
    assert!(bounds.is_some());
    let rect = bounds.unwrap();
    assert_eq!(rect.y, 216.0); // 9 * 24
    assert_eq!(rect.height, 24.0);

    // Out of bounds
    assert!(list.item_bounds(10).is_none());
    assert!(list.item_bounds(100).is_none());
}

// ============================================================================
// Intent Idempotence (only latest focus change counts)
// ============================================================================

#[test]
fn test_multiple_focus_changes_only_last_intent_stored() {
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(0..5);

    // INV-CLICK-NO-FOCUS-REPOSITION: Pointer clicks do NOT produce scroll intent.
    // Use keyboard navigation to test multiple focus changes.
    let down_event = KeyEvent {
        key_code: KeyCode::Down,
        modifiers: Modifiers::default(),
        is_down: true,
        is_repeat: false,
        text: None,
    };

    // Multiple focus changes without consuming intent
    list.handle_keyboard(&down_event); // focus 0
    list.handle_keyboard(&down_event); // focus 1
    list.handle_keyboard(&down_event); // focus 2

    // Only the last intent should be stored (index 2)
    let intent = list.take_pending_scroll_intent();
    assert!(intent.is_some());
    match intent.unwrap() {
        ScrollIntent::RevealIndex {
            logical_index,
            align,
        } => {
            assert_eq!(logical_index, 2);
            assert_eq!(align, ScrollAlign::Nearest);
        }
        _ => panic!("Expected RevealIndex intent"),
    }

    // Intent should be consumed
    assert!(list.take_pending_scroll_intent().is_none());
}
