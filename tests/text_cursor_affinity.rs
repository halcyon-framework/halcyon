// RFC-HAL-052 Stage 13: Hard Cursor Affinity Rules Tests

use halcyon::core::editing::{
    ClusterBoundary, CursorAffinity, Selection, TextCursor, hit_test_click, move_down,
    move_down_select, move_end, move_end_select, move_home, move_home_select, move_left_collapse,
    move_left_select, move_right_collapse, move_right_select, move_to_paragraph_end,
    move_to_paragraph_end_select, move_to_paragraph_start, move_to_paragraph_start_select, move_up,
    move_up_select, move_word_left, move_word_left_select, move_word_right, move_word_right_select,
};

// ============================================================================
// Test Helpers
// ============================================================================

/// Create boundaries for simple ASCII text where each char is one cluster.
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
    // Sentinel
    boundaries.push(ClusterBoundary {
        byte_start: text.len(),
        byte_end: text.len(),
        line_index: 0,
        x_logical: text.len() as f32 * 10.0,
    });
    boundaries
}

/// Create boundaries for multiline ASCII text.
fn make_multiline_boundaries(lines: &[&str]) -> Vec<ClusterBoundary> {
    let mut boundaries = Vec::new();
    let mut byte_offset = 0;

    for (line_idx, line) in lines.iter().enumerate() {
        for (i, _) in line.char_indices() {
            boundaries.push(ClusterBoundary {
                byte_start: byte_offset + i,
                byte_end: byte_offset + i + 1,
                line_index: line_idx,
                x_logical: i as f32 * 10.0,
            });
        }
        byte_offset += line.len();
    }

    // Sentinel on last line
    let last_line = if lines.is_empty() { 0 } else { lines.len() - 1 };
    boundaries.push(ClusterBoundary {
        byte_start: byte_offset,
        byte_end: byte_offset,
        line_index: last_line,
        x_logical: lines.last().map(|l| l.len() as f32 * 10.0).unwrap_or(0.0),
    });

    boundaries
}

// ============================================================================
// 13.1 Horizontal Movement Updates Affinity
// ============================================================================

#[test]
fn test_left_arrow_sets_affinity_left() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(3);
    cursor.affinity = CursorAffinity::Right; // Start with Right
    let mut selection = Selection::at(3);

    move_left_collapse(&mut cursor, &mut selection, &boundaries);

    assert_eq!(cursor.pos, 2);
    assert_eq!(cursor.affinity, CursorAffinity::Left);
}

#[test]
fn test_right_arrow_sets_affinity_right() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(2);
    cursor.affinity = CursorAffinity::Left; // Start with Left
    let mut selection = Selection::at(2);

    move_right_collapse(&mut cursor, &mut selection, &boundaries);

    assert_eq!(cursor.pos, 3);
    assert_eq!(cursor.affinity, CursorAffinity::Right);
}

#[test]
fn test_shift_left_sets_affinity_left() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(3);
    cursor.affinity = CursorAffinity::Right;
    let mut selection = Selection::at(3);

    move_left_select(&mut cursor, &mut selection, &boundaries);

    assert_eq!(cursor.pos, 2);
    assert_eq!(cursor.affinity, CursorAffinity::Left);
}

#[test]
fn test_shift_right_sets_affinity_right() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(2);
    cursor.affinity = CursorAffinity::Left;
    let mut selection = Selection::at(2);

    move_right_select(&mut cursor, &mut selection, &boundaries);

    assert_eq!(cursor.pos, 3);
    assert_eq!(cursor.affinity, CursorAffinity::Right);
}

// ============================================================================
// 13.2 Vertical Movement Preserves Affinity
// ============================================================================

#[test]
fn test_move_up_preserves_affinity_left() {
    let boundaries = make_multiline_boundaries(&["hello", "world"]);

    let mut cursor = TextCursor::at(7); // 'o' in "world" (byte 5 + 2)
    cursor.affinity = CursorAffinity::Left;
    let mut selection = Selection::at(7);

    move_up(&mut cursor, &mut selection, &boundaries);

    // Affinity should be preserved
    assert_eq!(cursor.affinity, CursorAffinity::Left);
}

#[test]
fn test_move_up_preserves_affinity_right() {
    let boundaries = make_multiline_boundaries(&["hello", "world"]);

    let mut cursor = TextCursor::at(7);
    cursor.affinity = CursorAffinity::Right;
    let mut selection = Selection::at(7);

    move_up(&mut cursor, &mut selection, &boundaries);

    // Affinity should be preserved
    assert_eq!(cursor.affinity, CursorAffinity::Right);
}

#[test]
fn test_move_down_preserves_affinity_left() {
    let boundaries = make_multiline_boundaries(&["hello", "world"]);

    let mut cursor = TextCursor::at(2); // 'l' in "hello"
    cursor.affinity = CursorAffinity::Left;
    let mut selection = Selection::at(2);

    move_down(&mut cursor, &mut selection, &boundaries);

    // Affinity should be preserved
    assert_eq!(cursor.affinity, CursorAffinity::Left);
}

#[test]
fn test_move_down_preserves_affinity_right() {
    let boundaries = make_multiline_boundaries(&["hello", "world"]);

    let mut cursor = TextCursor::at(2);
    cursor.affinity = CursorAffinity::Right;
    let mut selection = Selection::at(2);

    move_down(&mut cursor, &mut selection, &boundaries);

    // Affinity should be preserved
    assert_eq!(cursor.affinity, CursorAffinity::Right);
}

#[test]
fn test_shift_up_preserves_affinity() {
    let boundaries = make_multiline_boundaries(&["hello", "world"]);

    let mut cursor = TextCursor::at(7);
    cursor.affinity = CursorAffinity::Right;
    let mut selection = Selection::at(7);

    move_up_select(&mut cursor, &mut selection, &boundaries);

    // Shift+Up does NOT change affinity
    assert_eq!(cursor.affinity, CursorAffinity::Right);
}

#[test]
fn test_shift_down_preserves_affinity() {
    let boundaries = make_multiline_boundaries(&["hello", "world"]);

    let mut cursor = TextCursor::at(2);
    cursor.affinity = CursorAffinity::Left;
    let mut selection = Selection::at(2);

    move_down_select(&mut cursor, &mut selection, &boundaries);

    // Shift+Down does NOT change affinity
    assert_eq!(cursor.affinity, CursorAffinity::Left);
}

// ============================================================================
// 13.3 Selection Collapse Obeys Affinity Rules
// ============================================================================

#[test]
fn test_left_collapse_to_selection_start() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(4); // head
    let mut selection = Selection::new();
    selection.anchor = 1;
    selection.head = 4; // Selection: "ell"

    move_left_collapse(&mut cursor, &mut selection, &boundaries);

    assert_eq!(cursor.pos, 1); // Collapses to selection.start()
    assert_eq!(cursor.affinity, CursorAffinity::Left);
    assert!(selection.is_empty());
}

#[test]
fn test_right_collapse_to_selection_end() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(1); // head
    let mut selection = Selection::new();
    selection.anchor = 4;
    selection.head = 1; // Reversed selection: "ell"

    move_right_collapse(&mut cursor, &mut selection, &boundaries);

    assert_eq!(cursor.pos, 4); // Collapses to selection.end()
    assert_eq!(cursor.affinity, CursorAffinity::Right);
    assert!(selection.is_empty());
}

// ============================================================================
// 13.4 Hit-Test Resets Affinity to Left
// ============================================================================

#[test]
fn test_hit_test_click_sets_affinity_left() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(0);
    cursor.affinity = CursorAffinity::Right; // Start with Right
    let mut selection = Selection::at(0);

    // Click at x=25.0 (between 'e' and 'l')
    hit_test_click(&mut cursor, &mut selection, &boundaries, 25.0, 0.0);

    // Affinity should be Left regardless of where click lands
    assert_eq!(cursor.affinity, CursorAffinity::Left);
}

#[test]
fn test_hit_test_click_always_left_even_rightside() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(0);
    cursor.affinity = CursorAffinity::Right;
    let mut selection = Selection::at(0);

    // Click at right side of text
    hit_test_click(&mut cursor, &mut selection, &boundaries, 45.0, 0.0);

    // Affinity should still be Left
    assert_eq!(cursor.affinity, CursorAffinity::Left);
}

// ============================================================================
// 13.5 Word Navigation Aligns Affinity with Direction
// ============================================================================

#[test]
fn test_ctrl_left_sets_affinity_left() {
    let text = "hello world";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(8); // In "world"
    cursor.affinity = CursorAffinity::Right;
    let mut selection = Selection::at(8);

    move_word_left(&mut cursor, &mut selection, &boundaries, text);

    assert_eq!(cursor.affinity, CursorAffinity::Left);
}

#[test]
fn test_ctrl_right_sets_affinity_right() {
    let text = "hello world";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(2); // In "hello"
    cursor.affinity = CursorAffinity::Left;
    let mut selection = Selection::at(2);

    move_word_right(&mut cursor, &mut selection, &boundaries, text);

    assert_eq!(cursor.affinity, CursorAffinity::Right);
}

#[test]
fn test_ctrl_shift_left_sets_affinity_left() {
    let text = "hello world";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(8);
    cursor.affinity = CursorAffinity::Right;
    let mut selection = Selection::at(8);

    move_word_left_select(&mut cursor, &mut selection, &boundaries, text);

    assert_eq!(cursor.affinity, CursorAffinity::Left);
}

#[test]
fn test_ctrl_shift_right_sets_affinity_right() {
    let text = "hello world";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(2);
    cursor.affinity = CursorAffinity::Left;
    let mut selection = Selection::at(2);

    move_word_right_select(&mut cursor, &mut selection, &boundaries, text);

    assert_eq!(cursor.affinity, CursorAffinity::Right);
}

// ============================================================================
// 13.6 Home/End Sets Affinity Appropriately
// ============================================================================

#[test]
fn test_home_sets_affinity_left() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(3);
    cursor.affinity = CursorAffinity::Right;
    let mut selection = Selection::at(3);

    move_home(&mut cursor, &mut selection, &boundaries);

    assert_eq!(cursor.pos, 0);
    assert_eq!(cursor.affinity, CursorAffinity::Left);
}

#[test]
fn test_end_sets_affinity_right() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(2);
    cursor.affinity = CursorAffinity::Left;
    let mut selection = Selection::at(2);

    move_end(&mut cursor, &mut selection, &boundaries);

    assert_eq!(cursor.affinity, CursorAffinity::Right);
}

#[test]
fn test_shift_home_sets_affinity_left() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(3);
    cursor.affinity = CursorAffinity::Right;
    let mut selection = Selection::at(3);

    move_home_select(&mut cursor, &mut selection, &boundaries);

    assert_eq!(cursor.affinity, CursorAffinity::Left);
}

#[test]
fn test_shift_end_sets_affinity_right() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(2);
    cursor.affinity = CursorAffinity::Left;
    let mut selection = Selection::at(2);

    move_end_select(&mut cursor, &mut selection, &boundaries);

    assert_eq!(cursor.affinity, CursorAffinity::Right);
}

#[test]
fn test_ctrl_home_sets_affinity_left() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(3);
    cursor.affinity = CursorAffinity::Right;
    let mut selection = Selection::at(3);

    move_to_paragraph_start(&mut cursor, &mut selection, &boundaries);

    assert_eq!(cursor.pos, 0);
    assert_eq!(cursor.affinity, CursorAffinity::Left);
}

#[test]
fn test_ctrl_end_sets_affinity_right() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(2);
    cursor.affinity = CursorAffinity::Left;
    let mut selection = Selection::at(2);

    move_to_paragraph_end(&mut cursor, &mut selection, &boundaries);

    assert_eq!(cursor.pos, 5); // Sentinel
    assert_eq!(cursor.affinity, CursorAffinity::Right);
}

#[test]
fn test_ctrl_shift_home_sets_affinity_left() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(3);
    cursor.affinity = CursorAffinity::Right;
    let mut selection = Selection::at(3);

    move_to_paragraph_start_select(&mut cursor, &mut selection, &boundaries);

    assert_eq!(cursor.affinity, CursorAffinity::Left);
}

#[test]
fn test_ctrl_shift_end_sets_affinity_right() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(2);
    cursor.affinity = CursorAffinity::Left;
    let mut selection = Selection::at(2);

    move_to_paragraph_end_select(&mut cursor, &mut selection, &boundaries);

    assert_eq!(cursor.affinity, CursorAffinity::Right);
}

// ============================================================================
// 13.7 No Illegal Jumps at Boundaries
// ============================================================================

#[test]
fn test_left_at_first_cluster_stays_put() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(0);
    let mut selection = Selection::at(0);

    move_left_collapse(&mut cursor, &mut selection, &boundaries);

    assert_eq!(cursor.pos, 0);
    assert_eq!(cursor.affinity, CursorAffinity::Left);
}

#[test]
fn test_right_at_last_cluster_stays_put() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(5); // Sentinel
    let mut selection = Selection::at(5);

    move_right_collapse(&mut cursor, &mut selection, &boundaries);

    assert_eq!(cursor.pos, 5);
    assert_eq!(cursor.affinity, CursorAffinity::Right);
}

// ============================================================================
// 13.8 Ligature Scenario Simulation (ASCII stand-in)
// ============================================================================

/// Simulate a ligature where multiple input chars map to one visual cluster.
/// For example, "fi" ligature: two chars (byte 0-1 and 1-2) but one visual unit.
fn make_ligature_boundaries() -> Vec<ClusterBoundary> {
    // Text: "fib" where "fi" is a ligature
    // Cluster 0: bytes 0-2 (the "fi" ligature), x=0
    // Cluster 1: byte 2-3 ("b"), x=10
    // Sentinel: byte 3, x=20
    vec![
        ClusterBoundary {
            byte_start: 0,
            byte_end: 2,
            line_index: 0,
            x_logical: 0.0,
        },
        ClusterBoundary {
            byte_start: 2,
            byte_end: 3,
            line_index: 0,
            x_logical: 10.0,
        },
        ClusterBoundary {
            byte_start: 3,
            byte_end: 3,
            line_index: 0,
            x_logical: 20.0,
        },
    ]
}

#[test]
fn test_ligature_left_from_after_ligature() {
    let boundaries = make_ligature_boundaries();

    let mut cursor = TextCursor::at(2); // After "fi" ligature
    let mut selection = Selection::at(2);

    move_left_collapse(&mut cursor, &mut selection, &boundaries);

    // Should go to start of ligature (byte 0)
    assert_eq!(cursor.pos, 0);
    assert_eq!(cursor.affinity, CursorAffinity::Left);
}

#[test]
fn test_ligature_right_from_before_ligature() {
    let boundaries = make_ligature_boundaries();

    let mut cursor = TextCursor::at(0); // At start
    let mut selection = Selection::at(0);

    move_right_collapse(&mut cursor, &mut selection, &boundaries);

    // Should skip entire ligature and land at byte 2
    assert_eq!(cursor.pos, 2);
    assert_eq!(cursor.affinity, CursorAffinity::Right);
}

#[test]
fn test_ligature_affinity_preserved_on_vertical_nav() {
    // Two-line text where line 0 has a ligature
    let boundaries = vec![
        // Line 0: "fi" ligature + "b"
        ClusterBoundary {
            byte_start: 0,
            byte_end: 2,
            line_index: 0,
            x_logical: 0.0,
        },
        ClusterBoundary {
            byte_start: 2,
            byte_end: 3,
            line_index: 0,
            x_logical: 10.0,
        },
        // Line 1: "abc"
        ClusterBoundary {
            byte_start: 3,
            byte_end: 4,
            line_index: 1,
            x_logical: 0.0,
        },
        ClusterBoundary {
            byte_start: 4,
            byte_end: 5,
            line_index: 1,
            x_logical: 10.0,
        },
        ClusterBoundary {
            byte_start: 5,
            byte_end: 6,
            line_index: 1,
            x_logical: 20.0,
        },
        // Sentinel
        ClusterBoundary {
            byte_start: 6,
            byte_end: 6,
            line_index: 1,
            x_logical: 30.0,
        },
    ];

    let mut cursor = TextCursor::at(3); // Start of line 1
    cursor.affinity = CursorAffinity::Right;
    let mut selection = Selection::at(3);

    move_up(&mut cursor, &mut selection, &boundaries);

    // Affinity should be preserved after vertical navigation
    assert_eq!(cursor.affinity, CursorAffinity::Right);
}

// ============================================================================
// 13.9 Default Affinity Tests
// ============================================================================

#[test]
fn test_new_cursor_has_left_affinity() {
    let cursor = TextCursor::new();
    assert_eq!(cursor.affinity, CursorAffinity::Left);
}

#[test]
fn test_cursor_at_has_left_affinity() {
    let cursor = TextCursor::at(5);
    assert_eq!(cursor.affinity, CursorAffinity::Left);
}

#[test]
fn test_cursor_at_with_affinity() {
    let cursor = TextCursor::at_with_affinity(5, CursorAffinity::Right);
    assert_eq!(cursor.pos, 5);
    assert_eq!(cursor.affinity, CursorAffinity::Right);
}

// ============================================================================
// 13.10 TextCursor Method Affinity Updates
// ============================================================================

#[test]
fn test_text_cursor_move_left_sets_affinity() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(3);
    cursor.affinity = CursorAffinity::Right;

    cursor.move_left(&boundaries);

    assert_eq!(cursor.pos, 2);
    assert_eq!(cursor.affinity, CursorAffinity::Left);
}

#[test]
fn test_text_cursor_move_right_sets_affinity() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(2);
    cursor.affinity = CursorAffinity::Left;

    cursor.move_right(&boundaries);

    assert_eq!(cursor.pos, 3);
    assert_eq!(cursor.affinity, CursorAffinity::Right);
}

#[test]
fn test_text_cursor_move_to_start_of_line_sets_affinity() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(3);
    cursor.affinity = CursorAffinity::Right;

    cursor.move_to_start_of_line(&boundaries);

    assert_eq!(cursor.pos, 0);
    assert_eq!(cursor.affinity, CursorAffinity::Left);
}

#[test]
fn test_text_cursor_move_to_end_of_line_sets_affinity() {
    let text = "hello";
    let boundaries = make_ascii_boundaries(text);

    let mut cursor = TextCursor::at(2);
    cursor.affinity = CursorAffinity::Left;

    cursor.move_to_end_of_line(&boundaries);

    assert_eq!(cursor.affinity, CursorAffinity::Right);
}

#[test]
fn test_collapse_to_preserves_affinity() {
    let mut cursor = TextCursor::at(0);
    cursor.affinity = CursorAffinity::Right;

    cursor.collapse_to(5);

    // collapse_to preserves current affinity
    assert_eq!(cursor.pos, 5);
    assert_eq!(cursor.affinity, CursorAffinity::Right);
}

#[test]
fn test_collapse_to_with_affinity() {
    let mut cursor = TextCursor::at(0);
    cursor.affinity = CursorAffinity::Left;

    cursor.collapse_to_with_affinity(5, CursorAffinity::Right);

    assert_eq!(cursor.pos, 5);
    assert_eq!(cursor.affinity, CursorAffinity::Right);
}
