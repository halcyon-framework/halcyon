// RFC-HAL-114 Stage 7: Scroll Application Wiring Tests
//
// Tests for on_scroll_request callback:
// - Focus outside viewport → scroll requested exactly once
// - Focus inside viewport → no scroll request
// - Repeated focus on same item → no cumulative scrolling (idempotent)

use std::cell::RefCell;
use std::rc::Rc;

use halcyon::widgets::list::List;
use halcyon::widgets::list_state::SelectionMode;

// ============================================================================
// Test Helpers
// ============================================================================

fn create_list_with_viewport(item_count: usize, item_height: f32, viewport_height: f32) -> List {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(item_count);
    list.set_item_height(item_height);
    list.set_viewport_height(viewport_height);
    list
}

// ============================================================================
// Integration Test: Focus Outside Viewport
// ============================================================================

#[test]
fn test_focus_outside_viewport_triggers_scroll_request() {
    let scroll_requests: Rc<RefCell<Vec<f32>>> = Rc::new(RefCell::new(Vec::new()));
    let requests_clone = Rc::clone(&scroll_requests);

    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(0..5); // Items 0-4 visible

    list.set_on_scroll_request(move |scroll_y| {
        requests_clone.borrow_mut().push(scroll_y);
    });

    // Focus item 10 (outside visible range 0..5)
    list.handle_item_click(10, Default::default());

    // Scroll should be requested exactly once
    let requests = scroll_requests.borrow();
    assert_eq!(requests.len(), 1, "Expected exactly one scroll request");

    // Verify correct scroll offset: (10 + 1) * 24 - 100 = 264 - 100 = 164
    assert_eq!(requests[0], 164.0);
}

#[test]
fn test_focus_above_viewport_triggers_scroll_request() {
    let scroll_requests: Rc<RefCell<Vec<f32>>> = Rc::new(RefCell::new(Vec::new()));
    let requests_clone = Rc::clone(&scroll_requests);

    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(20..25); // Items 20-24 visible

    list.set_on_scroll_request(move |scroll_y| {
        requests_clone.borrow_mut().push(scroll_y);
    });

    // Focus item 5 (above visible range 20..25)
    list.handle_item_click(5, Default::default());

    // Scroll should be requested exactly once
    let requests = scroll_requests.borrow();
    assert_eq!(requests.len(), 1, "Expected exactly one scroll request");

    // Verify correct scroll offset: 5 * 24 = 120 (top-align)
    assert_eq!(requests[0], 120.0);
}

// ============================================================================
// No-Op Test: Focus Inside Viewport
// ============================================================================

#[test]
fn test_focus_inside_viewport_no_scroll_request() {
    let scroll_requests: Rc<RefCell<Vec<f32>>> = Rc::new(RefCell::new(Vec::new()));
    let requests_clone = Rc::clone(&scroll_requests);

    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(0..5); // Items 0-4 visible

    list.set_on_scroll_request(move |scroll_y| {
        requests_clone.borrow_mut().push(scroll_y);
    });

    // Focus item 2 (inside visible range 0..5)
    list.handle_item_click(2, Default::default());

    // No scroll request should be made
    let requests = scroll_requests.borrow();
    assert!(
        requests.is_empty(),
        "Expected no scroll request for visible item"
    );
}

#[test]
fn test_focus_at_visible_boundary_no_scroll_request() {
    let scroll_requests: Rc<RefCell<Vec<f32>>> = Rc::new(RefCell::new(Vec::new()));
    let requests_clone = Rc::clone(&scroll_requests);

    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(5..10); // Items 5-9 visible

    list.set_on_scroll_request(move |scroll_y| {
        requests_clone.borrow_mut().push(scroll_y);
    });

    // Focus item 5 (at start of visible range)
    list.handle_item_click(5, Default::default());
    assert!(
        scroll_requests.borrow().is_empty(),
        "Start of range should not trigger scroll"
    );

    // Focus item 9 (at end of visible range, end-1)
    list.handle_item_click(9, Default::default());
    assert!(
        scroll_requests.borrow().is_empty(),
        "End-1 of range should not trigger scroll"
    );
}

// ============================================================================
// Idempotence Test: Repeated Focus
// ============================================================================

#[test]
fn test_repeated_focus_on_same_item_no_cumulative_scrolling() {
    let scroll_requests: Rc<RefCell<Vec<f32>>> = Rc::new(RefCell::new(Vec::new()));
    let requests_clone = Rc::clone(&scroll_requests);

    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(0..5); // Items 0-4 visible

    list.set_on_scroll_request(move |scroll_y| {
        requests_clone.borrow_mut().push(scroll_y);
    });

    // Focus item 10 (outside visible range)
    list.handle_item_click(10, Default::default());
    assert_eq!(
        scroll_requests.borrow().len(),
        1,
        "First focus should trigger scroll"
    );

    // Simulate scroll update by setting visible_range to include item 10
    list.set_visible_range(6..12);

    // Click same item again - focus doesn't change, item now visible
    list.handle_item_click(10, Default::default());

    // No additional scroll request should be made
    assert_eq!(
        scroll_requests.borrow().len(),
        1,
        "Second focus on same visible item should not trigger scroll"
    );
}

#[test]
fn test_repeated_click_same_item_only_one_request() {
    // Repeated clicks on the same item do NOT trigger repeated scroll requests.
    // Scroll request fires ONLY on focus change (focus_after != focus_before).
    let scroll_requests: Rc<RefCell<Vec<f32>>> = Rc::new(RefCell::new(Vec::new()));
    let requests_clone = Rc::clone(&scroll_requests);

    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(0..5); // Items 0-4 visible

    list.set_on_scroll_request(move |scroll_y| {
        requests_clone.borrow_mut().push(scroll_y);
    });

    // Focus item 10 multiple times (visible_range never updated)
    list.handle_item_click(10, Default::default());
    list.handle_item_click(10, Default::default());
    list.handle_item_click(10, Default::default());

    // Only ONE scroll request should be made (first click changes focus)
    let requests = scroll_requests.borrow();
    assert_eq!(
        requests.len(),
        1,
        "Repeated clicks on same item should only trigger one scroll request"
    );
}

// ============================================================================
// Keyboard Navigation Tests
// ============================================================================

#[test]
fn test_keyboard_navigation_triggers_scroll_request() {
    use halcyon::core::event::{KeyCode, KeyEvent, Modifiers};

    let scroll_requests: Rc<RefCell<Vec<f32>>> = Rc::new(RefCell::new(Vec::new()));
    let requests_clone = Rc::clone(&scroll_requests);

    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(0..5); // Items 0-4 visible

    list.set_on_scroll_request(move |scroll_y| {
        requests_clone.borrow_mut().push(scroll_y);
    });

    // First click to set initial focus
    list.handle_item_click(4, Default::default());
    assert!(
        scroll_requests.borrow().is_empty(),
        "Focus on visible item should not scroll"
    );

    // Arrow down to item 5 (outside visible range)
    let down_event = KeyEvent {
        key_code: KeyCode::Down,
        modifiers: Modifiers::default(),
        is_down: true,
        is_repeat: false,
        text: None,
    };
    list.handle_keyboard(&down_event);

    // Should trigger scroll request
    assert_eq!(
        scroll_requests.borrow().len(),
        1,
        "Arrow down to non-visible item should scroll"
    );
}

#[test]
fn test_keyboard_end_triggers_scroll_request() {
    use halcyon::core::event::{KeyCode, KeyEvent, Modifiers};

    let scroll_requests: Rc<RefCell<Vec<f32>>> = Rc::new(RefCell::new(Vec::new()));
    let requests_clone = Rc::clone(&scroll_requests);

    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(0..5);

    list.set_on_scroll_request(move |scroll_y| {
        requests_clone.borrow_mut().push(scroll_y);
    });

    // First click to set initial focus
    list.handle_item_click(0, Default::default());

    // End key to jump to last item
    let end_event = KeyEvent {
        key_code: KeyCode::End,
        modifiers: Modifiers::default(),
        is_down: true,
        is_repeat: false,
        text: None,
    };
    list.handle_keyboard(&end_event);

    // Should trigger scroll request to item 99
    let requests = scroll_requests.borrow();
    assert_eq!(requests.len(), 1, "End key should trigger scroll");

    // Verify scroll to last item: (99 + 1) * 24 - 100 = 2400 - 100 = 2300
    assert_eq!(requests[0], 2300.0);
}

// ============================================================================
// No Callback Set
// ============================================================================

#[test]
fn test_no_callback_set_no_panic() {
    // Ensure no panic when callback isn't set
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(0..5);

    // No callback set - should not panic
    list.handle_item_click(10, Default::default());

    // Just verify focus changed
    assert_eq!(list.focused_index(), Some(10));
}

// ============================================================================
// Builder Pattern
// ============================================================================

#[test]
fn test_on_scroll_request_builder_pattern() {
    let scroll_requests: Rc<RefCell<Vec<f32>>> = Rc::new(RefCell::new(Vec::new()));
    let requests_clone = Rc::clone(&scroll_requests);

    let mut list = List::new(SelectionMode::Single).on_scroll_request(move |scroll_y| {
        requests_clone.borrow_mut().push(scroll_y);
    });

    list.set_item_count(100);
    list.set_item_height(24.0);
    list.set_viewport_height(100.0);
    list.set_visible_range(0..5);

    list.handle_item_click(10, Default::default());

    assert_eq!(scroll_requests.borrow().len(), 1);
}
