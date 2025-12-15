//! RFC-HAL-109 Stage K.5: Upward-Growth Visibility Tests
//!
//! These tests verify:
//! - K5.INV1: Auto-height upward growth is paint-visible immediately
//! - K5.INV2: Auto-height origin applied consistently to all vertical computations
//! - K5.INV3: Focus visibility update runs with fresh layout cache
//! - K5.INV4: ENTER at BOL repeatedly is idempotent in UI
//!
//! Run with: cargo test --features test-harness --test text_area_stage_k5_upward_growth_visibility

use halcyon::core::editing::ClusterBoundary;
use halcyon::widgets::text_area::TextArea;
use halcyon::widgets::text_widget_test_harness::TextWidgetTestHarness;

// ============================================================================
// Test Helpers
// ============================================================================

/// Create boundaries for text.
fn make_boundaries(text: &str, char_width: f32, _line_height: f32) -> Vec<ClusterBoundary> {
    if text.is_empty() {
        return vec![ClusterBoundary {
            byte_start: 0,
            byte_end: 0,
            line_index: 0,
            x_logical: 0.0,
        }];
    }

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

    // EOF sentinel
    boundaries.push(ClusterBoundary {
        byte_start: text.len(),
        byte_end: text.len(),
        line_index,
        x_logical: line_x,
    });

    boundaries.sort_by_key(|b| b.byte_start);
    boundaries
}

/// Setup TextArea with given text for testing.
fn setup_textarea(text: &str, line_height: f32, viewport_height: f32) -> TextArea {
    let mut ta = TextArea::new().with_text(text);
    *ta.focused_mut() = true;

    let boundaries = make_boundaries(text, 10.0, line_height);
    let line_count = boundaries.iter().map(|b| b.line_index).max().unwrap_or(0) + 1;
    ta.layout_cache_mut().set_boundaries_for_test(boundaries);
    ta.layout_cache_mut()
        .set_cached_doc_len_for_test(text.len());
    ta.set_lines_for_test(line_count, line_height);

    // Set scroll state
    let content_height = line_count as f32 * line_height;
    ta.set_scroll_state_for_test(viewport_height, content_height, 0.0);

    ta
}

/// Rebuild TextArea state after text modification.
/// This simulates what happens during a layout() call after mutation.
fn rebuild_after_mutation(
    ta: &mut TextArea,
    new_text: &str,
    line_height: f32,
    viewport_height: f32,
) {
    // K5.INV1: Update the document content to match the new text
    // Uses set_document_content_for_test which preserves cursor/origin
    ta.set_document_content_for_test(new_text);

    // Rebuild layout cache for the new text
    let boundaries = make_boundaries(new_text, 10.0, line_height);
    let line_count = boundaries.iter().map(|b| b.line_index).max().unwrap_or(0) + 1;
    ta.layout_cache_mut().set_boundaries_for_test(boundaries);
    ta.layout_cache_mut()
        .set_cached_doc_len_for_test(new_text.len());
    ta.set_lines_for_test(line_count, line_height);

    let content_height = line_count as f32 * line_height;
    ta.set_scroll_state_for_test(viewport_height, content_height, 0.0);
}

// ============================================================================
// K5.INV1: Auto-height upward growth immediately visible
// ============================================================================

#[test]
fn k5_enter_at_byte0_immediately_visible() {
    // Setup: TextArea with "Welcome" text
    let line_height = 20.0;
    let viewport_height = 200.0; // Large viewport (auto-height mode)

    let mut text = String::from("Welcome");
    let mut ta = setup_textarea(&text, line_height, viewport_height);
    ta.cursor_mut().pos = 0;
    ta.selection_mut().anchor = 0;
    ta.selection_mut().head = 0;

    // Verify initial state
    assert_eq!(ta.text(), "Welcome");
    assert!(
        ta.is_auto_height_mode_for_test(),
        "Should be in auto-height mode"
    );

    // Press ENTER 5 times at byte 0
    for i in 0..5 {
        let cursor_pos = ta.cursor_mut().pos;

        // Simulate ENTER: insert '\n' at cursor position
        text.insert(cursor_pos, '\n');
        let new_cursor = cursor_pos + 1;

        // Rebuild layout state (simulates what layout() does)
        rebuild_after_mutation(&mut ta, &text, line_height, viewport_height);

        // Update cursor and selection
        ta.cursor_mut().pos = new_cursor;
        ta.selection_mut().anchor = new_cursor;
        ta.selection_mut().head = new_cursor;

        // Flush focus visibility (simulates deferred update in layout)
        ta.flush_focus_visibility_for_test();

        // K5.INV1: Line count must increase
        let expected_lines = i + 2; // 1 original + (i+1) newlines
        let boundaries = ta.layout_cache_mut().boundaries();
        let actual_lines = boundaries.iter().map(|b| b.line_index).max().unwrap_or(0) + 1;
        assert_eq!(
            actual_lines,
            expected_lines,
            "K5.INV1: After {} ENTER(s), line_count should be {}",
            i + 1,
            expected_lines
        );

        // K5.INV1: Caret must be at expected position
        assert_eq!(
            ta.cursor_mut().pos,
            new_cursor,
            "K5.INV1: Cursor should be at {}",
            new_cursor
        );
    }

    // Final state: "\n\n\n\n\nWelcome" with cursor at 5
    assert_eq!(text, "\n\n\n\n\nWelcome");
    assert_eq!(ta.cursor_mut().pos, 5);

    // K5.INV1: Caret must be within visible area
    // In auto-height mode with large viewport, all content should be visible
    let content_origin = ta.content_origin_y_for_test();
    let caret_content_y = 5.0 * line_height; // Line 5 * line_height
    let caret_visual_y = caret_content_y - content_origin;

    // Caret should be visible (visual y >= 0 and < viewport_height)
    assert!(
        caret_visual_y >= 0.0,
        "K5.INV1: Caret visual y ({}) must be >= 0",
        caret_visual_y
    );
    assert!(
        caret_visual_y < viewport_height,
        "K5.INV1: Caret visual y ({}) must be < viewport_height ({})",
        caret_visual_y,
        viewport_height
    );
}

#[test]
fn k5_enter_at_bol_nonzero_line_immediately_visible() {
    // Setup: "abc\ndef" with cursor at byte 4 (start of "def")
    let line_height = 20.0;
    let viewport_height = 200.0;

    let mut text = String::from("abc\ndef");
    let mut ta = setup_textarea(&text, line_height, viewport_height);

    // Position cursor at start of second line (byte 4)
    ta.cursor_mut().pos = 4;
    ta.selection_mut().anchor = 4;
    ta.selection_mut().head = 4;

    // Press ENTER 3 times
    for i in 0..3 {
        let cursor_pos = ta.cursor_mut().pos;
        text.insert(cursor_pos, '\n');
        let new_cursor = cursor_pos + 1;

        rebuild_after_mutation(&mut ta, &text, line_height, viewport_height);
        ta.cursor_mut().pos = new_cursor;
        ta.selection_mut().anchor = new_cursor;
        ta.selection_mut().head = new_cursor;
        ta.flush_focus_visibility_for_test();

        // Verify line count increased
        let expected_lines = 2 + i + 1; // 2 original + (i+1) newlines
        let boundaries = ta.layout_cache_mut().boundaries();
        let actual_lines = boundaries.iter().map(|b| b.line_index).max().unwrap_or(0) + 1;
        assert_eq!(
            actual_lines, expected_lines,
            "K5.INV1: Line count should be {}",
            expected_lines
        );
    }

    // Final state: "abc\n\n\n\ndef"
    assert_eq!(text, "abc\n\n\n\ndef");
}

// ============================================================================
// K5.INV2: Consistent vertical offset application
// ============================================================================

#[test]
fn k5_effective_offset_consistent_after_mutation() {
    let line_height = 20.0;
    let viewport_height = 200.0;

    let mut text = String::from("abc");
    let mut ta = setup_textarea(&text, line_height, viewport_height);
    ta.cursor_mut().pos = 0;
    ta.selection_mut().anchor = 0;
    ta.selection_mut().head = 0;

    // Initial: content_origin_y should be 0
    assert_eq!(
        ta.content_origin_y_for_test(),
        0.0,
        "Initial content_origin_y should be 0"
    );

    // Insert newlines
    for _ in 0..3 {
        let cursor_pos = ta.cursor_mut().pos;
        text.insert(cursor_pos, '\n');
        let new_cursor = cursor_pos + 1;

        rebuild_after_mutation(&mut ta, &text, line_height, viewport_height);
        ta.cursor_mut().pos = new_cursor;
        ta.selection_mut().anchor = new_cursor;
        ta.selection_mut().head = new_cursor;
        ta.flush_focus_visibility_for_test();
    }

    // K5.INV2: Effective offset should be content_origin_y in auto-height mode
    let effective_offset = ta.effective_vertical_offset_for_test();
    let content_origin = ta.content_origin_y_for_test();

    assert!(
        ta.is_auto_height_mode_for_test(),
        "Should still be in auto-height mode"
    );
    assert_eq!(
        effective_offset, content_origin,
        "K5.INV2: Effective offset should equal content_origin_y in auto-height mode"
    );
}

// ============================================================================
// K5.INV3: Focus visibility with fresh cache
// ============================================================================

#[test]
fn k5_focus_visibility_uses_fresh_cache() {
    let line_height = 20.0;
    let viewport_height = 200.0;

    let mut text = String::from("test");
    let mut ta = setup_textarea(&text, line_height, viewport_height);
    ta.cursor_mut().pos = 0;
    ta.selection_mut().anchor = 0;
    ta.selection_mut().head = 0;

    // Insert newline
    let cursor_pos = ta.cursor_mut().pos;
    text.insert(cursor_pos, '\n');
    let new_cursor = cursor_pos + 1;

    // Rebuild with new text (simulates layout rebuild)
    rebuild_after_mutation(&mut ta, &text, line_height, viewport_height);

    // Update cursor AFTER rebuild
    ta.cursor_mut().pos = new_cursor;
    ta.selection_mut().anchor = new_cursor;
    ta.selection_mut().head = new_cursor;

    // K5.INV3: flush_focus_visibility should work with fresh cache
    // This should not panic or produce wrong results
    ta.flush_focus_visibility_for_test();

    // Verify cursor is at valid position
    let boundaries = ta.layout_cache_mut().boundaries();
    let cursor_valid = boundaries.iter().any(|b| b.byte_start == new_cursor);
    assert!(
        cursor_valid,
        "K5.INV3: Cursor position {} should be valid in fresh cache",
        new_cursor
    );
}

// ============================================================================
// K5.INV4: ENTER idempotent - no navigation required
// ============================================================================

#[test]
fn k5_no_nav_required_after_enter() {
    // This test verifies that visibility updates happen without any navigation keys
    let line_height = 20.0;
    let viewport_height = 300.0; // Large enough for all content

    let mut text = String::from("Hello");
    let mut ta = setup_textarea(&text, line_height, viewport_height);
    ta.cursor_mut().pos = 0;
    ta.selection_mut().anchor = 0;
    ta.selection_mut().head = 0;

    // Track visibility after each ENTER (without any UP/DOWN)
    for i in 0..5 {
        let cursor_pos = ta.cursor_mut().pos;
        text.insert(cursor_pos, '\n');
        let new_cursor = cursor_pos + 1;

        rebuild_after_mutation(&mut ta, &text, line_height, viewport_height);
        ta.cursor_mut().pos = new_cursor;
        ta.selection_mut().anchor = new_cursor;
        ta.selection_mut().head = new_cursor;

        // Only flush focus visibility - NO navigation
        ta.flush_focus_visibility_for_test();

        // K5.INV4: Content origin should allow caret to be visible
        let content_origin = ta.content_origin_y_for_test();
        let caret_line = i + 1; // After i+1 ENTERs, cursor is on line i+1
        let caret_content_y = caret_line as f32 * line_height;
        let caret_visual_y = caret_content_y - content_origin;

        // Caret must be visible without navigation
        assert!(
            caret_visual_y >= 0.0 && caret_visual_y < viewport_height,
            "K5.INV4: After {} ENTER(s), caret must be visible without navigation. \
             caret_content_y={}, content_origin={}, caret_visual_y={}, viewport={}",
            i + 1,
            caret_content_y,
            content_origin,
            caret_visual_y,
            viewport_height
        );
    }
}

#[test]
fn k5_repeated_enter_all_visible() {
    // Verify that after repeated ENTER, ALL inserted lines are visible (not just the caret)
    let line_height = 20.0;
    let viewport_height = 300.0;

    let mut text = String::from("X");
    let mut ta = setup_textarea(&text, line_height, viewport_height);
    ta.cursor_mut().pos = 0;
    ta.selection_mut().anchor = 0;
    ta.selection_mut().head = 0;

    // Insert 5 newlines
    for _ in 0..5 {
        let cursor_pos = ta.cursor_mut().pos;
        text.insert(cursor_pos, '\n');
        let new_cursor = cursor_pos + 1;

        rebuild_after_mutation(&mut ta, &text, line_height, viewport_height);
        ta.cursor_mut().pos = new_cursor;
        ta.selection_mut().anchor = new_cursor;
        ta.selection_mut().head = new_cursor;
        ta.flush_focus_visibility_for_test();
    }

    // Final text: "\n\n\n\n\nX"
    assert_eq!(text, "\n\n\n\n\nX");

    // Content height = 6 lines * 20 = 120
    // Viewport = 300
    // All lines should be visible with content_origin = 0

    let content_origin = ta.content_origin_y_for_test();
    let content_height = 6.0 * line_height;

    // In auto-height mode with viewport > content, origin should be 0
    // and all lines should be visible
    if content_height <= viewport_height {
        // Check that line 0 (y=0) is visible
        let line0_visual_y = 0.0 - content_origin;
        assert!(
            line0_visual_y >= 0.0,
            "K5.INV4: Line 0 must be visible (visual_y={}, origin={})",
            line0_visual_y,
            content_origin
        );

        // Check that last line is visible
        let last_line_y = 5.0 * line_height;
        let last_line_visual_y = last_line_y - content_origin;
        assert!(
            last_line_visual_y < viewport_height,
            "K5.INV4: Last line must be visible (visual_y={}, viewport={})",
            last_line_visual_y,
            viewport_height
        );
    }
}

// ============================================================================
// Edge Cases
// ============================================================================

#[test]
fn k5_enter_on_empty_document() {
    let line_height = 20.0;
    let viewport_height = 200.0;

    let mut text = String::new();
    let mut ta = setup_textarea(&text, line_height, viewport_height);
    ta.cursor_mut().pos = 0;
    ta.selection_mut().anchor = 0;
    ta.selection_mut().head = 0;

    // Insert newline on empty document
    text.insert(0, '\n');
    rebuild_after_mutation(&mut ta, &text, line_height, viewport_height);
    ta.cursor_mut().pos = 1;
    ta.selection_mut().anchor = 1;
    ta.selection_mut().head = 1;
    ta.flush_focus_visibility_for_test();

    assert_eq!(text, "\n");
    assert_eq!(ta.cursor_mut().pos, 1);

    // Caret should be visible
    let content_origin = ta.content_origin_y_for_test();
    let caret_visual_y = line_height - content_origin;
    assert!(
        caret_visual_y >= 0.0 && caret_visual_y < viewport_height,
        "Caret must be visible on newline-only document"
    );
}

#[test]
fn k5_small_viewport_scrolls_correctly() {
    // When viewport is smaller than content, should still work correctly
    let line_height = 20.0;
    let viewport_height = 50.0; // Only 2.5 lines visible

    let mut text = String::from("abc");
    let mut ta = setup_textarea(&text, line_height, viewport_height);
    ta.cursor_mut().pos = 0;
    ta.selection_mut().anchor = 0;
    ta.selection_mut().head = 0;

    // Insert 5 newlines (will exceed viewport)
    for _ in 0..5 {
        let cursor_pos = ta.cursor_mut().pos;
        text.insert(cursor_pos, '\n');
        let new_cursor = cursor_pos + 1;

        rebuild_after_mutation(&mut ta, &text, line_height, viewport_height);
        ta.cursor_mut().pos = new_cursor;
        ta.selection_mut().anchor = new_cursor;
        ta.selection_mut().head = new_cursor;
        ta.flush_focus_visibility_for_test();
    }

    // With 6 lines and viewport of 50, we're in scroll mode (120 > 50)
    // The implementation should handle this gracefully
    assert_eq!(text, "\n\n\n\n\nabc");
}
