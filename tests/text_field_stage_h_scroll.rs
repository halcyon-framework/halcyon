// RFC-HAL-109 Stage H.1: TextField Horizontal Scroll Tests
//
// These tests validate the Stage H invariants for TextField:
// - Focus X visibility after cursor/selection changes (INV-H.VIS1)
// - Scroll idempotence (INV-H.VIS2)
// - Scroll monotonicity (INV-H.VIS3)
// - No overscroll (INV-H.VIS4)
// - Single focus target (INV-H.FOCUS1)

use halcyon::core::editing::ClusterBoundary;
use halcyon::widgets::text_field::{TextField, TextFieldConfig};
use halcyon::widgets::text_widget_test_harness::TextWidgetTestHarness;

// ============================================================================
// Test Helpers
// ============================================================================

fn policy_enabled() -> TextFieldConfig {
    TextFieldConfig {
        placeholder: None,
        is_password: false,
        select_all_on_focus: false,
        commit_on_enter: false,
        max_len_bytes: None,
        is_read_only: false,
        is_enabled: true,
    }
}

/// Create boundaries for single-line text.
/// Each character is 10px wide (simple monospace assumption).
fn make_single_line_boundaries(text: &str) -> Vec<ClusterBoundary> {
    let mut boundaries = Vec::new();
    let char_width = 10.0;

    for (char_idx, ch) in text.char_indices() {
        boundaries.push(ClusterBoundary {
            byte_start: char_idx,
            byte_end: char_idx + ch.len_utf8(),
            line_index: 0,
            x_logical: char_idx as f32 * char_width,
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

// ============================================================================
// T-H.1 — Caret scrolls right when moving beyond viewport
// ============================================================================

#[test]
fn th1_caret_scrolls_right_beyond_viewport() {
    // Setup: 30 chars of text (300px), viewport 100px wide, caret at start
    let text = "abcdefghijklmnopqrstuvwxyz1234";
    let mut textfield = TextField::new().with_text(text);
    textfield.set_focused_for_test(true);
    textfield.set_config_for_test(policy_enabled());
    textfield.set_boundaries_for_test(make_single_line_boundaries(text));

    // Viewport is 100px, content is 300px
    // CARET_MARGIN is 4.0, so effective visible range is [4, 94]
    let viewport_width = 100.0;

    // Start with scroll_x = 0, cursor at position 0
    textfield.set_scroll_x_for_test(0.0);
    textfield.set_cursor_pos_for_test(0);

    let scroll_before = textfield.scroll_x_for_test();
    assert!(scroll_before.abs() < 0.001, "Initial scroll_x should be 0");

    // Move cursor to position 15 (x = 150px, beyond viewport)
    textfield.set_cursor_pos_for_test(15);
    textfield.ensure_visible_for_test(viewport_width);

    let scroll_after = textfield.scroll_x_for_test();
    assert!(
        scroll_after > scroll_before,
        "T-H.1: scroll_x should increase when caret moves right beyond viewport (was {}, now {})",
        scroll_before,
        scroll_after
    );

    // Verify caret is now visible (x=150 should be within viewport after scroll)
    let caret_viewport_x = 150.0 - scroll_after;
    assert!(
        caret_viewport_x >= 4.0 && caret_viewport_x <= 94.0,
        "T-H.1: caret should be visible after scroll (viewport_x = {})",
        caret_viewport_x
    );
}

// ============================================================================
// T-H.2 — Caret scrolls left when moving back beyond left edge
// ============================================================================

#[test]
fn th2_caret_scrolls_left_beyond_viewport() {
    // Setup: 30 chars of text (300px), viewport 100px, start scrolled right
    let text = "abcdefghijklmnopqrstuvwxyz1234";
    let mut textfield = TextField::new().with_text(text);
    textfield.set_focused_for_test(true);
    textfield.set_config_for_test(policy_enabled());
    textfield.set_boundaries_for_test(make_single_line_boundaries(text));

    let viewport_width = 100.0;

    // Start scrolled to show end of text (scroll_x = 100, showing chars 10-20)
    textfield.set_scroll_x_for_test(100.0);
    // Cursor at position 15 (visible at x=150-100=50)
    textfield.set_cursor_pos_for_test(15);

    let scroll_before = textfield.scroll_x_for_test();

    // Move cursor to position 5 (x = 50px, but with scroll_x=100 it's at -50, off-screen left)
    textfield.set_cursor_pos_for_test(5);
    textfield.ensure_visible_for_test(viewport_width);

    let scroll_after = textfield.scroll_x_for_test();
    assert!(
        scroll_after < scroll_before,
        "T-H.2: scroll_x should decrease when caret moves left beyond viewport (was {}, now {})",
        scroll_before,
        scroll_after
    );

    // Verify caret is now visible
    let caret_viewport_x = 50.0 - scroll_after;
    assert!(
        caret_viewport_x >= 4.0 && caret_viewport_x <= 94.0,
        "T-H.2: caret should be visible after scroll (viewport_x = {})",
        caret_viewport_x
    );
}

// ============================================================================
// T-H.SEL1 — Selection extend right scrolls following selection.head
// ============================================================================

#[test]
fn th_sel1_selection_extend_right_scrolls() {
    // Setup: 30 chars of text, viewport 100px
    let text = "abcdefghijklmnopqrstuvwxyz1234";
    let mut textfield = TextField::new().with_text(text);
    textfield.set_focused_for_test(true);
    textfield.set_config_for_test(policy_enabled());
    textfield.set_boundaries_for_test(make_single_line_boundaries(text));

    let viewport_width = 100.0;

    // Start at position 5, no selection, scroll_x = 0
    textfield.set_scroll_x_for_test(0.0);
    textfield.set_cursor_pos_for_test(5);

    let scroll_before = textfield.scroll_x_for_test();

    // Extend selection to position 20 (anchor=5, head=20)
    // head at x=200 is beyond viewport
    textfield.set_selection_for_test(5, 20);
    textfield.ensure_visible_for_test(viewport_width);

    let scroll_after = textfield.scroll_x_for_test();
    assert!(
        scroll_after > scroll_before,
        "T-H.SEL1: scroll_x should increase when selection.head moves right beyond viewport (was {}, now {})",
        scroll_before,
        scroll_after
    );

    // Verify selection.head (at x=200) is now visible
    let head_viewport_x = 200.0 - scroll_after;
    assert!(
        head_viewport_x >= 4.0 && head_viewport_x <= 94.0,
        "T-H.SEL1: selection.head should be visible after scroll (viewport_x = {})",
        head_viewport_x
    );
}

// ============================================================================
// T-H.IDEMP — Idempotence: calling ensure twice doesn't change scroll
// ============================================================================

#[test]
fn th_idemp_ensure_twice_no_change() {
    // Setup: text with caret visible
    let text = "abcdefghijklmnopqrstuvwxyz1234";
    let mut textfield = TextField::new().with_text(text);
    textfield.set_focused_for_test(true);
    textfield.set_config_for_test(policy_enabled());
    textfield.set_boundaries_for_test(make_single_line_boundaries(text));

    let viewport_width = 100.0;

    // Position caret at 5 (x=50), scroll_x=0 (caret visible)
    textfield.set_scroll_x_for_test(0.0);
    textfield.set_cursor_pos_for_test(5);

    // First ensure call
    textfield.ensure_visible_for_test(viewport_width);
    let scroll_after_first = textfield.scroll_x_for_test();

    // Second ensure call (should be idempotent)
    textfield.ensure_visible_for_test(viewport_width);
    let scroll_after_second = textfield.scroll_x_for_test();

    assert!(
        (scroll_after_first - scroll_after_second).abs() < 0.001,
        "T-H.IDEMP: calling ensure twice should not change scroll_x (first: {}, second: {})",
        scroll_after_first,
        scroll_after_second
    );
}
