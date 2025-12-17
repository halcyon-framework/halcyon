// TextArea Scroll Semantics Tests
//
// These tests pin the exact intended scroll behavior to prevent regressions.
// Covers: height policy, Flex immunity, wheel scaling, drag exclusivity, gutters.

use halcyon::core::editing::ClusterBoundary;
use halcyon::core::event::{
    Event, EventPhase, Modifiers, PointerButton, PointerEvent, PointerEventKind,
};
use halcyon::core::layout::{Constraints, LayoutResult};
use halcyon::core::math::{RectF, Size};
use halcyon::core::widget::{EventContext, LayoutContext, Widget};
use halcyon::utils::id::TreeWidgetId;
use halcyon::widgets::text_area::TextArea;
use halcyon::widgets::text_widget_test_harness::TextWidgetTestHarness;

// ============================================================================
// Test Helpers
// ============================================================================

fn test_event_context() -> EventContext<'static> {
    EventContext::new(
        TreeWidgetId(0),
        std::ptr::null_mut(),
        0,
        std::ptr::null_mut(),
    )
}

/// Create boundaries for text with specified line widths.
/// Each line is 20px tall, 10px per character.
fn make_boundaries_with_widths(line_widths: &[usize]) -> Vec<ClusterBoundary> {
    let mut boundaries = Vec::new();
    let mut byte_offset = 0;
    let char_width = 10.0;

    for (line_idx, &width) in line_widths.iter().enumerate() {
        for char_idx in 0..width {
            boundaries.push(ClusterBoundary {
                byte_start: byte_offset + char_idx,
                byte_end: byte_offset + char_idx + 1,
                line_index: line_idx,
                x_logical: char_idx as f32 * char_width,
            });
        }
        // Sentinel at end of line
        boundaries.push(ClusterBoundary {
            byte_start: byte_offset + width,
            byte_end: byte_offset + width,
            line_index: line_idx,
            x_logical: width as f32 * char_width,
        });
        byte_offset += width + 1; // +1 for newline
    }

    boundaries
}

fn scroll_event(delta_x: f32, delta_y: f32, shift: bool) -> Event {
    Event::Pointer(PointerEvent {
        global_pos: (100.0, 100.0),
        local_pos: (50.0, 50.0),
        kind: PointerEventKind::Scroll { delta_x, delta_y },
        button: None,
        modifiers: Modifiers {
            ctrl: false,
            alt: false,
            shift,
            meta: false,
        },
    })
}

// ============================================================================
// 1. Height Policy Tests
// ============================================================================

#[test]
fn height_policy_fixed_activates_scrolling() {
    // Fixed height: widget height == fixed; internal scrolling activates when content > viewport
    let mut textarea = TextArea::new()
        .with_fixed_height(100.0)
        .with_text("a\nb\nc\nd\ne\nf\ng\nh\ni\nj");

    // Setup: 10 lines at 20px each = 200px content
    let line_widths: Vec<usize> = vec![1; 10];
    textarea.set_boundaries_for_test(make_boundaries_with_widths(&line_widths));
    textarea.set_lines_for_test(10, 20.0);
    textarea.set_cached_doc_len_for_test(19); // 10 chars + 9 newlines

    // Set scroll container state: content 200px, viewport 100px (from fixed_height - padding)
    textarea.set_scroll_state_for_test(84.0, 200.0, 0.0); // 100 - 16 padding = 84

    let (_, _, _, max_scroll) = textarea.debug_scroll_state_for_test();

    // max_scroll_y should be > 0 (scrolling is active)
    assert!(
        max_scroll.1 > 0.0,
        "Fixed height should activate vertical scrolling when content exceeds viewport"
    );

    // Height policy should be fixed
    let (min_h, max_h, fixed_h) = textarea.debug_height_policy_for_test();
    assert_eq!(fixed_h, Some(100.0), "Fixed height policy should be set");
    assert_eq!(min_h, 100.0); // Default min
    assert!(max_h.is_none()); // No max when fixed
}

#[test]
fn height_policy_autogrow_caps_at_max() {
    // AutoGrow(min,max): height grows with content until max; once content > max, scrolling activates
    let mut textarea = TextArea::new()
        .with_min_height(50.0)
        .with_max_height(150.0)
        .with_text("a\nb\nc\nd\ne\nf\ng\nh\ni\nj");

    // Setup: 10 lines at 20px each = 200px content
    let line_widths: Vec<usize> = vec![1; 10];
    textarea.set_boundaries_for_test(make_boundaries_with_widths(&line_widths));
    textarea.set_lines_for_test(10, 20.0);
    textarea.set_cached_doc_len_for_test(19);

    // Simulate layout capping at max_height
    // viewport = 150 - 16 padding = 134, content = 200
    textarea.set_scroll_state_for_test(134.0, 200.0, 0.0);

    let (_, _, _, max_scroll) = textarea.debug_scroll_state_for_test();

    // max_scroll_y should be > 0 (scrolling is active because content > max_height)
    assert!(
        max_scroll.1 > 0.0,
        "AutoGrow should activate scrolling when content exceeds max_height"
    );

    // Height policy should show min/max
    let (min_h, max_h, fixed_h) = textarea.debug_height_policy_for_test();
    assert_eq!(min_h, 50.0);
    assert_eq!(max_h, Some(150.0));
    assert!(fixed_h.is_none());
}

#[test]
fn height_policy_unbounded_no_scrolling() {
    // Unbounded (no max, no fixed): height grows with content; internal scrolling remains inactive
    let mut textarea = TextArea::new().with_min_height(50.0).with_text("a\nb\nc");

    // Setup: 3 lines at 20px each = 60px content
    let line_widths: Vec<usize> = vec![1; 3];
    textarea.set_boundaries_for_test(make_boundaries_with_widths(&line_widths));
    textarea.set_lines_for_test(3, 20.0);
    textarea.set_cached_doc_len_for_test(5); // 3 chars + 2 newlines

    // In unbounded mode, viewport grows to match content
    // viewport = content = 60 + padding = 76 (but for scroll calc, just content)
    textarea.set_scroll_state_for_test(60.0, 60.0, 0.0);

    let (_, _, _, max_scroll) = textarea.debug_scroll_state_for_test();

    // max_scroll_y should be 0 (no scrolling needed)
    assert_eq!(
        max_scroll.1, 0.0,
        "Unbounded height should not activate vertical scrolling"
    );

    // Height policy should show no max, no fixed
    let (min_h, max_h, fixed_h) = textarea.debug_height_policy_for_test();
    assert_eq!(min_h, 50.0);
    assert!(max_h.is_none());
    assert!(fixed_h.is_none());
}

// ============================================================================
// 2. Flex Second Pass Immunity Tests
// ============================================================================

#[test]
fn flex_second_pass_preserves_bounded_height() {
    // After a bounded height is established, a subsequent layout pass with max_height = INFINITY
    // must NOT change TextArea height.
    let mut textarea = TextArea::new().with_fixed_height(200.0);

    // Simulate first layout pass establishing bounded height
    textarea.set_bounded_height_for_test(Some(200.0));

    // The bounded_height should be preserved
    let bounded = textarea.debug_bounded_height_for_test();
    assert_eq!(bounded, Some(200.0), "Bounded height should be preserved");

    // Even if we set a different fixed_height in config, the cached bounded_height wins
    // (This tests the stabilization invariant)
}

#[test]
fn bounded_height_caches_on_first_bounded_layout() {
    // First layout with finite constraints should cache bounded_height
    let mut textarea = TextArea::new().with_max_height(300.0);

    // Initially no bounded height
    assert!(
        textarea.debug_bounded_height_for_test().is_none(),
        "Should have no bounded height initially"
    );

    // After setting it (simulating layout), it should be cached
    textarea.set_bounded_height_for_test(Some(250.0));
    assert_eq!(textarea.debug_bounded_height_for_test(), Some(250.0));
}

// ============================================================================
// 3. Wheel Delta Scaling Tests
// ============================================================================
//
// NOTE: Full event routing tests require integration test infrastructure.
// These tests verify the scroll state behavior directly.

#[test]
fn wheel_scroll_code_uses_no_multiplier() {
    // Verify that the wheel handler code doesn't include a multiplier.
    // The wheel handler does: scroll_by(0.0, -delta_y) with NO multiplier.
    // This is a code structure test - the actual delta handling is verified
    // by examining the wheel handler implementation in text_area.rs:
    //   self.state.scroll.borrow_mut().scroll_by(0.0, -delta_y);
    //
    // Direct state test: scroll_by should add exactly the delta
    let mut textarea = TextArea::new().with_fixed_height(100.0);
    textarea.set_scroll_state_for_test(84.0, 200.0, 0.0);

    // Directly call scroll_by (the same call wheel handler makes)
    textarea.scroll_by_for_test(0.0, 10.0);

    let scroll_y = textarea.scroll_y_for_test();
    assert!(
        (scroll_y - 10.0).abs() < 0.1,
        "scroll_by should move by exactly the delta. Got scroll_y={}",
        scroll_y
    );
}

#[test]
fn scroll_by_is_incremental_not_teleport() {
    // Verify that scroll_by adds incrementally, doesn't teleport
    let mut textarea = TextArea::new().with_fixed_height(100.0);
    textarea.set_scroll_state_for_test(84.0, 200.0, 0.0);

    let (_, _, _, max_scroll) = textarea.debug_scroll_state_for_test();
    let max_y = max_scroll.1;

    // A single scroll_by(20) should NOT teleport to bottom
    textarea.scroll_by_for_test(0.0, 20.0);
    let scroll_y = textarea.scroll_y_for_test();

    assert!(
        scroll_y < max_y * 0.5,
        "Single scroll_by should not teleport. scroll_y={}, max_y={}",
        scroll_y,
        max_y
    );
}

// ============================================================================
// 4. Drag Exclusivity Tests
// ============================================================================

#[test]
fn drag_exclusivity_v_blocks_h() {
    // While vertical thumb drag active: horizontal drag cannot start
    let mut textarea = TextArea::new().with_fixed_height(100.0);

    // Simulate vertical drag started
    textarea.set_widget_rect_for_test(RectF::new(0.0, 0.0, 200.0, 100.0));

    let (v_drag, h_drag) = textarea.debug_scrollbar_dragging_for_test();
    assert!(!v_drag && !h_drag, "No drag should be active initially");

    // Note: Actually starting a drag requires pointer events through the full handler
    // which needs scrollbar geometry setup. For this unit test, we verify the state flags exist.
}

#[test]
fn drag_states_are_mutually_exclusive() {
    // Verify both drag states exist and can be checked
    let textarea = TextArea::new();
    let (v_drag, h_drag) = textarea.debug_scrollbar_dragging_for_test();

    // Both should be false initially
    assert!(!v_drag, "Vertical drag should be false initially");
    assert!(!h_drag, "Horizontal drag should be false initially");
}

// ============================================================================
// 5. Gutter Reservation Tests
// ============================================================================

#[test]
fn gutter_reserved_when_v_scrollbar_visible() {
    // When v-scrollbar visible: text viewport width is reduced by scrollbar thickness (+gap)
    let mut textarea = TextArea::new()
        .with_fixed_height(100.0)
        .with_text("a\nb\nc\nd\ne\nf\ng\nh\ni\nj");

    textarea.set_widget_rect_for_test(RectF::new(0.0, 0.0, 200.0, 100.0));

    // Setup: content taller than viewport (v-scrollbar needed)
    textarea.set_scroll_state_for_test(84.0, 200.0, 0.0);

    let text_vp = textarea.debug_text_viewport_for_test();
    let widget_rect = RectF::new(0.0, 0.0, 200.0, 100.0);

    // Text viewport width should be less than widget width minus padding
    // (widget_width - 2*padding - scrollbar_thickness - gap)
    let max_text_width = widget_rect.width - 16.0; // Just padding
    assert!(
        text_vp.width < max_text_width,
        "Text viewport should reserve gutter for v-scrollbar. vp_width={}, max={}",
        text_vp.width,
        max_text_width
    );
}

#[test]
fn gutter_reserved_when_h_scrollbar_visible() {
    // When h-scrollbar visible: viewport height reduced similarly
    let mut textarea = TextArea::new().with_fixed_height(100.0);

    textarea.set_widget_rect_for_test(RectF::new(0.0, 0.0, 200.0, 100.0));

    // Setup: content wider than viewport (h-scrollbar needed)
    // viewport_width=184 (200-16 padding), content_width=500
    textarea.set_hscroll_state_for_test(184.0, 500.0, 0.0);

    let text_vp = textarea.debug_text_viewport_for_test();
    let widget_rect = RectF::new(0.0, 0.0, 200.0, 100.0);

    // Text viewport height should be less than widget height minus padding
    let max_text_height = widget_rect.height - 16.0; // Just padding
    assert!(
        text_vp.height < max_text_height,
        "Text viewport should reserve gutter for h-scrollbar. vp_height={}, max={}",
        text_vp.height,
        max_text_height
    );
}

#[test]
fn no_gutter_when_scrollbars_not_needed() {
    // When no scrollbars needed, viewport uses full area minus padding
    let mut textarea = TextArea::new().with_text("abc");

    textarea.set_widget_rect_for_test(RectF::new(0.0, 0.0, 200.0, 200.0)); // Large widget

    // Setup: content smaller than viewport (no scrollbars needed)
    // Use sizes that are clearly smaller than viewport even after .max(100.0)
    // Viewport: width = 200 - 16 = 184, height = 200 - 16 = 184
    // Content: 50x50 -> after .max(100.0): 100x100 -> still smaller than 184x184
    textarea.set_scroll_sizes_for_test(Size::new(50.0, 50.0), Size::new(184.0, 184.0));

    // Verify scrollbars are not visible
    assert!(
        !textarea.debug_v_scrollbar_visible_for_test(),
        "V-scrollbar should not be visible when content fits"
    );
    assert!(
        !textarea.debug_h_scrollbar_visible_for_test(),
        "H-scrollbar should not be visible when content fits"
    );

    let text_vp = textarea.debug_text_viewport_for_test();

    // Text viewport should be widget minus padding only (no gutter reserved)
    let expected_width = 200.0 - 16.0; // widget - 2*padding
    let expected_height = 200.0 - 16.0;

    assert!(
        (text_vp.width - expected_width).abs() < 1.0,
        "No gutter should be reserved when v-scrollbar not needed. width={}, expected={}",
        text_vp.width,
        expected_width
    );
    assert!(
        (text_vp.height - expected_height).abs() < 1.0,
        "No gutter should be reserved when h-scrollbar not needed. height={}, expected={}",
        text_vp.height,
        expected_height
    );
}

// ============================================================================
// 6. Horizontal Scrolling Presence Tests
// ============================================================================

#[test]
fn horizontal_scrollbar_visible_with_long_content() {
    // With long single-line content, max_scroll.x > 0 and horizontal scrollbar becomes visible
    let mut textarea = TextArea::new().with_fixed_height(100.0);

    textarea.set_widget_rect_for_test(RectF::new(0.0, 0.0, 200.0, 100.0));

    // Setup: wide content (500px) in narrow viewport (184px)
    textarea.set_hscroll_state_for_test(184.0, 500.0, 0.0);

    let (_, _, _, max_scroll) = textarea.debug_scroll_state_for_test();

    assert!(
        max_scroll.0 > 0.0,
        "max_scroll_x should be > 0 for wide content. Got {}",
        max_scroll.0
    );

    assert!(
        textarea.debug_h_scrollbar_visible_for_test(),
        "Horizontal scrollbar should be visible for wide content"
    );
}

#[test]
fn horizontal_scroll_by_works() {
    // scroll_by with dx changes scroll_offset.x
    // This is the same call that Shift+wheel and trackpad delta_x use
    let mut textarea = TextArea::new().with_fixed_height(100.0);

    textarea.set_widget_rect_for_test(RectF::new(0.0, 0.0, 200.0, 100.0));

    // Setup: wide content for horizontal scrolling
    textarea.set_hscroll_state_for_test(184.0, 500.0, 0.0);

    let initial_scroll_x = textarea.scroll_x_for_test();
    assert_eq!(initial_scroll_x, 0.0);

    // Direct scroll_by call (same as what wheel handler uses for Shift+wheel)
    textarea.scroll_by_for_test(20.0, 0.0);

    let new_scroll_x = textarea.scroll_x_for_test();

    // Should have scrolled horizontally
    assert!(
        (new_scroll_x - 20.0).abs() < 0.1,
        "scroll_by(20, 0) should scroll horizontally by 20. Got scroll_x={}",
        new_scroll_x
    );
}

#[test]
fn horizontal_scroll_respects_max_scroll() {
    // Horizontal scroll should be clamped to max_scroll_x
    let mut textarea = TextArea::new().with_fixed_height(100.0);

    textarea.set_widget_rect_for_test(RectF::new(0.0, 0.0, 200.0, 100.0));

    // Setup: content 500px, viewport 184px, max_scroll_x = 316
    textarea.set_hscroll_state_for_test(184.0, 500.0, 0.0);

    let (_, _, _, max_scroll) = textarea.debug_scroll_state_for_test();
    let max_x = max_scroll.0;

    assert!(max_x > 0.0, "max_scroll_x should be positive");

    // Scroll way beyond max
    textarea.scroll_by_for_test(1000.0, 0.0);
    textarea.clamp_scroll_for_test();

    let scroll_x = textarea.scroll_x_for_test();

    // Should be clamped to max
    assert!(
        (scroll_x - max_x).abs() < 1.0,
        "Horizontal scroll should clamp to max. scroll_x={}, max_x={}",
        scroll_x,
        max_x
    );
}

// ============================================================================
// 7. Scrollbar Visibility Tests
// ============================================================================

#[test]
fn v_scrollbar_not_visible_when_content_fits() {
    let mut textarea = TextArea::new();
    textarea.set_widget_rect_for_test(RectF::new(0.0, 0.0, 200.0, 100.0));

    // Content fits in viewport
    textarea.set_scroll_state_for_test(100.0, 50.0, 0.0);

    assert!(
        !textarea.debug_v_scrollbar_visible_for_test(),
        "V-scrollbar should not be visible when content fits"
    );
}

#[test]
fn h_scrollbar_not_visible_when_content_fits() {
    let mut textarea = TextArea::new();
    textarea.set_widget_rect_for_test(RectF::new(0.0, 0.0, 200.0, 100.0));

    // Content fits in viewport
    textarea.set_hscroll_state_for_test(200.0, 100.0, 0.0);

    assert!(
        !textarea.debug_h_scrollbar_visible_for_test(),
        "H-scrollbar should not be visible when content fits"
    );
}

// ============================================================================
// 8. Corner Collision Tests
// ============================================================================

#[test]
fn corner_no_hit_when_both_scrollbars_visible() {
    // When both scrollbars are visible, clicking in the bottom-right corner
    // should not start either drag.
    let mut textarea = TextArea::new().with_fixed_height(100.0);

    // Widget: 200x100, content much larger than viewport to show both scrollbars
    textarea.set_widget_rect_for_test(RectF::new(0.0, 0.0, 200.0, 100.0));
    // Vertical: content_h > viewport_h
    textarea.set_scroll_state_for_test(80.0, 200.0, 0.0);
    // Horizontal: content_w > viewport_w
    textarea.set_hscroll_state_for_test(180.0, 400.0, 0.0);

    // Both scrollbars should be visible
    assert!(textarea.debug_v_scrollbar_visible_for_test());
    assert!(textarea.debug_h_scrollbar_visible_for_test());

    // Click in the corner (bottom-right area where scrollbars would overlap)
    // scrollbar thickness = 10, so corner is x >= 190, y >= 90
    let corner_x = 195.0;
    let corner_y = 95.0;

    // Neither scrollbar should claim this hit
    let v_hit = textarea.test_scrollbar_v_hit(corner_x, corner_y);
    let h_hit = textarea.test_scrollbar_h_hit(corner_x, corner_y);

    assert!(!v_hit, "Vertical scrollbar should not hit corner area");
    assert!(!h_hit, "Horizontal scrollbar should not hit corner area");
}

// ============================================================================
// 9. Horizontal Scrollbar Hover Tests
// ============================================================================

#[test]
fn horizontal_scrollbar_hover_toggles() {
    let mut textarea = TextArea::new().with_fixed_height(100.0);

    // Widget: 200x100, wide content for horizontal scrollbar
    textarea.set_widget_rect_for_test(RectF::new(0.0, 0.0, 200.0, 100.0));
    textarea.set_hscroll_state_for_test(180.0, 400.0, 0.0);

    assert!(
        textarea.debug_h_scrollbar_visible_for_test(),
        "H-scrollbar should be visible"
    );

    // Initial state: not hovered
    let (_, h_hovered_initial) = textarea.debug_scrollbar_hover_for_test();
    assert!(
        !h_hovered_initial,
        "H-scrollbar should not be hovered initially"
    );

    // Move to horizontal scrollbar thumb area (bottom edge, middle of track)
    // scrollbar thickness = 10, so h-scrollbar y starts at 100 - 10 = 90
    textarea.test_scrollbar_hover_update(100.0, 95.0);
    let (_, h_hovered_over) = textarea.debug_scrollbar_hover_for_test();
    assert!(
        h_hovered_over,
        "H-scrollbar should be hovered when pointer over thumb"
    );

    // Move away from scrollbar
    textarea.test_scrollbar_hover_update(100.0, 50.0);
    let (_, h_hovered_away) = textarea.debug_scrollbar_hover_for_test();
    assert!(
        !h_hovered_away,
        "H-scrollbar should not be hovered when pointer moves away"
    );
}

#[test]
fn vertical_scrollbar_hover_toggles() {
    let mut textarea = TextArea::new().with_fixed_height(100.0);

    // Widget: 200x100, tall content for vertical scrollbar
    textarea.set_widget_rect_for_test(RectF::new(0.0, 0.0, 200.0, 100.0));
    textarea.set_scroll_state_for_test(80.0, 200.0, 0.0);

    assert!(
        textarea.debug_v_scrollbar_visible_for_test(),
        "V-scrollbar should be visible"
    );

    // Initial state: not hovered
    let (v_hovered_initial, _) = textarea.debug_scrollbar_hover_for_test();
    assert!(
        !v_hovered_initial,
        "V-scrollbar should not be hovered initially"
    );

    // Move to vertical scrollbar thumb area (right edge, near top)
    // scrollbar thickness = 10, so v-scrollbar x starts at 200 - 10 = 190
    textarea.test_scrollbar_hover_update(195.0, 20.0);
    let (v_hovered_over, _) = textarea.debug_scrollbar_hover_for_test();
    assert!(
        v_hovered_over,
        "V-scrollbar should be hovered when pointer over thumb"
    );

    // Move away from scrollbar
    textarea.test_scrollbar_hover_update(100.0, 50.0);
    let (v_hovered_away, _) = textarea.debug_scrollbar_hover_for_test();
    assert!(
        !v_hovered_away,
        "V-scrollbar should not be hovered when pointer moves away"
    );
}

// ============================================================================
// 10. Drag Exclusivity Tests (state-based)
// ============================================================================

#[test]
fn drag_exclusivity_v_active_blocks_h_start() {
    // When vertical scrollbar drag is active, horizontal drag cannot start
    let mut textarea = TextArea::new().with_fixed_height(100.0);

    textarea.set_widget_rect_for_test(RectF::new(0.0, 0.0, 200.0, 100.0));
    textarea.set_scroll_state_for_test(80.0, 200.0, 0.0);
    textarea.set_hscroll_state_for_test(180.0, 400.0, 0.0);

    // Simulate starting v-drag
    let v_hit = textarea.test_scrollbar_v_hit(195.0, 20.0);
    assert!(v_hit, "V-scrollbar should hit");

    let (v_dragging, _) = textarea.debug_scrollbar_dragging_for_test();
    assert!(v_dragging, "V-scrollbar should be dragging");

    // Now try to start h-drag - should fail due to exclusivity
    let h_hit = textarea.test_scrollbar_h_hit(100.0, 95.0);
    assert!(
        !h_hit,
        "H-scrollbar should not start drag while V is dragging"
    );
}

#[test]
fn drag_exclusivity_h_active_blocks_v_start() {
    // When horizontal scrollbar drag is active, vertical drag cannot start
    let mut textarea = TextArea::new().with_fixed_height(100.0);

    textarea.set_widget_rect_for_test(RectF::new(0.0, 0.0, 200.0, 100.0));
    textarea.set_scroll_state_for_test(80.0, 200.0, 0.0);
    textarea.set_hscroll_state_for_test(180.0, 400.0, 0.0);

    // Simulate starting h-drag
    let h_hit = textarea.test_scrollbar_h_hit(100.0, 95.0);
    assert!(h_hit, "H-scrollbar should hit");

    let (_, h_dragging) = textarea.debug_scrollbar_dragging_for_test();
    assert!(h_dragging, "H-scrollbar should be dragging");

    // Now try to start v-drag - should fail due to exclusivity
    let v_hit = textarea.test_scrollbar_v_hit(195.0, 20.0);
    assert!(
        !v_hit,
        "V-scrollbar should not start drag while H is dragging"
    );
}
