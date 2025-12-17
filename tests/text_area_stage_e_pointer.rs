// RFC-HAL-109 Stage E: Pointer Hit-Test ↔ Caret Placement Consistency Tests
//
// These tests validate the Stage E invariants for TextArea:
// - Hit-test coordinate transform uses target_offset (INV-E.XFORM1-2)
// - No visual_offset leakage (FORBID-E.XFORM1)
// - Direct byte position assignment (INV-E.PLACE1)
// - No scroll after click (FORBID-E.4)
// - Drag maintains transform (INV-E.DRAG1)

use halcyon::core::editing::ClusterBoundary;
use halcyon::core::event::{
    Event, EventPhase, Modifiers, PointerButton, PointerEvent, PointerEventKind,
};
use halcyon::core::math::RectF;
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

/// Create a pointer down event at given local position.
fn pointer_down(x: f32, y: f32) -> Event {
    Event::Pointer(PointerEvent {
        kind: PointerEventKind::Down,
        button: Some(PointerButton::Primary),
        global_pos: (x, y),
        local_pos: (x, y),
        modifiers: Modifiers::default(),
    })
}

/// Create a pointer move event at given local position.
fn pointer_move(x: f32, y: f32) -> Event {
    Event::Pointer(PointerEvent {
        kind: PointerEventKind::Move,
        button: None,
        global_pos: (x, y),
        local_pos: (x, y),
        modifiers: Modifiers::default(),
    })
}

/// Create a pointer up event.
fn pointer_up(x: f32, y: f32) -> Event {
    Event::Pointer(PointerEvent {
        kind: PointerEventKind::Up,
        button: Some(PointerButton::Primary),
        global_pos: (x, y),
        local_pos: (x, y),
        modifiers: Modifiers::default(),
    })
}

/// Setup a TextArea for pointer testing.
fn setup_textarea_for_pointer(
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
// T-E.1 — Click in viewport
// ============================================================================

/// INV-E.PLACE1: Direct byte position assignment.
/// Click at (x, y) within viewport → cursor.pos matches expected position.
#[test]
fn te1_click_in_viewport() {
    let lines: Vec<&str> = (0..10).map(|_| "abcdef").collect();
    let widget_rect = RectF::new(0.0, 0.0, 300.0, 200.0);
    let mut textarea = setup_textarea_for_pointer(&lines, widget_rect, 180.0, 200.0);

    // PADDING = 8.0
    // Click at line 2, character 3
    // y_local = 8 + 2*20 + 10 = 58 (middle of line 2)
    // x_local = 8 + 3*10 = 38 (after 3 chars)
    let x_local = 38.0;
    let y_local = 58.0;

    let mut cx = test_event_context();
    textarea.handle_event(&mut cx, &pointer_down(x_local, y_local), EventPhase::Target);

    // Line 2, byte position = 2 * 7 + 3 = 17 (2 lines of "abcdef\n" = 14 bytes, + 3 chars)
    let cursor_pos = textarea.cursor_byte_pos_for_test();

    // The hit-test should place cursor near byte 17 (line 2, after "abc")
    // Allow some tolerance since hit-test rounds to nearest cluster
    assert!(
        cursor_pos >= 14 && cursor_pos <= 20,
        "T-E.1: cursor should be on line 2, got byte {}",
        cursor_pos
    );
}

// ============================================================================
// T-E.2 — Click with scroll
// ============================================================================

/// INV-E.XFORM1: Coordinate transform uses target_offset.
/// With scroll_y=100, click at y_local=50 → hit-test receives y_content=50-8+100=142.
#[test]
fn te2_click_with_scroll() {
    let lines: Vec<&str> = (0..15).map(|_| "abcdef").collect();
    // 15 lines * 20px = 300px content
    let widget_rect = RectF::new(0.0, 0.0, 300.0, 116.0);
    let mut textarea = setup_textarea_for_pointer(&lines, widget_rect, 100.0, 300.0);

    // Set scroll to 100 (viewing lines 5-9 approximately)
    textarea.set_scroll_state_for_test(100.0, 300.0, 100.0);

    // Click at y_local = 28 (just inside padding + some offset)
    // y_content = 28 - 8 + 100 = 120 → line 6 (at y=120 in content)
    let x_local = 18.0; // 8 + 10 = after 'a'
    let y_local = 28.0;

    let mut cx = test_event_context();
    textarea.handle_event(&mut cx, &pointer_down(x_local, y_local), EventPhase::Target);

    let cursor_pos = textarea.cursor_byte_pos_for_test();

    // Line 6 starts at byte 6*7 = 42
    // Cursor should be around byte 42-48 (line 6)
    assert!(
        cursor_pos >= 42 && cursor_pos <= 48,
        "T-E.2: with scroll_y=100, cursor should be on line 6, got byte {} (expected 42-48)",
        cursor_pos
    );
}

// ============================================================================
// T-E.3 — Visual vs target during click
// ============================================================================

/// FORBID-E.XFORM1: Visual offset in hit-test is forbidden.
/// If visual_offset=50, target_offset=100, click uses target (100) for hit-test.
#[test]
fn te3_visual_vs_target_during_click() {
    let lines: Vec<&str> = (0..15).map(|_| "abcdef").collect();
    let widget_rect = RectF::new(0.0, 0.0, 300.0, 116.0);
    let mut textarea = setup_textarea_for_pointer(&lines, widget_rect, 100.0, 300.0);

    // Set target_offset = 100, visual_offset = 50 (animation in progress)
    textarea.set_scroll_state_for_test(100.0, 300.0, 100.0);
    textarea.set_visual_scroll_for_test(50.0);

    // Verify the offsets are different
    let target = textarea.scroll_y_for_test();
    let visual = textarea.visual_scroll_y_for_test();
    assert!(
        (target - 100.0).abs() < 0.1,
        "Setup: target should be 100, got {}",
        target
    );
    assert!(
        (visual - 50.0).abs() < 0.1,
        "Setup: visual should be 50, got {}",
        visual
    );

    // Click at y_local = 28
    // If using target (100): y_content = 28 - 8 + 100 = 120 → line 6
    // If using visual (50): y_content = 28 - 8 + 50 = 70 → line 3
    let x_local = 18.0;
    let y_local = 28.0;

    let mut cx = test_event_context();
    textarea.handle_event(&mut cx, &pointer_down(x_local, y_local), EventPhase::Target);

    let cursor_pos = textarea.cursor_byte_pos_for_test();

    // Must use target_offset → line 6 (byte 42-48)
    // NOT visual_offset → line 3 (byte 21-27)
    assert!(
        cursor_pos >= 42 && cursor_pos <= 48,
        "T-E.3: hit-test must use target_offset (100), not visual_offset (50). \
         Expected line 6 (byte 42-48), got byte {} (line {})",
        cursor_pos,
        cursor_pos / 7
    );
}

// ============================================================================
// T-E.4 — No scroll after click
// ============================================================================

/// FORBID-E.4: Implicit scroll during click is forbidden.
/// After pointer down, scroll_y remains unchanged.
#[test]
fn te4_no_scroll_after_click() {
    let lines: Vec<&str> = (0..15).map(|_| "abcdef").collect();
    let widget_rect = RectF::new(0.0, 0.0, 300.0, 116.0);
    let mut textarea = setup_textarea_for_pointer(&lines, widget_rect, 100.0, 300.0);

    // Set scroll to 50
    textarea.set_scroll_state_for_test(100.0, 300.0, 50.0);
    let scroll_before = textarea.scroll_y_for_test();

    // Click somewhere
    let mut cx = test_event_context();
    textarea.handle_event(&mut cx, &pointer_down(50.0, 50.0), EventPhase::Target);

    let scroll_after = textarea.scroll_y_for_test();

    assert!(
        (scroll_after - scroll_before).abs() < 0.1,
        "T-E.4: scroll_y must not change after click. Before: {}, after: {}",
        scroll_before,
        scroll_after
    );
}

// ============================================================================
// T-E.5 — Drag maintains transform
// ============================================================================

/// INV-E.DRAG1: Drag uses same transform as initial click.
/// During drag, each move event uses the same coordinate transform.
#[test]
fn te5_drag_maintains_transform() {
    let lines: Vec<&str> = (0..15).map(|_| "abcdef").collect();
    let widget_rect = RectF::new(0.0, 0.0, 300.0, 116.0);
    let mut textarea = setup_textarea_for_pointer(&lines, widget_rect, 100.0, 300.0);

    // Set scroll to 60
    textarea.set_scroll_state_for_test(100.0, 300.0, 60.0);

    let mut cx = test_event_context();

    // Initial click at line ~3
    // y_content = 28 - 8 + 60 = 80 → line 4
    textarea.handle_event(&mut cx, &pointer_down(18.0, 28.0), EventPhase::Target);
    let cursor_after_click = textarea.cursor_byte_pos_for_test();

    // Drag to line ~5
    // y_content = 48 - 8 + 60 = 100 → line 5
    textarea.handle_event(&mut cx, &pointer_move(18.0, 48.0), EventPhase::Target);
    let cursor_after_drag = textarea.cursor_byte_pos_for_test();

    // Selection should span from click position to drag position
    let (anchor, head) = textarea.selection_range_for_test();

    // Cursor should have moved
    assert!(
        cursor_after_drag != cursor_after_click,
        "T-E.5: cursor should move during drag"
    );

    // Selection should be active (anchor != head)
    assert!(
        anchor != head || cursor_after_click == cursor_after_drag,
        "T-E.5: selection should be active during drag"
    );

    // Verify positions are consistent with scroll offset
    // Line 4 is byte 28, line 5 is byte 35
    assert!(
        cursor_after_click >= 21 && cursor_after_click <= 35,
        "T-E.5: click position should be line 3-5, got byte {}",
        cursor_after_click
    );
    assert!(
        cursor_after_drag >= 28 && cursor_after_drag <= 42,
        "T-E.5: drag position should be line 4-6, got byte {}",
        cursor_after_drag
    );

    // Clean up
    textarea.handle_event(&mut cx, &pointer_up(18.0, 48.0), EventPhase::Target);
}
