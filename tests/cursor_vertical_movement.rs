// RFC-HAL-107-V
// Any failing test indicates a violation of RFC-HAL-107.
// Demo behavior is non-authoritative.
//
// NOTE:
// These tests construct multi-line boundaries manually.
// line_index field determines visual line membership.

use halcyon::core::editing::{
    ClusterBoundary, Selection, TextCursor, move_down, move_down_select, move_left_collapse,
    move_right_collapse, move_up, move_up_select,
};

// ============================================================================
// Helper: Create boundaries for multi-line ASCII text
// ============================================================================

/// Create boundaries for multi-line text.
/// Each character gets a boundary; newlines are treated as line separators.
/// Line indices are assigned based on newline positions.
fn make_multiline_boundaries(text: &str) -> Vec<ClusterBoundary> {
    let mut boundaries = Vec::new();
    let mut line_index = 0;
    let mut x_on_line = 0.0;
    let char_width = 10.0;

    for (byte_idx, ch) in text.char_indices() {
        boundaries.push(ClusterBoundary {
            byte_start: byte_idx,
            byte_end: byte_idx + ch.len_utf8(),
            line_index,
            x_logical: x_on_line,
        });

        if ch == '\n' {
            line_index += 1;
            x_on_line = 0.0;
        } else {
            x_on_line += char_width;
        }
    }

    // Sentinel at end
    boundaries.push(ClusterBoundary {
        byte_start: text.len(),
        byte_end: text.len(),
        line_index,
        x_logical: x_on_line,
    });

    boundaries
}

/// Create boundaries for single-line ASCII text.
fn make_ascii_boundaries(text: &str) -> Vec<ClusterBoundary> {
    let mut boundaries = Vec::new();
    for (i, _) in text.char_indices() {
        boundaries.push(ClusterBoundary {
            byte_start: i,
            byte_end: i + 1,
            line_index: 0,
            x_logical: i as f32 * 10.0,
        });
    }
    // Sentinel at end
    boundaries.push(ClusterBoundary {
        byte_start: text.len(),
        byte_end: text.len(),
        line_index: 0,
        x_logical: text.len() as f32 * 10.0,
    });
    boundaries
}

// ============================================================================
// RFC-HAL-107 §4.1 — Vertical Movement is Line-Based
// ============================================================================

#[test]
fn move_up_changes_line_not_just_bytes_rfc_107_4_1() {
    // RFC-HAL-107 §4.1: Vertical movement is line-based, not byte-based.

    let text = "ABC\nDEF\nGHI";
    // Line 0: A(0) B(1) C(2) \n(3)
    // Line 1: D(4) E(5) F(6) \n(7)
    // Line 2: G(8) H(9) I(10) sentinel(11)
    let boundaries = make_multiline_boundaries(text);

    // Start on line 2 (at 'H', byte 9)
    let mut cursor = TextCursor::at(9);
    let mut selection = Selection::at(9);

    move_up(&mut cursor, &mut selection, &boundaries);

    // Should land on line 1, not just move back a few bytes
    // 'H' is at x=10.0 (second char), so should land on 'E' at byte 5
    assert!(
        cursor.pos >= 4 && cursor.pos <= 7,
        "move_up must land on line 1 (bytes 4-7), got {}",
        cursor.pos
    );
}

#[test]
fn move_down_changes_line_not_just_bytes_rfc_107_4_1() {
    // RFC-HAL-107 §4.1: Vertical movement is line-based, not byte-based.

    let text = "ABC\nDEF\nGHI";
    let boundaries = make_multiline_boundaries(text);

    // Start on line 0 (at 'B', byte 1)
    let mut cursor = TextCursor::at(1);
    let mut selection = Selection::at(1);

    move_down(&mut cursor, &mut selection, &boundaries);

    // Should land on line 1, not just move forward a few bytes
    assert!(
        cursor.pos >= 4 && cursor.pos <= 7,
        "move_down must land on line 1 (bytes 4-7), got {}",
        cursor.pos
    );
}

// ============================================================================
// RFC-HAL-107 §4.2 — Preferred Column Handling
// ============================================================================

#[test]
fn preferred_column_captured_on_first_vertical_move_rfc_107_4_2() {
    // RFC-HAL-107 §4.2: Preferred column captured on first vertical move.

    let text = "ABCDE\nFGH\nIJKLM";
    let boundaries = make_multiline_boundaries(text);

    // Start on line 0, column 3 (at 'D', x=30.0)
    let mut cursor = TextCursor::at(3);
    cursor.preferred_x = None; // Ensure not set
    let mut selection = Selection::at(3);

    // First vertical move should capture preferred_x
    move_down(&mut cursor, &mut selection, &boundaries);

    assert!(
        cursor.preferred_x.is_some(),
        "preferred_x must be set after first vertical move"
    );
}

#[test]
fn preferred_column_preserved_across_consecutive_vertical_moves_rfc_107_4_2() {
    // RFC-HAL-107 §4.2: Preferred column preserved across consecutive vertical moves.

    // Lines of varying lengths:
    // Line 0: ABCDEFGH (8 chars, x: 0-70)
    // Line 1: IJ       (2 chars, x: 0-10)
    // Line 2: KLMNOPQR (8 chars, x: 0-70)
    let text = "ABCDEFGH\nIJ\nKLMNOPQR";
    let boundaries = make_multiline_boundaries(text);

    // Start on line 0, column 5 (at 'F', x=50.0)
    let mut cursor = TextCursor::at(5);
    cursor.preferred_x = None;
    let mut selection = Selection::at(5);

    // Move down to short line 1 - cursor will clamp to end
    move_down(&mut cursor, &mut selection, &boundaries);
    let preferred_after_first = cursor.preferred_x;

    // Move down to line 2 - should return to column 5 position
    move_down(&mut cursor, &mut selection, &boundaries);
    let preferred_after_second = cursor.preferred_x;

    assert_eq!(
        preferred_after_first, preferred_after_second,
        "preferred_x must be preserved across consecutive vertical moves"
    );
}

#[test]
fn preferred_column_cleared_on_horizontal_move_rfc_107_4_2() {
    // RFC-HAL-107 §4.2: Horizontal movement clears preferred column.

    let text = "ABC\nDEF\nGHI";
    let boundaries = make_multiline_boundaries(text);

    // Start with a vertical move to establish preferred_x
    let mut cursor = TextCursor::at(5); // Line 1, 'E'
    let mut selection = Selection::at(5);

    move_up(&mut cursor, &mut selection, &boundaries);
    assert!(
        cursor.preferred_x.is_some(),
        "preferred_x should be set after vertical move"
    );

    // Horizontal move should clear preferred_x
    move_right_collapse(&mut cursor, &mut selection, &boundaries);

    assert!(
        cursor.preferred_x.is_none(),
        "preferred_x must be cleared after horizontal move"
    );
}

#[test]
fn horizontal_move_left_clears_preferred_column_rfc_107_4_2() {
    // RFC-HAL-107 §4.2: Left arrow clears preferred column.

    let text = "ABC\nDEF";
    let boundaries = make_multiline_boundaries(text);

    let mut cursor = TextCursor::at(5);
    let mut selection = Selection::at(5);

    // Establish preferred_x
    move_up(&mut cursor, &mut selection, &boundaries);
    assert!(cursor.preferred_x.is_some());

    // Left should clear it
    move_left_collapse(&mut cursor, &mut selection, &boundaries);

    assert!(
        cursor.preferred_x.is_none(),
        "preferred_x must be cleared after move_left"
    );
}

// ============================================================================
// RFC-HAL-107 §4.3 — Edge Clamping
// ============================================================================

#[test]
fn move_up_on_first_line_clamps_to_start_rfc_107_4_3() {
    // RFC-HAL-107 §4.3: Up on first line moves to start of line.

    let text = "ABCDEF\nGHI";
    let boundaries = make_multiline_boundaries(text);

    // Start on line 0, in the middle (at 'D', byte 3)
    let mut cursor = TextCursor::at(3);
    let mut selection = Selection::at(3);

    move_up(&mut cursor, &mut selection, &boundaries);

    // Should clamp to start of line 0 (byte 0)
    assert_eq!(
        cursor.pos, 0,
        "move_up on first line must move to line start"
    );
}

#[test]
fn move_down_on_last_line_is_noop_rfc_107_4_3() {
    // RFC-HAL-107 §4.3: Down on last line does not change position.

    let text = "ABC\nDEF\nGHI";
    let boundaries = make_multiline_boundaries(text);

    // Start on line 2 (at 'H', byte 9)
    let mut cursor = TextCursor::at(9);
    let mut selection = Selection::at(9);

    let old_pos = cursor.pos;
    move_down(&mut cursor, &mut selection, &boundaries);

    assert_eq!(
        cursor.pos, old_pos,
        "move_down on last line must not change position"
    );
}

#[test]
fn move_up_at_document_start_is_noop_rfc_107_4_3() {
    // RFC-HAL-107 §4.3: Up at position 0 on first line is no-op.

    let text = "ABCDEF";
    let boundaries = make_multiline_boundaries(text);

    let mut cursor = TextCursor::at(0);
    let mut selection = Selection::at(0);

    move_up(&mut cursor, &mut selection, &boundaries);

    // At start of first line, up should stay at 0
    assert_eq!(cursor.pos, 0, "move_up at document start must stay at 0");
}

#[test]
fn move_down_at_document_end_is_noop_rfc_107_4_3() {
    // RFC-HAL-107 §4.3: Down at document end on last line is no-op.

    let text = "ABC";
    let boundaries = make_multiline_boundaries(text);

    let mut cursor = TextCursor::at(3); // Sentinel position
    let mut selection = Selection::at(3);

    let old_pos = cursor.pos;
    move_down(&mut cursor, &mut selection, &boundaries);

    assert_eq!(
        cursor.pos, old_pos,
        "move_down at document end must not change position"
    );
}

// ============================================================================
// RFC-HAL-107 §4.4 — Collapse vs Select
// ============================================================================

#[test]
fn move_up_collapses_selection_rfc_107_4_4() {
    // RFC-HAL-107 §4.4: move_up clears/collapses selection.

    let text = "ABC\nDEF\nGHI";
    let boundaries = make_multiline_boundaries(text);

    let mut cursor = TextCursor::at(9); // Line 2
    let mut selection = Selection::new();
    selection.anchor = 5;
    selection.head = 9; // Non-empty selection

    move_up(&mut cursor, &mut selection, &boundaries);

    assert!(selection.is_empty(), "move_up must collapse selection");
    assert_eq!(
        selection.anchor, cursor.pos,
        "selection.anchor must equal cursor after collapse"
    );
}

#[test]
fn move_down_collapses_selection_rfc_107_4_4() {
    // RFC-HAL-107 §4.4: move_down clears/collapses selection.

    let text = "ABC\nDEF\nGHI";
    let boundaries = make_multiline_boundaries(text);

    let mut cursor = TextCursor::at(1); // Line 0
    let mut selection = Selection::new();
    selection.anchor = 0;
    selection.head = 2; // Non-empty selection

    move_down(&mut cursor, &mut selection, &boundaries);

    assert!(selection.is_empty(), "move_down must collapse selection");
}

#[test]
fn move_up_select_extends_selection_rfc_107_4_4() {
    // RFC-HAL-107 §4.4: move_up_select extends selection, anchor fixed.

    let text = "ABC\nDEF\nGHI";
    let boundaries = make_multiline_boundaries(text);

    let mut cursor = TextCursor::at(9); // Line 2, 'H'
    let mut selection = Selection::at(9);

    move_up_select(&mut cursor, &mut selection, &boundaries);

    // Anchor should be at original position (9)
    assert_eq!(
        selection.anchor, 9,
        "move_up_select must preserve anchor at original position"
    );

    // Head should follow cursor
    assert_eq!(
        selection.head, cursor.pos,
        "move_up_select: head must follow cursor"
    );

    // Selection should be non-empty
    assert!(
        !selection.is_empty(),
        "Selection must be non-empty after move_up_select"
    );
}

#[test]
fn move_down_select_extends_selection_rfc_107_4_4() {
    // RFC-HAL-107 §4.4: move_down_select extends selection, anchor fixed.

    let text = "ABC\nDEF\nGHI";
    let boundaries = make_multiline_boundaries(text);

    let mut cursor = TextCursor::at(1); // Line 0, 'B'
    let mut selection = Selection::at(1);

    move_down_select(&mut cursor, &mut selection, &boundaries);

    // Anchor should be at original position (1)
    assert_eq!(
        selection.anchor, 1,
        "move_down_select must preserve anchor at original position"
    );

    // Head should follow cursor
    assert_eq!(
        selection.head, cursor.pos,
        "move_down_select: head must follow cursor"
    );

    // Selection should be non-empty
    assert!(
        !selection.is_empty(),
        "Selection must be non-empty after move_down_select"
    );
}

#[test]
fn move_up_select_preserves_anchor_through_multiple_moves_rfc_107_4_4() {
    // RFC-HAL-107 §4.4: Anchor preserved through multiple select moves.

    let text = "ABC\nDEF\nGHI";
    let boundaries = make_multiline_boundaries(text);

    let mut cursor = TextCursor::at(9); // Line 2
    let mut selection = Selection::at(9);

    move_up_select(&mut cursor, &mut selection, &boundaries);
    let anchor_after_first = selection.anchor;

    move_up_select(&mut cursor, &mut selection, &boundaries);

    assert_eq!(
        selection.anchor, anchor_after_first,
        "Anchor must remain fixed through multiple move_up_select"
    );
}

// ============================================================================
// RFC-HAL-107 §4.5 — Boundary Validity
// ============================================================================

#[test]
fn cursor_lands_on_valid_boundary_after_move_up_rfc_107_4_5() {
    // RFC-HAL-107 §4.5: Cursor always lands on an existing boundary.

    let text = "ABCDEF\nGHIJKL\nMNOPQR";
    let boundaries = make_multiline_boundaries(text);

    let mut cursor = TextCursor::at(10); // Line 1
    let mut selection = Selection::at(10);

    move_up(&mut cursor, &mut selection, &boundaries);

    let is_valid_boundary = boundaries.iter().any(|b| b.byte_start == cursor.pos);
    assert!(
        is_valid_boundary,
        "cursor.pos {} must be a valid boundary after move_up",
        cursor.pos
    );
}

#[test]
fn cursor_lands_on_valid_boundary_after_move_down_rfc_107_4_5() {
    // RFC-HAL-107 §4.5: Cursor always lands on an existing boundary.

    let text = "ABCDEF\nGHIJKL\nMNOPQR";
    let boundaries = make_multiline_boundaries(text);

    let mut cursor = TextCursor::at(3); // Line 0
    let mut selection = Selection::at(3);

    move_down(&mut cursor, &mut selection, &boundaries);

    let is_valid_boundary = boundaries.iter().any(|b| b.byte_start == cursor.pos);
    assert!(
        is_valid_boundary,
        "cursor.pos {} must be a valid boundary after move_down",
        cursor.pos
    );
}

#[test]
fn cursor_lands_on_valid_boundary_through_full_vertical_traversal_rfc_107_4_5() {
    // RFC-HAL-107 §4.5: Every position visited during vertical traversal is valid.

    let text = "Line1\nLine2\nLine3\nLine4";
    let boundaries = make_multiline_boundaries(text);

    // Start at bottom, traverse up
    let mut cursor = TextCursor::at(18); // Line 3
    let mut selection = Selection::at(18);

    // Move up through all lines
    for _ in 0..4 {
        let is_valid = boundaries.iter().any(|b| b.byte_start == cursor.pos);
        assert!(
            is_valid,
            "Every cursor position must be valid boundary during vertical traversal. pos={}",
            cursor.pos
        );
        move_up(&mut cursor, &mut selection, &boundaries);
    }
}

// ============================================================================
// RFC-HAL-107 §4.6 — UTF-8 Safety
// ============================================================================

/// Create boundaries for multi-line text with UTF-8 characters.
fn make_multiline_utf8_boundaries(text: &str) -> Vec<ClusterBoundary> {
    let mut boundaries = Vec::new();
    let mut line_index = 0;
    let mut x_on_line = 0.0;
    let char_width = 10.0;

    for (byte_idx, ch) in text.char_indices() {
        boundaries.push(ClusterBoundary {
            byte_start: byte_idx,
            byte_end: byte_idx + ch.len_utf8(),
            line_index,
            x_logical: x_on_line,
        });

        if ch == '\n' {
            line_index += 1;
            x_on_line = 0.0;
        } else {
            x_on_line += char_width;
        }
    }

    // Sentinel at end
    boundaries.push(ClusterBoundary {
        byte_start: text.len(),
        byte_end: text.len(),
        line_index,
        x_logical: x_on_line,
    });

    boundaries
}

#[test]
fn move_up_never_lands_inside_utf8_codepoint_rfc_107_4_6() {
    // RFC-HAL-107 §4.6: Vertical movement never lands inside a multi-byte codepoint.

    // Mix of ASCII and multi-byte chars on each line
    let text = "Héllo\n日本語\nWorld";
    let boundaries = make_multiline_utf8_boundaries(text);

    // Start on last line
    let mut cursor = TextCursor::at(text.rfind('W').unwrap());
    let mut selection = Selection::at(cursor.pos);

    // Move up through all lines
    for _ in 0..3 {
        move_up(&mut cursor, &mut selection, &boundaries);
        assert!(
            text.is_char_boundary(cursor.pos),
            "cursor.pos {} must be char boundary after move_up",
            cursor.pos
        );
    }
}

#[test]
fn move_down_never_lands_inside_utf8_codepoint_rfc_107_4_6() {
    // RFC-HAL-107 §4.6: Vertical movement never lands inside a multi-byte codepoint.

    let text = "Héllo\n日本語\nWorld";
    let boundaries = make_multiline_utf8_boundaries(text);

    // Start at beginning
    let mut cursor = TextCursor::at(0);
    let mut selection = Selection::at(0);

    // Move down through all lines
    for _ in 0..3 {
        move_down(&mut cursor, &mut selection, &boundaries);
        assert!(
            text.is_char_boundary(cursor.pos),
            "cursor.pos {} must be char boundary after move_down",
            cursor.pos
        );
    }
}

#[test]
fn move_up_select_never_lands_inside_utf8_codepoint_rfc_107_4_6() {
    // RFC-HAL-107 §4.6: Select movement also respects UTF-8 boundaries.

    let text = "日本\n語テ\nスト";
    let boundaries = make_multiline_utf8_boundaries(text);

    // Start on last line
    let mut cursor = TextCursor::at(text.len() - 3); // Before last char
    let mut selection = Selection::at(cursor.pos);

    for _ in 0..3 {
        move_up_select(&mut cursor, &mut selection, &boundaries);
        assert!(
            text.is_char_boundary(cursor.pos),
            "cursor.pos {} must be char boundary after move_up_select",
            cursor.pos
        );
    }
}

#[test]
fn move_down_select_never_lands_inside_utf8_codepoint_rfc_107_4_6() {
    // RFC-HAL-107 §4.6: Select movement also respects UTF-8 boundaries.

    let text = "日本\n語テ\nスト";
    let boundaries = make_multiline_utf8_boundaries(text);

    let mut cursor = TextCursor::at(0);
    let mut selection = Selection::at(0);

    for _ in 0..3 {
        move_down_select(&mut cursor, &mut selection, &boundaries);
        assert!(
            text.is_char_boundary(cursor.pos),
            "cursor.pos {} must be char boundary after move_down_select",
            cursor.pos
        );
    }
}

// ============================================================================
// RFC-HAL-107 §4.7 — Empty Document / Single Line
// ============================================================================

#[test]
fn move_up_on_empty_boundaries_is_noop_rfc_107_4_7() {
    // RFC-HAL-107 §4.7: Empty boundaries = no-op.

    let boundaries: Vec<ClusterBoundary> = vec![];

    let mut cursor = TextCursor::at(0);
    let mut selection = Selection::at(0);

    move_up(&mut cursor, &mut selection, &boundaries);

    assert_eq!(cursor.pos, 0, "move_up with empty boundaries must be no-op");
}

#[test]
fn move_down_on_empty_boundaries_is_noop_rfc_107_4_7() {
    // RFC-HAL-107 §4.7: Empty boundaries = no-op.

    let boundaries: Vec<ClusterBoundary> = vec![];

    let mut cursor = TextCursor::at(0);
    let mut selection = Selection::at(0);

    move_down(&mut cursor, &mut selection, &boundaries);

    assert_eq!(
        cursor.pos, 0,
        "move_down with empty boundaries must be no-op"
    );
}

#[test]
fn single_line_move_up_clamps_to_start_rfc_107_4_7() {
    // RFC-HAL-107 §4.7: Single line - up moves to start.

    let text = "SingleLine";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(5);
    let mut selection = Selection::at(5);

    move_up(&mut cursor, &mut selection, &boundaries);

    assert_eq!(cursor.pos, 0, "move_up on single line must move to start");
}

#[test]
fn single_line_move_down_is_noop_rfc_107_4_7() {
    // RFC-HAL-107 §4.7: Single line - down is no-op.

    let text = "SingleLine";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(5);
    let mut selection = Selection::at(5);

    let old_pos = cursor.pos;
    move_down(&mut cursor, &mut selection, &boundaries);

    assert_eq!(
        cursor.pos, old_pos,
        "move_down on single line must not change position"
    );
}

// ============================================================================
// RFC-HAL-107 §7.2 — Horizontal Intent Preservation (Vertical Movement)
// ============================================================================

#[test]
fn cursor_down_preserves_horizontal_intent_rfc_107_7_2() {
    // RFC-HAL-107 §7.2: Down arrow preserves horizontal intent (preferred_x).
    // When moving down to a line of equal or greater width, cursor lands at same X.

    // Lines of equal width:
    // Line 0: ABCDE\n  (5 chars, x: 0,10,20,30,40)
    // Line 1: FGHIJ\n  (5 chars, x: 0,10,20,30,40)
    // Line 2: KLMNO    (5 chars, x: 0,10,20,30,40)
    let text = "ABCDE\nFGHIJ\nKLMNO";
    let boundaries = make_multiline_boundaries(text);

    // Start at 'C' on line 0 (byte 2, x=20.0)
    let mut cursor = TextCursor::at(2);
    cursor.preferred_x = None;
    let mut selection = Selection::at(2);

    // Move down to line 1
    move_down(&mut cursor, &mut selection, &boundaries);

    // Should land at 'H' on line 1 (byte 8, x=20.0 - same horizontal position)
    assert_eq!(
        cursor.pos, 8,
        "RFC-HAL-107 §7.2: Down must land at same X position. Expected 8 ('H'), got {}",
        cursor.pos
    );

    // preferred_x should be set
    assert!(
        cursor.preferred_x.is_some(),
        "preferred_x must be set after vertical move"
    );
    assert_eq!(
        cursor.preferred_x.unwrap(),
        20.0,
        "preferred_x must match original X position"
    );
}

#[test]
fn cursor_up_preserves_horizontal_intent_rfc_107_7_2() {
    // RFC-HAL-107 §7.2: Up arrow preserves horizontal intent (preferred_x).
    // When moving up to a line of equal or greater width, cursor lands at same X.

    // Lines of equal width:
    // Line 0: ABCDE\n  (5 chars)
    // Line 1: FGHIJ\n  (5 chars)
    // Line 2: KLMNO    (5 chars)
    let text = "ABCDE\nFGHIJ\nKLMNO";
    let boundaries = make_multiline_boundaries(text);

    // Start at 'N' on line 2 (byte 15, x=30.0)
    let mut cursor = TextCursor::at(15);
    cursor.preferred_x = None;
    let mut selection = Selection::at(15);

    // Move up to line 1
    move_up(&mut cursor, &mut selection, &boundaries);

    // Should land at 'I' on line 1 (byte 9, x=30.0 - same horizontal position)
    // Line 1: F(6,x=0) G(7,x=10) H(8,x=20) I(9,x=30) J(10,x=40)
    assert_eq!(
        cursor.pos, 9,
        "RFC-HAL-107 §7.2: Up must land at same X position. Expected 9 ('I'), got {}",
        cursor.pos
    );

    // preferred_x should be preserved
    assert!(
        cursor.preferred_x.is_some(),
        "preferred_x must be set after vertical move"
    );
    assert_eq!(
        cursor.preferred_x.unwrap(),
        30.0,
        "preferred_x must match original X position"
    );
}

#[test]
fn cursor_down_clamps_to_line_end_if_shorter_rfc_107_7_2() {
    // RFC-HAL-107 §7.2: If target line is shorter, cursor clamps to line end.
    // Horizontal intent is preserved in preferred_x for future moves.

    // Lines of varying widths:
    // Line 0: ABCDEFGH\n  (8 chars, x: 0-70)
    // Line 1: IJ\n        (2 chars, x: 0-10)
    // Line 2: KLMNOPQR    (8 chars, x: 0-70)
    let text = "ABCDEFGH\nIJ\nKLMNOPQR";
    let boundaries = make_multiline_boundaries(text);

    // Start at 'F' on line 0 (byte 5, x=50.0)
    let mut cursor = TextCursor::at(5);
    cursor.preferred_x = None;
    let mut selection = Selection::at(5);

    // Move down to short line 1
    move_down(&mut cursor, &mut selection, &boundaries);

    // Line 1 is only "IJ\n", so cursor should clamp to end of content
    // 'J' is at byte 10, \n is at byte 11
    // Expected: land at 'J' (byte 10) or newline boundary (byte 11)
    assert!(
        cursor.pos >= 9 && cursor.pos <= 11,
        "RFC-HAL-107 §7.2: Down to shorter line must clamp to line end. Expected 9-11, got {}",
        cursor.pos
    );

    // preferred_x must be PRESERVED at original value (50.0), not overwritten
    assert_eq!(
        cursor.preferred_x.unwrap(),
        50.0,
        "RFC-HAL-107 §7.2: preferred_x must be preserved when clamping to shorter line"
    );

    // Move down again to line 2 (long line) - should return to original X
    move_down(&mut cursor, &mut selection, &boundaries);

    // Should land at 'P' on line 2 (x=50.0)
    // Line 2 starts at byte 12: K(12) L(13) M(14) N(15) O(16) P(17) Q(18) R(19)
    assert_eq!(
        cursor.pos, 17,
        "RFC-HAL-107 §7.2: After short line, must return to preferred_x. Expected 17 ('P'), got {}",
        cursor.pos
    );
}

#[test]
fn cursor_up_clamps_to_line_end_if_shorter_rfc_107_7_2() {
    // RFC-HAL-107 §7.2: If target line is shorter, cursor clamps to line end.
    // Horizontal intent is preserved in preferred_x for future moves.

    // Lines of varying widths:
    // Line 0: ABCDEFGH\n  (8 chars)
    // Line 1: IJ\n        (2 chars)
    // Line 2: KLMNOPQR    (8 chars)
    let text = "ABCDEFGH\nIJ\nKLMNOPQR";
    let boundaries = make_multiline_boundaries(text);

    // Start at 'P' on line 2 (byte 17, x=50.0)
    let mut cursor = TextCursor::at(17);
    cursor.preferred_x = None;
    let mut selection = Selection::at(17);

    // Move up to short line 1
    move_up(&mut cursor, &mut selection, &boundaries);

    // Should clamp to end of line 1
    assert!(
        cursor.pos >= 9 && cursor.pos <= 11,
        "RFC-HAL-107 §7.2: Up to shorter line must clamp to line end. Expected 9-11, got {}",
        cursor.pos
    );

    // preferred_x must be preserved
    assert_eq!(
        cursor.preferred_x.unwrap(),
        50.0,
        "RFC-HAL-107 §7.2: preferred_x must be preserved when clamping to shorter line"
    );

    // Move up again to line 0 (long line)
    move_up(&mut cursor, &mut selection, &boundaries);

    // Should land at 'F' on line 0 (byte 5, x=50.0)
    assert_eq!(
        cursor.pos, 5,
        "RFC-HAL-107 §7.2: After short line, must return to preferred_x. Expected 5 ('F'), got {}",
        cursor.pos
    );
}

#[test]
fn cursor_vertical_movement_ignores_previous_line_width_rfc_107_7_2() {
    // RFC-HAL-107 §7.2: Vertical movement uses preferred_x, not previous line width.
    // Moving from short line to long line should NOT stop at previous line's width.

    // Lines:
    // Line 0: ABCDEFGHIJ\n  (10 chars, x: 0-90)
    // Line 1: KL\n          (2 chars, x: 0-10)
    // Line 2: MNOPQRSTUV    (10 chars, x: 0-90)
    let text = "ABCDEFGHIJ\nKL\nMNOPQRSTUV";
    let boundaries = make_multiline_boundaries(text);

    // Start at 'H' on line 0 (byte 7, x=70.0)
    let mut cursor = TextCursor::at(7);
    cursor.preferred_x = None;
    let mut selection = Selection::at(7);

    // Move down to short line 1 - clamps to 'L' but remembers x=70
    move_down(&mut cursor, &mut selection, &boundaries);
    let pos_after_first = cursor.pos;

    // Move down to long line 2 - should land at x=70, NOT at previous line's end
    move_down(&mut cursor, &mut selection, &boundaries);

    // Line 2 starts at byte 14: M(14) N(15) O(16) P(17) Q(18) R(19) S(20) T(21) U(22) V(23)
    // x=70 corresponds to 'T' at byte 21
    assert_eq!(
        cursor.pos, 21,
        "RFC-HAL-107 §7.2: Must use preferred_x, not previous line width. Expected 21 ('T'), got {}. Previous pos was {}",
        cursor.pos, pos_after_first
    );

    // Verify preferred_x is still 70.0
    assert_eq!(
        cursor.preferred_x.unwrap(),
        70.0,
        "preferred_x must remain at original intent (70.0)"
    );
}
