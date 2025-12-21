// RFC-HAL-114 Stage 8: ScrollArea ↔ List Integration Tests
//
// Tests for the wiring pattern between List and ScrollArea:
// - List::on_scroll_request → ScrollArea::scroll_to_y
// - ScrollArea scroll offset → List::set_visible_range (via Stage 5)
//
// This is the final structural stage. After this, List virtualization + auto-reveal is stable.

use std::cell::RefCell;
use std::rc::Rc;

use halcyon::core::event::{KeyCode, KeyEvent, Modifiers};
use halcyon::core::math::Size;
use halcyon::core::widget::Widget;
use halcyon::core::widget_tree::NodeId;
use halcyon::widgets::list::List;
use halcyon::widgets::list_state::SelectionMode;
use halcyon::widgets::scroll_area::ScrollArea;

// ============================================================================
// Test Helpers
// ============================================================================

/// Simulates the wiring pattern a parent widget would implement.
///
/// In a real app:
/// 1. List emits on_scroll_request(scroll_y)
/// 2. Callback calls scroll_area.scroll_to_y(scroll_y)
/// 3. After frame, parent reads scroll_area offset and calls list.set_visible_range()
struct ListScrollAreaBinding {
    list: List,
    scroll_area: Rc<RefCell<ScrollArea>>,
    item_height: f32,
    viewport_height: f32,
}

impl ListScrollAreaBinding {
    fn new(item_count: usize, item_height: f32, viewport_height: f32) -> Self {
        // Create ScrollArea with a dummy content node (we just need scroll offset tracking)
        let dummy_content = NodeId(9999); // Dummy node ID for testing
        let mut scroll_area = ScrollArea::new(dummy_content);

        // Configure scroll geometry directly on ScrollArea
        // RFC-HAL-131A: ScrollArea owns ScrollState, use set_viewport_size/set_content_size
        scroll_area.set_viewport_size(Size::new(300.0, viewport_height));
        scroll_area.set_content_size(Size::new(300.0, item_count as f32 * item_height));

        let scroll_area = Rc::new(RefCell::new(scroll_area));

        // Create List
        let mut list = List::new(SelectionMode::Single);
        list.set_item_count(item_count);
        list.set_item_height(item_height);
        list.set_viewport_height(viewport_height);
        list.set_visible_range(0..Self::items_visible(viewport_height, item_height));

        // Wire List::on_scroll_request → ScrollArea::scroll_to_y
        let scroll_ref = Rc::clone(&scroll_area);
        list.set_on_scroll_request(move |scroll_y| {
            scroll_ref.borrow_mut().scroll_to_y(scroll_y);
        });

        Self {
            list,
            scroll_area,
            item_height,
            viewport_height,
        }
    }

    fn items_visible(viewport_height: f32, item_height: f32) -> usize {
        (viewport_height / item_height).ceil() as usize
    }

    /// Simulate what a parent widget does after scroll offset changes:
    /// Read scroll offset from ScrollArea and update List's visible_range.
    fn sync_visible_range(&mut self) {
        let scroll_y = self.scroll_area.borrow().target_scroll_y();
        let first_visible = (scroll_y / self.item_height).floor() as usize;
        let visible_count = Self::items_visible(self.viewport_height, self.item_height);
        // Match initial setup: visible_range = first..first+visible_count
        self.list
            .set_visible_range(first_visible..first_visible + visible_count);
    }

    fn click_item(&mut self, index: usize) {
        self.list.handle_item_click(index, Default::default());
    }

    fn key_down(&mut self, key_code: KeyCode) {
        let event = KeyEvent {
            key_code,
            modifiers: Modifiers::default(),
            is_down: true,
            is_repeat: false,
            text: None,
        };
        self.list.handle_keyboard(&event);
    }

    fn scroll_y(&self) -> f32 {
        self.scroll_area.borrow().target_scroll_y()
    }

    fn focused_index(&self) -> Option<usize> {
        self.list.focused_index()
    }

    fn visible_range(&self) -> std::ops::Range<usize> {
        self.list.visible_range()
    }
}

// ============================================================================
// Integration Test: Focus Change → Scroll Offset Changes
// ============================================================================

#[test]
fn test_focus_below_viewport_scrolls() {
    // 100 items, 24px each, 100px viewport → ~4 items visible
    let mut binding = ListScrollAreaBinding::new(100, 24.0, 100.0);

    assert_eq!(binding.scroll_y(), 0.0, "Initial scroll should be 0");
    assert_eq!(binding.visible_range(), 0..5);

    // Click item 10 (outside visible range 0..5)
    binding.click_item(10);

    // Verify scroll offset changed
    // Expected: (10 + 1) * 24 - 100 = 264 - 100 = 164
    assert_eq!(
        binding.scroll_y(),
        164.0,
        "Scroll should adjust to reveal item 10"
    );
    assert_eq!(binding.focused_index(), Some(10));
}

#[test]
fn test_focus_above_viewport_scrolls() {
    let mut binding = ListScrollAreaBinding::new(100, 24.0, 100.0);

    // Scroll down first by focusing on item 20
    binding.click_item(20);
    binding.sync_visible_range();

    // Now click item 5 (above current visible range)
    binding.click_item(5);

    // Expected: 5 * 24 = 120 (top-align)
    assert_eq!(binding.scroll_y(), 120.0);
    assert_eq!(binding.focused_index(), Some(5));
}

#[test]
fn test_focus_inside_viewport_no_scroll() {
    let mut binding = ListScrollAreaBinding::new(100, 24.0, 100.0);

    let initial_scroll = binding.scroll_y();

    // Click item 2 (inside visible range 0..5)
    binding.click_item(2);

    // Scroll should not change
    assert_eq!(binding.scroll_y(), initial_scroll);
    assert_eq!(binding.focused_index(), Some(2));
}

// ============================================================================
// Integration Test: Scroll Offset → Visible Range Updates
// ============================================================================

#[test]
fn test_scroll_offset_updates_visible_range() {
    let mut binding = ListScrollAreaBinding::new(100, 24.0, 100.0);

    // Focus outside viewport triggers scroll
    binding.click_item(20);

    // Simulate parent syncing visible range after scroll
    binding.sync_visible_range();

    // New visible range should include item 20
    let range = binding.visible_range();
    assert!(
        range.contains(&20),
        "Visible range {:?} should contain focused item 20",
        range
    );
}

#[test]
fn test_visible_range_after_keyboard_navigation() {
    let mut binding = ListScrollAreaBinding::new(100, 24.0, 100.0);

    // Click item 4 (last visible in 0..5)
    binding.click_item(4);
    binding.sync_visible_range();

    // Arrow down to item 5 (outside initial visible range)
    binding.key_down(KeyCode::Down);

    // Scroll should have happened
    // Expected for item 5: (5 + 1) * 24 - 100 = 144 - 100 = 44
    assert_eq!(binding.scroll_y(), 44.0);

    // Sync and verify
    binding.sync_visible_range();
    let range = binding.visible_range();
    assert!(
        range.contains(&5),
        "Visible range {:?} should contain item 5",
        range
    );
}

// ============================================================================
// Integration Test: No Infinite Loops
// ============================================================================

#[test]
fn test_no_infinite_loop_on_focus_change() {
    // The key invariant: on_scroll_request only fires on focus CHANGE.
    // If scroll_to_y is called, it doesn't fire on_scroll_request again.
    // This prevents: focus -> scroll -> visible_range update -> NO re-scroll

    let scroll_count = Rc::new(RefCell::new(0usize));
    let scroll_count_clone = Rc::clone(&scroll_count);

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(100);
    list.set_item_height(24.0);
    list.set_viewport_height(100.0);
    list.set_visible_range(0..5);

    list.set_on_scroll_request(move |_scroll_y| {
        *scroll_count_clone.borrow_mut() += 1;
    });

    // Focus on item 10 (outside viewport) - should fire once
    list.handle_item_click(10, Default::default());
    assert_eq!(*scroll_count.borrow(), 1, "First focus should fire once");

    // Simulate visible_range update from scroll (Stage 5 wiring)
    list.set_visible_range(6..12);

    // The same item is now visible. Clicking it again = no focus change = no scroll
    list.handle_item_click(10, Default::default());
    assert_eq!(
        *scroll_count.borrow(),
        1,
        "No scroll request when focus unchanged and item visible"
    );

    // Focus different item inside visible range - focus changes but item visible
    list.handle_item_click(8, Default::default());
    assert_eq!(
        *scroll_count.borrow(),
        1,
        "Focus change to visible item should not scroll"
    );
}

// ============================================================================
// Integration Test: No Double Scroll on Same Focus
// ============================================================================

#[test]
fn test_no_double_scroll_on_repeated_focus() {
    let scroll_requests: Rc<RefCell<Vec<f32>>> = Rc::new(RefCell::new(Vec::new()));
    let requests_clone = Rc::clone(&scroll_requests);

    let mut list = List::new(SelectionMode::Single);
    list.set_item_count(100);
    list.set_item_height(24.0);
    list.set_viewport_height(100.0);
    list.set_visible_range(0..5);

    list.set_on_scroll_request(move |scroll_y| {
        requests_clone.borrow_mut().push(scroll_y);
    });

    // First focus on item 10
    list.handle_item_click(10, Default::default());
    assert_eq!(scroll_requests.borrow().len(), 1);

    // Click same item again (focus unchanged)
    list.handle_item_click(10, Default::default());
    assert_eq!(
        scroll_requests.borrow().len(),
        1,
        "Repeated click should not re-scroll"
    );

    // Click same item a third time
    list.handle_item_click(10, Default::default());
    assert_eq!(
        scroll_requests.borrow().len(),
        1,
        "Still just one scroll request"
    );
}

// ============================================================================
// Integration Test: Keyboard End Key
// ============================================================================

#[test]
fn test_end_key_scrolls_to_last_item() {
    let mut binding = ListScrollAreaBinding::new(100, 24.0, 100.0);

    // Click item 0 first
    binding.click_item(0);

    // Press End to jump to last item
    binding.key_down(KeyCode::End);

    // Expected: (99 + 1) * 24 - 100 = 2400 - 100 = 2300
    assert_eq!(binding.scroll_y(), 2300.0);
    assert_eq!(binding.focused_index(), Some(99));

    // Sync visible range
    binding.sync_visible_range();
    let range = binding.visible_range();
    assert!(
        range.contains(&99),
        "Visible range {:?} should contain item 99",
        range
    );
}

#[test]
fn test_home_key_scrolls_to_first_item() {
    let mut binding = ListScrollAreaBinding::new(100, 24.0, 100.0);

    // First scroll down
    binding.click_item(50);
    binding.sync_visible_range();

    assert!(binding.scroll_y() > 0.0, "Should have scrolled");

    // Press Home to jump to first item
    binding.key_down(KeyCode::Home);

    // Expected: 0 * 24 = 0 (top-align)
    assert_eq!(binding.scroll_y(), 0.0);
    assert_eq!(binding.focused_index(), Some(0));
}

// ============================================================================
// ScrollArea API Tests
// ============================================================================

#[test]
fn test_scroll_area_scroll_to_y_clamps() {
    let dummy = NodeId(9999);
    let mut scroll_area = ScrollArea::new(dummy);

    // RFC-HAL-131A: ScrollArea owns ScrollState, use set_viewport_size/set_content_size
    scroll_area.set_viewport_size(Size::new(300.0, 100.0));
    scroll_area.set_content_size(Size::new(300.0, 500.0)); // max_scroll_y = 400

    // Scroll to valid position
    scroll_area.scroll_to_y(200.0);
    assert_eq!(scroll_area.target_scroll_y(), 200.0);

    // Scroll to position above max
    scroll_area.scroll_to_y(1000.0);
    assert_eq!(scroll_area.target_scroll_y(), 400.0, "Should clamp to max");

    // Scroll to negative
    scroll_area.scroll_to_y(-50.0);
    assert_eq!(scroll_area.target_scroll_y(), 0.0, "Should clamp to 0");
}

#[test]
fn test_scroll_area_scroll_to_y_idempotent() {
    let dummy = NodeId(9999);
    let mut scroll_area = ScrollArea::new(dummy);

    // RFC-HAL-131A: ScrollArea owns ScrollState, use set_viewport_size/set_content_size
    scroll_area.set_viewport_size(Size::new(300.0, 100.0));
    scroll_area.set_content_size(Size::new(300.0, 500.0));

    // Set to 200
    scroll_area.scroll_to_y(200.0);
    let first = scroll_area.target_scroll_y();

    // Set to same value
    scroll_area.scroll_to_y(200.0);
    let second = scroll_area.target_scroll_y();

    assert_eq!(first, second, "Setting same value should be idempotent");
}
