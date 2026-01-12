// RFC-HAL-114 Stage 6: Focus Auto-Reveal Tests
//
// Tests for `desired_scroll_for_focus()` - pure computation of scroll intent.
// No side effects, no scrolling, no state mutation.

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
// No Focus → None
// ============================================================================

#[test]
fn test_no_focus_returns_none() {
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(0..5);

    // No focus set
    assert!(list.desired_scroll_for_focus().is_none());
}

// ============================================================================
// Focus Already Visible → None
// ============================================================================

#[test]
fn test_focus_visible_at_start_returns_none() {
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(10..15);

    // Focus at start of visible range
    list.handle_item_click(10, Default::default());
    assert!(list.desired_scroll_for_focus().is_none());
}

#[test]
fn test_focus_visible_at_middle_returns_none() {
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(10..15);

    // Focus in middle of visible range
    list.handle_item_click(12, Default::default());
    assert!(list.desired_scroll_for_focus().is_none());
}

#[test]
fn test_focus_visible_at_end_minus_one_returns_none() {
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(10..15);

    // Focus at last visible item (index 14, since range is 10..15)
    list.handle_item_click(14, Default::default());
    assert!(list.desired_scroll_for_focus().is_none());
}

// ============================================================================
// Focus Above Viewport
// ============================================================================

#[test]
fn test_focus_above_viewport_top_aligns() {
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(10..15);

    // Focus on item 5 (above visible range 10..15)
    list.handle_item_click(5, Default::default());

    // Expected: scroll_y = 5 * 24 = 120
    let scroll = list.desired_scroll_for_focus();
    assert_eq!(scroll, Some(120.0));
}

#[test]
fn test_focus_just_above_viewport() {
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(10..15);

    // Focus on item 9 (just above visible range)
    list.handle_item_click(9, Default::default());

    // Expected: scroll_y = 9 * 24 = 216
    let scroll = list.desired_scroll_for_focus();
    assert_eq!(scroll, Some(216.0));
}

#[test]
fn test_focus_at_first_item_above() {
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(10..15);

    // Focus on item 0
    list.handle_item_click(0, Default::default());

    // Expected: scroll_y = 0 * 24 = 0
    let scroll = list.desired_scroll_for_focus();
    assert_eq!(scroll, Some(0.0));
}

// ============================================================================
// Focus Below Viewport
// ============================================================================

#[test]
fn test_focus_below_viewport_bottom_aligns() {
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(10..15);

    // Focus on item 20 (below visible range)
    list.handle_item_click(20, Default::default());

    // Expected: scroll_y = (20 + 1) * 24 - 100 = 21 * 24 - 100 = 504 - 100 = 404
    let scroll = list.desired_scroll_for_focus();
    assert_eq!(scroll, Some(404.0));
}

#[test]
fn test_focus_just_below_viewport() {
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(10..15);

    // Focus on item 15 (just below visible range, since range is 10..15)
    list.handle_item_click(15, Default::default());

    // Expected: scroll_y = (15 + 1) * 24 - 100 = 16 * 24 - 100 = 384 - 100 = 284
    let scroll = list.desired_scroll_for_focus();
    assert_eq!(scroll, Some(284.0));
}

#[test]
fn test_focus_at_last_item_below() {
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(10..15);

    // Focus on last item (index 99)
    list.handle_item_click(99, Default::default());

    // Expected: scroll_y = (99 + 1) * 24 - 100 = 100 * 24 - 100 = 2400 - 100 = 2300
    let scroll = list.desired_scroll_for_focus();
    assert_eq!(scroll, Some(2300.0));
}

// ============================================================================
// Edge Cases: Exact Boundaries
// ============================================================================

#[test]
fn test_focus_at_exact_visible_start() {
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(5..10);

    // Focus on item 5 (exact start of visible range)
    list.handle_item_click(5, Default::default());
    assert!(list.desired_scroll_for_focus().is_none());
}

#[test]
fn test_focus_at_exact_visible_end_minus_one() {
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(5..10);

    // Focus on item 9 (end - 1, last item in range 5..10)
    list.handle_item_click(9, Default::default());
    assert!(list.desired_scroll_for_focus().is_none());
}

#[test]
fn test_focus_at_exact_visible_end_is_outside() {
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(5..10);

    // Focus on item 10 (equals end, so outside visible range)
    list.handle_item_click(10, Default::default());
    assert!(list.desired_scroll_for_focus().is_some());
}

// ============================================================================
// Invalid Configuration → None
// ============================================================================

#[test]
fn test_zero_item_height_returns_none() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(0.0); // Invalid
    list.set_viewport_height(100.0);
    list.set_visible_range(10..15);

    // Focus outside visible range
    list.handle_item_click(5, Default::default());
    assert!(list.desired_scroll_for_focus().is_none());
}

#[test]
fn test_zero_viewport_height_returns_none() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(24.0);
    list.set_viewport_height(0.0); // Invalid
    list.set_visible_range(10..15);

    // Focus outside visible range
    list.handle_item_click(5, Default::default());
    assert!(list.desired_scroll_for_focus().is_none());
}

#[test]
fn test_negative_item_height_returns_none() {
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(100);
    list.set_item_height_for_test(-24.0); // Invalid
    list.set_viewport_height(100.0);
    list.set_visible_range(10..15);

    list.handle_item_click(5, Default::default());
    assert!(list.desired_scroll_for_focus().is_none());
}

// ============================================================================
// Focused Index Bounds Clamping
// ============================================================================

#[test]
fn test_focused_index_exceeds_item_count_clamps_correctly() {
    // INV: focused_index is clamped to min(focused_index, item_count - 1).
    // This ensures out-of-bounds focus doesn't cause invalid scroll offsets.
    let mut list = List::new(SelectionMode::Single);
    list.set_item_count_for_test(10); // Items 0..9
    list.set_item_height_for_test(24.0);
    list.set_viewport_height(100.0);
    list.set_visible_range(0..5);

    // Manually set focused_index to 50 (way beyond item_count=10)
    // We use handle_item_click which clamps, but the reducer allows setting any index.
    // Use click on valid index then test what happens with visible_range excluding it.
    list.handle_item_click(9, Default::default()); // Focus last valid item
    assert_eq!(list.focused_index(), Some(9));

    // visible_range 0..5 doesn't include 9, so scroll intent should be computed
    // scroll_y = (9 + 1) * 24 - 100 = 240 - 100 = 140
    assert_eq!(list.desired_scroll_for_focus(), Some(140.0));

    // Now simulate a case where focused_index > item_count by reducing item_count
    // after focus was set (edge case in dynamic lists)
    list.set_item_count_for_test(5); // Now items 0..4, but focus is still 9
    list.set_visible_range(0..5);

    // Focus 9 should clamp to 4 (item_count - 1 = 5 - 1 = 4)
    // Item 4 is in visible_range 0..5, so should return None
    assert!(list.desired_scroll_for_focus().is_none());
}

// ============================================================================
// Clamp to ≥ 0
// ============================================================================

#[test]
fn test_scroll_clamped_to_zero() {
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(10..15);

    // Focus on item 0 (already computes to 0, but verifies no negative)
    list.handle_item_click(0, Default::default());
    let scroll = list.desired_scroll_for_focus();
    assert_eq!(scroll, Some(0.0));
}

// ============================================================================
// Different Item Heights
// ============================================================================

#[test]
fn test_large_item_height() {
    let mut list = create_list_with_viewport(20, 100.0, 300.0);
    list.set_visible_range(5..8); // Visible: items 5, 6, 7

    // Focus on item 10 (below visible)
    list.handle_item_click(10, Default::default());

    // Expected: scroll_y = (10 + 1) * 100 - 300 = 1100 - 300 = 800
    let scroll = list.desired_scroll_for_focus();
    assert_eq!(scroll, Some(800.0));
}

#[test]
fn test_small_item_height() {
    let mut list = create_list_with_viewport(1000, 10.0, 100.0);
    list.set_visible_range(100..111); // 11 items visible (10 full + 1 partial)

    // Focus on item 50 (above visible)
    list.handle_item_click(50, Default::default());

    // Expected: scroll_y = 50 * 10 = 500
    let scroll = list.desired_scroll_for_focus();
    assert_eq!(scroll, Some(500.0));
}

// ============================================================================
// Single Item Viewport
// ============================================================================

#[test]
fn test_viewport_fits_one_item() {
    let mut list = create_list_with_viewport(100, 50.0, 50.0);
    list.set_visible_range(10..11); // Only item 10 visible

    // Focus on item 10 (visible)
    list.handle_item_click(10, Default::default());
    assert!(list.desired_scroll_for_focus().is_none());

    // Focus on item 11 (below)
    list.handle_item_click(11, Default::default());
    // scroll_y = (11 + 1) * 50 - 50 = 600 - 50 = 550
    assert_eq!(list.desired_scroll_for_focus(), Some(550.0));

    // Focus on item 9 (above)
    list.handle_item_click(9, Default::default());
    // scroll_y = 9 * 50 = 450
    assert_eq!(list.desired_scroll_for_focus(), Some(450.0));
}

// ============================================================================
// Empty Visible Range
// ============================================================================

#[test]
fn test_empty_visible_range_focus_always_outside() {
    // INV: Empty visible_range is treated as off-screen (above viewport).
    // Focus is never "visible" in an empty range, so scroll intent is computed.
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(0..0); // Empty range

    // Focus on item 0
    list.handle_item_click(0, Default::default());

    // Empty range → treated as above viewport → top-align: scroll_y = 0 * 24 = 0
    let scroll = list.desired_scroll_for_focus();
    assert_eq!(scroll, Some(0.0));
}

// ============================================================================
// Verify No State Mutation
// ============================================================================

#[test]
fn test_desired_scroll_is_pure() {
    let mut list = create_list_with_viewport(100, 24.0, 100.0);
    list.set_visible_range(10..15);
    list.handle_item_click(5, Default::default());

    // Capture state before
    let visible_range_before = list.visible_range();
    let focused_before = list.focused_index();

    // Call desired_scroll multiple times
    let _ = list.desired_scroll_for_focus();
    let _ = list.desired_scroll_for_focus();
    let _ = list.desired_scroll_for_focus();

    // State should be unchanged
    assert_eq!(list.visible_range(), visible_range_before);
    assert_eq!(list.focused_index(), focused_before);
}
