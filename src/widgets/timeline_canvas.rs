// SPEC-HAL-336 §5: TimelineCanvas — Row-Bound Interval Projection Widget
//
// Thin projection over TemporalSubstrate. Paints intervals, bands, arrows,
// and markers from the substrate's per-frame snapshot, lane resolution, and
// geometry resolution.
//
// INV-336-1:  Mapping, spans, gridlines, and the now marker come from the
//             substrate (resolution + engine). The canvas computes none of it.
// INV-336-R1: push_rect, push_path (filled), and the text engine only.
//             Hollow style renders as four 1px strips — no border-rect or
//             rounded primitives.
// SPEC-PM-009-R3: All paint geometry lives in the pure functions below;
//             hit-testing (interaction task) calls the same functions.
//
// Interaction is NOT implemented here: no handle_event override exists, so
// the canvas is inert beyond painting (Display tier). FORBID-336-1/2/3 hold
// by construction until the interaction task lands.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{Color, LAYER_CONTENT};
use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::engines::temporal::{
    IntervalEdge, IntervalLayer, IntervalStyle, MarkerStyle, TemporalSubstrate,
};
use crate::renderer::path::Path;
use crate::utils::id::WidgetInternalId;

// Deterministic rendering constants (SPEC-HAL-336 §5).
pub(crate) const BAR_MARGIN: f32 = 2.0;
pub(crate) const LANE_GAP: f32 = 1.0;
const PROGRESS_DARKEN: f32 = 0.25;
const BASELINE_ALPHA: f32 = 0.30;
const PREVIEW_ALPHA: f32 = 0.50;
const NON_WORKING_ALPHA: f32 = 0.50;
pub(crate) const DASH_LEN: f32 = 4.0;
pub(crate) const DASH_GAP: f32 = 3.0;
const OUTLINE: f32 = 1.0;
const HATCH_PITCH: f32 = 4.0;
const ARROW_STUB: f32 = 8.0;
const ARROW_HEAD: f32 = 5.0;
const MARKER_GLYPH: f32 = 8.0;

/// SPEC-HAL-336 §2: interaction policy. Display renders and (in the
/// interaction task) navigates the viewport only; Select adds selection and
/// activation intents; Edit adds drag-move and drag-resize intents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TemporalCanvasPolicy {
    #[default]
    Display,
    Select,
    Edit,
}

/// Frame-resolved row geometry from the row authority (INV-335-R2).
/// `y` is relative to the canvas top.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowGeometry {
    pub id: u64,
    pub y: f32,
    pub height: f32,
}

// =============================================================================
// Pure geometry (SPEC-PM-009-R3: paint and hit-test share these verbatim)
// =============================================================================

/// INV-336-R2: interval rect from resolved horizontal extent, row geometry,
/// and lane resolution. Non-milestone intervals paint at minimum 1px width.
pub(crate) fn interval_paint_rect(
    x0: f32,
    x1: f32,
    row_y: f32,
    row_h: f32,
    lane: u8,
    lane_count: u8,
    margin: f32,
    lane_gap: f32,
) -> RectF {
    let n = lane_count.max(1) as f32;
    let lane_h = (row_h - 2.0 * margin) / n;
    let y = row_y + margin + lane as f32 * lane_h;
    let h = (lane_h - lane_gap).max(1.0);
    let w = (x1 - x0).max(1.0);
    RectF::new(x0, y, w, h)
}

/// INV-336-R6: dash spans along an edge of the given length.
/// Returns (offset, len) pairs; the final dash clips to the edge.
pub(crate) fn dash_spans(len: f32, dash: f32, gap: f32) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    let mut at = 0.0;
    while at < len {
        out.push((at, dash.min(len - at)));
        at += dash + gap;
    }
    out
}

/// INV-336-R4: deterministic label placement rule.
pub(crate) fn label_fits_inside(run_width: f32, bar_width: f32, pad: f32) -> bool {
    run_width <= bar_width - 2.0 * pad
}

// =============================================================================
// Widget
// =============================================================================

pub struct TimelineCanvas {
    id: WidgetInternalId,
    substrate: Rc<RefCell<TemporalSubstrate>>,
    policy: TemporalCanvasPolicy,
    rows: Vec<RowGeometry>,
}

impl TimelineCanvas {
    pub fn new(substrate: Rc<RefCell<TemporalSubstrate>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            substrate,
            policy: TemporalCanvasPolicy::Display,
            rows: Vec::new(),
        }
    }

    pub fn with_policy(mut self, policy: TemporalCanvasPolicy) -> Self {
        self.policy = policy;
        self
    }

    pub fn policy(&self) -> TemporalCanvasPolicy {
        self.policy
    }

    /// Frame-resolved row geometry from the row authority. Empty = free
    /// mode: one implicit row spanning the canvas; descriptor row ids are
    /// ignored (SPEC-HAL-335 §7).
    pub fn set_row_geometry(&mut self, rows: Vec<RowGeometry>) {
        self.rows = rows;
    }

    /// Four 1px strips forming a rectangle outline (INV-336-R1: no
    /// border-rect primitive).
    fn stroke_rect_strips(cx: &mut PaintContext, r: RectF, t: f32, color: Color) {
        cx.scene
            .push_rect(RectF::new(r.x, r.y, r.width, t), color, LAYER_CONTENT, None);
        cx.scene.push_rect(
            RectF::new(r.x, r.y + r.height - t, r.width, t),
            color,
            LAYER_CONTENT,
            None,
        );
        cx.scene
            .push_rect(RectF::new(r.x, r.y, t, r.height), color, LAYER_CONTENT, None);
        cx.scene.push_rect(
            RectF::new(r.x + r.width - t, r.y, t, r.height),
            color,
            LAYER_CONTENT,
            None,
        );
    }

    fn dashed_rect_outline(cx: &mut PaintContext, r: RectF, color: Color) {
        for (off, len) in dash_spans(r.width, DASH_LEN, DASH_GAP) {
            cx.scene.push_rect(
                RectF::new(r.x + off, r.y, len, OUTLINE),
                color,
                LAYER_CONTENT,
                None,
            );
            cx.scene.push_rect(
                RectF::new(r.x + off, r.y + r.height - OUTLINE, len, OUTLINE),
                color,
                LAYER_CONTENT,
                None,
            );
        }
        for (off, len) in dash_spans(r.height, DASH_LEN, DASH_GAP) {
            cx.scene.push_rect(
                RectF::new(r.x, r.y + off, OUTLINE, len),
                color,
                LAYER_CONTENT,
                None,
            );
            cx.scene.push_rect(
                RectF::new(r.x + r.width - OUTLINE, r.y + off, OUTLINE, len),
                color,
                LAYER_CONTENT,
                None,
            );
        }
    }

    /// INV-336-R7: 45° hatch as filled parallelograms, clipped to the bar.
    fn hatch_rect(cx: &mut PaintContext, r: RectF, color: Color) {
        cx.scene.begin_clip(r, None);
        let mut x = r.x - r.height;
        while x < r.x + r.width {
            let mut p = Path::new();
            p.move_to(x, r.y + r.height);
            p.line_to(x + r.height, r.y);
            p.line_to(x + r.height + 1.0, r.y);
            p.line_to(x + 1.0, r.y + r.height);
            p.close();
            cx.scene.push_path(p, color, LAYER_CONTENT, None);
            x += HATCH_PITCH;
        }
        cx.scene.end_clip();
    }

    /// INV-336-R5: filled diamond, side = lane content height, centered on x.
    fn diamond(cx: &mut PaintContext, center_x: f32, center_y: f32, half: f32, color: Color) {
        let mut p = Path::new();
        p.move_to(center_x, center_y - half);
        p.line_to(center_x + half, center_y);
        p.line_to(center_x, center_y + half);
        p.line_to(center_x - half, center_y);
        p.close();
        cx.scene.push_path(p, color, LAYER_CONTENT, None);
    }

    fn h_seg(cx: &mut PaintContext, x0: f32, x1: f32, y: f32, t: f32, color: Color) {
        let (a, b) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        cx.scene.push_rect(
            RectF::new(a, y - t / 2.0, (b - a).max(t), t),
            color,
            LAYER_CONTENT,
            None,
        );
    }

    fn v_seg(cx: &mut PaintContext, x: f32, y0: f32, y1: f32, t: f32, color: Color) {
        let (a, b) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        cx.scene.push_rect(
            RectF::new(x - t / 2.0, a, t, (b - a).max(t)),
            color,
            LAYER_CONTENT,
            None,
        );
    }

    /// Filled triangle arrowhead at (x, y), pointing right (+1) or left (−1).
    fn arrow_head(cx: &mut PaintContext, x: f32, y: f32, dir: f32, color: Color) {
        let mut p = Path::new();
        p.move_to(x, y);
        p.line_to(x - dir * ARROW_HEAD, y - ARROW_HEAD * 0.6);
        p.line_to(x - dir * ARROW_HEAD, y + ARROW_HEAD * 0.6);
        p.close();
        cx.scene.push_path(p, color, LAYER_CONTENT, None);
    }
}

impl WidgetDowncast for TimelineCanvas {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for TimelineCanvas {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let width = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            constraints.min_width
        };
        let height = if constraints.max_height.is_finite() {
            constraints.max_height
        } else {
            constraints.min_height
        };
        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let substrate = self.substrate.borrow();
        let resolution = substrate.resolution();
        let snapshot = substrate.snapshot();
        let lanes = substrate.lanes();
        let geometry = substrate.geometry();

        let pad = cx.theme.list_geom.padding_x;
        let font_size = cx.theme.typography.font_size;
        let bg = cx.theme.colors.surfaces.base0;
        let non_working = cx.theme.colors.surfaces.content.with_alpha(NON_WORKING_ALPHA);
        let grid = cx.theme.colors.borders.subtle;
        let label_inside = cx.theme.colors.typography.inverse;
        let label_outside = cx.theme.colors.typography.primary;
        let label_secondary = cx.theme.colors.typography.secondary;
        let arrow_default = cx.theme.colors.borders.strong;
        let arrow_critical = cx.theme.colors.semantic.error;
        let now_color = cx.theme.colors.accents.primary;

        // Row map: id → (absolute y, height). Free mode: one implicit row
        // spanning the canvas; every descriptor row id maps to it.
        let free_mode = self.rows.is_empty();
        let mut row_map: HashMap<u64, (f32, f32)> = HashMap::new();
        if !free_mode {
            for r in &self.rows {
                row_map.insert(r.id, (rect.y + r.y, r.height));
            }
        }
        let row_rect = |row: u64| -> Option<(f32, f32)> {
            if free_mode {
                Some((rect.y, rect.height))
            } else {
                row_map.get(&row).copied()
            }
        };

        cx.scene.push_rect(rect, bg, LAYER_CONTENT, None);
        cx.scene.begin_clip(rect, None);

        // 2. Non-working shading.
        for &(x0, x1) in &resolution.non_working {
            cx.scene.push_rect(
                RectF::new(rect.x + x0, rect.y, x1 - x0, rect.height),
                non_working,
                LAYER_CONTENT,
                None,
            );
        }

        // 3. Row bands.
        for band in &snapshot.bands {
            if let Some((ry, rh)) = row_rect(band.row) {
                let x0 = rect.x + geometry.x_of(band.range.start);
                let x1 = rect.x + geometry.x_of(band.range.end);
                cx.scene.push_rect(
                    RectF::new(x0, ry, (x1 - x0).max(1.0), rh),
                    band.color,
                    LAYER_CONTENT,
                    None,
                );
            }
        }

        // 4. Gridlines.
        for &gx in &resolution.gridlines {
            cx.scene.push_rect(
                RectF::new(rect.x + gx, rect.y, 1.0, rect.height),
                grid,
                LAYER_CONTENT,
                None,
            );
        }

        // 5/6/8. Intervals: Baseline → Primary → Preview (canonical order
        // already groups layers; explicit passes keep the paint order law).
        for pass in [
            IntervalLayer::Baseline,
            IntervalLayer::Primary,
            IntervalLayer::Preview,
        ] {
            for (i, d) in snapshot.intervals.iter().enumerate() {
                if d.layer != pass {
                    continue;
                }
                let Some((row_y, row_h)) = row_rect(d.row) else {
                    continue;
                };
                let lane = lanes.lane_of(i);
                let n = lanes.lane_count(d.row);
                let x0 = rect.x + geometry.x_of(d.range.start);
                let x1 = rect.x + geometry.x_of(d.range.end);
                let bar = interval_paint_rect(x0, x1, row_y, row_h, lane, n, BAR_MARGIN, LANE_GAP);

                match pass {
                    IntervalLayer::Baseline => {
                        cx.scene.push_rect(
                            bar,
                            d.color.with_alpha(BASELINE_ALPHA),
                            LAYER_CONTENT,
                            None,
                        );
                    }
                    IntervalLayer::Preview => {
                        cx.scene.push_rect(
                            bar,
                            d.color.with_alpha(PREVIEW_ALPHA),
                            LAYER_CONTENT,
                            None,
                        );
                        Self::dashed_rect_outline(cx, bar, d.color);
                    }
                    IntervalLayer::Primary => {
                        match d.style {
                            IntervalStyle::Milestone => {
                                let half = bar.height / 2.0;
                                Self::diamond(
                                    cx,
                                    x0,
                                    bar.y + half,
                                    half,
                                    d.color,
                                );
                                continue; // no progress, no label width rules
                            }
                            IntervalStyle::Solid => {
                                cx.scene.push_rect(bar, d.color, LAYER_CONTENT, None);
                            }
                            IntervalStyle::Hollow => {
                                Self::stroke_rect_strips(cx, bar, OUTLINE, d.color);
                            }
                            IntervalStyle::Hatched => {
                                Self::hatch_rect(cx, bar, d.color);
                            }
                        }

                        // INV-336-R3: progress fill.
                        if d.progress > 0.0 {
                            let pw = bar.width * d.progress.clamp(0.0, 1.0);
                            cx.scene.push_rect(
                                RectF::new(bar.x, bar.y, pw, bar.height),
                                d.color.darken(PROGRESS_DARKEN),
                                LAYER_CONTENT,
                                None,
                            );
                        }

                        // INV-336-R4: deterministic label rule.
                        if let Some(label) = &d.label {
                            let run = cx.text_engine.shape(label, font_size);
                            let ty = bar.y + (bar.height - run.height) / 2.0;
                            if label_fits_inside(run.width, bar.width, pad) {
                                cx.text_engine.draw(
                                    &run,
                                    bar.x + pad,
                                    ty,
                                    label_inside,
                                    cx.scene,
                                );
                            } else {
                                cx.text_engine.draw(
                                    &run,
                                    bar.x + bar.width + pad,
                                    ty,
                                    label_outside,
                                    cx.scene,
                                );
                            }
                        }
                    }
                }
            }
        }

        // 7. Arrows (painted after primaries; preview overlays them).
        for a in &snapshot.arrows {
            let (Some(fd), Some(td)) = (snapshot.interval(a.from), snapshot.interval(a.to))
            else {
                continue;
            };
            let (Some(fi), Some(ti)) = (snapshot.index_of(a.from), snapshot.index_of(a.to))
            else {
                continue;
            };
            let (Some((f_ry, f_rh)), Some((t_ry, t_rh))) = (row_rect(fd.row), row_rect(td.row))
            else {
                continue;
            };
            let f_bar = interval_paint_rect(
                rect.x + geometry.x_of(fd.range.start),
                rect.x + geometry.x_of(fd.range.end),
                f_ry,
                f_rh,
                lanes.lane_of(fi),
                lanes.lane_count(fd.row),
                BAR_MARGIN,
                LANE_GAP,
            );
            let t_bar = interval_paint_rect(
                rect.x + geometry.x_of(td.range.start),
                rect.x + geometry.x_of(td.range.end),
                t_ry,
                t_rh,
                lanes.lane_of(ti),
                lanes.lane_count(td.row),
                BAR_MARGIN,
                LANE_GAP,
            );

            let t = if a.critical { 2.0 } else { 1.0 };
            let color = if a.critical {
                arrow_critical
            } else {
                a.color.unwrap_or(arrow_default)
            };

            let fy = f_bar.y + f_bar.height / 2.0;
            let ty = t_bar.y + t_bar.height / 2.0;
            let fx = match a.from_edge {
                IntervalEdge::Start => f_bar.x,
                IntervalEdge::End => f_bar.x + f_bar.width,
            };
            let out_dir = match a.from_edge {
                IntervalEdge::Start => -1.0,
                IntervalEdge::End => 1.0,
            };
            let (tx, head_dir) = match a.to_edge {
                IntervalEdge::Start => (t_bar.x, 1.0),
                IntervalEdge::End => (t_bar.x + t_bar.width, -1.0),
            };
            let mid_x = fx + out_dir * ARROW_STUB;
            let approach_x = tx - head_dir * ARROW_HEAD;

            Self::h_seg(cx, fx, mid_x, fy, t, color);
            Self::v_seg(cx, mid_x, fy, ty, t, color);
            Self::h_seg(cx, mid_x, approach_x, ty, t, color);
            Self::arrow_head(cx, tx, ty, head_dir, color);
        }

        // 9. Markers, then the now marker on top.
        for m in &snapshot.markers {
            let mx = rect.x + geometry.x_of(m.ts);
            match m.style {
                MarkerStyle::VerticalLine => {
                    cx.scene.push_rect(
                        RectF::new(mx, rect.y, 1.0, rect.height),
                        m.color,
                        LAYER_CONTENT,
                        None,
                    );
                }
                MarkerStyle::Diamond => {
                    cx.scene.push_rect(
                        RectF::new(mx, rect.y, 1.0, rect.height),
                        m.color,
                        LAYER_CONTENT,
                        None,
                    );
                    Self::diamond(
                        cx,
                        mx + 0.5,
                        rect.y + 1.0 + MARKER_GLYPH / 2.0,
                        MARKER_GLYPH / 2.0,
                        m.color,
                    );
                }
                MarkerStyle::Flag => {
                    cx.scene.push_rect(
                        RectF::new(mx, rect.y, 1.0, rect.height),
                        m.color,
                        LAYER_CONTENT,
                        None,
                    );
                    let mut p = Path::new();
                    p.move_to(mx + 1.0, rect.y + 1.0);
                    p.line_to(mx + 1.0 + MARKER_GLYPH, rect.y + 1.0 + MARKER_GLYPH * 0.4);
                    p.line_to(mx + 1.0, rect.y + 1.0 + MARKER_GLYPH * 0.8);
                    p.close();
                    cx.scene.push_path(p, m.color, LAYER_CONTENT, None);
                }
            }
            if let Some(label) = &m.label {
                let run = cx.text_engine.shape(label, font_size);
                cx.text_engine
                    .draw(&run, mx + 3.0, rect.y + 2.0, label_secondary, cx.scene);
            }
        }

        if let Some(nx) = resolution.now_x {
            cx.scene.push_rect(
                RectF::new(rect.x + nx, rect.y, 2.0, rect.height),
                now_color,
                LAYER_CONTENT,
                None,
            );
        }

        cx.scene.end_clip();
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn debug_type_name(&self) -> &'static str {
        "TimelineCanvas"
    }
}
