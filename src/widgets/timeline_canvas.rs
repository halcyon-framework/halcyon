//! Timeline rendering and routed interaction over a shared [`TemporalSubstrate`] (HAL335/336).
//!
//! The engine supplies horizontal time mapping, frame descriptors, lanes and prepared
//! resolution. Composition supplies row geometry and owns vertical scrolling. The
//! canvas writes viewport width during Layout, but does not prepare a fresh resolution;
//! the caller prepares the ordinary shared per-frame engine state.
//!
//! [`TemporalCanvasPolicy`] gates interval interaction while viewport navigation/cursor
//! observation remain available in Display. Engine selection/geometry changes and
//! queued temporal intents are distinct from application-owned interval mutation.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

pub use crate::engines::temporal::RowGeometry;
use crate::{
    core::{
        event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        ordered_selection::OrderedSelectionAction,
        paint::{Color, LAYER_CONTENT},
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    engines::temporal::{
        IntervalId, IntervalLayer, IntervalStyle, LaneLayoutEngine, MarkerStyle, TemporalFrameSnapshot, TemporalIntent, TemporalSubstrate, TimeGeometryEngine,
    },
    model::{
        spatial::{
            SpatialAdapter, SpatialGestureClass, SpatialGestureFacts, SpatialInteractionPolicy, SpatialProjection, SpatialProjectionError, SpatialRouteSegment,
            SpatialRouteSegmentAxis, SpatialVisualPolicy, SpatialWheelZoomPolicy, realize_spatial_route_plan,
        },
        time::{TimeRange, Timestamp},
    },
    renderer::path::Path,
    utils::id::WidgetInternalId,
    widgets::timeline_spatial::{TimelineProjectionSession, TimelineSpatialAdapter, TimelineSpatialSnapshot, timeline_arrow_route_plan},
};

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
pub(crate) const ARROW_STUB: f32 = 8.0;
pub(crate) const ARROW_HEAD: f32 = 5.0;
pub(crate) const MARKER_GLYPH: f32 = 8.0;
pub(crate) const RESIZE_GRIP: f32 = 4.0;

/// Interaction tiers for the existing timeline canvas.
///
/// Display is the default and still permits cursor observation, horizontal viewport
/// changes and their intents, plus bound hand-tool vertical-pan output. Select adds
/// interval selection/activation/context paths; Edit also permits press arming and
/// DragStart-activated move/end-resize intent streams. Application intervals remain
/// owner-managed in every tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TemporalCanvasPolicy {
    /// Default: paint and viewport/cursor behavior, without interval selection/activation/context or Edit drag paths.
    #[default]
    Display,

    /// Adds press selection, context requests and double-click/Enter activation to Display behavior.
    Select,

    /// Adds captured press arming and DragStart-activated body/end-grip edit intents; the owner applies interval changes.
    Edit,
}

// =============================================================================
// Pure geometry (SPEC-PM-009-R3: paint and hit-test share these verbatim)
// =============================================================================

/// INV-336-R2: interval rect from resolved horizontal extent, row geometry,
/// and lane resolution. Non-milestone intervals paint at minimum 1px width.
pub(crate) fn interval_paint_rect(x0: f32, x1: f32, row_y: f32, row_h: f32, lane: u8, lane_count: u8, margin: f32, lane_gap: f32) -> RectF {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HitZone {
    Body,
    ResizeEnd,
}

/// INV-336-H1 / SPEC-PM-009-R3: identity hit-testing over the Primary layer,
/// topmost-first, walking the same interval_paint_rect paint uses. Operates
/// in widget-local space (x_of is viewport-local; rows are canvas-local).
pub(crate) fn hit_test_primary(
    snapshot: &TemporalFrameSnapshot,
    lanes: &LaneLayoutEngine,
    geometry: &TimeGeometryEngine,
    row_rect: impl Fn(u64) -> Option<(f32, f32)>,
    pos: (f32, f32),
    edit_grip: bool,
) -> (Option<(IntervalId, HitZone)>, Timestamp) {
    let ts = geometry.instant_at(pos.0);
    let lo = snapshot.intervals.partition_point(|d| d.layer < IntervalLayer::Primary);
    let hi = snapshot.intervals.partition_point(|d| d.layer <= IntervalLayer::Primary);

    for i in (lo..hi).rev() {
        let d = &snapshot.intervals[i];
        // A missing bound row contributes no Primary hit.
        let Some((row_y, row_h)) = row_rect(d.row) else {
            continue;
        };

        let x0 = geometry.x_of(d.range.start);
        let x1 = geometry.x_of(d.range.end);
        let bar = interval_paint_rect(x0, x1, row_y, row_h, lanes.lane_of(i), lanes.lane_count(d.row), BAR_MARGIN, LANE_GAP);

        // Milestones retain the existing independent half-height checks on both axes.
        let hit = if d.style == IntervalStyle::Milestone {
            let half = bar.height / 2.0;
            let cy = bar.y + half;
            (pos.0 - x0).abs() <= half && (pos.1 - cy).abs() <= half
        } else {
            pos.0 >= bar.x && pos.0 < bar.x + bar.width && pos.1 >= bar.y && pos.1 < bar.y + bar.height
        };

        if hit {
            let zone = if edit_grip && d.style != IntervalStyle::Milestone && pos.0 >= bar.x + bar.width - RESIZE_GRIP {
                HitZone::ResizeEnd
            } else {
                HitZone::Body
            };
            return (Some((d.id, zone)), ts);
        }
    }

    (None, ts)
}

// A press retains a descriptor-range copy; DragStart alone enables edit-intent output.
#[derive(Debug, Clone, Copy)]
struct DragState {
    id:     IntervalId,
    zone:   HitZone,
    grab:   Timestamp,
    orig:   TimeRange,
    active: bool,
}

// =============================================================================
// Widget
// =============================================================================

/// Retained interval canvas sharing an explicit temporal engine with its header/composition.
///
/// Uses current engine mapping/resolution/frame/lanes and caller-fed rows. It retains
/// only policy, row geometry, local drag/pan mechanics and last allocation. Empty rows
/// mean one implicit full-height free row; bound row geometry/vertical scroll remain
/// composition-owned.
///
/// Selection and horizontal navigation use existing substrate owners. DragMove and
/// DragResize are application intents; the owner applies them and supplies any Preview
/// descriptors. No source subscription, frame-resolution refresh or interval mutation
/// is installed by constructing or configuring this widget.
pub struct TimelineCanvas {
    // Engine/row ownership is external; these are the retained handles and policy inputs.
    id:        WidgetInternalId,
    substrate: Rc<RefCell<TemporalSubstrate>>,
    policy:    TemporalCanvasPolicy,
    rows:      Vec<RowGeometry>,

    // Composition feeds Space; only local tracking and last allocation are retained here.
    drag:         Option<DragState>,
    pan_modifier: bool,
    pan:          Option<(f32, f32)>,
    last_size:    Size,
}

impl TimelineCanvas {
    /// Retains the supplied shared `substrate` with fresh widget identity.
    ///
    /// Starts Display, empty rows, no local drag/pan, pan modifier false and zero allocation.
    /// Does not create an engine copy, prepare a frame/resolution or mount the widget.
    pub fn new(substrate: Rc<RefCell<TemporalSubstrate>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            substrate,
            policy: TemporalCanvasPolicy::Display,
            rows: Vec::new(),
            drag: None,
            pan_modifier: false,
            pan: None,
            last_size: Size::new(0.0, 0.0),
        }
    }

    /// Stores the raw interaction tier and returns this canvas.
    ///
    /// Does not retire existing local drag/pan state, invalidate the tree or prepare engine resolution.
    pub fn with_policy(mut self, policy: TemporalCanvasPolicy) -> Self {
        self.policy = policy;
        self
    }

    /// Copies the current interaction tier without changing or scheduling work.
    pub fn policy(&self) -> TemporalCanvasPolicy {
        self.policy
    }

    /// Replaces the caller-supplied per-frame row geometry without validating or normalizing it.
    ///
    /// Empty means an implicit canvas-height row for every descriptor row ID. Nonempty
    /// rows supply the bound geometry; composition keeps it consistent with its row owner
    /// and vertical scroll. This setter schedules no Layout/Paint or resolution refresh.
    pub fn set_row_geometry(&mut self, rows: Vec<RowGeometry>) {
        self.rows = rows;
    }

    /// Stores composition-fed Space-held state; false also clears local pan tracking.
    ///
    /// Does not release pointer capture, clear the Edit drag or schedule invalidation.
    /// The composition/framework retains its existing input-lifetime ownership.
    pub fn set_pan_modifier(&mut self, held: bool) {
        self.pan_modifier = held;

        if !held {
            self.pan = None;
        }
    }

    /// Copies current resolution/frame/geometry/rows/lanes into an owned passive spatial snapshot for `rect`.
    ///
    /// Derives its local revision and row-lane counts using the existing adapter rules.
    /// Does not refresh engine state, remeasure labels or mutate the shared substrate.
    pub fn spatial_snapshot(&self, rect: RectF) -> TimelineSpatialSnapshot {
        let substrate = self.substrate.borrow();
        TimelineSpatialSnapshot::with_derived_revision(
            rect,
            substrate.resolution().clone(),
            substrate.snapshot().clone(),
            substrate.geometry().clone(),
            self.rows.clone(),
            substrate.lanes().lanes().to_vec(),
        )
    }

    /// Builds a disposable neutral projection using [`SpatialVisualPolicy::default`].
    ///
    /// Delegates to [`Self::spatial_projection_with_policy`] with no affine viewport/orientation;
    /// normal Canvas Paint remains the separate domain rendering path.
    pub fn spatial_projection(&self, rect: RectF) -> Result<SpatialProjection, SpatialProjectionError> {
        self.spatial_projection_with_policy(rect, SpatialVisualPolicy::default())
    }

    /// Builds the current snapshot and forwards `visual_policy` to the same neutral adapter.
    ///
    /// Passes no affine viewport/orientation for DomainMappedSurface mode and returns the
    /// actual typed projection result. No engine/application mutation or text remeasurement
    /// occurs; projection output is not an interval-edit or full paint/hit-equivalence guarantee.
    pub fn spatial_projection_with_policy(&self, rect: RectF, visual_policy: SpatialVisualPolicy) -> Result<SpatialProjection, SpatialProjectionError> {
        let snapshot = self.spatial_snapshot(rect);
        TimelineSpatialAdapter.build_projection(&snapshot, &TimelineProjectionSession, None, None, &visual_policy)
    }

    /// Returns the explicit shared-policy facts used by this canvas.
    ///
    /// Declares Space-primary pan, Unmodified wheel zoom and no alternate pan, rubber band,
    /// route creation, delete or fit/reset keys; other fields retain shared defaults.
    /// Unmodified requires no modifier and does not forbid modifiers. Shift wheel keeps
    /// its earlier canvas-owned pan precedence.
    pub fn spatial_interaction_policy(&self) -> SpatialInteractionPolicy {
        SpatialInteractionPolicy {
            pan_gesture: SpatialGestureClass::SpacePrimaryDrag,
            alternate_pan_gesture: SpatialGestureClass::Disabled,
            wheel_zoom: SpatialWheelZoomPolicy::Unmodified,
            rubber_band_gesture: SpatialGestureClass::Disabled,
            fit_key: None,
            reset_key: None,
            delete_keys_enabled: false,
            route_creation_gesture: SpatialGestureClass::Disabled,
            ..SpatialInteractionPolicy::default()
        }
    }

    /// Four 1px strips forming a rectangle outline (INV-336-R1: no
    /// border-rect primitive).
    fn stroke_rect_strips(cx: &mut PaintContext, r: RectF, t: f32, color: Color) {
        cx.scene.push_rect(RectF::new(r.x, r.y, r.width, t), color, LAYER_CONTENT, None);
        cx.scene.push_rect(RectF::new(r.x, r.y + r.height - t, r.width, t), color, LAYER_CONTENT, None);
        cx.scene.push_rect(RectF::new(r.x, r.y, t, r.height), color, LAYER_CONTENT, None);
        cx.scene.push_rect(RectF::new(r.x + r.width - t, r.y, t, r.height), color, LAYER_CONTENT, None);
    }

    fn dashed_rect_outline(cx: &mut PaintContext, r: RectF, color: Color) {
        for (off, len) in dash_spans(r.width, DASH_LEN, DASH_GAP) {
            cx.scene.push_rect(RectF::new(r.x + off, r.y, len, OUTLINE), color, LAYER_CONTENT, None);
            cx.scene
                .push_rect(RectF::new(r.x + off, r.y + r.height - OUTLINE, len, OUTLINE), color, LAYER_CONTENT, None);
        }
        for (off, len) in dash_spans(r.height, DASH_LEN, DASH_GAP) {
            cx.scene.push_rect(RectF::new(r.x, r.y + off, OUTLINE, len), color, LAYER_CONTENT, None);
            cx.scene
                .push_rect(RectF::new(r.x + r.width - OUTLINE, r.y + off, OUTLINE, len), color, LAYER_CONTENT, None);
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
        cx.scene.push_rect(RectF::new(a, y - t / 2.0, (b - a).max(t), t), color, LAYER_CONTENT, None);
    }

    fn v_seg(cx: &mut PaintContext, x: f32, y0: f32, y1: f32, t: f32, color: Color) {
        let (a, b) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        cx.scene.push_rect(RectF::new(x - t / 2.0, a, t, (b - a).max(t)), color, LAYER_CONTENT, None);
    }

    fn route_segment(cx: &mut PaintContext, segment: SpatialRouteSegment, t: f32, color: Color) {
        match segment.axis {
            SpatialRouteSegmentAxis::Horizontal => {
                Self::h_seg(cx, segment.from.x, segment.to.x, segment.from.y, t, color);
            }
            SpatialRouteSegmentAxis::Vertical => {
                Self::v_seg(cx, segment.from.x, segment.from.y, segment.to.y, t, color);
            }
            SpatialRouteSegmentAxis::Freeform => {}
        }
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
    /// Borrows the concrete canvas for checked immutable widget downcasting.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Borrows the concrete canvas for checked mutable widget downcasting.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for TimelineCanvas {
    /// Stores finite maximum bounds or the respective minimum-bound fallback as allocation.
    ///
    /// Writes that width into the existing time-geometry engine. It does not recompute the
    /// shared per-frame resolution or own row layout/vertical scrolling.
    fn layout(&mut self, _cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let width = if constraints.max_width.is_finite() { constraints.max_width } else { constraints.min_width };
        let height = if constraints.max_height.is_finite() { constraints.max_height } else { constraints.min_height };
        self.last_size = Size::new(width, height);

        // INV-335-G1 / FORBID-336-4 context: Canvas writes its laid-out width;
        // Header never writes it. The caller still prepares shared frame resolution.
        self.substrate.borrow_mut().geometry_mut().set_viewport_width(width);

        LayoutResult::fit(self.last_size)
    }

    /// Paints the current prepared engine state within the actual rectangle and clip.
    ///
    /// Keeps background z0, nonworking spans/bands/grid, then the Baseline/Primary/Preview
    /// interval loop, followed by arrows, markers/now and Select/Edit selection affordances.
    /// Uses existing interval geometry, progress, label placement and filled paths/strips;
    /// no time resolution or application interval update occurs here.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let substrate = self.substrate.borrow();
        let resolution = substrate.resolution();
        let snapshot = substrate.snapshot();
        let lanes = substrate.lanes();
        let geometry = substrate.geometry();

        // Copy the same current inputs for arrow-route projection without resolving a new frame.
        let spatial_snapshot = TimelineSpatialSnapshot::with_derived_revision(
            rect,
            resolution.clone(),
            snapshot.clone(),
            geometry.clone(),
            self.rows.clone(),
            lanes.lanes().to_vec(),
        );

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

        let row_rect = |row: u64| -> Option<(f32, f32)> { if free_mode { Some((rect.y, rect.height)) } else { row_map.get(&row).copied() } };

        // SPEC-PM-007 INV-PM-007-3: the background fill is z-index 0, strictly
        // below LAYER_CONTENT. It is pushed outside the clip opened below, so at
        // the same z_layer it would order against the clipped content by clip_hash
        // (FORBID-PM-007-1/2) and could overpaint it. z=0 forces it beneath all
        // content via the primary z_layer sort, at every window size.
        cx.scene.push_rect(rect, bg, 0, None);
        cx.scene.begin_clip(rect, None);

        // 2. Non-working shading.
        for &(x0, x1) in &resolution.non_working {
            cx.scene
                .push_rect(RectF::new(rect.x + x0, rect.y, x1 - x0, rect.height), non_working, LAYER_CONTENT, None);
        }

        // 3. Row bands.
        for band in &snapshot.bands {
            if let Some((ry, rh)) = row_rect(band.row) {
                let x0 = rect.x + geometry.x_of(band.range.start);
                let x1 = rect.x + geometry.x_of(band.range.end);
                cx.scene.push_rect(RectF::new(x0, ry, (x1 - x0).max(1.0), rh), band.color, LAYER_CONTENT, None);
            }
        }

        // 4. Gridlines.
        for &gx in &resolution.gridlines {
            cx.scene.push_rect(RectF::new(rect.x + gx, rect.y, 1.0, rect.height), grid, LAYER_CONTENT, None);
        }

        // Intervals retain Baseline → Primary → Preview passes;
        // arrow emission follows the completed loop below.
        for pass in [IntervalLayer::Baseline, IntervalLayer::Primary, IntervalLayer::Preview] {
            for (i, d) in snapshot.intervals.iter().enumerate() {
                // Each pass keeps its layer; a missing bound row is skipped separately.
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
                        cx.scene.push_rect(bar, d.color.with_alpha(BASELINE_ALPHA), LAYER_CONTENT, None);
                    }
                    IntervalLayer::Preview => {
                        cx.scene.push_rect(bar, d.color.with_alpha(PREVIEW_ALPHA), LAYER_CONTENT, None);
                        Self::dashed_rect_outline(cx, bar, d.color);
                    }
                    IntervalLayer::Primary => {
                        match d.style {
                            IntervalStyle::Milestone => {
                                let half = bar.height / 2.0;
                                Self::diamond(cx, x0, bar.y + half, half, d.color);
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
                            cx.scene
                                .push_rect(RectF::new(bar.x, bar.y, pw, bar.height), d.color.darken(PROGRESS_DARKEN), LAYER_CONTENT, None);
                        }

                        // INV-336-R4: deterministic label rule.
                        if let Some(label) = &d.label {
                            let run = cx.theme.ui_body(font_size).shape(cx.text_engine, label);
                            let ty = bar.y + (bar.height - run.height) / 2.0;
                            if label_fits_inside(run.width, bar.width, pad) {
                                cx.text_engine.draw(&run, bar.x + pad, ty, label_inside, LAYER_CONTENT + 1, cx.scene);
                            } else {
                                cx.text_engine
                                    .draw(&run, bar.x + bar.width + pad, ty, label_outside, LAYER_CONTENT + 1, cx.scene);
                            }
                        }
                    }
                }
            }
        }

        // Arrows are emitted after the completed Baseline/Primary/Preview interval passes.
        for a in &snapshot.arrows {
            let Some(plan) = timeline_arrow_route_plan(&spatial_snapshot, a) else {
                continue;
            };

            let t = if a.critical { 2.0 } else { 1.0 };
            let color = if a.critical { arrow_critical } else { a.color.unwrap_or(arrow_default) };

            let route = realize_spatial_route_plan(plan);

            for segment in route.segments() {
                Self::route_segment(cx, *segment, t, color);
            }
            Self::arrow_head(cx, route.head.anchor.x, route.head.anchor.y, route.head.dir.sign(), color);
        }

        // 9. Markers, then the now marker on top.
        for m in &snapshot.markers {
            let mx = rect.x + geometry.x_of(m.ts);
            match m.style {
                MarkerStyle::VerticalLine => {
                    cx.scene.push_rect(RectF::new(mx, rect.y, 1.0, rect.height), m.color, LAYER_CONTENT, None);
                }
                MarkerStyle::Diamond => {
                    cx.scene.push_rect(RectF::new(mx, rect.y, 1.0, rect.height), m.color, LAYER_CONTENT, None);
                    Self::diamond(cx, mx + 0.5, rect.y + 1.0 + MARKER_GLYPH / 2.0, MARKER_GLYPH / 2.0, m.color);
                }
                MarkerStyle::Flag => {
                    cx.scene.push_rect(RectF::new(mx, rect.y, 1.0, rect.height), m.color, LAYER_CONTENT, None);
                    let mut p = Path::new();
                    p.move_to(mx + 1.0, rect.y + 1.0);
                    p.line_to(mx + 1.0 + MARKER_GLYPH, rect.y + 1.0 + MARKER_GLYPH * 0.4);
                    p.line_to(mx + 1.0, rect.y + 1.0 + MARKER_GLYPH * 0.8);
                    p.close();
                    cx.scene.push_path(p, m.color, LAYER_CONTENT, None);
                }
            }

            if let Some(label) = &m.label {
                let run = cx.theme.ui_body(font_size).shape(cx.text_engine, label);
                cx.text_engine.draw(&run, mx + 3.0, rect.y + 2.0, label_secondary, LAYER_CONTENT + 1, cx.scene);
            }
        }

        if let Some(nx) = resolution.now_x {
            cx.scene
                .push_rect(RectF::new(rect.x + nx, rect.y, 2.0, rect.height), now_color, LAYER_CONTENT, None);
        }

        // 10. Selection/focus affordances. FORBID-336-1: never in Display.
        if self.policy != TemporalCanvasPolicy::Display {
            let selected_color = cx.theme.colors.accents.primary;
            let focus_color = cx.theme.colors.borders.focus;
            let selection = substrate.selection();
            let lo = snapshot.intervals.partition_point(|d| d.layer < IntervalLayer::Primary);
            let hi = snapshot.intervals.partition_point(|d| d.layer <= IntervalLayer::Primary);
            for i in lo..hi {
                let d = &snapshot.intervals[i];
                let is_selected = selection.is_selected(d.id);
                let is_focused = selection.is_focused(d.id);

                // Only selected/focused Primary items need affordance geometry.
                if !is_selected && !is_focused {
                    continue;
                }

                let Some((row_y, row_h)) = row_rect(d.row) else {
                    continue;
                };

                let bar = interval_paint_rect(
                    rect.x + geometry.x_of(d.range.start),
                    rect.x + geometry.x_of(d.range.end),
                    row_y,
                    row_h,
                    lanes.lane_of(i),
                    lanes.lane_count(d.row),
                    BAR_MARGIN,
                    LANE_GAP,
                );

                // Selection and focus are separate overlays; an item can receive both.
                if is_selected {
                    Self::stroke_rect_strips(cx, bar, OUTLINE, selected_color);
                }

                if is_focused {
                    let inflated = RectF::new(bar.x - 2.0, bar.y - 2.0, bar.width + 4.0, bar.height + 4.0);
                    Self::stroke_rect_strips(cx, inflated, OUTLINE, focus_color);
                }
            }
        }

        cx.scene.end_clip();
    }

    /// Accepts Target or Bubble delivery using current engine/frame and local row geometry.
    ///
    /// Shift wheel pans by delta_y minus delta_x before the nonzero-Y Unmodified zoom
    /// branch (factors 1.25/0.8 about the pointer). Non-Shift horizontal-only wheel is
    /// unhandled. Accepted horizontal navigation queues VisibleRangeChanged, including Display.
    /// Move first publishes Some(cursor instant); this owner supplies no hover-exit clear.
    ///
    /// Space-primary pan precedes the interval-policy gate: horizontal drag updates geometry,
    /// while bound vertical movement queues VerticalPanBy. Otherwise primary Down reduces
    /// selection (Ctrl/Meta toggle before Shift range) and queues its observation. Edit
    /// arms body/end-grip dragging, activated only by DragStart; subsequent Move queues
    /// DragMove/DragResize. Up takes pan and returns if present, otherwise takes drag;
    /// there is no pointer-release call in that branch.
    /// Secondary Down requests context; primary double-click and Key Down Enter can activate.
    /// Space comes from composition's setter, not a local ToggleFocused key action.
    ///
    /// The substrate owns selection/geometry/cursor and intent storage; application interval
    /// changes and ordinary framework routing/capture ownership remain external.
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target && phase != EventPhase::Bubble {
            return false;
        }

        // Free/bound row lookup in widget-local space (mirrors paint).
        let free_mode = self.rows.is_empty();

        match event {
            // ── Wheel: viewport navigation, all tiers (§7). ──
            Event::Pointer(pe) => {
                if let PointerEventKind::Scroll { delta_x, delta_y } = pe.kind {
                    let mut substrate = self.substrate.borrow_mut();

                    if pe.modifiers.shift {
                        // §7: Shift+wheel pans the time axis. Down or left
                        // advances forward (later); up or right moves back.
                        // scroll_by_px(+) advances the anchor (INV-335-G4).
                        let pan = delta_y - delta_x;
                        if pan == 0.0 {
                            return false;
                        }

                        substrate.geometry_mut().scroll_by_px(pan);
                    } else if delta_y != 0.0 && self.spatial_interaction_policy().wheel_zoom_requested(pe.modifiers) {
                        // Non-Shift vertical wheel zooms about the cursor. Unmodified
                        // has no modifier requirement; positive delta_y uses the existing zoom-in factor.
                        let factor = if delta_y > 0.0 { 1.25 } else { 0.8 };
                        substrate.geometry_mut().zoom_at(pe.local_pos.0, factor);
                    } else {
                        // Non-Shift horizontal-only wheel is not a timeline action.
                        return false;
                    }

                    let range = substrate.geometry().visible_range();
                    substrate.push_intent(TemporalIntent::VisibleRangeChanged { range });
                    return true;
                }

                // Hit-test once for the pointer arms below.
                let hit = {
                    let substrate = self.substrate.borrow();
                    let rows = &self.rows;
                    let canvas_h = self.last_size.height;
                    let row_rect = |row: u64| -> Option<(f32, f32)> {
                        if free_mode {
                            // Free mode: one implicit row spanning the canvas
                            // (height cached from layout, SPEC-HAL-335 §7).
                            Some((0.0, canvas_h))
                        } else {
                            rows.iter().find(|r| r.id == row).map(|r| (r.y, r.height))
                        }
                    };
                    hit_test_primary(
                        substrate.snapshot(),
                        substrate.lanes(),
                        substrate.geometry(),
                        row_rect,
                        pe.local_pos,
                        self.policy == TemporalCanvasPolicy::Edit,
                    )
                };

                match pe.kind {
                    PointerEventKind::Move => {
                        // INV-336-I2: publish the cursor instant, all tiers.
                        let (_, ts) = hit;
                        let mut substrate = self.substrate.borrow_mut();
                        substrate.set_cursor(Some(ts));

                        // §7 hand tool: content follows the pointer, both axes.
                        if let Some(last) = self.pan {
                            let dx = pe.local_pos.0 - last.0;
                            let dy = pe.local_pos.1 - last.1;
                            self.pan = Some(pe.local_pos);
                            let mut range_changed = false;

                            // Only horizontal motion mutates the temporal viewport.
                            if dx != 0.0 {
                                substrate.geometry_mut().scroll_by_px(-dx);
                                range_changed = true;
                            }

                            // Bound vertical motion requests row-owner scrolling instead.
                            if !free_mode && dy != 0.0 {
                                substrate.push_intent(TemporalIntent::VerticalPanBy { dy: -dy });
                            }

                            if range_changed {
                                let range = substrate.geometry().visible_range();
                                substrate.push_intent(TemporalIntent::VisibleRangeChanged { range });
                            }

                            return true;
                        }

                        // Only activated Edit drags emit interval-change requests.
                        if let Some(drag) = self.drag {
                            if drag.active && self.policy == TemporalCanvasPolicy::Edit {
                                let cur = substrate.geometry().instant_at(pe.local_pos.0);
                                match drag.zone {
                                    HitZone::Body => {
                                        let shift = cur.0 - drag.grab.0;
                                        let new_range = TimeRange::new(Timestamp(drag.orig.start.0 + shift), Timestamp(drag.orig.end.0 + shift));
                                        substrate.push_intent(TemporalIntent::DragMove { id: drag.id, new_range });
                                    }
                                    HitZone::ResizeEnd => {
                                        let new_end = Timestamp(cur.0.max(drag.orig.start.0));
                                        substrate.push_intent(TemporalIntent::DragResize { id: drag.id, new_end });
                                    }
                                }
                                return true;
                            }
                        }

                        false
                    }

                    PointerEventKind::Down if pe.button == Some(PointerButton::Primary) => {
                        let interaction_policy = self.spatial_interaction_policy();
                        let gesture = interaction_policy.gesture_class(SpatialGestureFacts {
                            modifiers:     pe.modifiers,
                            button:        PointerButton::Primary,
                            space_pressed: self.pan_modifier,
                        });

                        if interaction_policy.is_pan_gesture(gesture) {
                            // §7 hand tool (Display+): suppresses the selection
                            // and Edit-drag arms while active.
                            self.pan = Some(pe.local_pos);
                            cx.capture_pointer(PointerButton::Primary);
                            return true;
                        }

                        // Interval selection/edit paths start beyond the Display fence.
                        if self.policy == TemporalCanvasPolicy::Display {
                            return false;
                        }

                        let (target, _) = hit;
                        let mut substrate = self.substrate.borrow_mut();
                        match target {
                            Some((id, zone)) => {
                                // SPEC-HAL-135: commit on press.
                                let action = if pe.modifiers.ctrl || pe.modifiers.meta {
                                    OrderedSelectionAction::Toggle { key: id }
                                } else if pe.modifiers.shift {
                                    OrderedSelectionAction::ExtendTo { key: id }
                                } else {
                                    OrderedSelectionAction::Select { key: id }
                                };

                                // Reduce substrate selection, then queue the press observation; interval data is unchanged.
                                substrate.reduce_selection(action);
                                substrate.push_intent(TemporalIntent::Select { id, modifiers: pe.modifiers });

                                // Edit arming copies descriptor facts; DragStart is the activation owner.
                                if self.policy == TemporalCanvasPolicy::Edit {
                                    let orig = substrate.snapshot().interval(id).map(|d| d.range);
                                    if let Some(orig) = orig {
                                        let grab = substrate.geometry().instant_at(pe.local_pos.0);
                                        self.drag = Some(DragState {
                                            id,
                                            zone,
                                            grab,
                                            orig,
                                            active: false,
                                        });
                                        cx.capture_pointer(PointerButton::Primary);
                                    }
                                }

                                true
                            }
                            None => {
                                // §7 empty-space rule per SPEC-HAL-135.
                                substrate.reduce_selection(OrderedSelectionAction::ClearSelection);
                                substrate.push_intent(TemporalIntent::DeselectAll);
                                true
                            }
                        }
                    }

                    PointerEventKind::Down if pe.button == Some(PointerButton::Secondary) => {
                        if self.policy == TemporalCanvasPolicy::Display {
                            return false;
                        }

                        let (target, ts) = hit;
                        let mut substrate = self.substrate.borrow_mut();
                        substrate.push_intent(TemporalIntent::ContextMenu {
                            id: target.map(|(id, _)| id),
                            ts,
                        });
                        true
                    }

                    PointerEventKind::DoubleClick if pe.button == Some(PointerButton::Primary) => {
                        if self.policy == TemporalCanvasPolicy::Display {
                            return false;
                        }

                        if let (Some((id, _)), _) = hit {
                            let mut substrate = self.substrate.borrow_mut();
                            substrate.push_intent(TemporalIntent::Activate { id });
                            return true;
                        }
                        false
                    }

                    PointerEventKind::DragStart => {
                        // INV-LV-RESIZE-ACTIVATION: activation on DragStart only.
                        if self.policy == TemporalCanvasPolicy::Edit {
                            if let Some(drag) = &mut self.drag {
                                drag.active = true;
                                return true;
                            }
                        }
                        false
                    }

                    PointerEventKind::Up => {
                        // Pan wins this Up; otherwise local Edit tracking is taken. No pointer release is issued here.
                        if self.pan.take().is_some() {
                            return true;
                        }

                        if self.drag.take().is_some() {
                            return true;
                        }
                        false
                    }

                    _ => false,
                }
            }

            // Key Down exposes focused-interval activation.
            Event::Key(ke) if ke.is_down => {
                if self.policy == TemporalCanvasPolicy::Display {
                    return false;
                }

                match ke.key_code {
                    KeyCode::Enter => {
                        let focused = self.substrate.borrow().selection().focused_key();
                        if let Some(id) = focused {
                            self.substrate.borrow_mut().push_intent(TemporalIntent::Activate { id });
                            return true;
                        }
                        false
                    }
                    // Space is fed through set_pan_modifier; this key branch does not toggle selection.
                    _ => false,
                }
            }

            _ => false,
        }
    }

    /// Returns the canvas's stable internal widget identity.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Returns `TimelineCanvas` for widget diagnostics.
    fn debug_type_name(&self) -> &'static str {
        "TimelineCanvas"
    }

    /// Offers wheel routing to this canvas.
    ///
    /// The handler chooses Shift time-pan or nonzero-Y zoom. Bound vertical row-pan output
    /// comes from the hand-tool drag, not an ordinary vertical-wheel pan.
    fn wants_scroll(&self) -> bool {
        true
    }
}
