// =============================================================================
// TabularSubstrate Tree Guide Paint Integration Tests
// =============================================================================
//
// Tests for RFC-HAL-172: Tree guide rendering (mask → segments mapping).
// Verifies emit_tree_guide_segments produces correct segment rects and kinds
// for various tree structures and expansion states.
// All tests use only public APIs.
// =============================================================================

use halcyon::widgets::tabular_view::row::RowId;
use halcyon::widgets::tabular_view::tree_paint::{
    TreeGuideKind, TreeGuideSegment, emit_tree_guide_segments,
};
use halcyon::widgets::tabular_view::{RowProjection, TreeNodeMeta, TreeProjection};

const INDENT_STEP: f32 = 16.0;
const LINE_WIDTH: f32 = 1.0;
const FIRST_COL_X: f32 = 0.0;
const VIEWPORT_Y: f32 = 24.0; // header height
const ROW_HEIGHT: f32 = 24.0;

/// Helper: compute center x for a given depth.
fn center_x(depth: u32) -> f32 {
    FIRST_COL_X + depth as f32 * INDENT_STEP + INDENT_STEP * 0.5
}

/// Helper: collect all segments for given rows and tree.
fn collect_segments(
    realized_rows: &[RowProjection],
    tree: &TreeProjection,
) -> Vec<TreeGuideSegment> {
    let mut segments = Vec::new();
    emit_tree_guide_segments(
        realized_rows,
        tree,
        FIRST_COL_X,
        INDENT_STEP,
        LINE_WIDTH,
        VIEWPORT_Y,
        |seg| segments.push(seg),
    );
    segments
}

/// Helper: create a RowProjection for testing.
fn make_row(row_index: usize, y_offset: f32) -> RowProjection {
    RowProjection::new(RowId::new(), row_index, y_offset, ROW_HEIGHT)
}

/// Helper: filter segments by kind.
fn filter_kind(segments: &[TreeGuideSegment], kind: TreeGuideKind) -> Vec<TreeGuideSegment> {
    segments
        .iter()
        .filter(|s| s.kind == kind)
        .copied()
        .collect()
}

// =============================================================================
// Test 1: Inactive tree emits no segments
// =============================================================================

#[test]
fn test_inactive_tree_no_segments() {
    let tree = TreeProjection::new();
    let rows = vec![make_row(0, 0.0), make_row(1, ROW_HEIGHT)];

    let segments = collect_segments(&rows, &tree);
    assert!(segments.is_empty(), "Inactive tree should emit no segments");
}

// =============================================================================
// Test 2: Single root with stem_down
// =============================================================================

#[test]
fn test_single_root_stem_down() {
    let mut tree = TreeProjection::new();
    tree.set_metadata(vec![
        TreeNodeMeta::root(true), // 0: root, expanded, has_children
        TreeNodeMeta::leaf(0, 1), // 1: child
    ]);
    tree.compute_visible_indices();

    let rows = vec![make_row(0, 0.0), make_row(1, ROW_HEIGHT)];
    let segments = collect_segments(&rows, &tree);

    // Root: stem_down only (no continuation, no elbow since depth=0)
    let stems = filter_kind(&segments, TreeGuideKind::StemDown);
    assert_eq!(stems.len(), 1, "Root should have one stem segment");

    let stem = &stems[0];
    let cx = center_x(0);
    let row_y = 0.0 + VIEWPORT_Y;
    let mid_y = row_y + ROW_HEIGHT * 0.5;
    assert_eq!(stem.rect.x, cx - LINE_WIDTH * 0.5);
    assert_eq!(stem.rect.y, mid_y);
    assert_eq!(stem.rect.width, LINE_WIDTH);
    assert_eq!(stem.rect.height, ROW_HEIGHT * 0.5);
}

// =============================================================================
// Test 3: Child node gets elbow segments
// =============================================================================

#[test]
fn test_child_elbow_segments() {
    let mut tree = TreeProjection::new();
    tree.set_metadata(vec![
        TreeNodeMeta::root(true), // 0: root (only root → last root)
        TreeNodeMeta::leaf(0, 1), // 1: child (last child of root)
    ]);
    tree.compute_visible_indices();

    let rows = vec![make_row(0, 0.0), make_row(1, ROW_HEIGHT)];
    let segments = collect_segments(&rows, &tree);

    // Child (depth=1): elbow from parent's depth (0).
    // guide_mask = 0 (root is last/only root), so elbow vertical IS emitted.
    let elbow_v = filter_kind(&segments, TreeGuideKind::ElbowVertical);
    assert_eq!(elbow_v.len(), 1, "Child should have elbow vertical");

    let ev = &elbow_v[0];
    let cx = center_x(0); // parent depth
    let row_y = ROW_HEIGHT + VIEWPORT_Y;
    assert_eq!(ev.rect.x, cx - LINE_WIDTH * 0.5);
    assert_eq!(ev.rect.y, row_y);
    assert_eq!(ev.rect.width, LINE_WIDTH);
    assert_eq!(ev.rect.height, ROW_HEIGHT * 0.5);

    let elbow_h = filter_kind(&segments, TreeGuideKind::ElbowHorizontal);
    assert_eq!(elbow_h.len(), 1, "Child should have elbow horizontal");

    let eh = &elbow_h[0];
    let content_x = FIRST_COL_X + 1.0 * INDENT_STEP; // depth=1
    let mid_y = row_y + ROW_HEIGHT * 0.5;
    assert_eq!(eh.rect.x, cx);
    assert_eq!(eh.rect.y, mid_y - LINE_WIDTH * 0.5);
    assert_eq!(eh.rect.width, content_x - cx);
    assert_eq!(eh.rect.height, LINE_WIDTH);
}

// =============================================================================
// Test 4: Continuation suppresses elbow vertical
// =============================================================================

#[test]
fn test_continuation_suppresses_elbow_vertical() {
    // When guide_mask has the bit at parent's depth set,
    // the continuation line covers the elbow vertical → no ElbowVertical emitted.

    let mut tree = TreeProjection::new();
    tree.set_metadata(vec![
        TreeNodeMeta::root(true),        // 0: root0 (NOT last root)
        TreeNodeMeta::child(0, 1, true), // 1: a (has children)
        TreeNodeMeta::leaf(1, 2),        // 2: a1 (child of a)
        TreeNodeMeta::root(false),       // 3: root1 (last root)
    ]);
    tree.compute_visible_indices();

    // a1 (index 2): parent=a(1), mask = bit 1 (a is NOT last child... wait)
    // Actually: a's parent is root0. root0 is NOT last root → bit 0 set.
    // So a1.mask has bit 0 (root0 not last root via a's mask inheritance).
    // But a1's direct parent is a(depth=1). Elbow at parent_depth=1.
    // Does mask have bit 1? a1.mask = mask[a] | (if a not last child: 1<<a.depth)
    // a is the only child of root0 → a IS last child → no bit 1.
    // So a1.mask = mask[a] = mask[root0] | (if root0 not last: 1<<0) = 0|1 = 1.
    // Wait: mask[a] = mask[root0] | (if root0 not last root: 1<<root0.depth=0) = 0 | 1 = 1.
    // a1.mask = mask[a] | (if a not last child of root0: 1<<a.depth) = 1 | (a IS last child→0) = 1.
    // So a1.mask = 1 (bit 0 only). Elbow at parent_depth=1. Bit 1 NOT set.
    // Therefore elbow vertical IS emitted for a1.

    // For the suppression test, we need a case where bit at parent_depth IS set.
    // Let's use a multi-root tree:
    //   root0 (not last root)
    //     child0 (depth=1)
    //   root1 (last root)
    // child0.mask: root0 not last → bit 0 set. Elbow at parent_depth=0. Bit 0 IS set.
    // → ElbowVertical suppressed.

    let mut tree2 = TreeProjection::new();
    tree2.set_metadata(vec![
        TreeNodeMeta::root(true),  // 0: root0 (NOT last root)
        TreeNodeMeta::leaf(0, 1),  // 1: child0 of root0
        TreeNodeMeta::root(false), // 2: root1 (last root)
    ]);
    tree2.compute_visible_indices();

    // child0 (index 1): mask = bit 0 (root0 not last root).
    // Elbow at parent_depth = 0. Bit 0 IS set → suppressed.
    assert_eq!(tree2.guide_mask(1) & 1, 1, "bit 0 should be set");

    let rows = vec![make_row(1, ROW_HEIGHT)]; // only child0 realized
    let segments = collect_segments(&rows, &tree2);

    let elbow_v = filter_kind(&segments, TreeGuideKind::ElbowVertical);
    assert!(
        elbow_v.is_empty(),
        "ElbowVertical suppressed when continuation covers it"
    );

    // Continuation and ElbowHorizontal should still be present
    let conts = filter_kind(&segments, TreeGuideKind::Continuation);
    assert_eq!(conts.len(), 1, "Continuation at depth 0");

    let elbow_h = filter_kind(&segments, TreeGuideKind::ElbowHorizontal);
    assert_eq!(elbow_h.len(), 1, "ElbowHorizontal still emitted");
}

// =============================================================================
// Test 5: Deep tree multi-level continuation
// =============================================================================

#[test]
fn test_deep_tree_continuations() {
    // Tree:
    //   root0 (NOT last root)
    //     a (NOT last child of root0)
    //       a1 (last child of a)
    //     b (last child of root0)
    //   root1 (last root)

    let mut tree = TreeProjection::new();
    tree.set_metadata(vec![
        TreeNodeMeta::root(true),        // 0: root0
        TreeNodeMeta::child(0, 1, true), // 1: a
        TreeNodeMeta::leaf(1, 2),        // 2: a1
        TreeNodeMeta::leaf(0, 1),        // 3: b
        TreeNodeMeta::root(false),       // 4: root1
    ]);
    tree.compute_visible_indices();

    // a1 (index 2): mask = bits 0+1 (root0 not last, a not last child)
    assert_eq!(tree.guide_mask(2), 0b11);

    let rows = vec![make_row(2, 2.0 * ROW_HEIGHT)];
    let segments = collect_segments(&rows, &tree);

    let conts = filter_kind(&segments, TreeGuideKind::Continuation);
    assert_eq!(conts.len(), 2, "Two continuation lines (bits 0 and 1)");

    // Verify positions
    let mut cont_xs: Vec<f32> = conts.iter().map(|s| s.rect.x + LINE_WIDTH * 0.5).collect();
    cont_xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(cont_xs[0], center_x(0), "Continuation at depth 0");
    assert_eq!(cont_xs[1], center_x(1), "Continuation at depth 1");

    // Elbow: depth=2, parent_depth=1. Bit 1 IS set → no ElbowVertical.
    let elbow_v = filter_kind(&segments, TreeGuideKind::ElbowVertical);
    assert!(elbow_v.is_empty(), "Bit 1 set → ElbowVertical suppressed");

    // ElbowHorizontal still present
    let elbow_h = filter_kind(&segments, TreeGuideKind::ElbowHorizontal);
    assert_eq!(elbow_h.len(), 1);
    let eh = &elbow_h[0];
    assert_eq!(
        eh.rect.x,
        center_x(1),
        "Horizontal from parent depth 1 center"
    );
}

// =============================================================================
// Test 6: Collapsed node has no stem, children hidden
// =============================================================================

#[test]
fn test_collapsed_node_no_stem() {
    let mut tree = TreeProjection::new();
    tree.set_metadata(vec![
        TreeNodeMeta::root(true),        // 0: root
        TreeNodeMeta::child(0, 1, true), // 1: child with children
        TreeNodeMeta::leaf(1, 2),        // 2: grandchild
    ]);
    tree.collapse(1); // collapse child
    tree.compute_visible_indices();

    // Only root and child visible (grandchild hidden)
    assert_eq!(tree.visible_indices(), &[0, 1]);

    // Realize only visible rows
    let rows = vec![make_row(0, 0.0), make_row(1, ROW_HEIGHT)];
    let segments = collect_segments(&rows, &tree);

    // Root: stem_down = true (expanded, has children)
    let stems = filter_kind(&segments, TreeGuideKind::StemDown);
    assert_eq!(stems.len(), 1, "Only root has stem");
    assert_eq!(
        stems[0].rect.x + LINE_WIDTH * 0.5,
        center_x(0),
        "Root stem at depth 0"
    );

    // Child: stem_down = false (collapsed)
    // No stem for child
    let child_stems: Vec<_> = stems
        .iter()
        .filter(|s| s.rect.y > VIEWPORT_Y + ROW_HEIGHT * 0.5)
        .collect();
    assert!(child_stems.is_empty(), "Collapsed child has no stem");
}

// =============================================================================
// Test 7: Empty realized rows produces no segments
// =============================================================================

#[test]
fn test_empty_realized_rows() {
    let mut tree = TreeProjection::new();
    tree.set_metadata(vec![TreeNodeMeta::root(true)]);
    tree.compute_visible_indices();

    let rows: Vec<RowProjection> = vec![];
    let segments = collect_segments(&rows, &tree);
    assert!(segments.is_empty(), "No realized rows → no segments");
}

// =============================================================================
// Test 8: Multiple siblings continuation positioning
// =============================================================================

#[test]
fn test_sibling_continuation_full_height() {
    // Three children under root (only root), root not last → no bit 0.
    // Children don't generate continuations here since root is only root.

    let mut tree = TreeProjection::new();
    tree.set_metadata(vec![
        TreeNodeMeta::root(true), // 0: root (only root)
        TreeNodeMeta::leaf(0, 1), // 1: child0
        TreeNodeMeta::leaf(0, 1), // 2: child1
        TreeNodeMeta::leaf(0, 1), // 3: child2
    ]);
    tree.compute_visible_indices();

    // All masks are 0 (root is only/last root)
    assert_eq!(tree.guide_mask(1), 0);
    assert_eq!(tree.guide_mask(2), 0);
    assert_eq!(tree.guide_mask(3), 0);

    let rows = vec![
        make_row(1, ROW_HEIGHT),
        make_row(2, 2.0 * ROW_HEIGHT),
        make_row(3, 3.0 * ROW_HEIGHT),
    ];
    let segments = collect_segments(&rows, &tree);

    // No continuation segments (all masks = 0)
    let conts = filter_kind(&segments, TreeGuideKind::Continuation);
    assert!(conts.is_empty(), "Only-root tree: no continuations");

    // All children have ElbowVertical (bit 0 not set, depth=1, parent_depth=0)
    let elbow_v = filter_kind(&segments, TreeGuideKind::ElbowVertical);
    assert_eq!(elbow_v.len(), 3, "Three children get elbow verticals");
}

// =============================================================================
// Test 9: Segment rect precision for non-zero first_col_x
// =============================================================================

#[test]
fn test_nonzero_first_col_x() {
    let mut tree = TreeProjection::new();
    tree.set_metadata(vec![
        TreeNodeMeta::root(true), // 0: root
        TreeNodeMeta::leaf(0, 1), // 1: child
    ]);
    tree.compute_visible_indices();

    let first_col_x = 50.0;
    let rows = vec![make_row(0, 0.0), make_row(1, ROW_HEIGHT)];

    let mut segments = Vec::new();
    emit_tree_guide_segments(
        &rows,
        &tree,
        first_col_x,
        INDENT_STEP,
        LINE_WIDTH,
        VIEWPORT_Y,
        |seg| segments.push(seg),
    );

    // Root stem at center_x(0) = 50 + 0 + 8 = 58
    let stems = filter_kind(&segments, TreeGuideKind::StemDown);
    assert_eq!(stems.len(), 1);
    assert_eq!(stems[0].rect.x, 58.0 - LINE_WIDTH * 0.5);

    // Child elbow horizontal from center_x(0)=58 to content_x=50+16=66
    let elbow_h = filter_kind(&segments, TreeGuideKind::ElbowHorizontal);
    assert_eq!(elbow_h.len(), 1);
    assert_eq!(elbow_h[0].rect.x, 58.0);
    assert_eq!(elbow_h[0].rect.width, 66.0 - 58.0);
}

// =============================================================================
// Test 10: Viewport Y offset applied correctly
// =============================================================================

#[test]
fn test_viewport_y_offset() {
    let mut tree = TreeProjection::new();
    tree.set_metadata(vec![
        TreeNodeMeta::root(true), // 0: root
        TreeNodeMeta::leaf(0, 1), // 1: child
    ]);
    tree.compute_visible_indices();

    let viewport_y = 32.0; // custom header height
    let rows = vec![make_row(0, 0.0), make_row(1, ROW_HEIGHT)];

    let mut segments = Vec::new();
    emit_tree_guide_segments(
        &rows,
        &tree,
        FIRST_COL_X,
        INDENT_STEP,
        LINE_WIDTH,
        viewport_y,
        |seg| segments.push(seg),
    );

    // Root stem: y = 0.0 + 32.0 + 24.0*0.5 = 44.0
    let stems = filter_kind(&segments, TreeGuideKind::StemDown);
    assert_eq!(stems[0].rect.y, 44.0);

    // Child elbow vertical: y = 24.0 + 32.0 = 56.0
    let elbow_v = filter_kind(&segments, TreeGuideKind::ElbowVertical);
    assert_eq!(elbow_v[0].rect.y, 56.0);
}

// =============================================================================
// Test 11: Root node has no elbow
// =============================================================================

#[test]
fn test_root_no_elbow() {
    let mut tree = TreeProjection::new();
    tree.set_metadata(vec![TreeNodeMeta::root(true), TreeNodeMeta::leaf(0, 1)]);
    tree.compute_visible_indices();

    // Only realize root
    let rows = vec![make_row(0, 0.0)];
    let segments = collect_segments(&rows, &tree);

    let elbow_v = filter_kind(&segments, TreeGuideKind::ElbowVertical);
    let elbow_h = filter_kind(&segments, TreeGuideKind::ElbowHorizontal);
    assert!(elbow_v.is_empty(), "Root has no elbow vertical");
    assert!(elbow_h.is_empty(), "Root has no elbow horizontal");

    // Only stem_down for root
    let stems = filter_kind(&segments, TreeGuideKind::StemDown);
    assert_eq!(stems.len(), 1);
}
