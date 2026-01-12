// RFC-HAL-114 Stage 8: ScrollArea ↔ List Integration Tests
//
// Tests for the scroll intent pipeline:
// - List produces ScrollIntent on focus change
// - ScrollArea::resolve_reveal_rect computes correct scroll offset
// - Integration test simulating the App's resolution phase
//
// This validates the intent-driven scroll architecture.

use halcyon::core::event::{KeyCode, KeyEvent, Modifiers, ScrollAlign, ScrollIntent};
use halcyon::core::math::{RectF, Size};
use halcyon::core::widget_tree::NodeId;
use halcyon::widgets::list::List;
use halcyon::widgets::list_state::SelectionMode;
use halcyon::widgets::scroll_area::ScrollArea;

// ============================================================================
// Test Helpers
// ============================================================================

/// Simulates the intent resolution pattern the App implements.
///
/// In the real app:
/// 1. List stores pending_scroll_intent on focus change
/// 2. App takes the intent in post-layout phase
/// 3. App gets item_bounds from List
/// 4. App calls ScrollArea::resolve_reveal_rect with the bounds
struct ListScrollAreaBinding {
    list: List,
    scroll_area: ScrollArea,
    item_height: f32,
    viewport_height: f32,
}

impl ListScrollAreaBinding {
    fn new(item_count: usize, item_height: f32, viewport_height: f32) -> Self {
        // Create ScrollArea
        let dummy_content = NodeId(9999);
        let mut scroll_area = ScrollArea::new(dummy_content);
        scroll_area.set_viewport_size(Size::new(300.0, viewport_height));
        scroll_area.set_content_size(Size::new(300.0, item_count as f32 * item_height));

        // Create List
        let mut list = List::new(SelectionMode::Single);
        list.set_item_count_for_test(item_count);
        list.set_item_height_for_test(item_height);
        list.set_viewport_height(viewport_height);
        list.set_visible_range(0..Self::items_visible(viewport_height, item_height));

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

    /// Simulate the App's post-layout intent resolution.
    fn resolve_pending_intent(&mut self) {
        if let Some(intent) = self.list.take_pending_scroll_intent() {
            match intent {
                ScrollIntent::RevealIndex {
                    logical_index,
                    align,
                } => {
                    if let Some(rect) = self.list.item_bounds(logical_index) {
                        self.scroll_area.resolve_reveal_rect(rect, align);
                    }
                }
                ScrollIntent::RevealRect { rect, align } => {
                    self.scroll_area.resolve_reveal_rect(rect, align);
                }
            }
        }
    }

    /// Simulate what a parent widget does after scroll offset changes.
    fn sync_visible_range(&mut self) {
        let scroll_y = self.scroll_area.target_scroll_y();
        let first_visible = (scroll_y / self.item_height).floor() as usize;
        let visible_count = Self::items_visible(self.viewport_height, self.item_height);
        self.list
            .set_visible_range(first_visible..first_visible + visible_count);
    }

    fn click_item(&mut self, index: usize) {
        self.list.handle_item_click(index, Default::default());
        self.resolve_pending_intent();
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
        self.resolve_pending_intent();
    }

    /// Navigate to an item via keyboard (triggers scroll on focus change).
    ///
    /// INV-CLICK-NO-FOCUS-REPOSITION: Pointer clicks do NOT trigger scroll.
    /// Only keyboard navigation triggers scroll, so tests must use this method.
    fn focus_to_via_keyboard(&mut self, target_index: usize) {
        // First, ensure we have focus on something (start at 0)
        if self.list.focused_index().is_none() {
            self.key_down(KeyCode::Down); // Focus first item
            self.sync_visible_range();
        }

        while let Some(current) = self.list.focused_index() {
            if current == target_index {
                break;
            }
            if current < target_index {
                self.key_down(KeyCode::Down);
            } else {
                self.key_down(KeyCode::Up);
            }
            self.sync_visible_range();
        }
    }

    fn scroll_y(&self) -> f32 {
        self.scroll_area.target_scroll_y()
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
    // 100 items, 24px each, 100px viewport -> ~4 items visible
    let mut binding = ListScrollAreaBinding::new(100, 24.0, 100.0);

    assert_eq!(binding.scroll_y(), 0.0, "Initial scroll should be 0");
    assert_eq!(binding.visible_range(), 0..5);

    // INV-CLICK-NO-FOCUS-REPOSITION: Pointer clicks do NOT trigger scroll.
    // Use keyboard navigation to reach item 10 (outside visible range 0..5).
    binding.focus_to_via_keyboard(10);

    // Verify scroll offset changed
    // Item 10: top=240, bottom=264. Viewport=100. Nearest aligns bottom.
    // Expected: 264 - 100 = 164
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

    // INV-CLICK-NO-FOCUS-REPOSITION: Pointer clicks do NOT trigger scroll.
    // Scroll down first by navigating to item 20 via keyboard.
    binding.focus_to_via_keyboard(20);

    // Now navigate up to item 5 (above current visible range)
    binding.focus_to_via_keyboard(5);

    // Item 5: top=120. Nearest aligns top.
    // Expected: 120
    assert_eq!(binding.scroll_y(), 120.0);
    assert_eq!(binding.focused_index(), Some(5));
}

#[test]
fn test_focus_inside_viewport_no_scroll() {
    let mut binding = ListScrollAreaBinding::new(100, 24.0, 100.0);

    let initial_scroll = binding.scroll_y();

    // Click item 2 (inside visible range 0..5)
    binding.click_item(2);

    // Scroll should not change (Nearest alignment returns early if visible)
    assert_eq!(binding.scroll_y(), initial_scroll);
    assert_eq!(binding.focused_index(), Some(2));
}

// ============================================================================
// Integration Test: Scroll Offset → Visible Range Updates
// ============================================================================

#[test]
fn test_scroll_offset_updates_visible_range() {
    let mut binding = ListScrollAreaBinding::new(100, 24.0, 100.0);

    // INV-CLICK-NO-FOCUS-REPOSITION: Pointer clicks do NOT trigger scroll.
    // Focus outside viewport via keyboard triggers scroll.
    binding.focus_to_via_keyboard(20);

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

    // Item 5: top=120, bottom=144. Current scroll after item 4 should be ~0-ish
    // After navigating to item 5: Nearest should scroll to reveal bottom
    // Expected: 144 - 100 = 44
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
    // The key invariant: intent only fires on focus CHANGE.
    // If we resolve the intent, it doesn't fire again.
    let mut binding = ListScrollAreaBinding::new(100, 24.0, 100.0);

    // INV-CLICK-NO-FOCUS-REPOSITION: Pointer clicks do NOT trigger scroll.
    // Focus on item 10 (outside viewport) via keyboard.
    binding.focus_to_via_keyboard(10);

    // Verify item 10 is now visible
    assert!(binding.visible_range().contains(&10));

    // Navigate to same item again (no-op) - no focus change = no new intent
    binding.focus_to_via_keyboard(10);
    assert!(
        binding.list.take_pending_scroll_intent().is_none(),
        "No new intent when focus unchanged"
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

    // Item 99: top=2376, bottom=2400. Nearest aligns bottom.
    // Expected: 2400 - 100 = 2300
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

    // INV-CLICK-NO-FOCUS-REPOSITION: Pointer clicks do NOT trigger scroll.
    // First scroll down via keyboard navigation.
    binding.focus_to_via_keyboard(50);

    assert!(binding.scroll_y() > 0.0, "Should have scrolled");

    // Press Home to jump to first item
    binding.key_down(KeyCode::Home);

    // Item 0: top=0. Nearest aligns top.
    // Expected: 0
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

// ============================================================================
// resolve_reveal_rect Tests
// ============================================================================

#[test]
fn test_resolve_reveal_rect_nearest_below_viewport() {
    let dummy = NodeId(9999);
    let mut scroll_area = ScrollArea::new(dummy);

    scroll_area.set_viewport_size(Size::new(300.0, 100.0));
    scroll_area.set_content_size(Size::new(300.0, 500.0));

    // Item below viewport: y=200, height=30
    let rect = RectF::new(0.0, 200.0, 300.0, 30.0);
    scroll_area.resolve_reveal_rect(rect, ScrollAlign::Nearest);

    // Expected: bottom-align -> 200 + 30 - 100 = 130
    assert_eq!(scroll_area.target_scroll_y(), 130.0);
}

#[test]
fn test_resolve_reveal_rect_nearest_above_viewport() {
    let dummy = NodeId(9999);
    let mut scroll_area = ScrollArea::new(dummy);

    scroll_area.set_viewport_size(Size::new(300.0, 100.0));
    scroll_area.set_content_size(Size::new(300.0, 500.0));

    // Scroll down first
    scroll_area.scroll_to_y(200.0);

    // Item above viewport: y=50, height=30
    let rect = RectF::new(0.0, 50.0, 300.0, 30.0);
    scroll_area.resolve_reveal_rect(rect, ScrollAlign::Nearest);

    // Expected: top-align -> 50
    assert_eq!(scroll_area.target_scroll_y(), 50.0);
}

#[test]
fn test_resolve_reveal_rect_nearest_already_visible() {
    let dummy = NodeId(9999);
    let mut scroll_area = ScrollArea::new(dummy);

    scroll_area.set_viewport_size(Size::new(300.0, 100.0));
    scroll_area.set_content_size(Size::new(300.0, 500.0));

    // Scroll to 50
    scroll_area.scroll_to_y(50.0);

    // Item inside viewport: y=60, height=30 (60-90 is within 50-150)
    let rect = RectF::new(0.0, 60.0, 300.0, 30.0);
    scroll_area.resolve_reveal_rect(rect, ScrollAlign::Nearest);

    // Should not change
    assert_eq!(scroll_area.target_scroll_y(), 50.0);
}

#[test]
fn test_resolve_reveal_rect_start_alignment() {
    let dummy = NodeId(9999);
    let mut scroll_area = ScrollArea::new(dummy);

    scroll_area.set_viewport_size(Size::new(300.0, 100.0));
    scroll_area.set_content_size(Size::new(300.0, 500.0));

    let rect = RectF::new(0.0, 200.0, 300.0, 30.0);
    scroll_area.resolve_reveal_rect(rect, ScrollAlign::Start);

    // Expected: rect.y = 200
    assert_eq!(scroll_area.target_scroll_y(), 200.0);
}

#[test]
fn test_resolve_reveal_rect_end_alignment() {
    let dummy = NodeId(9999);
    let mut scroll_area = ScrollArea::new(dummy);

    scroll_area.set_viewport_size(Size::new(300.0, 100.0));
    scroll_area.set_content_size(Size::new(300.0, 500.0));

    let rect = RectF::new(0.0, 200.0, 300.0, 30.0);
    scroll_area.resolve_reveal_rect(rect, ScrollAlign::End);

    // Expected: rect.y + rect.height - viewport_height = 200 + 30 - 100 = 130
    assert_eq!(scroll_area.target_scroll_y(), 130.0);
}

#[test]
fn test_resolve_reveal_rect_center_alignment() {
    let dummy = NodeId(9999);
    let mut scroll_area = ScrollArea::new(dummy);

    scroll_area.set_viewport_size(Size::new(300.0, 100.0));
    scroll_area.set_content_size(Size::new(300.0, 500.0));

    let rect = RectF::new(0.0, 200.0, 300.0, 30.0);
    scroll_area.resolve_reveal_rect(rect, ScrollAlign::Center);

    // Expected: rect.y + (rect.height - viewport_height) / 2 = 200 + (30 - 100) / 2 = 200 - 35 = 165
    assert_eq!(scroll_area.target_scroll_y(), 165.0);
}

#[test]
fn test_resolve_reveal_rect_clamps_to_valid_range() {
    let dummy = NodeId(9999);
    let mut scroll_area = ScrollArea::new(dummy);

    scroll_area.set_viewport_size(Size::new(300.0, 100.0));
    scroll_area.set_content_size(Size::new(300.0, 500.0)); // max_scroll = 400

    // Item that would require scrolling past content
    let rect = RectF::new(0.0, 480.0, 300.0, 30.0);
    scroll_area.resolve_reveal_rect(rect, ScrollAlign::Start);

    // Expected: clamped to max_scroll = 400
    assert_eq!(scroll_area.target_scroll_y(), 400.0);
}
