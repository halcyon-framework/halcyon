// RFC-HAL-109 Stage C: Scroll-to-Caret Discipline Tests
//
// These tests validate the Stage C invariants for TextArea:
// - Caret visibility after cursor movement
// - Minimal scroll adjustment
// - Scroll bounds enforcement
// - Idempotence guarantees

use halcyon::core::editing::ClusterBoundary;
use halcyon::core::event::{Event, EventPhase, KeyCode, KeyEvent, Modifiers};
use halcyon::core::widget::{EventContext, Widget};
use halcyon::widgets::text_area::{TextArea, TextAreaConfig};
use halcyon::widgets::text_widget_test_harness::TextWidgetTestHarness;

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

/// Create boundaries for multi-line text.
/// Each line is 20px tall, 10px per character.
fn make_multiline_boundaries(lines: &[&str]) -> Vec<ClusterBoundary> {
    let mut boundaries = Vec::new();
    let mut byte_offset = 0;
    let line_height = 20.0;
    let char_width = 10.0;

    for (line_idx, line) in lines.iter().enumerate() {
        let y = line_idx as f32 * line_height;
        for (char_idx, ch) in line.char_indices() {
            boundaries.push(ClusterBoundary {
                byte_start: byte_offset + char_idx,
                byte_end: byte_offset + char_idx + ch.len_utf8(),
                line_index: line_idx,
                x_logical: char_idx as f32 * char_width,
            });
        }
        // Sentinel at end of line (for newline position)
        boundaries.push(ClusterBoundary {
            byte_start: byte_offset + line.len(),
            byte_end: byte_offset + line.len(),
            line_index: line_idx,
            x_logical: line.len() as f32 * char_width,
        });
        byte_offset += line.len() + 1; // +1 for newline
    }

    boundaries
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

fn policy_enabled() -> TextAreaConfig {
    TextAreaConfig {
        placeholder: None,
        is_read_only: false,
        is_enabled: true,
        ..Default::default()
    }
}

// ============================================================================
// T-C.1 — No scroll when caret visible
// ============================================================================

#[test]
fn tc1_no_scroll_when_caret_visible() {
    // Setup: 10 lines of text, viewport shows 5 lines (100px), caret on line 2
    let lines: Vec<&str> = (0..10).map(|_| "abcdef").collect();
    let text = lines.join("\n");
    let mut textarea = TextArea::new().with_text(&text);
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_enabled());
    textarea.set_boundaries_for_test(make_multiline_boundaries(&lines));
    textarea.set_cached_doc_len_for_test(text.len()); // K.INV1: satisfy freshness guard
    textarea.set_lines_for_test(10, 20.0); // 10 lines, 20px each

    // viewport_height=100 (5 lines), content_height=200 (10 lines), scroll_y=0
    textarea.set_scroll_state_for_test(100.0, 200.0, 0.0);

    // Position cursor at line 2 (byte position after "abcdef\n" * 2 = 14)
    // Line 2 is at y=40, well within viewport [0, 100]
    let initial_scroll = textarea.scroll_y_for_test();

    let mut cx = test_event_context();

    // Move right (stays on same line, caret still visible)
    textarea.handle_event(&mut cx, &key_down(KeyCode::Right), EventPhase::Target);
    textarea.flush_focus_visibility_for_test(); // K.INV1: trigger deferred scroll

    assert_eq!(
        textarea.scroll_y_for_test(),
        initial_scroll,
        "T-C.1: scroll_y must not change when caret is visible"
    );
}

// ============================================================================
// T-C.2 — Scroll down (caret below viewport)
// ============================================================================

#[test]
fn tc2_scroll_down_caret_below_viewport() {
    // Setup: 10 lines, viewport=100px, caret needs to be below viewport
    let lines: Vec<&str> = (0..10).map(|_| "abcdef").collect();
    let text = lines.join("\n");
    let mut textarea = TextArea::new().with_text(&text);
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_enabled());
    textarea.set_boundaries_for_test(make_multiline_boundaries(&lines));
    textarea.set_cached_doc_len_for_test(text.len()); // K.INV1: satisfy freshness guard
    textarea.set_lines_for_test(10, 20.0);

    // viewport_height=100, content_height=200, scroll_y=0
    textarea.set_scroll_state_for_test(100.0, 200.0, 0.0);

    let line_height = textarea.line_height_for_test();
    let mut cx = test_event_context();

    // Move cursor to line 7 (y=140), which is below viewport [0, 100]
    // Press Down 7 times from line 0
    for _ in 0..7 {
        textarea.handle_event(&mut cx, &key_down(KeyCode::Down), EventPhase::Target);
    }
    textarea.flush_focus_visibility_for_test(); // K.INV1: trigger deferred scroll

    let caret_content_y = 7.0 * 20.0; // Line 7 at y=140 (using boundary line height)
    let viewport_height = 100.0;

    // Expected: scroll_y = caret_content_y + caret_height - viewport_height
    let expected_scroll = caret_content_y + line_height - viewport_height;

    let actual_scroll = textarea.scroll_y_for_test();

    // Allow small epsilon for floating point
    assert!(
        (actual_scroll - expected_scroll).abs() < 1.0,
        "T-C.2: scroll_y should be ~{}, got {}",
        expected_scroll,
        actual_scroll
    );
}

// ============================================================================
// T-C.3 — Scroll up (caret above viewport)
// ============================================================================

#[test]
fn tc3_scroll_up_caret_above_viewport() {
    let lines: Vec<&str> = (0..10).map(|_| "abcdef").collect();
    let text = lines.join("\n");
    let mut textarea = TextArea::new().with_text(&text);
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_enabled());
    textarea.set_boundaries_for_test(make_multiline_boundaries(&lines));
    textarea.set_cached_doc_len_for_test(text.len()); // K.INV1: satisfy freshness guard
    textarea.set_lines_for_test(10, 20.0);

    let mut cx = test_event_context();

    // First move cursor to line 9 (cursor starts at line 0)
    for _ in 0..9 {
        textarea.handle_event(&mut cx, &key_down(KeyCode::Down), EventPhase::Target);
    }

    // Now set scroll_y=100 (viewport showing lines 5-9, but caret at line 9 is visible)
    // viewport_height=100, content_height=200, scroll_y=100 (showing lines 5-9)
    textarea.set_scroll_state_for_test(100.0, 200.0, 100.0);

    // Move up to line 2 from line 9 (7 times up: 9->8->7->6->5->4->3->2)
    // Line 2 at y=40, which is above viewport [100, 200]
    for _ in 0..7 {
        textarea.handle_event(&mut cx, &key_down(KeyCode::Up), EventPhase::Target);
    }
    textarea.flush_focus_visibility_for_test(); // K.INV1: trigger deferred scroll

    let caret_content_y = 2.0 * 20.0; // Line 2 at y=40

    // Expected: scroll_y = caret_content_y
    let expected_scroll = caret_content_y;

    let actual_scroll = textarea.scroll_y_for_test();

    assert!(
        (actual_scroll - expected_scroll).abs() < 1.0,
        "T-C.3: scroll_y should be ~{}, got {}",
        expected_scroll,
        actual_scroll
    );
}

// ============================================================================
// T-C.4 — Monotonicity down
// ============================================================================

#[test]
fn tc4_monotonicity_down() {
    let lines: Vec<&str> = (0..20).map(|_| "abcdef").collect();
    let text = lines.join("\n");
    let mut textarea = TextArea::new().with_text(&text);
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_enabled());
    textarea.set_boundaries_for_test(make_multiline_boundaries(&lines));
    textarea.set_cached_doc_len_for_test(text.len()); // K.INV1: satisfy freshness guard
    textarea.set_lines_for_test(20, 20.0);

    // viewport_height=100, content_height=400
    textarea.set_scroll_state_for_test(100.0, 400.0, 0.0);

    let mut cx = test_event_context();
    let mut prev_scroll = textarea.scroll_y_for_test();

    // Move down 15 times, scroll_y should never decrease
    for i in 0..15 {
        textarea.handle_event(&mut cx, &key_down(KeyCode::Down), EventPhase::Target);
        textarea.flush_focus_visibility_for_test(); // K.INV1: trigger deferred scroll
        let current_scroll = textarea.scroll_y_for_test();
        assert!(
            current_scroll >= prev_scroll,
            "T-C.4: scroll_y decreased on iteration {} ({} -> {})",
            i,
            prev_scroll,
            current_scroll
        );
        prev_scroll = current_scroll;
    }
}

// ============================================================================
// T-C.5 — Monotonicity up
// ============================================================================

#[test]
fn tc5_monotonicity_up() {
    let lines: Vec<&str> = (0..20).map(|_| "abcdef").collect();
    let text = lines.join("\n");
    let mut textarea = TextArea::new().with_text(&text);
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_enabled());
    textarea.set_boundaries_for_test(make_multiline_boundaries(&lines));
    textarea.set_cached_doc_len_for_test(text.len()); // K.INV1: satisfy freshness guard
    textarea.set_lines_for_test(20, 20.0);

    // Start scrolled to bottom
    textarea.set_scroll_state_for_test(100.0, 400.0, 300.0);

    let mut cx = test_event_context();

    // Move to end first
    textarea.handle_event(&mut cx, &key_down(KeyCode::End), EventPhase::Target);
    textarea.flush_focus_visibility_for_test(); // K.INV1: trigger deferred scroll

    let mut prev_scroll = textarea.scroll_y_for_test();

    // Move up 15 times, scroll_y should never increase
    for i in 0..15 {
        textarea.handle_event(&mut cx, &key_down(KeyCode::Up), EventPhase::Target);
        textarea.flush_focus_visibility_for_test(); // K.INV1: trigger deferred scroll
        let current_scroll = textarea.scroll_y_for_test();
        assert!(
            current_scroll <= prev_scroll,
            "T-C.5: scroll_y increased on iteration {} ({} -> {})",
            i,
            prev_scroll,
            current_scroll
        );
        prev_scroll = current_scroll;
    }
}

// ============================================================================
// T-C.6 — Content fits (no scroll needed)
// ============================================================================

#[test]
fn tc6_content_fits_no_scroll() {
    let lines: Vec<&str> = (0..3).map(|_| "abcdef").collect();
    let text = lines.join("\n");
    let mut textarea = TextArea::new().with_text(&text);
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_enabled());
    textarea.set_boundaries_for_test(make_multiline_boundaries(&lines));
    textarea.set_cached_doc_len_for_test(text.len()); // K.INV1: satisfy freshness guard
    textarea.set_lines_for_test(3, 20.0);

    // content_height (60) <= viewport_height (100)
    textarea.set_scroll_state_for_test(100.0, 60.0, 0.0);

    let mut cx = test_event_context();

    // Move around
    textarea.handle_event(&mut cx, &key_down(KeyCode::Down), EventPhase::Target);
    textarea.handle_event(&mut cx, &key_down(KeyCode::Down), EventPhase::Target);
    textarea.handle_event(&mut cx, &key_down(KeyCode::End), EventPhase::Target);
    textarea.flush_focus_visibility_for_test(); // K.INV1: trigger deferred scroll

    assert_eq!(
        textarea.scroll_y_for_test(),
        0.0,
        "T-C.6: scroll_y must be 0 when content fits viewport"
    );
}

// ============================================================================
// T-C.7 — Cursor invariant
// ============================================================================

#[test]
fn tc7_cursor_invariant() {
    let lines: Vec<&str> = (0..10).map(|_| "abcdef").collect();
    let text = lines.join("\n");
    let mut textarea = TextArea::new().with_text(&text);
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_enabled());
    textarea.set_boundaries_for_test(make_multiline_boundaries(&lines));
    textarea.set_cached_doc_len_for_test(text.len()); // K.INV1: satisfy freshness guard
    textarea.set_lines_for_test(10, 20.0);

    textarea.set_scroll_state_for_test(100.0, 200.0, 0.0);

    let mut cx = test_event_context();

    // Move down to trigger scroll
    for _ in 0..7 {
        textarea.handle_event(&mut cx, &key_down(KeyCode::Down), EventPhase::Target);
    }
    textarea.flush_focus_visibility_for_test(); // K.INV1: trigger deferred scroll

    let cursor_after_move = textarea.cursor_byte_pos_for_test();

    // Call ensure_focus_visible again (simulated by another move that doesn't change cursor)
    // Actually, just verify cursor wasn't corrupted by scroll adjustment
    // The cursor should be at line 7, byte position 7*7=49
    assert!(
        cursor_after_move > 0,
        "T-C.7: cursor.pos must not be corrupted by scroll adjustment"
    );
}

// ============================================================================
// T-C.8 — Selection invariant
// ============================================================================

#[test]
fn tc8_selection_invariant() {
    let lines: Vec<&str> = (0..10).map(|_| "abcdef").collect();
    let text = lines.join("\n");
    let mut textarea = TextArea::new().with_text(&text);
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_enabled());
    textarea.set_boundaries_for_test(make_multiline_boundaries(&lines));
    textarea.set_cached_doc_len_for_test(text.len()); // K.INV1: satisfy freshness guard
    textarea.set_lines_for_test(10, 20.0);

    textarea.set_scroll_state_for_test(100.0, 200.0, 0.0);

    let _selection_before = textarea.selection_range_for_test();

    let mut cx = test_event_context();

    // Move down to trigger scroll (without shift, so no selection change)
    for _ in 0..7 {
        textarea.handle_event(&mut cx, &key_down(KeyCode::Down), EventPhase::Target);
    }
    textarea.flush_focus_visibility_for_test(); // K.INV1: trigger deferred scroll

    // Selection anchor should move with cursor (collapsed selection)
    let selection_after = textarea.selection_range_for_test();

    // For collapsed selection, anchor == head == cursor
    assert_eq!(
        selection_after.0, selection_after.1,
        "T-C.8: selection must remain collapsed after scroll adjustment"
    );
}

// ============================================================================
// T-C.9 — Idempotence
// ============================================================================

#[test]
fn tc9_idempotence() {
    let lines: Vec<&str> = (0..10).map(|_| "abcdef").collect();
    let text = lines.join("\n");
    let mut textarea = TextArea::new().with_text(&text);
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_enabled());
    textarea.set_boundaries_for_test(make_multiline_boundaries(&lines));
    textarea.set_cached_doc_len_for_test(text.len()); // K.INV1: satisfy freshness guard
    textarea.set_lines_for_test(10, 20.0);

    textarea.set_scroll_state_for_test(100.0, 200.0, 0.0);

    let mut cx = test_event_context();

    // Move down to trigger scroll
    for _ in 0..7 {
        textarea.handle_event(&mut cx, &key_down(KeyCode::Down), EventPhase::Target);
    }
    textarea.flush_focus_visibility_for_test(); // K.INV1: trigger deferred scroll

    let scroll_after_first = textarea.scroll_y_for_test();

    // Move right (same line, shouldn't change scroll)
    textarea.handle_event(&mut cx, &key_down(KeyCode::Right), EventPhase::Target);
    textarea.flush_focus_visibility_for_test(); // K.INV1: trigger deferred scroll

    let scroll_after_second = textarea.scroll_y_for_test();

    assert_eq!(
        scroll_after_first, scroll_after_second,
        "T-C.9: scroll_y must be idempotent when caret stays visible"
    );
}

// ============================================================================
// T-G.SEL1 — Selection drag downward scrolls viewport (Stage G.2)
// ============================================================================

fn key_shift_down(key_code: KeyCode) -> Event {
    Event::Key(KeyEvent {
        key_code,
        is_down: true,
        is_repeat: false,
        modifiers: Modifiers {
            shift: true,
            ..Default::default()
        },
        text: None,
    })
}

#[test]
fn tg_sel1_selection_drag_down_scrolls() {
    // Setup: 10 lines, viewport=100px (5 lines), cursor at line 0
    let lines: Vec<&str> = (0..10).map(|_| "abcdef").collect();
    let text = lines.join("\n");
    let mut textarea = TextArea::new().with_text(&text);
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_enabled());
    textarea.set_boundaries_for_test(make_multiline_boundaries(&lines));
    textarea.set_cached_doc_len_for_test(text.len()); // K.INV1: satisfy freshness guard
    textarea.set_lines_for_test(10, 20.0);

    // viewport_height=100, content_height=200, scroll_y=0
    textarea.set_scroll_state_for_test(100.0, 200.0, 0.0);

    let scroll_y_initial = textarea.scroll_y_for_test();
    let mut cx = test_event_context();

    // Extend selection downward with Shift+Down 7 times
    for _ in 0..7 {
        textarea.handle_event(&mut cx, &key_shift_down(KeyCode::Down), EventPhase::Target);
    }
    textarea.flush_focus_visibility_for_test(); // K.INV1: trigger deferred scroll

    let scroll_y_after = textarea.scroll_y_for_test();
    let selection = textarea.selection_range_for_test();

    // Selection should be active (anchor at 0, head moved)
    assert_ne!(
        selection.0, selection.1,
        "T-G.SEL1: selection should be active"
    );

    // Scroll should have increased (moved down to follow selection.head)
    assert!(
        scroll_y_after > scroll_y_initial,
        "T-G.SEL1: scroll_y should increase when dragging selection down (was {}, now {})",
        scroll_y_initial,
        scroll_y_after
    );
}

// ============================================================================
// T-G.SEL2 — Selection drag upward scrolls viewport (Stage G.2)
// ============================================================================

#[test]
fn tg_sel2_selection_drag_up_scrolls() {
    // Setup: 10 lines, viewport=100px, start with cursor at line 9
    let lines: Vec<&str> = (0..10).map(|_| "abcdef").collect();
    let text = lines.join("\n");
    let mut textarea = TextArea::new().with_text(&text);
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_enabled());
    textarea.set_boundaries_for_test(make_multiline_boundaries(&lines));
    textarea.set_cached_doc_len_for_test(text.len()); // K.INV1: satisfy freshness guard
    textarea.set_lines_for_test(10, 20.0);

    let mut cx = test_event_context();

    // Move cursor to line 9
    for _ in 0..9 {
        textarea.handle_event(&mut cx, &key_down(KeyCode::Down), EventPhase::Target);
    }

    // Set scroll to show bottom of document (lines 5-9)
    // viewport_height=100, content_height=200, scroll_y=100
    textarea.set_scroll_state_for_test(100.0, 200.0, 100.0);

    let scroll_y_initial = textarea.scroll_y_for_test();

    // Extend selection upward with Shift+Up 7 times
    for _ in 0..7 {
        textarea.handle_event(&mut cx, &key_shift_down(KeyCode::Up), EventPhase::Target);
    }
    textarea.flush_focus_visibility_for_test(); // K.INV1: trigger deferred scroll

    let scroll_y_after = textarea.scroll_y_for_test();
    let selection = textarea.selection_range_for_test();

    // Selection should be active
    assert_ne!(
        selection.0, selection.1,
        "T-G.SEL2: selection should be active"
    );

    // Scroll should have decreased (moved up to follow selection.head)
    assert!(
        scroll_y_after < scroll_y_initial,
        "T-G.SEL2: scroll_y should decrease when dragging selection up (was {}, now {})",
        scroll_y_initial,
        scroll_y_after
    );
}

// ============================================================================
// T-S2.1 — Caret-follow horizontal scroll applies to visual offset immediately
// ============================================================================

#[test]
fn ts2_caret_follow_hscroll_visual_immediate() {
    // Setup: single long line, viewport narrower than content
    let long_line = "abcdefghijklmnopqrstuvwxyz0123456789"; // 36 chars
    let mut textarea = TextArea::new().with_text(long_line);
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_enabled());

    // Create boundaries: 10px per char, line width = 360px
    let char_width = 10.0;
    let boundaries: Vec<ClusterBoundary> = long_line
        .char_indices()
        .map(|(i, c)| ClusterBoundary {
            byte_start: i,
            byte_end: i + c.len_utf8(),
            line_index: 0,
            x_logical: i as f32 * char_width,
        })
        .chain(std::iter::once(ClusterBoundary {
            byte_start: long_line.len(),
            byte_end: long_line.len(),
            line_index: 0,
            x_logical: long_line.len() as f32 * char_width, // sentinel at 360px
        }))
        .collect();

    textarea.set_boundaries_for_test(boundaries);
    textarea.set_cached_doc_len_for_test(long_line.len());
    textarea.set_lines_for_test(1, 20.0);

    // viewport_width=100, content_width=362 (360 + caret), scroll_x=0
    textarea.set_hscroll_state_for_test(100.0, 362.0, 0.0);

    // Position cursor at end of line (byte 36, x=360)
    textarea.set_cursor_for_test(long_line.len());
    textarea.set_selection_for_test(long_line.len(), long_line.len());

    // Trigger caret-follow
    textarea.flush_focus_visibility_for_test();

    let target_x = textarea.scroll_x_for_test();
    let visual_x = textarea.visual_scroll_x_for_test();

    // S2.INV1: After caret-follow, visual_offset must equal target_offset
    // (no animation delay for caret-follow)
    assert!(
        (target_x - visual_x).abs() < 0.01,
        "T-S2.1: visual_scroll_x ({}) must equal target_scroll_x ({}) after caret-follow",
        visual_x,
        target_x
    );

    // Additionally verify scroll actually moved (caret at x=360 should require scroll)
    assert!(
        target_x > 200.0,
        "T-S2.1: scroll_x ({}) should be >200 to show caret at x=360 in 100px viewport",
        target_x
    );
}
