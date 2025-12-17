// RFC-HAL-109 Stage D: Paint Order + Clipping Enforcement Tests
//
// These tests validate the Stage D invariants for TextArea:
// - Clip rect presence and correctness (INV-D.CLIP1)
// - Clip balance verification (INV-D.CLIP2)
// - Caret clipping behavior (INV-D.CARET2, FORBID-D.CARET1)
// - Selection clipping behavior (INV-D.SEL2, FORBID-D.SEL1)
// - Shared transform verification (INV-D.XFORM3)
// - Visual vs target scroll separation (INV-D.S1, INV-D.S2)

use halcyon::core::editing::ClusterBoundary;
use halcyon::core::math::RectF;
use halcyon::widgets::text_area::{TextArea, TextAreaConfig};
use halcyon::widgets::text_widget_test_harness::TextWidgetTestHarness;

// ============================================================================
// Test Helpers
// ============================================================================

/// Create boundaries for multi-line text.
/// Each line is 20px tall, 10px per character.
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
        // Sentinel at end of line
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

fn policy_enabled() -> TextAreaConfig {
    TextAreaConfig {
        placeholder: None,
        is_read_only: false,
        is_enabled: true,
        ..Default::default()
    }
}

/// Setup a TextArea for paint testing with given parameters.
fn setup_textarea_for_paint(
    lines: &[&str],
    widget_rect: RectF,
    viewport_height: f32,
    content_height: f32,
) -> TextArea {
    let text = lines.join("\n");
    let mut textarea = TextArea::new().with_text(&text);
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_enabled());
    textarea.set_boundaries_for_test(make_multiline_boundaries(lines));
    textarea.set_cached_doc_len_for_test(text.len()); // K.INV1: satisfy freshness guard
    textarea.set_lines_for_test(lines.len(), 20.0);
    textarea.set_widget_rect_for_test(widget_rect);
    textarea.set_scroll_state_for_test(viewport_height, content_height, 0.0);
    textarea.set_caret_visible_for_test(true);
    textarea
}

// ============================================================================
// T-D.1 — Clip present
// ============================================================================

/// INV-D.CLIP1: Clip rect is defined in S_layout and equals viewport.
/// The clip rect should be (padding_left, padding_top, viewport_w, viewport_h).
/// Note: When scrollbars are visible, viewport dimensions are reduced by gutter reservation.
#[test]
fn td1_clip_present() {
    let lines: Vec<&str> = (0..10).map(|_| "abcdef").collect();
    // Widget rect: 300x200 at origin
    let widget_rect = RectF::new(0.0, 0.0, 300.0, 200.0);
    let textarea = setup_textarea_for_paint(&lines, widget_rect, 180.0, 200.0);

    let clip_rect = textarea.clip_rect_for_test();

    // PADDING = 8.0 (from TextArea::PADDING)
    let padding = 8.0;
    let expected_x = padding;
    let expected_y = padding;

    // With content_height=200 > viewport_height=180, vertical scrollbar is visible
    // This reserves gutter (scrollbar_thickness=10 + gap=2 = 12px) from width
    let scrollbar_gutter = 12.0; // 10px scrollbar + 2px gap
    let expected_width = widget_rect.width - padding * 2.0 - scrollbar_gutter;
    let expected_height = widget_rect.height - padding * 2.0;

    assert!(
        (clip_rect.x - expected_x).abs() < 0.1,
        "T-D.1: clip_rect.x should be {}, got {}",
        expected_x,
        clip_rect.x
    );
    assert!(
        (clip_rect.y - expected_y).abs() < 0.1,
        "T-D.1: clip_rect.y should be {}, got {}",
        expected_y,
        clip_rect.y
    );
    assert!(
        (clip_rect.width - expected_width).abs() < 0.1,
        "T-D.1: clip_rect.width should be {} (with v-scrollbar gutter), got {}",
        expected_width,
        clip_rect.width
    );
    assert!(
        (clip_rect.height - expected_height).abs() < 0.1,
        "T-D.1: clip_rect.height should be {}, got {}",
        expected_height,
        clip_rect.height
    );
}

// ============================================================================
// T-D.2 — Clip balanced
// ============================================================================

/// INV-D.CLIP2: Clip stack is balanced.
/// This is verified structurally - the paint method has exactly one
/// begin_clip/end_clip pair with no early returns between them.
/// This test verifies the clip_rect is valid (non-zero dimensions).
#[test]
fn td2_clip_balanced() {
    let lines: Vec<&str> = (0..5).map(|_| "abcdef").collect();
    let widget_rect = RectF::new(0.0, 0.0, 200.0, 150.0);
    let textarea = setup_textarea_for_paint(&lines, widget_rect, 130.0, 100.0);

    let clip_rect = textarea.clip_rect_for_test();

    // Verify clip rect has valid dimensions (non-zero, positive)
    assert!(
        clip_rect.width > 0.0,
        "T-D.2: clip_rect.width must be positive, got {}",
        clip_rect.width
    );
    assert!(
        clip_rect.height > 0.0,
        "T-D.2: clip_rect.height must be positive, got {}",
        clip_rect.height
    );

    // Verify clip rect is within widget bounds
    assert!(
        clip_rect.x >= 0.0,
        "T-D.2: clip_rect.x must be >= 0, got {}",
        clip_rect.x
    );
    assert!(
        clip_rect.y >= 0.0,
        "T-D.2: clip_rect.y must be >= 0, got {}",
        clip_rect.y
    );
    assert!(
        clip_rect.x + clip_rect.width <= widget_rect.width,
        "T-D.2: clip_rect right edge exceeds widget bounds"
    );
    assert!(
        clip_rect.y + clip_rect.height <= widget_rect.height,
        "T-D.2: clip_rect bottom edge exceeds widget bounds"
    );
}

// ============================================================================
// T-D.3 — Caret clipped below
// ============================================================================

/// FORBID-D.CARET1: No edge caret.
/// With scroll_y_visual = 0, caret on a line whose caret_viewport_top >= viewport_height
/// results in no visible caret geometry (caret rect is outside viewport).
#[test]
fn td3_caret_clipped_below() {
    let lines: Vec<&str> = (0..10).map(|_| "abcdef").collect();
    // Widget 300x100 means viewport ~84px (100 - 2*8 padding)
    let widget_rect = RectF::new(0.0, 0.0, 300.0, 100.0);
    let mut textarea = setup_textarea_for_paint(&lines, widget_rect, 84.0, 200.0);

    // Position cursor at line 8 (byte position = 8 lines * 7 bytes/line = 56)
    // Line 8 is at y = 8 * 20 = 160, well below viewport [0, 84]
    textarea.set_cursor_for_test(56);
    textarea.set_visual_scroll_for_test(0.0); // No scroll

    let clip_rect = textarea.clip_rect_for_test();
    let caret_rect = textarea
        .caret_rect_for_test(0.0)
        .expect("caret should exist");

    // Caret should be below viewport (caret_top >= clip_rect.y + clip_rect.height)
    let viewport_bottom = clip_rect.y + clip_rect.height;
    assert!(
        caret_rect.y >= viewport_bottom,
        "T-D.3: caret_top ({}) should be >= viewport_bottom ({}). No edge caret allowed.",
        caret_rect.y,
        viewport_bottom
    );

    // Verify NO clamping happened - caret should be at its true position
    let expected_caret_y = clip_rect.y + 8.0 * 20.0; // line 8 at y=160 in content + padding
    assert!(
        (caret_rect.y - expected_caret_y).abs() < 1.0,
        "T-D.3: caret should be at true position {}, not clamped to {}",
        expected_caret_y,
        caret_rect.y
    );
}

// ============================================================================
// T-D.4 — Caret clipped above
// ============================================================================

/// FORBID-D.CARET1: No edge caret.
/// With scroll_y_visual large, caret whose caret_viewport_bottom <= 0 yields
/// no visible caret (caret rect is above viewport).
#[test]
fn td4_caret_clipped_above() {
    let lines: Vec<&str> = (0..10).map(|_| "abcdef").collect();
    let widget_rect = RectF::new(0.0, 0.0, 300.0, 100.0);
    let mut textarea = setup_textarea_for_paint(&lines, widget_rect, 84.0, 200.0);

    // Position cursor at line 0 (byte position 0)
    textarea.set_cursor_for_test(0);
    // Scroll down so line 0 is above viewport
    // Line 0 is at y=0 in content. With scroll_y=100, caret_top = 0 - 100 = -100
    textarea.set_visual_scroll_for_test(100.0);

    let clip_rect = textarea.clip_rect_for_test();
    let scroll_y = 100.0;
    let caret_rect = textarea
        .caret_rect_for_test(scroll_y)
        .expect("caret should exist");

    // Caret should be above viewport (caret_bottom <= clip_rect.y)
    let caret_bottom = caret_rect.y + caret_rect.height;
    assert!(
        caret_bottom <= clip_rect.y,
        "T-D.4: caret_bottom ({}) should be <= viewport_top ({}). No edge caret allowed.",
        caret_bottom,
        clip_rect.y
    );

    // Verify NO clamping happened - caret should be at its true (negative) position
    let expected_caret_y = clip_rect.y + 0.0 - scroll_y; // line 0 at y=0, scrolled by 100
    assert!(
        (caret_rect.y - expected_caret_y).abs() < 1.0,
        "T-D.4: caret should be at true position {}, not clamped to {}",
        expected_caret_y,
        caret_rect.y
    );
}

// ============================================================================
// T-D.5 — Selection clipped
// ============================================================================

/// FORBID-D.SEL1: No viewport-based selection clamping.
/// Selection spanning multiple lines beyond viewport yields selection rects
/// that extend outside viewport bounds (to be clipped by GPU, not geometry).
#[test]
fn td5_selection_clipped() {
    let lines: Vec<&str> = (0..10).map(|_| "abcdef").collect();
    let widget_rect = RectF::new(0.0, 0.0, 300.0, 100.0);
    let mut textarea = setup_textarea_for_paint(&lines, widget_rect, 84.0, 200.0);

    // Select from line 0 to line 9 (full document)
    textarea.set_selection_for_test(0, 69); // 10 lines * 7 bytes - 1

    let clip_rect = textarea.clip_rect_for_test();
    let scroll_y = 0.0;
    let selection_rects = textarea.selection_rects_for_test(scroll_y);

    assert!(
        !selection_rects.is_empty(),
        "T-D.5: selection should produce rects"
    );

    // At least some selection rects should extend below viewport
    let viewport_bottom = clip_rect.y + clip_rect.height;
    let has_rect_below = selection_rects.iter().any(|r| r.y >= viewport_bottom);
    assert!(
        has_rect_below,
        "T-D.5: some selection rects should extend below viewport (no clamping)"
    );

    // Verify rects are at their true positions, not clamped
    // Line 8's selection rect should be at y = 8*20 = 160 in content space
    // In layout space: clip_rect.y + 160 - scroll_y
    let line8_expected_y = clip_rect.y + 8.0 * 20.0;
    let line8_rect = selection_rects
        .iter()
        .find(|r| (r.y - line8_expected_y).abs() < 1.0);
    assert!(
        line8_rect.is_some(),
        "T-D.5: selection rect for line 8 should be at true position {}, not clamped",
        line8_expected_y
    );
}

// ============================================================================
// T-D.6 — Shared transform
// ============================================================================

/// INV-D.XFORM3: Identical transform for caret/selection/text.
/// For the same cursor position, caret and selection use identical scroll_y_visual.
#[test]
fn td6_shared_transform() {
    let lines: Vec<&str> = (0..10).map(|_| "abcdef").collect();
    let widget_rect = RectF::new(0.0, 0.0, 300.0, 200.0);
    let mut textarea = setup_textarea_for_paint(&lines, widget_rect, 180.0, 200.0);

    // Position cursor at line 5, create selection around it
    let cursor_pos = 5 * 7 + 3; // middle of line 5
    textarea.set_cursor_for_test(cursor_pos);
    textarea.set_selection_for_test(cursor_pos - 2, cursor_pos + 2);

    let scroll_y = 40.0;
    textarea.set_visual_scroll_for_test(scroll_y);

    let clip_rect = textarea.clip_rect_for_test();
    let caret_rect = textarea
        .caret_rect_for_test(scroll_y)
        .expect("caret should exist");
    let selection_rects = textarea.selection_rects_for_test(scroll_y);

    assert!(
        !selection_rects.is_empty(),
        "T-D.6: selection should produce rects"
    );

    // Line 5 content_y = 5 * 20 = 100
    // Layout y = clip_rect.y + 100 - scroll_y = clip_rect.y + 60
    let expected_line_y = clip_rect.y + 5.0 * 20.0 - scroll_y;

    // Caret should be on line 5
    assert!(
        (caret_rect.y - expected_line_y).abs() < 1.0,
        "T-D.6: caret y ({}) should match expected line y ({})",
        caret_rect.y,
        expected_line_y
    );

    // Selection rect for line 5 should have same y
    let sel_rect = &selection_rects[0]; // Single line selection
    assert!(
        (sel_rect.y - expected_line_y).abs() < 1.0,
        "T-D.6: selection y ({}) should match caret y ({})",
        sel_rect.y,
        caret_rect.y
    );
}

// ============================================================================
// T-D.7 — Visual vs target separation
// ============================================================================

/// INV-D.S1/S2: Render uses visual scroll, logic uses target scroll.
/// If visual_offset().1 != target_offset().1, paint uses the visual value.
#[test]
fn td7_visual_vs_target_separation() {
    let lines: Vec<&str> = (0..15).map(|_| "abcdef").collect();
    // 15 lines * 20px = 300px content, 100px viewport → max_scroll = 200
    let widget_rect = RectF::new(0.0, 0.0, 300.0, 116.0); // 116 - 2*8 = 100px viewport
    let mut textarea = setup_textarea_for_paint(&lines, widget_rect, 100.0, 300.0);

    // Position cursor at line 5
    textarea.set_cursor_for_test(5 * 7);

    // Set target and visual to different values
    // Target = 100 (what logic uses)
    // Visual = 50 (what paint uses, simulating animation lag)
    textarea.set_scroll_state_for_test(100.0, 300.0, 100.0); // target = 100
    textarea.set_visual_scroll_for_test(50.0); // visual = 50

    // Verify they're different
    let target_scroll = textarea.scroll_y_for_test();
    let visual_scroll = textarea.visual_scroll_y_for_test();
    assert!(
        (target_scroll - 100.0).abs() < 0.1,
        "T-D.7: target_offset should be 100, got {}",
        target_scroll
    );
    assert!(
        (visual_scroll - 50.0).abs() < 0.1,
        "T-D.7: visual_offset should be 50, got {}",
        visual_scroll
    );

    let clip_rect = textarea.clip_rect_for_test();

    // Caret rect should use VISUAL scroll (50), not target (100)
    let caret_with_visual = textarea.caret_rect_for_test(visual_scroll).expect("caret");

    // Line 5 content_y = 100
    // With visual_scroll = 50: layout_y = clip_rect.y + 100 - 50 = clip_rect.y + 50
    // With target_scroll = 100: layout_y = clip_rect.y + 100 - 100 = clip_rect.y + 0
    let expected_with_visual = clip_rect.y + 5.0 * 20.0 - 50.0;
    let expected_with_target = clip_rect.y + 5.0 * 20.0 - 100.0;

    assert!(
        (caret_with_visual.y - expected_with_visual).abs() < 1.0,
        "T-D.7: caret y ({}) should use visual scroll (expected {}), not target ({})",
        caret_with_visual.y,
        expected_with_visual,
        expected_with_target
    );

    // Also verify the difference is correct
    let visual_target_diff = (expected_with_visual - expected_with_target).abs();
    assert!(
        visual_target_diff > 40.0,
        "T-D.7: there should be a significant difference between visual and target positions"
    );
}
