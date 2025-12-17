// RFC-HAL-109 Stage K: TextArea Auto-Height Editing Correctness Tests
//
// These tests validate the Stage K invariants for TextArea:
// - K.INV0: Auto-height mode behavior
// - K.INV1: No stale layout reads
// - K.INV2: Newline is first-class caret stop
// - K.INV3: No fallback-to-end
// - K.INV4: Selection paint consistency
//
// All tests assert exact caret byte positions.

use halcyon::core::editing::ClusterBoundary;
use halcyon::core::event::{Event, EventPhase, KeyCode, KeyEvent, Modifiers, TextInputEvent};
use halcyon::core::math::RectF;
use halcyon::core::widget::{EventContext, Widget};
use halcyon::widgets::text_area::{TextArea, TextAreaConfig};
// Stage J: Shared test harness trait
use halcyon::widgets::text_widget_test_harness::{
    TextWidgetTestHarness, TextWidgetTestHarnessRead,
};

// ============================================================================
// Test Helpers
// ============================================================================

fn test_event_context() -> EventContext<'static> {
    use halcyon::utils::id::TreeWidgetId;
    EventContext::new(
        TreeWidgetId(0),
        std::ptr::null_mut(),
        0,
        std::ptr::null_mut(),
    )
}

fn policy_enabled() -> TextAreaConfig {
    TextAreaConfig {
        placeholder: None,
        is_read_only: false,
        is_enabled: true,
        ..Default::default()
    }
}

fn key_down(key_code: KeyCode) -> Event {
    Event::Key(KeyEvent {
        key_code,
        is_down: true,
        is_repeat: false,
        modifiers: Modifiers::default(),
        text: None,
    })
}

fn text_input(text: &str) -> Event {
    Event::Text(TextInputEvent {
        text: text.to_string(),
        modifiers: Modifiers::default(),
    })
}

/// Create boundaries for simple ASCII text on a single line.
fn make_single_line_boundaries(text: &str) -> Vec<ClusterBoundary> {
    let mut boundaries = Vec::new();
    let char_width = 10.0;

    for (byte_idx, ch) in text.char_indices() {
        boundaries.push(ClusterBoundary {
            byte_start: byte_idx,
            byte_end: byte_idx + ch.len_utf8(),
            line_index: 0,
            x_logical: byte_idx as f32 * char_width,
        });
    }
    // Sentinel at end
    boundaries.push(ClusterBoundary {
        byte_start: text.len(),
        byte_end: text.len(),
        line_index: 0,
        x_logical: text.len() as f32 * char_width,
    });

    boundaries
}

/// Create boundaries for multi-line text.
/// Each line is 20px tall, 10px per character.
/// For lines not at the end, the newline character is represented as a boundary.
fn make_multiline_boundaries(lines: &[&str]) -> Vec<ClusterBoundary> {
    let mut boundaries = Vec::new();
    let mut byte_offset = 0;
    let char_width = 10.0;

    for (line_idx, line) in lines.iter().enumerate() {
        for (char_idx, ch) in line.char_indices() {
            boundaries.push(ClusterBoundary {
                byte_start: byte_offset + char_idx,
                byte_end: byte_offset + char_idx + ch.len_utf8(),
                line_index: line_idx,
                x_logical: char_idx as f32 * char_width,
            });
        }

        let is_last_line = line_idx == lines.len() - 1;
        if is_last_line {
            // Sentinel at end of document (byte_start == byte_end)
            boundaries.push(ClusterBoundary {
                byte_start: byte_offset + line.len(),
                byte_end: byte_offset + line.len(),
                line_index: line_idx,
                x_logical: line.len() as f32 * char_width,
            });
        } else {
            // Boundary for newline character (byte_end = byte_start + 1)
            // This allows Delete to work on the newline
            boundaries.push(ClusterBoundary {
                byte_start: byte_offset + line.len(),
                byte_end: byte_offset + line.len() + 1,
                line_index: line_idx,
                x_logical: line.len() as f32 * char_width,
            });
        }
        byte_offset += line.len() + 1; // +1 for newline
    }

    boundaries
}

/// Setup TextArea for auto-height mode (no scrolling).
fn setup_textarea_auto_height(text: &str) -> TextArea {
    let mut textarea = TextArea::new().with_text(text);
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_enabled());
    textarea.set_boundaries_for_test(make_single_line_boundaries(text));
    textarea.set_cached_doc_len_for_test(text.len()); // K.INV1: satisfy freshness guard
    textarea.set_caret_visible_for_test(true);
    // Auto-height: viewport == content
    let line_count = text.lines().count().max(1);
    textarea.set_lines_for_test(line_count, 20.0);
    let content_height = line_count as f32 * 20.0;
    let widget_rect = RectF::new(0.0, 0.0, 300.0, content_height + 16.0); // +16 for padding
    textarea.set_widget_rect_for_test(widget_rect);
    textarea.set_scroll_state_for_test(content_height, content_height, 0.0);
    textarea
}

// ============================================================================
// T-K.1 — ENTER at start of document
// ============================================================================

/// K.INV2: Newline at byte 0 must work.
/// After ENTER at start, cursor must be at byte 1.
#[test]
fn tk1_enter_at_document_start() {
    let mut textarea = setup_textarea_auto_height("abc");
    // Position cursor at start
    textarea.set_cursor_for_test(0);

    let cursor_before = textarea.cursor_byte_pos_for_test();
    assert_eq!(cursor_before, 0, "Setup: cursor should be at 0");

    let mut cx = test_event_context();

    // Press Enter
    let result = textarea.handle_event(&mut cx, &key_down(KeyCode::Enter), EventPhase::Target);

    assert!(result, "T-K.1: Enter key should be consumed");

    // After Enter, document should be "\nabc" (4 bytes)
    // Cursor should be at byte 1 (after the newline)
    let cursor_after = textarea.cursor_byte_pos_for_test();
    assert_eq!(
        cursor_after, 1,
        "T-K.1: After ENTER at start, cursor must be at byte 1, got {}",
        cursor_after
    );

    // Document should have newline at start
    assert!(
        textarea.text().starts_with('\n'),
        "T-K.1: Document should start with newline"
    );
}

// ============================================================================
// T-K.2 — ENTER twice on same line
// ============================================================================

/// K.INV2: Two consecutive ENTERs must both work.
/// Each ENTER advances cursor by 1.
#[test]
fn tk2_enter_twice_on_same_line() {
    let mut textarea = setup_textarea_auto_height("abc");
    // Position cursor at end
    textarea.set_cursor_for_test(3); // "abc" = 3 bytes

    let mut cx = test_event_context();

    // First Enter
    textarea.handle_event(&mut cx, &key_down(KeyCode::Enter), EventPhase::Target);
    let cursor_after_first = textarea.cursor_byte_pos_for_test();
    assert_eq!(
        cursor_after_first, 4,
        "T-K.2: After first ENTER, cursor should be at 4 (abc\\n|), got {}",
        cursor_after_first
    );

    // Rebuild boundaries for new document state (simulate layout pass)
    // Document is now "abc\n" (4 bytes)
    let text_after_first = textarea.text().to_string();
    let lines_after_first: Vec<&str> = text_after_first.lines().collect();
    let new_boundaries = make_multiline_boundaries(&lines_after_first);
    textarea.set_boundaries_for_test(new_boundaries);
    textarea.set_lines_for_test(lines_after_first.len().max(2), 20.0);

    // Second Enter (at start of new empty line)
    textarea.handle_event(&mut cx, &key_down(KeyCode::Enter), EventPhase::Target);
    let cursor_after_second = textarea.cursor_byte_pos_for_test();

    assert_eq!(
        cursor_after_second, 5,
        "T-K.2: After second ENTER, cursor should be at 5 (abc\\n\\n|), got {}",
        cursor_after_second
    );

    // Document should have two newlines
    let text = textarea.text();
    assert_eq!(
        text.matches('\n').count(),
        2,
        "T-K.2: Document should have 2 newlines, got {:?}",
        text
    );
}

// ============================================================================
// T-K.3 — Selection across many lines (auto-height mode)
// ============================================================================

/// K.INV4: Selection rects must be computed for all lines in auto-height mode.
/// No line should be incorrectly skipped due to viewport clipping.
#[test]
fn tk3_selection_across_many_lines_auto_height() {
    let lines = vec!["line1", "line2", "line3", "line4", "line5"];
    let text = lines.join("\n");

    let mut textarea = TextArea::new().with_text(&text);
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_enabled());

    let boundaries = make_multiline_boundaries(&lines);
    textarea.set_boundaries_for_test(boundaries);
    textarea.set_cached_doc_len_for_test(text.len()); // K.INV1: satisfy freshness guard
    textarea.set_lines_for_test(lines.len(), 20.0);

    // Auto-height setup: viewport == content
    let content_height = lines.len() as f32 * 20.0;
    let widget_rect = RectF::new(0.0, 0.0, 300.0, content_height + 16.0);
    textarea.set_widget_rect_for_test(widget_rect);
    textarea.set_scroll_state_for_test(content_height, content_height, 0.0);
    textarea.set_caret_visible_for_test(true);

    // Select from start of line 1 to end of line 5
    // line1 = bytes 0-5, line2 = bytes 6-11, ..., line5 = bytes 24-29
    textarea.set_selection_for_test(0, 29); // Full selection

    // Get selection rects (should have 5 rects, one per line)
    let scroll_y = 0.0; // Auto-height mode
    let rects = textarea.selection_rects_for_test(scroll_y);

    assert_eq!(
        rects.len(),
        5,
        "T-K.3: Should have 5 selection rects (one per line) in auto-height mode, got {}",
        rects.len()
    );

    // All rects should have positive height
    for (i, rect) in rects.iter().enumerate() {
        assert!(
            rect.height > 0.0,
            "T-K.3: Selection rect {} should have positive height",
            i
        );
    }
}

// ============================================================================
// T-K.4 — Caret after newline at end of document
// ============================================================================

/// K.INV2: Newline at end of document must position caret correctly.
/// Caret must be on the new empty line.
#[test]
fn tk4_caret_after_newline_at_end() {
    let mut textarea = setup_textarea_auto_height("abc");
    // Position cursor at end
    textarea.set_cursor_for_test(3);

    let mut cx = test_event_context();

    // Press Enter
    textarea.handle_event(&mut cx, &key_down(KeyCode::Enter), EventPhase::Target);

    let cursor_after = textarea.cursor_byte_pos_for_test();
    assert_eq!(
        cursor_after, 4,
        "T-K.4: After ENTER at end, cursor must be at byte 4 (after newline), got {}",
        cursor_after
    );

    // Document should be "abc\n"
    assert_eq!(
        textarea.text(),
        "abc\n",
        "T-K.4: Document should be 'abc\\n'"
    );

    // Cursor should be at the end position (byte 4)
    assert_eq!(
        cursor_after,
        textarea.text().len(),
        "T-K.4: Cursor should be at document end"
    );
}

// ============================================================================
// T-K.5 — No caret teleportation
// ============================================================================

/// K.INV3: Caret must never jump to unexpected positions.
/// Text insertion must advance caret by exactly text length.
#[test]
fn tk5_no_caret_teleportation_on_insert() {
    let mut cx = test_event_context();

    // Test insertion at various positions
    let test_cases = [
        (0, "x", 1),  // Insert at start
        (1, "y", 2),  // Insert in middle
        (3, "z", 4),  // Insert at end (after "abc")
        (2, "XY", 4), // Insert multi-char
        (0, "\n", 1), // Insert newline
    ];

    for (initial_pos, insert_text, expected_pos) in test_cases {
        // Reset textarea
        let mut textarea = setup_textarea_auto_height("abc");
        textarea.set_cursor_for_test(initial_pos);

        let cursor_before = textarea.cursor_byte_pos_for_test();
        assert_eq!(cursor_before, initial_pos);

        // Insert text
        textarea.handle_event(&mut cx, &text_input(insert_text), EventPhase::Target);

        let cursor_after = textarea.cursor_byte_pos_for_test();
        assert_eq!(
            cursor_after,
            expected_pos,
            "T-K.5: Insert '{}' at pos {}: expected cursor at {}, got {}",
            insert_text.escape_default(),
            initial_pos,
            expected_pos,
            cursor_after
        );
    }
}

// ============================================================================
// T-K.6 — Backspace at various positions
// ============================================================================

/// K.INV1/K.INV3: Backspace must work at all positions without teleportation.
#[test]
fn tk6_backspace_no_teleportation() {
    let mut cx = test_event_context();

    // Test backspace at various positions
    let test_cases = [
        ("abc", 3, 2, "ab"),  // Backspace at end
        ("abc", 2, 1, "ac"),  // Backspace in middle
        ("abc", 1, 0, "bc"),  // Backspace near start
        ("abc", 0, 0, "abc"), // Backspace at start (no-op)
    ];

    for (initial_text, initial_pos, expected_pos, expected_text) in test_cases {
        let mut textarea = setup_textarea_auto_height(initial_text);
        textarea.set_cursor_for_test(initial_pos);

        textarea.handle_event(&mut cx, &key_down(KeyCode::Backspace), EventPhase::Target);

        let cursor_after = textarea.cursor_byte_pos_for_test();
        assert_eq!(
            cursor_after, expected_pos,
            "T-K.6: Backspace at pos {} in '{}': expected cursor at {}, got {}",
            initial_pos, initial_text, expected_pos, cursor_after
        );

        assert_eq!(
            textarea.text(),
            expected_text,
            "T-K.6: Backspace at pos {} in '{}': expected text '{}'",
            initial_pos,
            initial_text,
            expected_text
        );
    }
}

// ============================================================================
// T-K.7 — Delete newline behavior
// ============================================================================

/// K.INV2: Delete on newline must join lines correctly.
#[test]
fn tk7_delete_newline() {
    let lines = vec!["abc", "def"];
    let text = lines.join("\n"); // "abc\ndef"

    let mut textarea = TextArea::new().with_text(&text);
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_enabled());
    textarea.set_boundaries_for_test(make_multiline_boundaries(&lines));
    textarea.set_cached_doc_len_for_test(text.len()); // K.INV1: satisfy freshness guard
    textarea.set_lines_for_test(2, 20.0);
    textarea.set_caret_visible_for_test(true);

    // Auto-height setup
    let content_height = 40.0;
    let widget_rect = RectF::new(0.0, 0.0, 300.0, content_height + 16.0);
    textarea.set_widget_rect_for_test(widget_rect);
    textarea.set_scroll_state_for_test(content_height, content_height, 0.0);

    // Position cursor at end of first line (before newline)
    textarea.set_cursor_for_test(3); // After "abc", before "\n"

    let mut cx = test_event_context();

    // Press Delete (should delete the newline)
    textarea.handle_event(&mut cx, &key_down(KeyCode::Delete), EventPhase::Target);

    // Cursor should stay at position 3
    let cursor_after = textarea.cursor_byte_pos_for_test();
    assert_eq!(
        cursor_after, 3,
        "T-K.7: After deleting newline, cursor should remain at 3, got {}",
        cursor_after
    );

    // Document should be "abcdef" (joined lines)
    assert_eq!(textarea.text(), "abcdef", "T-K.7: Lines should be joined");
}
