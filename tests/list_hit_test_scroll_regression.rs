// RFC-HAL-135: Scroll + Click Hit-Testing Regression Tests
//
// These tests lock the behavior fixed in the hit-testing coordinate space fix.
// The bug was mixing screen-space pointer coordinates with content-space rects
// when hit-testing inside scroll containers.
//
// ============================================================================
// INVARIANTS (binding)
// ============================================================================
//
// INV-HITTEST-SCROLL-1: A pointer hit inside the visible viewport must resolve
// to the same logical item regardless of scroll offset transformation.
//
// INV-HITTEST-CONTENT-SPACE-1: Hit-testing inside scroll containers must use
// content-space coordinates (pointer + scroll_offset) for containment checks.
//
// INV-HITTEST-PROJECTION-1: The hit path must include the list container
// and resolve to the correct item slot based on content-space Y position.
//
// ============================================================================

use halcyon::core::event::Modifiers;
use halcyon::widgets::list::List;
use halcyon::widgets::list_state::SelectionMode;

// ============================================================================
// Test 1: Scroll + Click Hit-Testing Regression
// ============================================================================

/// INV-HITTEST-SCROLL-1: Pointer hit resolves to correct logical item after scroll.
///
/// Scenario:
/// 1. Create a minimal tree: List with viewport=100, item_height=20, item_count=20
/// 2. Apply scroll_offset.y = 200 (10 items scrolled past)
/// 3. Hit-test a screen Y that visually corresponds to an item in view
/// 4. Assert: resolved index matches expected logical index
///
/// This test ensures the coordinate space bug cannot return.
#[test]
fn test_scroll_hit_test_resolves_correct_logical_item() {
    // Setup: Fixed-height list with known geometry
    let mut list = List::new(SelectionMode::Single);
    let item_count = 20;
    let item_height = 20.0;
    let viewport_height = 100.0; // 5 items visible at a time

    list.set_item_count_for_test(item_count);
    list.set_item_height_for_test(item_height);
    list.set_viewport_height(viewport_height);
    // Set bounds for hit-testing (normally set by layout)
    list.test_set_bounds(400.0, viewport_height);

    // Apply scroll: scroll_y = 200 means items 0-9 are scrolled past
    // Visible range should now be 10..15
    let scroll_y = 200.0;
    list.update_visible_range_from_scroll(scroll_y);

    // Verify visible range after scroll
    let visible = list.visible_range();
    assert_eq!(
        visible.start, 10,
        "After scroll_y=200, visible should start at item 10"
    );

    // Now test test_hit_test_item at various screen-space Y positions
    // Screen Y=0 should hit item 10 (first visible after scroll)
    // Screen Y=20 should hit item 11
    // Screen Y=40 should hit item 12
    // etc.

    // test_hit_test_item takes list-local Y, which is screen-space
    // It should internally add scroll_y to convert to content space

    // Test: Screen Y = 10 (middle of first visible item)
    // Content Y = 10 + 200 = 210
    // Expected item = floor(210 / 20) = 10
    let hit_index = list.test_hit_test_item(10.0);
    assert_eq!(
        hit_index,
        Some(10),
        "INV-HITTEST-SCROLL-1: Screen Y=10 with scroll_y=200 should hit item 10, got {:?}",
        hit_index
    );

    // Test: Screen Y = 50 (middle of third visible item)
    // Content Y = 50 + 200 = 250
    // Expected item = floor(250 / 20) = 12
    let hit_index = list.test_hit_test_item(50.0);
    assert_eq!(
        hit_index,
        Some(12),
        "INV-HITTEST-SCROLL-1: Screen Y=50 with scroll_y=200 should hit item 12, got {:?}",
        hit_index
    );

    // Test: Screen Y = 90 (near bottom of viewport)
    // Content Y = 90 + 200 = 290
    // Expected item = floor(290 / 20) = 14
    let hit_index = list.test_hit_test_item(90.0);
    assert_eq!(
        hit_index,
        Some(14),
        "INV-HITTEST-SCROLL-1: Screen Y=90 with scroll_y=200 should hit item 14, got {:?}",
        hit_index
    );
}

/// INV-HITTEST-SCROLL-1: Hit-test consistency across different scroll positions.
///
/// Scenario:
/// 1. Create list and click item at index 15
/// 2. Scroll to different positions where item 15 is visible
/// 3. Verify hit_test_item returns 15 at the correct screen-space Y
///
/// This proves the same logical item is hit regardless of scroll offset.
#[test]
fn test_hit_test_same_item_at_different_scroll_offsets() {
    let mut list = List::new(SelectionMode::Single);
    let item_count = 50;
    let item_height = 32.0;
    let viewport_height = 160.0; // 5 items visible

    list.set_item_count_for_test(item_count);
    list.set_item_height_for_test(item_height);
    list.set_viewport_height(viewport_height);
    list.test_set_bounds(400.0, viewport_height);

    // Target: item 15
    // Content-space Y of item 15 = 15 * 32 = 480 to 512

    // Scroll position 1: scroll_y = 400 (item 15 is 2nd visible item)
    // Screen Y for item 15 = 480 - 400 = 80
    list.update_visible_range_from_scroll(400.0);
    let hit = list.test_hit_test_item(80.0);
    assert_eq!(
        hit,
        Some(15),
        "Item 15 should be hit at screen Y=80 when scroll_y=400"
    );

    // Scroll position 2: scroll_y = 448 (item 15 is 1st visible item)
    // Screen Y for item 15 = 480 - 448 = 32
    list.update_visible_range_from_scroll(448.0);
    let hit = list.test_hit_test_item(32.0);
    assert_eq!(
        hit,
        Some(15),
        "Item 15 should be hit at screen Y=32 when scroll_y=448"
    );

    // Scroll position 3: scroll_y = 352 (item 15 is 4th visible item)
    // Screen Y for item 15 = 480 - 352 = 128
    list.update_visible_range_from_scroll(352.0);
    let hit = list.test_hit_test_item(128.0);
    assert_eq!(
        hit,
        Some(15),
        "Item 15 should be hit at screen Y=128 when scroll_y=352"
    );
}

/// INV-HITTEST-PROJECTION-1: Hit outside visible items returns None.
///
/// Scenario:
/// 1. Scroll to middle of list
/// 2. Hit-test at screen Y beyond viewport
/// 3. Assert returns None (not a garbage index)
#[test]
fn test_hit_test_outside_viewport_returns_none() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(24.0);
    list.set_viewport_height(240.0); // 10 items visible
    list.test_set_bounds(400.0, 240.0);

    // Scroll to item 50
    list.update_visible_range_from_scroll(50.0 * 24.0);

    // Hit at screen Y = -10 (above viewport)
    let hit = list.test_hit_test_item(-10.0);
    assert!(hit.is_none(), "Hit above viewport should return None");

    // Hit at screen Y = 250 (beyond viewport height 240)
    // This should return None because local_y >= bounds.height
    let hit = list.test_hit_test_item(250.0);
    assert!(
        hit.is_none(),
        "Hit beyond viewport height should return None"
    );

    // Hit at valid position within viewport (screen Y = 100)
    // Content Y = 100 + 1200 = 1300, Item = floor(1300/24) = 54
    let hit = list.test_hit_test_item(100.0);
    assert_eq!(
        hit,
        Some(54),
        "Hit within viewport should return correct item"
    );
}

// ============================================================================
// Additional Regression: Click Selection After Scroll
// ============================================================================

/// Regression test: Click selection after scroll sets correct logical index.
///
/// This was the original bug: after scrolling, clicking on a visible item
/// would sometimes select the wrong logical index due to coordinate space mixing.
#[test]
fn test_click_selection_after_scroll_sets_correct_index() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(25.0);
    list.set_viewport_height(125.0); // 5 items visible
    list.test_set_bounds(400.0, 125.0);

    // Scroll to item 40
    list.update_visible_range_from_scroll(1000.0);
    let visible = list.visible_range();
    assert_eq!(visible.start, 40);

    // Simulate click at screen Y = 50 (middle of 3rd visible item)
    // Content Y = 50 + 1000 = 1050
    // Expected item = floor(1050 / 25) = 42
    let hit_index = list.test_hit_test_item(50.0);
    assert_eq!(hit_index, Some(42));

    // Actual click should select the correct item
    list.handle_item_click(42, Modifiers::default());
    assert_eq!(
        list.focused_index(),
        Some(42),
        "Click after scroll should select correct logical item"
    );
}
