//! RFC-HAL-109 Stage K.3: Auto-Height Vertical Origin & First-Line Visibility Tests
//!
//! These tests verify:
//! - K3.INV1: In auto-height mode, content_origin_y shifts when focus target moves
//! - Insert N newlines at byte 0 → caret remains visible (content_origin_y adjusts)
//! - Auto-height + focus target above origin → origin adjusts
//! - Switching to scroll mode → content_origin_y resets to 0
//!
//! Run with: cargo test --features test-harness --test text_area_stage_k3_auto_height_origin

use halcyon::core::editing::{ClusterBoundary, Selection, TextCursor};
use halcyon::widgets::text_area::TextArea;
use halcyon::widgets::text_widget_test_harness::TextWidgetTestHarness;

// ============================================================================
// Test Helpers
// ============================================================================

/// Create boundaries for multi-line text.
fn make_boundaries(text: &str, char_width: f32, line_height: f32) -> Vec<ClusterBoundary> {
    let mut boundaries = Vec::new();
    let mut line_index = 0;
    let mut line_x = 0.0_f32;

    for (byte_idx, ch) in text.char_indices() {
        if ch == '\n' {
            boundaries.push(ClusterBoundary {
                byte_start: byte_idx,
                byte_end: byte_idx + 1,
                line_index,
                x_logical: line_x,
            });
            line_index += 1;
            line_x = 0.0;
        } else {
            boundaries.push(ClusterBoundary {
                byte_start: byte_idx,
                byte_end: byte_idx + ch.len_utf8(),
                line_index,
                x_logical: line_x,
            });
            line_x += char_width;
        }
    }

    // Sentinel at end of document
    boundaries.push(ClusterBoundary {
        byte_start: text.len(),
        byte_end: text.len(),
        line_index,
        x_logical: line_x,
    });

    boundaries
}

/// Setup TextArea in auto-height mode with given text.
fn setup_auto_height(text: &str, line_height: f32) -> TextArea {
    let mut ta = TextArea::new().with_text(text);
    *ta.focused_mut() = true;

    // Setup boundaries
    let boundaries = make_boundaries(text, 10.0, line_height);
    let line_count = boundaries.iter().map(|b| b.line_index).max().unwrap_or(0) + 1;
    ta.layout_cache_mut().set_boundaries_for_test(boundaries);
    // K.INV1: Set cached doc length to satisfy cache freshness guards
    ta.layout_cache_mut()
        .set_cached_doc_len_for_test(text.len());
    ta.set_lines_for_test(line_count, line_height);

    // Setup scroll state for auto-height mode:
    // viewport_height >= content_height
    let content_height = line_count as f32 * line_height;
    let viewport_height = content_height + 100.0; // Extra space ensures auto-height mode
    ta.set_scroll_state_for_test(viewport_height, content_height, 0.0);

    ta
}

// ============================================================================
// K3.INV1: Content Origin Initialization
// ============================================================================

#[test]
fn k3_content_origin_initializes_to_zero() {
    let ta = TextArea::new();
    assert_eq!(
        ta.content_origin_y_for_test(),
        0.0,
        "K3.INV1: content_origin_y should initialize to 0.0"
    );
}

#[test]
fn k3_content_origin_resets_on_set_text() {
    let mut ta = TextArea::new().with_text("test");
    ta.set_content_origin_y_for_test(50.0);
    assert_eq!(ta.content_origin_y_for_test(), 50.0);

    // set_text should reset origin
    ta.set_text("new text");
    assert_eq!(
        ta.content_origin_y_for_test(),
        0.0,
        "K3.INV1: content_origin_y should reset to 0.0 on set_text"
    );
}

// ============================================================================
// K3.INV1: Auto-Height Mode Detection
// ============================================================================

#[test]
fn k3_auto_height_mode_when_content_fits() {
    let ta = setup_auto_height("abc", 20.0);
    assert!(
        ta.is_auto_height_mode_for_test(),
        "Should be in auto-height mode when content fits viewport"
    );
}

#[test]
fn k3_scroll_mode_when_content_exceeds() {
    let mut ta = TextArea::new().with_text("line1\nline2\nline3");
    *ta.focused_mut() = true;

    let line_height = 20.0;
    let boundaries = make_boundaries("line1\nline2\nline3", 10.0, line_height);
    let line_count = 3;
    ta.layout_cache_mut().set_boundaries_for_test(boundaries);
    ta.set_lines_for_test(line_count, line_height);

    // viewport < content → scroll mode
    let content_height = line_count as f32 * line_height; // 60
    let viewport_height = 40.0; // Less than content
    ta.set_scroll_state_for_test(viewport_height, content_height, 0.0);

    assert!(
        !ta.is_auto_height_mode_for_test(),
        "Should NOT be in auto-height mode when content exceeds viewport"
    );
}

// ============================================================================
// K3.INV1: Effective Vertical Offset
// ============================================================================

#[test]
fn k3_effective_offset_uses_content_origin_in_auto_height() {
    let mut ta = setup_auto_height("abc", 20.0);
    ta.set_content_origin_y_for_test(30.0);

    let effective = ta.effective_vertical_offset_for_test();
    assert_eq!(
        effective, 30.0,
        "K3.INV1: In auto-height mode, effective_vertical_offset should use content_origin_y"
    );
}

#[test]
fn k3_effective_offset_uses_scroll_y_in_scroll_mode() {
    let mut ta = TextArea::new().with_text("line1\nline2\nline3\nline4\nline5");
    *ta.focused_mut() = true;

    let line_height = 20.0;
    let boundaries = make_boundaries("line1\nline2\nline3\nline4\nline5", 10.0, line_height);
    let line_count = 5;
    ta.layout_cache_mut().set_boundaries_for_test(boundaries);
    ta.set_lines_for_test(line_count, line_height);

    // viewport < content → scroll mode
    let content_height = line_count as f32 * line_height; // 100
    let viewport_height = 60.0; // Less than content
    ta.set_scroll_state_for_test(viewport_height, content_height, 25.0);
    ta.set_visual_scroll_for_test(25.0);
    ta.set_content_origin_y_for_test(99.0); // Should be ignored in scroll mode

    let effective = ta.effective_vertical_offset_for_test();
    assert_eq!(
        effective, 25.0,
        "K3.INV1: In scroll mode, effective_vertical_offset should use scroll_y, not content_origin_y"
    );
}

// ============================================================================
// K3.INV1: Focus Target Visibility in Auto-Height
// ============================================================================

#[test]
fn k3_focus_above_origin_adjusts_origin() {
    let mut ta = setup_auto_height("line1\nline2\nline3", 20.0);
    let line_height = 20.0;

    // Put cursor on line 2 (byte offset for 'l' in "line3" after "line1\nline2\n")
    // "line1\n" = 6 bytes, "line2\n" = 6 bytes, so byte 12 is start of line3
    ta.cursor_mut().pos = 12;
    ta.selection_mut().anchor = 12;
    ta.selection_mut().head = 12;

    // Set origin so line 2 is the "first visible" (origin at line 2's y)
    ta.set_content_origin_y_for_test(line_height * 2.0); // 40.0

    // Now move cursor to line 0 (byte 0)
    ta.cursor_mut().pos = 0;
    ta.selection_mut().anchor = 0;
    ta.selection_mut().head = 0;

    // Flush focus visibility
    ta.flush_focus_visibility_for_test();

    // Origin should have adjusted to show line 0
    let origin = ta.content_origin_y_for_test();
    assert_eq!(
        origin, 0.0,
        "K3.INV1: Focus target above origin should adjust origin to show it (expected 0.0, got {})",
        origin
    );
}

#[test]
fn k3_focus_below_visible_area_adjusts_origin() {
    let text = "line1\nline2\nline3\nline4";
    let mut ta = TextArea::new().with_text(text);
    *ta.focused_mut() = true;

    let line_height = 20.0;
    let boundaries = make_boundaries(text, 10.0, line_height);
    let line_count = 4;
    ta.layout_cache_mut().set_boundaries_for_test(boundaries);
    ta.layout_cache_mut()
        .set_cached_doc_len_for_test(text.len());
    ta.set_lines_for_test(line_count, line_height);

    // Auto-height mode with viewport that can show 2 lines
    let content_height = line_count as f32 * line_height; // 80
    let viewport_height = 100.0; // Larger than content (auto-height mode)
    ta.set_scroll_state_for_test(viewport_height, content_height, 0.0);

    // Start with origin at 0, cursor at line 0
    ta.set_content_origin_y_for_test(0.0);
    ta.cursor_mut().pos = 0;
    ta.selection_mut().anchor = 0;
    ta.selection_mut().head = 0;

    // Move cursor to line 3 (last line, byte 18 = after "line1\nline2\nline3\n")
    // "line1\n" = 6, "line2\n" = 6, "line3\n" = 6, so byte 18 is start of line4
    ta.cursor_mut().pos = 18;
    ta.selection_mut().anchor = 18;
    ta.selection_mut().head = 18;

    ta.flush_focus_visibility_for_test();

    // With viewport 100 and content 80, all content fits - no adjustment needed
    // Origin should stay at 0 or only adjust minimally
    let origin = ta.content_origin_y_for_test();
    assert!(
        origin <= 0.1,
        "K3.INV1: In full auto-height (all content visible), origin should remain near 0, got {}",
        origin
    );
}

// ============================================================================
// K3.INV1: ENTER at Beginning - Caret Remains Visible
// ============================================================================

#[test]
fn k3_enter_at_beginning_caret_remains_visible() {
    // Simulate: text "abc", cursor at 0, press ENTER N times
    // After each ENTER:
    // - Caret moves DOWN to line N (content y = N * line_height)
    // - Origin stays at 0 (caret is BELOW origin, not above)
    // - Caret is still visible (viewport is large enough)
    //
    // K3.INV1 only adjusts origin when focus is ABOVE current origin.
    // Moving DOWN via ENTER does NOT trigger adjustment.

    let line_height = 20.0;
    let mut text = String::from("abc");
    let mut cursor_pos: usize = 0;

    for enter_count in 1..=3 {
        // Simulate ENTER: insert '\n' at cursor_pos, advance cursor
        text.insert(cursor_pos, '\n');
        cursor_pos += 1;

        // Setup TextArea with new text state
        let mut ta = TextArea::new().with_text(&text);
        *ta.focused_mut() = true;

        let boundaries = make_boundaries(&text, 10.0, line_height);
        let line_count = boundaries.iter().map(|b| b.line_index).max().unwrap_or(0) + 1;
        ta.layout_cache_mut().set_boundaries_for_test(boundaries);
        ta.layout_cache_mut()
            .set_cached_doc_len_for_test(text.len());
        ta.set_lines_for_test(line_count, line_height);

        // Auto-height mode with large viewport (all content visible)
        let content_height = line_count as f32 * line_height;
        let viewport_height = content_height + 100.0;
        ta.set_scroll_state_for_test(viewport_height, content_height, 0.0);

        // Set cursor position
        ta.cursor_mut().pos = cursor_pos;
        ta.selection_mut().anchor = cursor_pos;
        ta.selection_mut().head = cursor_pos;

        // Flush focus visibility
        ta.flush_focus_visibility_for_test();

        // Origin should stay at 0 because:
        // - Caret is at line N (y = N * line_height)
        // - This is BELOW origin (0), not ABOVE
        // - And the viewport is large enough to show all content
        let actual_origin = ta.content_origin_y_for_test();
        assert!(
            actual_origin < 0.1,
            "K3.INV1: After {} ENTER(s), origin should stay at 0 (caret moved DOWN, not UP), got {}",
            enter_count,
            actual_origin
        );

        // Caret should still be visible within viewport
        let caret_content_y = enter_count as f32 * line_height;
        let caret_visual_y = caret_content_y - actual_origin;
        assert!(
            caret_visual_y >= 0.0 && caret_visual_y < viewport_height,
            "K3.INV1: Caret should be visible after ENTER (visual y={}, viewport={})",
            caret_visual_y,
            viewport_height
        );
    }
}

#[test]
fn k3_navigate_up_after_enter_adjusts_origin() {
    // This tests the actual K3.INV1 scenario:
    // 1. Insert newlines at beginning
    // 2. Navigate UP to earlier lines
    // 3. Origin adjusts when focus goes ABOVE current origin

    let line_height = 20.0;

    // Start with "\n\n\nabc" (3 newlines at beginning)
    let text = "\n\n\nabc";
    let mut ta = TextArea::new().with_text(text);
    *ta.focused_mut() = true;

    let boundaries = make_boundaries(text, 10.0, line_height);
    let line_count = 4; // Lines 0, 1, 2, 3
    ta.layout_cache_mut().set_boundaries_for_test(boundaries);
    ta.layout_cache_mut()
        .set_cached_doc_len_for_test(text.len());
    ta.set_lines_for_test(line_count, line_height);

    // Auto-height mode
    let content_height = line_count as f32 * line_height; // 80
    let viewport_height = content_height + 50.0; // 130
    ta.set_scroll_state_for_test(viewport_height, content_height, 0.0);

    // Start cursor at line 3 (byte 3 = start of "abc")
    ta.cursor_mut().pos = 3;
    ta.selection_mut().anchor = 3;
    ta.selection_mut().head = 3;

    // Set origin at line 3 (simulating previous content_origin_y adjustment)
    ta.set_content_origin_y_for_test(line_height * 3.0); // 60.0

    // Now navigate UP to line 0 (byte 0)
    ta.cursor_mut().pos = 0;
    ta.selection_mut().anchor = 0;
    ta.selection_mut().head = 0;

    ta.flush_focus_visibility_for_test();

    // Origin should adjust to show line 0 (y=0)
    let actual_origin = ta.content_origin_y_for_test();
    assert!(
        actual_origin < 0.1,
        "K3.INV1: After UP navigation to line 0, origin should be ~0, got {}",
        actual_origin
    );
}

// ============================================================================
// K3.INV1: Transition to Scroll Mode Resets Origin
// ============================================================================

#[test]
fn k3_transition_to_scroll_mode_resets_origin() {
    let text = "line1\nline2\nline3\nline4\nline5";
    let mut ta = TextArea::new().with_text(text);
    *ta.focused_mut() = true;

    let line_height = 20.0;
    let boundaries = make_boundaries(text, 10.0, line_height);
    let line_count = 5;
    ta.layout_cache_mut().set_boundaries_for_test(boundaries);
    ta.layout_cache_mut()
        .set_cached_doc_len_for_test(text.len());
    ta.set_lines_for_test(line_count, line_height);

    // Start in auto-height mode with non-zero origin
    let content_height = line_count as f32 * line_height; // 100
    let viewport_height = 150.0; // Larger than content (auto-height mode)
    ta.set_scroll_state_for_test(viewport_height, content_height, 0.0);
    ta.set_content_origin_y_for_test(40.0);

    assert!(
        ta.is_auto_height_mode_for_test(),
        "Should start in auto-height mode"
    );
    assert_eq!(ta.content_origin_y_for_test(), 40.0);

    // Now transition to scroll mode (viewport < content)
    ta.set_scroll_state_for_test(60.0, content_height, 0.0);
    assert!(
        !ta.is_auto_height_mode_for_test(),
        "Should now be in scroll mode"
    );

    // Trigger ensure_focus_visible to cause the reset
    ta.flush_focus_visibility_for_test();

    assert_eq!(
        ta.content_origin_y_for_test(),
        0.0,
        "K3.INV1: content_origin_y should reset to 0 when transitioning to scroll mode"
    );
}

// ============================================================================
// K3.INV1: Navigation in Auto-Height Mode
// ============================================================================

#[test]
fn k3_up_navigation_adjusts_origin() {
    let mut ta = setup_auto_height("line1\nline2\nline3", 20.0);
    let line_height = 20.0;

    // Start cursor on line 2 (byte 12)
    ta.cursor_mut().pos = 12;
    ta.selection_mut().anchor = 12;
    ta.selection_mut().head = 12;

    // Set origin at line 2's position (40.0)
    ta.set_content_origin_y_for_test(line_height * 2.0);

    // Simulate UP: move cursor to line 1 (byte 6)
    ta.cursor_mut().pos = 6;
    ta.selection_mut().anchor = 6;
    ta.selection_mut().head = 6;

    ta.flush_focus_visibility_for_test();

    // Origin should adjust to show line 1
    let origin = ta.content_origin_y_for_test();
    assert!(
        origin <= line_height + 0.1,
        "K3.INV1: After UP navigation, origin should adjust to show focus target, got {}",
        origin
    );
}

#[test]
fn k3_down_navigation_does_not_overshoot() {
    let mut ta = setup_auto_height("line1\nline2\nline3", 20.0);

    // Start cursor on line 0
    ta.cursor_mut().pos = 0;
    ta.selection_mut().anchor = 0;
    ta.selection_mut().head = 0;
    ta.set_content_origin_y_for_test(0.0);

    // Simulate DOWN: move cursor to line 1 (byte 6)
    ta.cursor_mut().pos = 6;
    ta.selection_mut().anchor = 6;
    ta.selection_mut().head = 6;

    ta.flush_focus_visibility_for_test();

    // In auto-height with sufficient viewport, origin should stay at 0
    // (since line 1 is still visible from origin 0)
    let origin = ta.content_origin_y_for_test();
    assert!(
        origin <= 0.1,
        "K3.INV1: DOWN navigation should not adjust origin unnecessarily, got {}",
        origin
    );
}
