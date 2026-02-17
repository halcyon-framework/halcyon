// =============================================================================
// RFC-HAL-172/259: Tree Guide Paint Helper
// =============================================================================
//
// Paint-layer helper that maps tree guide data (guide_mask, stem_down, depth)
// to renderable line segments for realized rows.
//
// Engine-driven: accepts any implementation of TreeRenderData trait,
// not a specific TreeProjection type. Guide data is computed by the
// hierarchical engine (RFC-HAL-259) and provided at paint time.
//
// INVARIANT-TREE-2: No tree logic may mutate column model, geometry, header,
//                   or horizontal resolution.
// INVARIANT-TREE-GUIDE-3: Guide data does not alter any RectF / cell rect /
//                          column width/offset.
//
// This module is PURE computation: it reads tree state + row geometry and
// produces segment rects. It does NOT access PaintSink directly.
//
// Guide rendering is a direct projection of topology bits (guide_mask, depth,
// stem_down) to paint rects. No heuristics, no compensations, no phase logic.
// =============================================================================

use super::row::RowProjection;
use crate::core::math::RectF;

/// Trait providing tree metadata for paint and hit-test operations.
///
/// Decouples paint helpers from any specific tree state implementation.
/// Implementors include engine-side projection views and test harnesses.
pub trait TreeRenderData {
    /// Tree depth for a row (0 for root nodes).
    fn depth(&self, row_index: usize) -> u32;
    /// Whether a row has children (for tree control zone detection).
    fn has_children(&self, row_index: usize) -> bool;
    /// Guide mask: bit `d` set means "draw vertical continuation line at depth d".
    fn guide_mask(&self, row_index: usize) -> u64;
    /// Stem-down flag: true when node is expanded and has children.
    fn stem_down(&self, row_index: usize) -> bool;
}

/// Kind of tree guide line segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeGuideKind {
    /// Vertical continuation line (full row height at ancestor depth).
    /// Bit `d` in guide_mask → continuation at depth d.
    Continuation,
    /// Vertical part of elbow connector (top of row to row center).
    /// Drawn at depth-1 when guide_mask does NOT already cover that depth.
    ElbowVertical,
    /// Horizontal part of elbow connector (from parent line to content start).
    ElbowHorizontal,
    /// Vertical stem extending down from expanded node (center to bottom).
    StemDown,
}

/// A tree guide line segment to be painted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TreeGuideSegment {
    /// Bounding rect for this segment (in body-relative coordinates).
    pub rect: RectF,
    /// Segment kind (for color/style differentiation if needed).
    pub kind: TreeGuideKind,
}

/// Emit tree guide segments for all realized rows.
///
/// Pure topology → paint mapping. For each row, reads guide_mask/depth/stem_down
/// and emits the corresponding line segments. No allocations — the caller decides
/// whether to collect or push directly to PaintSink.
///
/// # Arguments
/// * `realized_rows` - Currently realized row projections.
/// * `tree_data` - Engine-provided tree render metadata.
/// * `first_col_x` - X position of the first visible column (before indentation).
/// * `indent_step` - Pixels per depth level (TREE_INDENT_STEP).
/// * `line_width` - Width of guide lines in pixels.
/// * `viewport_y` - Y offset of body viewport (header height).
/// * `emit` - Callback receiving each computed segment.
pub fn emit_tree_guide_segments<F>(
    realized_rows: &[RowProjection],
    tree_data: &dyn TreeRenderData,
    first_col_x: f32,
    indent_step: f32,
    line_width: f32,
    viewport_y: f32,
    mut emit: F,
) where
    F: FnMut(TreeGuideSegment),
{
    let half_lw = line_width * 0.5;

    for row in realized_rows {
        let row_index = row.row_index;
        let depth = tree_data.depth(row_index);
        let mask = tree_data.guide_mask(row_index);
        let stem = tree_data.stem_down(row_index);

        let row_top = row.y_offset + viewport_y;
        let row_h = row.height;
        let mid_y = row_top + row_h * 0.5;

        // 1. Continuations: for every bit d set in mask, full-height vertical at depth d.
        if mask != 0 {
            let mut remaining = mask;
            while remaining != 0 {
                let d = remaining.trailing_zeros();
                let cx = center_x(first_col_x, indent_step, d);
                emit(TreeGuideSegment {
                    rect: RectF::new(cx - half_lw, row_top, line_width, row_h),
                    kind: TreeGuideKind::Continuation,
                });
                remaining &= remaining - 1;
            }
        }

        // 2. Elbow: non-root rows (depth > 0).
        if depth > 0 {
            let parent_depth = depth - 1;
            let parent_cx = center_x(first_col_x, indent_step, parent_depth);
            let child_indent_x = first_col_x + depth as f32 * indent_step;

            // Vertical part: row_top → mid_y, ONLY if continuation bit for parent_depth is NOT set.
            if mask & (1u64 << parent_depth.min(63)) == 0 {
                emit(TreeGuideSegment {
                    rect: RectF::new(parent_cx - half_lw, row_top, line_width, row_h * 0.5),
                    kind: TreeGuideKind::ElbowVertical,
                });
            }

            // Horizontal part: always, from parent_center_x → child_indent_x at mid_y.
            let horiz_width = child_indent_x - parent_cx;
            if horiz_width > 0.0 {
                emit(TreeGuideSegment {
                    rect: RectF::new(parent_cx, mid_y - half_lw, horiz_width, line_width),
                    kind: TreeGuideKind::ElbowHorizontal,
                });
            }
        }

        // 3. Stem down: expanded node, vertical from mid_y → row_bottom at own depth.
        if stem {
            let cx = center_x(first_col_x, indent_step, depth);
            emit(TreeGuideSegment {
                rect: RectF::new(cx - half_lw, mid_y, line_width, row_h * 0.5),
                kind: TreeGuideKind::StemDown,
            });
        }
    }
}

/// Collect tree guide rects for all realized rows into a Vec.
///
/// Identical geometry to `emit_tree_guide_segments` but returns rects instead of
/// calling a callback. Used by single-mesh guide rendering (push_rect_mesh).
///
/// # Arguments
/// * `realized_rows` - Currently realized row projections.
/// * `tree_data` - Engine-provided tree render metadata.
/// * `first_col_x` - X position of the first visible column (before indentation).
/// * `indent_step` - Pixels per depth level (TREE_INDENT_STEP).
/// * `line_width` - Width of guide lines in pixels.
/// * `viewport_y` - Y offset of body viewport (header height).
pub fn build_tree_guide_rects(
    realized_rows: &[RowProjection],
    tree_data: &dyn TreeRenderData,
    first_col_x: f32,
    indent_step: f32,
    line_width: f32,
    viewport_y: f32,
) -> Vec<RectF> {
    let mut rects = Vec::new();
    emit_tree_guide_segments(
        realized_rows,
        tree_data,
        first_col_x,
        indent_step,
        line_width,
        viewport_y,
        |seg| {
            rects.push(seg.rect);
        },
    );
    rects
}

/// Compute center x position for a given depth level.
///
/// center_x(d) = first_col_x + d * indent_step + indent_step / 2
#[inline]
fn center_x(first_col_x: f32, indent_step: f32, depth: u32) -> f32 {
    first_col_x + depth as f32 * indent_step + indent_step * 0.5
}
