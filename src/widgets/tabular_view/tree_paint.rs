// =============================================================================
// RFC-HAL-172: Tree Guide Paint Helper
// =============================================================================
//
// Paint-layer helper that maps TreeProjection guide data (guide_mask, stem_down,
// elbow_depth) to renderable line segments for realized rows.
//
// INVARIANT-TREE-2: No tree logic may mutate column model, geometry, header,
//                   or horizontal resolution.
// INVARIANT-TREE-GUIDE-3: Guide data does not alter any RectF / cell rect /
//                          column width/offset.
//
// This module is PURE computation: it reads tree state + row geometry and
// produces segment rects. It does NOT access PaintSink directly.
// =============================================================================

use super::row::RowProjection;
use super::tree::TreeProjection;
use crate::core::math::RectF;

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
/// RFC-HAL-172: Consumes guide_mask/stem_down/elbow_depth during paint.
/// Calls `emit` for each segment. No allocations — the caller decides
/// whether to collect or push directly to PaintSink.
///
/// # Arguments
/// * `realized_rows` - Currently realized row projections (from BodyDomain).
/// * `tree` - Tree projection with guide data.
/// * `first_col_x` - X position of the first visible column (before indentation).
/// * `indent_step` - Pixels per depth level (TREE_INDENT_STEP).
/// * `line_width` - Width of guide lines in pixels.
/// * `viewport_y` - Y offset of body viewport (header height).
/// * `emit` - Callback receiving each computed segment.
pub fn emit_tree_guide_segments<F>(
    realized_rows: &[RowProjection],
    tree: &TreeProjection,
    first_col_x: f32,
    indent_step: f32,
    line_width: f32,
    viewport_y: f32,
    mut emit: F,
) where
    F: FnMut(TreeGuideSegment),
{
    if !tree.is_active() {
        return;
    }

    let half_lw = line_width * 0.5;

    for row in realized_rows {
        let row_index = row.row_index;
        let depth = tree.depth(row_index);
        let mask = tree.guide_mask(row_index);
        let stem = tree.stem_down(row_index);

        let row_y = row.y_offset + viewport_y;
        let row_h = row.height;
        let mid_y = row_y + row_h * 0.5;

        // 1. Continuation lines: for each bit set in guide_mask
        emit_continuations(
            mask,
            first_col_x,
            indent_step,
            half_lw,
            row_y,
            row_h,
            &mut emit,
        );

        // 2. Elbow connector: non-root nodes branch from parent's depth
        if depth > 0 {
            let parent_depth = depth - 1;
            let cx = center_x(first_col_x, indent_step, parent_depth);

            // Vertical part: only if continuation at parent_depth doesn't already cover it
            if mask & (1u64 << parent_depth.min(63)) == 0 {
                emit(TreeGuideSegment {
                    rect: RectF::new(cx - half_lw, row_y, line_width, row_h * 0.5),
                    kind: TreeGuideKind::ElbowVertical,
                });
            }

            // Horizontal part: from parent's center to content start
            let content_x = first_col_x + depth as f32 * indent_step;
            let horiz_width = content_x - cx;
            if horiz_width > 0.0 {
                emit(TreeGuideSegment {
                    rect: RectF::new(cx, mid_y - half_lw, horiz_width, line_width),
                    kind: TreeGuideKind::ElbowHorizontal,
                });
            }
        }

        // 3. Stem down: expanded node extends line below
        if stem {
            let cx = center_x(first_col_x, indent_step, depth);
            emit(TreeGuideSegment {
                rect: RectF::new(cx - half_lw, mid_y, line_width, row_h * 0.5),
                kind: TreeGuideKind::StemDown,
            });
        }
    }
}

/// Compute center x position for a given depth level.
///
/// center_x(d) = first_col_x + d * indent_step + indent_step / 2
#[inline]
fn center_x(first_col_x: f32, indent_step: f32, depth: u32) -> f32 {
    first_col_x + depth as f32 * indent_step + indent_step * 0.5
}

/// Emit continuation line segments for all set bits in the guide mask.
#[inline]
fn emit_continuations<F>(
    mask: u64,
    first_col_x: f32,
    indent_step: f32,
    half_lw: f32,
    row_y: f32,
    row_h: f32,
    emit: &mut F,
) where
    F: FnMut(TreeGuideSegment),
{
    if mask == 0 {
        return;
    }
    let line_width = half_lw * 2.0;
    let mut remaining = mask;
    while remaining != 0 {
        let bit = remaining.trailing_zeros();
        let cx = center_x(first_col_x, indent_step, bit);
        emit(TreeGuideSegment {
            rect: RectF::new(cx - half_lw, row_y, line_width, row_h),
            kind: TreeGuideKind::Continuation,
        });
        remaining &= remaining - 1; // clear lowest set bit
    }
}
