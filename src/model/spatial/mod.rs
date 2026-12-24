//! Domain-neutral spatial snapshots, checked affine views and explicit policies.
//!
//! HAL343 separates durable [`SpatialViewportState`] from an immutable
//! [`SpatialTransform`] for one logical target rectangle and explicit axis signs.
//! Domain documents and sessions retain mutation authority; adapters build
//! disposable projections and translate intent values without applying them.
//!
//! Route realization reuses the existing route-math owner. Raw records and policy
//! lookups do not admit input, schedule frames or render content. The Canvas
//! bridge retains its documented compatibility reductions; logical pixels are
//! not device-pixel or global-screen coordinates.

use std::collections::HashMap;

use crate::{
    core::{
        event::{KeyCode, Modifiers, PointerButton},
        math::{Point, RectF},
        paint::Color,
    },
    engines::route_geometry::{RightAnglePlan, RouteDirection},
    model::canvas::{
        CanvasEntityId, CanvasHit, CanvasHitRegion, CanvasIntent, CanvasPaintDescriptor, CanvasProjection, CanvasTransform, CanvasViewportState, HitPriority,
        WorldPoint, WorldRect,
    },
    renderer::path::Path,
};

/// Opaque caller-supplied item identity, without allocation, uniqueness validation or permission semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SpatialItemId(u64);

impl SpatialItemId {
    /// Wraps any opaque numeric value without reservation, collision or liveness checks.
    pub const fn from_opaque(value: u64) -> Self {
        Self(value)
    }
}

/// Raw caller-supplied projection revision; derived `Default` is zero.
///
/// This marker provides no observation or independent freshness proof.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct SpatialProjectionRevision(
    /// Raw owner-supplied snapshot revision.
    pub u64,
);

/// Sign relating increasing world coordinates to logical pixels on one axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpatialDirection {
    /// Increasing world coordinates map toward increasing logical pixels.
    IncreasingPixels,
    /// Increasing world coordinates map toward decreasing logical pixels.
    DecreasingPixels,
}

impl SpatialDirection {
    const fn sign(self) -> f64 {
        match self {
            Self::IncreasingPixels => 1.0,
            Self::DecreasingPixels => -1.0,
        }
    }
}

/// Explicit independent x/y signs for affine mapping, without implicit axis defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpatialAxisOrientation {
    x: SpatialDirection,
    y: SpatialDirection,
}

impl SpatialAxisOrientation {
    /// Stores explicit x/y axis signs without choosing defaults.
    pub const fn new(x: SpatialDirection, y: SpatialDirection) -> Self {
        Self { x, y }
    }

    /// Copies the x-axis direction.
    pub const fn x(self) -> SpatialDirection {
        self.x
    }

    /// Copies the y-axis direction.
    pub const fn y(self) -> SpatialDirection {
        self.y
    }
}

/// Typed camera, target-rectangle, coordinate and arithmetic diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpatialViewportError {
    /// A required world-center or Canvas-origin component is not finite.
    NonFiniteWorldCenter,
    /// The supplied scale or Canvas zoom is not finite.
    NonFinitePixelsPerWorldUnit,
    /// The supplied scale or Canvas zoom is not greater than zero.
    NonPositivePixelsPerWorldUnit,
    /// A logical target-rectangle component is not finite.
    NonFiniteViewportRect,
    /// The target width or height is not greater than zero.
    NonPositiveViewportRect,
    /// A supplied world coordinate is not finite.
    NonFiniteWorldPoint,
    /// A supplied logical-pixel coordinate is not finite.
    NonFinitePixelPoint,
    /// A pan-delta component is not finite.
    NonFinitePanDelta,
    /// A zoom factor is not finite.
    NonFiniteZoomFactor,
    /// A zoom factor is not greater than zero.
    NonPositiveZoomFactor,
    /// An intermediate result, pixel narrowing or grid-index calculation is outside its accepted finite/range limits.
    ArithmeticOverflow,
}

/// Durable checked camera state: finite world center and one positive finite scale for both axes.
///
/// Updates return new values; they do not mutate a domain/session or impose Canvas zoom clamps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialViewportState {
    world_center:          WorldPoint,
    pixels_per_world_unit: f64,
}

/// Immutable affine mapping from a checked camera and explicit axes to one validated logical `RectF`.
///
/// The target's origin and center belong to this transform, outside durable camera state. No DPR or global-screen conversion occurs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialTransform {
    viewport:         SpatialViewportState,
    axis_orientation: SpatialAxisOrientation,
    viewport_rect:    RectF,
}

/// Closed coordinate modes admitted by [`SpatialProjection::from_parts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpatialCoordinateMode {
    /// Requires both a camera and explicit axis orientation.
    AffineSurface,
    /// Requires neither camera nor axis orientation; mapping remains domain-owned.
    DomainMappedSurface,
}

/// Typed spatial-projection admission or viewport failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpatialProjectionError {
    /// The wrapped camera/coordinate diagnostic.
    InvalidViewport(SpatialViewportError),
    /// The mode and optional camera/axes do not form an admitted combination.
    InvalidCoordinateModeAdmission {
        /// Requested closed coordinate mode.
        coordinate_mode:          SpatialCoordinateMode,
        /// Whether a camera was supplied.
        viewport_present:         bool,
        /// Whether axis orientation was supplied.
        axis_orientation_present: bool,
    },
}

impl From<SpatialViewportError> for SpatialProjectionError {
    /// Wraps the viewport diagnostic without changing it.
    fn from(value: SpatialViewportError) -> Self {
        Self::InvalidViewport(value)
    }
}

/// Passive item-role vocabulary, without domain permission or automatic hit priority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpatialItemRole {
    /// A domain surface.
    Surface,
    /// An ordinary domain item.
    Item,
    /// A grouping/container item.
    Container,
    /// A connection or attachment anchor.
    Anchor,
    /// A manipulation handle.
    Handle,
    /// A connector route.
    Route,
    /// An alignment or structural guide.
    Guide,
    /// A text-label item.
    Label,
    /// An overlay item.
    Overlay,
    /// A background item.
    Background,
}

/// Raw projected item data; construction does not validate identity, geometry or primitives.
#[derive(Debug, Clone)]
pub struct SpatialItem {
    /// Owner-supplied item identity.
    pub id:         SpatialItemId,
    /// Passive domain-neutral role.
    pub role:       SpatialItemRole,
    /// Supplied query bounds, not recomputed from all primitive extents.
    pub bounds:     WorldRect,
    /// Draw/hit ordering value; item order breaks remaining ties where specified.
    pub z_order:    i32,
    /// Owned primitive descriptions, without rendering submission.
    pub primitives: Vec<SpatialPrimitive>,
}

/// Raw primitive descriptions; this enum performs no geometry validation or drawing.
#[derive(Debug, Clone)]
pub enum SpatialPrimitive {
    /// A supplied world rectangle.
    Rect(WorldRect),
    /// A rectangle and raw corner-radius hint.
    RoundedRect {
        /// Supplied rectangle.
        rect:   WorldRect,
        /// Raw corner radius.
        radius: f32,
    },
    /// A raw circle description.
    Circle {
        /// Supplied world center.
        center: WorldPoint,
        /// Raw radius, without positivity validation.
        radius: f64,
    },
    /// A segment and visual stroke role.
    Line {
        /// Supplied start point.
        from:   WorldPoint,
        /// Supplied end point.
        to:     WorldPoint,
        /// Requested stroke appearance.
        stroke: SpatialStrokeRole,
    },
    /// An owned backend path.
    Path(Path),
    /// A passive route plan for separate realization.
    Route(SpatialRoutePlan),
    /// A raw guide plan.
    Guide(SpatialGuidePlan),
    /// Supplied label bounds used by label/region/world-bound queries, without text measurement.
    TextBounds(WorldRect),
    /// A raw viewport-anchored overlay plan.
    Overlay(SpatialOverlayPlan),
}

/// Requested stroke appearances, without computed selection or availability state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpatialStrokeRole {
    /// Ordinary stroke appearance.
    Default,
    /// Requested selection stroke.
    Selected,
    /// Requested hover stroke.
    Hovered,
    /// Requested blocked stroke.
    Blocked,
    /// Requested provisional stroke.
    Preview,
}

/// Raw hit shapes matched to projected items by exact ID.
///
/// Rectangles use inclusive containment, circles square the raw radius, and paths use flattened consecutive-segment distance. No geometry normalization or input admission occurs.
#[derive(Debug, Clone)]
pub enum SpatialHitRegion {
    /// Inclusive rectangle hit shape.
    Rect {
        /// Item ID that must match a projected item.
        id:       SpatialItemId,
        /// Raw world rectangle.
        rect:     WorldRect,
        /// Hit precedence class.
        priority: SpatialHitPriority,
    },
    /// Circle hit shape using the raw squared radius.
    Circle {
        /// Item ID that must match a projected item.
        id:       SpatialItemId,
        /// Raw world center.
        center:   WorldPoint,
        /// Raw radius, without positivity validation.
        radius:   f64,
        /// Hit precedence class.
        priority: SpatialHitPriority,
    },
    /// Approximate hit shape using flattened path windows without reconstructing subpath boundaries.
    Path {
        /// Item ID that must match a projected item.
        id:        SpatialItemId,
        /// Owned path flattened during hit testing.
        path:      Path,
        /// Raw maximum point-to-segment distance.
        tolerance: f64,
        /// Hit precedence class.
        priority:  SpatialHitPriority,
    },
}

/// Ordered hit precedence from Background through Overlay, above z and item-order tie breakers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpatialHitPriority {
    /// Lowest background precedence.
    Background,
    /// Container precedence.
    Container,
    /// Connector precedence above containers.
    Route,
    /// Ordinary item precedence above routes.
    Item,
    /// Anchor precedence above items.
    Anchor,
    /// Highest overlay precedence.
    Overlay,
}

/// Passive route data, without solving, validation or domain mutation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpatialRoutePlan {
    /// An existing route-math owner's right-angle plan.
    RightAngle(RightAnglePlan),
    /// Raw fixed storage; direct construction can bypass the checked point-count constructor.
    Polyline {
        /// Four point slots, without finite-value checks.
        points:      [Point; 4],
        /// Requested used count; access/realization clamps it to four.
        point_count: usize,
        /// Raw arrowhead anchor copied into realized metadata.
        head_anchor: Point,
        /// Raw arrowhead direction copied into realized metadata.
        head_dir:    RouteDirection,
    },
}

/// Realized segment orientation.
///
/// Polyline classification tests horizontal within `f32::EPSILON` before vertical; right-angle plans supply fixed Horizontal/Vertical/Horizontal slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpatialRouteSegmentAxis {
    /// Horizontal orientation; polyline classification accepts a y delta within `f32::EPSILON`.
    Horizontal,
    /// Vertical orientation after the horizontal test, accepting an x delta within `f32::EPSILON`.
    Vertical,
    /// Neither axis test matched.
    Freeform,
}

/// One realized route segment, retaining raw or degenerate plan points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialRouteSegment {
    /// Start point copied from the route plan.
    pub from: Point,
    /// End point copied from the route plan.
    pub to:   Point,
    /// Derived or plan-supplied orientation metadata.
    pub axis: SpatialRouteSegmentAxis,
}

/// Arrowhead metadata copied from a route plan, without arrowhead geometry construction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialRouteHead {
    /// Raw head anchor.
    pub anchor: Point,
    /// Raw head direction.
    pub dir:    RouteDirection,
}

/// Fixed-capacity route realization containing at most three segments and copied head metadata.
///
/// This value does not own route solving or normalize degenerate geometry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialRouteGeometry {
    segments:      [SpatialRouteSegment; 3],
    segment_count: usize,
    /// Copied arrowhead metadata.
    pub head:      SpatialRouteHead,
}

impl SpatialRouteGeometry {
    /// Borrows stored realized segments in plan order, clamping the private count to capacity without allocating.
    pub fn segments(&self) -> &[SpatialRouteSegment] {
        &self.segments[..self.segment_count.min(self.segments.len())]
    }
}

impl SpatialRoutePlan {
    /// Copies two to four points and supplied head metadata into fixed storage.
    ///
    /// Other lengths return `None`; point/head finiteness and degeneracy are not validated.
    pub fn polyline(points: &[Point], head_anchor: Point, head_dir: RouteDirection) -> Option<Self> {
        if !(2..=4).contains(&points.len()) {
            return None;
        }

        let mut stored = [Point::zero(); 4];
        for (index, point) in points.iter().enumerate() {
            stored[index] = *point;
        }

        Some(Self::Polyline {
            points: stored,
            point_count: points.len(),
            head_anchor,
            head_dir,
        })
    }

    /// Borrows raw Polyline storage up to `min(point_count, 4)`, including zero/one counts from direct construction.
    ///
    /// RightAngle returns `None`; no realization or geometry validation occurs.
    pub fn polyline_points(&self) -> Option<&[Point]> {
        match self {
            SpatialRoutePlan::Polyline { points, point_count, .. } => Some(&points[..(*point_count).min(points.len())]),
            SpatialRoutePlan::RightAngle(_) => None,
        }
    }
}

/// Realizes existing route-plan data into at most three segments and copied head metadata.
///
/// RightAngle reuses its supplied points with Horizontal/Vertical/Horizontal axis
/// metadata. Polyline clamps raw count to four and classifies adjacent points
/// with the horizontal epsilon test before vertical. Raw short counts and
/// degenerate segments remain; no route solving, drawing or domain mutation occurs.
pub fn realize_spatial_route_plan(plan: SpatialRoutePlan) -> SpatialRouteGeometry {
    match plan {
        SpatialRoutePlan::RightAngle(plan) => spatial_route_geometry(
            &plan.points,
            [
                SpatialRouteSegmentAxis::Horizontal,
                SpatialRouteSegmentAxis::Vertical,
                SpatialRouteSegmentAxis::Horizontal,
            ],
            plan.head_anchor,
            plan.head_dir,
        ),
        SpatialRoutePlan::Polyline {
            points,
            point_count,
            head_anchor,
            head_dir,
        } => {
            let count = point_count.min(points.len());
            let mut axes = [SpatialRouteSegmentAxis::Freeform; 3];
            for index in 0..count.saturating_sub(1).min(axes.len()) {
                axes[index] = spatial_route_segment_axis(points[index], points[index + 1]);
            }

            spatial_route_geometry(&points[..count], axes, head_anchor, head_dir)
        }
    }
}

/// Passive distinction between active and structural guide appearance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpatialGuideRole {
    /// An active guide request.
    Active,
    /// A structural-context guide request.
    Structural,
}

/// Guide orientation, with coordinates supplied in the plan's domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpatialGuideAxis {
    /// Fixed y with an x span.
    Horizontal,
    /// Fixed x with a y span.
    Vertical,
}

/// Raw guide geometry, without validation, clipping, snapping or drawing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialGuidePlan {
    /// Guide orientation.
    pub axis:     SpatialGuideAxis,
    /// Requested guide appearance.
    pub role:     SpatialGuideRole,
    /// Fixed x for Vertical, or fixed y for Horizontal.
    pub position: f64,
    /// Start y for Vertical, or start x for Horizontal.
    pub start:    f64,
    /// End y for Vertical, or end x for Horizontal.
    pub end:      f64,
}

impl SpatialGuidePlan {
    /// Stores a raw vertical guide with fixed x and supplied y span, without validation or clipping.
    pub const fn vertical(role: SpatialGuideRole, position: f64, start: f64, end: f64) -> Self {
        Self {
            axis: SpatialGuideAxis::Vertical,
            role,
            position,
            start,
            end,
        }
    }

    /// Stores a raw horizontal guide with fixed y and supplied x span, without validation or clipping.
    pub const fn horizontal(role: SpatialGuideRole, position: f64, start: f64, end: f64) -> Self {
        Self {
            axis: SpatialGuideAxis::Horizontal,
            role,
            position,
            start,
            end,
        }
    }
}

/// Logical viewport corner used to position a raw overlay plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpatialOverlayAnchor {
    /// Inset from the top-left corner.
    TopLeft,
    /// Inset from the top-right corner.
    TopRight,
    /// Inset from the bottom-left corner.
    BottomLeft,
    /// Inset from the bottom-right corner.
    BottomRight,
}

/// Raw logical-pixel overlay placement inputs, without validation or inside-viewport clamping.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialOverlayPlan {
    /// Chosen viewport corner.
    pub anchor:       SpatialOverlayAnchor,
    /// Raw additive logical-pixel offset.
    pub offset:       Point,
    /// Only width and height are used by placement; x and y are ignored.
    pub size:         RectF,
    /// Raw inset from the chosen viewport edges.
    pub edge_padding: f32,
}

impl SpatialOverlayPlan {
    /// Stores the chosen corner, raw size/padding and zero offset, without placement validation.
    pub const fn anchored(anchor: SpatialOverlayAnchor, size: RectF, edge_padding: f32) -> Self {
        Self {
            anchor,
            offset: Point::zero(),
            size,
            edge_padding,
        }
    }

    /// Returns a copied plan with only its raw offset replaced.
    pub const fn with_offset(self, offset: Point) -> Self {
        Self { offset, ..self }
    }
}

/// Raw fill, stroke and width policy data; storing these values paints nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialRoleVisual {
    /// Requested fill color.
    pub fill:         Color,
    /// Requested stroke color.
    pub stroke:       Color,
    /// Raw consumer stroke width, without normalization here.
    pub stroke_width: f32,
}

/// Stored spatial role palette and HUD settings.
///
/// Construction chooses fixed dark/light values; this is not a theme observer or rendering operation.
#[derive(Debug, Clone, PartialEq)]
pub struct SpatialVisualPolicy {
    /// Canvas background color.
    pub canvas_background:  Color,
    /// Minor-grid appearance.
    pub grid_minor:         SpatialRoleVisual,
    /// Major-grid appearance.
    pub grid_major:         SpatialRoleVisual,
    /// Active-guide appearance.
    pub active_guide:       SpatialRoleVisual,
    /// Structural-guide appearance.
    pub structural_guide:   SpatialRoleVisual,
    /// Selection-outline appearance.
    pub selection_outline:  SpatialRoleVisual,
    /// Drag-preview appearance.
    pub drag_preview:       SpatialRoleVisual,
    /// Handle/anchor appearance.
    pub handle_anchor:      SpatialRoleVisual,
    /// Ordinary-route appearance.
    pub route_default:      SpatialRoleVisual,
    /// Selected-route appearance.
    pub route_selected:     SpatialRoleVisual,
    /// Hovered-route appearance.
    pub route_hovered:      SpatialRoleVisual,
    /// Blocked-route appearance, without availability computation.
    pub route_blocked:      SpatialRoleVisual,
    /// Provisional-route appearance.
    pub route_preview:      SpatialRoleVisual,
    /// HUD background color.
    pub hud_background:     Color,
    /// HUD border color.
    pub hud_border:         Color,
    /// Primary HUD text color.
    pub hud_text:           Color,
    /// Secondary HUD text color.
    pub hud_secondary_text: Color,
    /// Raw HUD edge padding; fixed theme policies use `22`.
    pub hud_edge_padding:   f32,
}

/// Raw grid policy interpreted explicitly by [`realize_spatial_grid`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialGridPolicy {
    /// Whether realization attempts grid generation; default `true`.
    pub enabled:            bool,
    /// World spacing before `max(1.0)`; default `32`.
    pub base_spacing:       f64,
    /// Major-line interval before `max(1)`; default `4`.
    pub major_every:        u32,
    /// Suppression threshold before `max(1.0)`; default `8` logical pixels.
    pub min_screen_spacing: f32,
}

/// Minor/major classification of one realized grid line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpatialGridLineRole {
    /// Ordinary grid line.
    Minor,
    /// Line selected by the configured major interval.
    Major,
}

/// One realized grid line with a rounded logical-pixel rectangle, without DPR conversion or drawing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialGridLine {
    /// Vertical or horizontal line orientation.
    pub axis:           SpatialGuideAxis,
    /// Minor/major interval role.
    pub role:           SpatialGridLineRole,
    /// World x for Vertical, or world y for Horizontal.
    pub world_position: f64,
    /// One-logical-pixel-wide or high viewport-spanning rectangle.
    pub rect:           RectF,
}

/// Gesture vocabulary resolved from supplied facts, without input admission or Capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpatialGestureClass {
    /// Unsupported-class value; individual policy predicates retain their own matching rules.
    Disabled,
    /// Primary button without the resolver's Space/Shift overrides.
    PrimaryDrag,
    /// Primary button with Shift when Space is not pressed.
    ShiftPrimaryDrag,
    /// Primary button with Space, taking precedence over Shift.
    SpacePrimaryDrag,
    /// Auxiliary-button drag class.
    MiddleDrag,
}

/// Caller-supplied classification facts, without event provenance or routing authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpatialGestureFacts {
    /// Supplied keyboard modifier state.
    pub modifiers:     Modifiers,
    /// Supplied pointer button.
    pub button:        PointerButton,
    /// Supplied Space-key state, considered before Shift for Primary.
    pub space_pressed: bool,
}

/// Requested cursor vocabulary; a value does not install a native cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpatialCursorPolicy {
    /// Ordinary cursor request.
    Default,
    /// Text cursor request.
    Text,
    /// Link cursor request.
    Link,
    /// Horizontal-resize cursor request.
    ResizeHorizontal,
    /// Vertical-resize cursor request.
    ResizeVertical,
    /// Active-drag cursor request.
    DragActive,
    /// Active crosshair cursor request.
    CrosshairActive,
}

/// Wheel-zoom lookup policy, without event consumption or camera mutation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpatialWheelZoomPolicy {
    /// The wheel-zoom helper returns `false`.
    Disabled,
    /// The current wheel-zoom helper returns `true` regardless of supplied modifiers.
    Unmodified,
    /// Requests zoom when either Control or Meta is supplied.
    ControlOrMeta,
}

/// Raw gesture, cursor and key lookup policy.
///
/// Helpers interpret supplied facts without validating an event route, acquiring
/// Capture, mutating a camera or consuming input. In particular, Disabled is
/// explicitly excluded by pan matching but can match raw rubber-band/route
/// equality predicates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpatialInteractionPolicy {
    /// Primary pan class; default `SpacePrimaryDrag`.
    pub pan_gesture:                       SpatialGestureClass,
    /// Alternate pan class; default `MiddleDrag`.
    pub alternate_pan_gesture:             SpatialGestureClass,
    /// Wheel modifier lookup; default `ControlOrMeta`.
    pub wheel_zoom:                        SpatialWheelZoomPolicy,
    /// Raw rubber-band class match; default `ShiftPrimaryDrag`.
    pub rubber_band_gesture:               SpatialGestureClass,
    /// Requires Control or Meta when `true`; default `true`. When false the helper accepts all modifier states.
    pub selection_toggle_requires_command: bool,
    /// Cursor returned for active recognized drag classes; default `DragActive`.
    pub drag_cursor:                       SpatialCursorPolicy,
    /// Cursor taking precedence for an active rubber-band class match; default `CrosshairActive`.
    pub rubber_band_cursor:                SpatialCursorPolicy,
    /// Optional exact fit key code; default lowercase `f`.
    pub fit_key:                           Option<KeyCode>,
    /// Optional exact reset key code; default `Home`.
    pub reset_key:                         Option<KeyCode>,
    /// Allows Delete/Backspace lookup when true; default `true`.
    pub delete_keys_enabled:               bool,
    /// Raw route-creation class match; default `PrimaryDrag`.
    pub route_creation_gesture:            SpatialGestureClass,
}

/// Raw pointer-intent facts, without proof of admission, current identity or Capture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialPointerFacts {
    /// Supplied keyboard modifiers.
    pub modifiers:   Modifiers,
    /// Supplied pointer button.
    pub button:      PointerButton,
    /// Optional projected item identity, subject to owner-specific translation and validation.
    pub item:        Option<SpatialItemId>,
    /// Supplied domain/surface position.
    pub surface_pos: WorldPoint,
    /// Supplied logical-pixel point; compatibility conversion can fill zero.
    pub screen_pos:  Point,
}

/// Passive spatial intent values for external owner interpretation, without automatic model or UI effects.
#[derive(Debug, Clone, PartialEq)]
pub enum SpatialIntent {
    /// A proposed camera value.
    ViewportChanged(SpatialViewportState),
    /// A hover-identity transition.
    HoverChanged {
        /// Previous optional item ID.
        previous: Option<SpatialItemId>,
        /// Current optional item ID.
        current:  Option<SpatialItemId>,
    },
    /// A press description carrying supplied pointer facts.
    Press(SpatialPointerFacts),
    /// A drag-start description carrying supplied pointer facts.
    DragStarted(SpatialPointerFacts),
    /// A drag update with supplied facts and movement.
    DragUpdated {
        /// Pointer facts supplied by the owner.
        facts: SpatialPointerFacts,
        /// Raw domain/surface movement value.
        delta: WorldPoint,
    },
    /// A drag-commit description, without applying domain work.
    DragCommitted(SpatialPointerFacts),
    /// A drag-cancel description, without acquiring cancellation authority.
    DragCanceled,
    /// A raw provisional world rectangle.
    RubberBandChanged(WorldRect),
    /// A raw committed-band rectangle for external interpretation.
    RubberBandCommitted(WorldRect),
    /// A key-code request, without phase/modifier/routing admission.
    KeyCommand(KeyCode),
}

/// Owned immutable projection data with closed coordinate-mode admission.
///
/// Affine mode admits exactly a camera and explicit axes; domain-mapped mode
/// admits neither. Admission does not validate item identities, raw geometry,
/// revision freshness or every hit/route reference. Queries allocate or borrow
/// derived views without observing or mutating a domain/session.
#[derive(Debug, Clone)]
pub struct SpatialProjection {
    revision:         SpatialProjectionRevision,
    viewport:         Option<SpatialViewportState>,
    axis_orientation: Option<SpatialAxisOrientation>,
    coordinate_mode:  SpatialCoordinateMode,
    items:            Vec<SpatialItem>,
    hit_regions:      Vec<SpatialHitRegion>,
    routes:           HashMap<SpatialItemId, SpatialRoutePlan>,
    guides:           Vec<SpatialGuidePlan>,
    overlays:         Vec<SpatialOverlayPlan>,
    visual_policy:    SpatialVisualPolicy,
}

/// Pure-by-contract adapter from owner snapshots to disposable projection and domain intent values.
///
/// Implementations must retain domain/session mutation and input admission with
/// their lawful owners. Borrowed parameters do not statically prohibit interior
/// mutability in associated data; purity is an implementation obligation, not
/// an execution or permission channel supplied by this trait.
pub trait SpatialAdapter {
    /// Owner-authoritative domain snapshot to read.
    type DomainSnapshot;
    /// Owner-managed interaction snapshot to read.
    type SessionSnapshot;
    /// Explicit owner-supplied policy.
    type PolicyInput;
    /// Explicit translation context supplied by the owner.
    type Context;
    /// Domain request value to return, without applying or authorizing it.
    type DomainIntent;

    /// Builds a disposable projection from explicit snapshots, optional camera/axes and policy.
    ///
    /// The implementation must preserve owner mutation and coordinate-mode boundaries; this call does not authorize domain work.
    fn build_projection(
        &self,
        domain: &Self::DomainSnapshot,
        session: &Self::SessionSnapshot,
        viewport: Option<&SpatialViewportState>,
        orientation: Option<&SpatialAxisOrientation>,
        policy: &Self::PolicyInput,
    ) -> Result<SpatialProjection, SpatialProjectionError>;

    /// Translates supported intent data into an optional domain request using explicit context.
    ///
    /// Unsupported intents can return `None`; validation, lawful application and effects remain with the domain owner.
    fn translate_intent(&self, intent: &SpatialIntent, context: &Self::Context) -> Option<Self::DomainIntent>;
}

/// Owned Canvas compatibility projection, identity map and explicit target rectangle.
///
/// The bridge uses increasing axes and rect-aware center/origin conversion.
/// Canvas role plus complete source identity determine opaque hashed IDs without
/// collision checks. Converted regions use their containing item's spatial ID.
/// This value does not mutate or observe the original Canvas projection.
#[derive(Debug, Clone)]
pub struct CanvasSpatialBridge {
    projection:      SpatialProjection,
    canvas_entities: HashMap<SpatialItemId, CanvasEntityId>,
    viewport_rect:   RectF,
}

impl SpatialViewportState {
    /// Checks world-center finiteness, then scale finiteness, then positive scale, in that order.
    ///
    /// Returns a checked camera or the corresponding typed diagnostic; no min/max zoom clamp is applied.
    pub fn new(world_center: WorldPoint, pixels_per_world_unit: f64) -> Result<Self, SpatialViewportError> {
        // Camera admission checks the center before scale.
        if !world_center.x.is_finite() || !world_center.y.is_finite() {
            return Err(SpatialViewportError::NonFiniteWorldCenter);
        }

        // Scale must be finite before its sign is checked.
        if !pixels_per_world_unit.is_finite() {
            return Err(SpatialViewportError::NonFinitePixelsPerWorldUnit);
        }

        // Positive scale is independent of center finiteness.
        if pixels_per_world_unit <= 0.0 {
            return Err(SpatialViewportError::NonPositivePixelsPerWorldUnit);
        }

        Ok(Self {
            world_center,
            pixels_per_world_unit,
        })
    }

    /// Copies the stored world center.
    pub const fn world_center(self) -> WorldPoint {
        self.world_center
    }

    /// Copies the uniform positive finite logical-pixel scale.
    pub const fn pixels_per_world_unit(self) -> f64 {
        self.pixels_per_world_unit
    }

    /// Returns a new camera with the supplied world delta added to its center and unchanged scale.
    ///
    /// Rejects nonfinite delta before checking the computed center for arithmetic overflow; it does not mutate a session.
    pub fn pan(self, delta: WorldPoint) -> Result<Self, SpatialViewportError> {
        // Reject nonfinite input movement before adding it to the center.
        if !delta.x.is_finite() || !delta.y.is_finite() {
            return Err(SpatialViewportError::NonFinitePanDelta);
        }

        let world_center = WorldPoint::new(self.world_center.x + delta.x, self.world_center.y + delta.y);

        // The translated center must remain finite.
        if !world_center.x.is_finite() || !world_center.y.is_finite() {
            return Err(SpatialViewportError::ArithmeticOverflow);
        }

        Self::new(world_center, self.pixels_per_world_unit)
    }
}

impl Default for SpatialViewportState {
    /// Creates world center `(0, 0)` and scale `1`.
    fn default() -> Self {
        Self {
            world_center:          WorldPoint::new(0.0, 0.0),
            pixels_per_world_unit: 1.0,
        }
    }
}

impl SpatialTransform {
    /// Checks finite target-rectangle components and then positive width/height, retaining the supplied checked camera and explicit axes.
    ///
    /// The rectangle is in logical target pixels; no native size or DPR query occurs.
    pub fn new(viewport: SpatialViewportState, axis_orientation: SpatialAxisOrientation, viewport_rect: RectF) -> Result<Self, SpatialViewportError> {
        validate_spatial_viewport_rect(viewport_rect)?;

        Ok(Self {
            viewport,
            axis_orientation,
            viewport_rect,
        })
    }

    /// Copies the camera retained by this target transform.
    pub const fn viewport(self) -> SpatialViewportState {
        self.viewport
    }

    /// Copies the retained explicit axis signs.
    pub const fn axis_orientation(self) -> SpatialAxisOrientation {
        self.axis_orientation
    }

    /// Copies the retained validated logical target rectangle.
    pub const fn viewport_rect(self) -> RectF {
        self.viewport_rect
    }

    /// Maps a world point about the camera/target centers with signed uniform scale.
    ///
    /// Rejects nonfinite world input, nonfinite intermediate math and results that cannot narrow to finite `f32` logical pixels.
    pub fn world_to_screen(&self, point: WorldPoint) -> Result<(f32, f32), SpatialViewportError> {
        let (pixel_x, pixel_y) = self.world_to_screen_f64(point)?;
        Ok((checked_pixel_f32(pixel_x)?, checked_pixel_f32(pixel_y)?))
    }

    /// Maps finite logical target pixels back to world coordinates, rejecting nonfinite input or intermediate math.
    ///
    /// Points are not clamped to the target rectangle; no global-screen or DPR conversion occurs.
    pub fn screen_to_world(&self, screen_x: f32, screen_y: f32) -> Result<WorldPoint, SpatialViewportError> {
        if !screen_x.is_finite() || !screen_y.is_finite() {
            return Err(SpatialViewportError::NonFinitePixelPoint);
        }

        self.screen_to_world_f64(f64::from(screen_x), f64::from(screen_y))
    }

    /// Returns normalized camera-centered world bounds for the target extent, independent of axis signs.
    ///
    /// Checks intermediate half-extents, edges and dimensions for finite arithmetic; this is not item-visibility or hit admission.
    pub fn visible_world_bounds(&self) -> Result<WorldRect, SpatialViewportError> {
        let scale = self.viewport.pixels_per_world_unit;
        let half_width = f64::from(self.viewport_rect.width) / (2.0 * scale);
        let half_height = f64::from(self.viewport_rect.height) / (2.0 * scale);
        let center = self.viewport.world_center;
        let x = center.x - half_width;
        let y = center.y - half_height;
        let width = half_width * 2.0;
        let height = half_height * 2.0;
        let right = x + width;
        let bottom = y + height;

        // Every derived extent and edge must remain finite.
        if !half_width.is_finite()
            || !half_height.is_finite()
            || !x.is_finite()
            || !y.is_finite()
            || !width.is_finite()
            || !height.is_finite()
            || !right.is_finite()
            || !bottom.is_finite()
        {
            return Err(SpatialViewportError::ArithmeticOverflow);
        }

        Ok(WorldRect::new(x, y, width, height))
    }

    /// Returns a checked camera preserving the world point under the supplied logical pixel.
    ///
    /// Checks the pixel and resolves its world anchor through the old transform before validating the zoom factor. Factor/product/center checks return typed errors; no Canvas zoom clamp or session mutation occurs.
    pub fn anchored_zoom_at_pixel(&self, factor: f64, anchor_pixel: Point) -> Result<SpatialViewportState, SpatialViewportError> {
        // Resolve a finite old pixel anchor before any zoom-factor validation.
        if !anchor_pixel.x.is_finite() || !anchor_pixel.y.is_finite() {
            return Err(SpatialViewportError::NonFinitePixelPoint);
        }

        let anchor_world = self.screen_to_world(anchor_pixel.x, anchor_pixel.y)?;

        self.anchored_zoom_from_pair(factor, anchor_world, f64::from(anchor_pixel.x), f64::from(anchor_pixel.y))
    }

    /// Resolves the world anchor through the old transform before validating the factor, then returns a camera preserving that logical pixel position.
    ///
    /// No existing camera/session is mutated and no Canvas min/max scale clamp is applied.
    pub fn anchored_zoom_at_world(&self, factor: f64, anchor_world: WorldPoint) -> Result<SpatialViewportState, SpatialViewportError> {
        let (anchor_pixel_x, anchor_pixel_y) = self.world_to_screen_f64(anchor_world)?;
        self.anchored_zoom_from_pair(factor, anchor_world, anchor_pixel_x, anchor_pixel_y)
    }

    fn world_to_screen_f64(&self, point: WorldPoint) -> Result<(f64, f64), SpatialViewportError> {
        // World input must be finite before signed camera arithmetic.
        if !point.x.is_finite() || !point.y.is_finite() {
            return Err(SpatialViewportError::NonFiniteWorldPoint);
        }

        let (pixel_center_x, pixel_center_y) = self.pixel_center()?;
        let scale = self.viewport.pixels_per_world_unit;
        let pixel_x = pixel_center_x + self.axis_orientation.x.sign() * (point.x - self.viewport.world_center.x) * scale;
        let pixel_y = pixel_center_y + self.axis_orientation.y.sign() * (point.y - self.viewport.world_center.y) * scale;

        // Both logical-pixel results must remain finite.
        if !pixel_x.is_finite() || !pixel_y.is_finite() {
            return Err(SpatialViewportError::ArithmeticOverflow);
        }

        Ok((pixel_x, pixel_y))
    }

    fn screen_to_world_f64(&self, screen_x: f64, screen_y: f64) -> Result<WorldPoint, SpatialViewportError> {
        // Logical-pixel input must be finite before inverse mapping.
        if !screen_x.is_finite() || !screen_y.is_finite() {
            return Err(SpatialViewportError::NonFinitePixelPoint);
        }

        let (pixel_center_x, pixel_center_y) = self.pixel_center()?;
        let scale = self.viewport.pixels_per_world_unit;
        let world_x = self.viewport.world_center.x + (screen_x - pixel_center_x) / (self.axis_orientation.x.sign() * scale);
        let world_y = self.viewport.world_center.y + (screen_y - pixel_center_y) / (self.axis_orientation.y.sign() * scale);

        // Both reconstructed world coordinates must remain finite.
        if !world_x.is_finite() || !world_y.is_finite() {
            return Err(SpatialViewportError::ArithmeticOverflow);
        }

        Ok(WorldPoint::new(world_x, world_y))
    }

    fn anchored_zoom_from_pair(
        &self,
        factor: f64,
        anchor_world: WorldPoint,
        anchor_pixel_x: f64,
        anchor_pixel_y: f64,
    ) -> Result<SpatialViewportState, SpatialViewportError> {
        // Zoom admission first checks factor finiteness.
        if !factor.is_finite() {
            return Err(SpatialViewportError::NonFiniteZoomFactor);
        }

        // A finite factor must also be positive.
        if factor <= 0.0 {
            return Err(SpatialViewportError::NonPositiveZoomFactor);
        }

        // The resolved world anchor is checked independently.
        if !anchor_world.x.is_finite() || !anchor_world.y.is_finite() {
            return Err(SpatialViewportError::NonFiniteWorldPoint);
        }

        let new_scale = self.viewport.pixels_per_world_unit * factor;

        // Reject a nonfinite scale product before recovering the center.
        if !new_scale.is_finite() {
            return Err(SpatialViewportError::ArithmeticOverflow);
        }

        let (pixel_center_x, pixel_center_y) = self.pixel_center()?;
        let world_center = WorldPoint::new(
            anchor_world.x - (anchor_pixel_x - pixel_center_x) / (self.axis_orientation.x.sign() * new_scale),
            anchor_world.y - (anchor_pixel_y - pixel_center_y) / (self.axis_orientation.y.sign() * new_scale),
        );

        // The preserved-anchor center must remain finite.
        if !world_center.x.is_finite() || !world_center.y.is_finite() {
            return Err(SpatialViewportError::ArithmeticOverflow);
        }

        SpatialViewportState::new(world_center, new_scale)
    }

    fn pixel_center(&self) -> Result<(f64, f64), SpatialViewportError> {
        let center_x = f64::from(self.viewport_rect.x) + f64::from(self.viewport_rect.width) * 0.5;
        let center_y = f64::from(self.viewport_rect.y) + f64::from(self.viewport_rect.height) * 0.5;

        // The logical target center must be representable in intermediate math.
        if !center_x.is_finite() || !center_y.is_finite() {
            return Err(SpatialViewportError::ArithmeticOverflow);
        }

        Ok((center_x, center_y))
    }
}

fn validate_spatial_viewport_rect(rect: RectF) -> Result<(), SpatialViewportError> {
    // Rectangle components must be finite before checking extents.
    if !rect.x.is_finite() || !rect.y.is_finite() || !rect.width.is_finite() || !rect.height.is_finite() {
        return Err(SpatialViewportError::NonFiniteViewportRect);
    }

    // Logical target width and height must independently be positive.
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return Err(SpatialViewportError::NonPositiveViewportRect);
    }

    Ok(())
}

fn checked_pixel_f32(value: f64) -> Result<f32, SpatialViewportError> {
    let value = value as f32;
    value.is_finite().then_some(value).ok_or(SpatialViewportError::ArithmeticOverflow)
}

impl Default for SpatialVisualPolicy {
    /// Creates the fixed dark policy via `Self::for_theme(true)`.
    fn default() -> Self {
        Self::for_theme(true)
    }
}

impl SpatialVisualPolicy {
    /// Creates the fixed dark or light role palette, stroke widths and HUD padding `22`.
    ///
    /// It reads only the supplied Boolean, without observing a theme, painting or invalidating UI.
    pub fn for_theme(dark: bool) -> Self {
        let transparent = Color::from_linear(0.0, 0.0, 0.0, 0.0);
        let (background, minor, major, active, structural, selected, preview_fill, route, hud_background, hud_border, hud_text, hud_secondary_text) = if dark {
            (
                Color::from_srgb(0.025, 0.030, 0.040, 1.0),
                Color::from_srgb(0.12, 0.14, 0.18, 0.42),
                Color::from_srgb(0.18, 0.21, 0.27, 0.55),
                Color::from_srgb(1.0, 0.24, 0.62, 0.88),
                Color::from_srgb(1.0, 0.24, 0.62, 0.34),
                Color::from_srgb(0.56, 0.78, 1.0, 0.88),
                Color::from_srgb(0.38, 0.66, 1.0, 0.14),
                Color::from_srgb(0.72, 0.78, 0.86, 1.0),
                Color::from_srgb(0.05, 0.06, 0.08, 0.92),
                Color::from_srgb(0.45, 0.50, 0.58, 0.55),
                Color::WHITE,
                Color::from_srgb(0.78, 0.83, 0.90, 1.0),
            )
        } else {
            (
                Color::from_srgb(0.965, 0.970, 0.975, 1.0),
                Color::from_srgb(0.16, 0.18, 0.22, 0.09),
                Color::from_srgb(0.12, 0.14, 0.18, 0.17),
                Color::from_srgb(0.82, 0.0, 0.42, 0.78),
                Color::from_srgb(0.82, 0.0, 0.42, 0.28),
                Color::from_srgb(0.56, 0.78, 1.0, 0.88),
                Color::from_srgb(0.38, 0.66, 1.0, 0.14),
                Color::from_srgb(0.30, 0.34, 0.42, 1.0),
                Color::from_srgb(0.98, 0.985, 0.99, 0.88),
                Color::from_srgb(0.36, 0.40, 0.48, 0.34),
                Color::from_srgb(0.12, 0.14, 0.18, 1.0),
                Color::from_srgb(0.30, 0.34, 0.42, 1.0),
            )
        };

        Self {
            canvas_background: background,
            grid_minor: SpatialRoleVisual {
                fill:         transparent,
                stroke:       minor,
                stroke_width: 1.0,
            },
            grid_major: SpatialRoleVisual {
                fill:         transparent,
                stroke:       major,
                stroke_width: 1.0,
            },
            active_guide: SpatialRoleVisual {
                fill:         transparent,
                stroke:       active,
                stroke_width: 1.5,
            },
            structural_guide: SpatialRoleVisual {
                fill:         transparent,
                stroke:       structural,
                stroke_width: 1.0,
            },
            selection_outline: SpatialRoleVisual {
                fill:         transparent,
                stroke:       selected,
                stroke_width: 1.0,
            },
            drag_preview: SpatialRoleVisual {
                fill:         preview_fill,
                stroke:       selected,
                stroke_width: 1.0,
            },
            handle_anchor: SpatialRoleVisual {
                fill:         background,
                stroke:       selected,
                stroke_width: 1.0,
            },
            route_default: SpatialRoleVisual {
                fill:         transparent,
                stroke:       route,
                stroke_width: 1.0,
            },
            route_selected: SpatialRoleVisual {
                fill:         transparent,
                stroke:       selected,
                stroke_width: 2.0,
            },
            route_hovered: SpatialRoleVisual {
                fill:         transparent,
                stroke:       active,
                stroke_width: 2.0,
            },
            route_blocked: SpatialRoleVisual {
                fill:         transparent,
                stroke:       Color::from_linear(0.95, 0.22, 0.27, 1.0),
                stroke_width: 2.0,
            },
            route_preview: SpatialRoleVisual {
                fill:         transparent,
                stroke:       preview_fill,
                stroke_width: 1.0,
            },
            hud_background,
            hud_border,
            hud_text,
            hud_secondary_text,
            hud_edge_padding: 22.0,
        }
    }
}

impl Default for SpatialGridPolicy {
    /// Enables the grid with world spacing `32`, major interval `4` and minimum screen spacing `8`.
    fn default() -> Self {
        Self {
            enabled:            true,
            base_spacing:       32.0,
            major_every:        4,
            min_screen_spacing: 8.0,
        }
    }
}

impl Default for SpatialInteractionPolicy {
    /// Creates Space+Primary/Middle pan, Control-or-Meta wheel, Shift+Primary band, command-toggle selection, drag/crosshair cursors, `f`/Home keys, delete enabled and Primary route creation.
    fn default() -> Self {
        Self {
            pan_gesture:                       SpatialGestureClass::SpacePrimaryDrag,
            alternate_pan_gesture:             SpatialGestureClass::MiddleDrag,
            wheel_zoom:                        SpatialWheelZoomPolicy::ControlOrMeta,
            rubber_band_gesture:               SpatialGestureClass::ShiftPrimaryDrag,
            selection_toggle_requires_command: true,
            drag_cursor:                       SpatialCursorPolicy::DragActive,
            rubber_band_cursor:                SpatialCursorPolicy::CrosshairActive,
            fit_key:                           Some(KeyCode::Character('f')),
            reset_key:                         Some(KeyCode::Home),
            delete_keys_enabled:               true,
            route_creation_gesture:            SpatialGestureClass::PrimaryDrag,
        }
    }
}

impl SpatialInteractionPolicy {
    /// Returns the configured wheel lookup: Disabled is false, Unmodified is always true, and ControlOrMeta checks either modifier.
    ///
    /// This does not consume wheel input or change a camera.
    pub fn wheel_zoom_requested(&self, modifiers: Modifiers) -> bool {
        match self.wheel_zoom {
            SpatialWheelZoomPolicy::Disabled => false,
            SpatialWheelZoomPolicy::Unmodified => true,
            SpatialWheelZoomPolicy::ControlOrMeta => modifiers.ctrl || modifiers.meta,
        }
    }

    /// Delegates supplied-fact classification to [`resolve_spatial_gesture_class`]; policy matching remains separate.
    pub fn gesture_class(&self, facts: SpatialGestureFacts) -> SpatialGestureClass {
        resolve_spatial_gesture_class(facts)
    }

    /// Matches either configured pan class while explicitly excluding `Disabled`.
    pub fn is_pan_gesture(&self, gesture: SpatialGestureClass) -> bool {
        gesture != SpatialGestureClass::Disabled && (gesture == self.pan_gesture || gesture == self.alternate_pan_gesture)
    }

    /// Tests raw equality with the configured band class; two `Disabled` values can match.
    pub fn is_rubber_band_gesture(&self, gesture: SpatialGestureClass) -> bool {
        gesture == self.rubber_band_gesture
    }

    /// Tests raw equality with the configured route class; this predicate does not exclude `Disabled` or admit input.
    pub fn is_route_creation_gesture(&self, gesture: SpatialGestureClass) -> bool {
        gesture == self.route_creation_gesture
    }

    /// Returns true when command-toggle is not required, or when Control/Meta is supplied.
    pub fn selection_toggle_requested(&self, modifiers: Modifiers) -> bool {
        !self.selection_toggle_requires_command || modifiers.meta || modifiers.ctrl
    }

    /// Returns Default when inactive, then prioritizes a raw rubber-band match.
    ///
    /// Other recognized drag classes use `drag_cursor`; Disabled otherwise uses Default. No native cursor is installed.
    pub fn cursor_for_gesture(&self, gesture: SpatialGestureClass, active: bool) -> SpatialCursorPolicy {
        // Inactive lookups request the ordinary cursor.
        if !active {
            return SpatialCursorPolicy::Default;
        }

        // An active raw band-class match takes precedence.
        if self.is_rubber_band_gesture(gesture) {
            return self.rubber_band_cursor;
        }

        match gesture {
            SpatialGestureClass::PrimaryDrag
            | SpatialGestureClass::ShiftPrimaryDrag
            | SpatialGestureClass::SpacePrimaryDrag
            | SpatialGestureClass::MiddleDrag => self.drag_cursor,
            SpatialGestureClass::Disabled => SpatialCursorPolicy::Default,
        }
    }

    /// Returns CrosshairActive for an active raw route-class match, otherwise delegates to the general cursor lookup.
    pub fn cursor_for_route_creation(&self, gesture: SpatialGestureClass, active: bool) -> SpatialCursorPolicy {
        if active && self.is_route_creation_gesture(gesture) {
            SpatialCursorPolicy::CrosshairActive
        } else {
            self.cursor_for_gesture(gesture, active)
        }
    }

    /// Returns KeyCommand for enabled Delete/Backspace or an exact configured fit/reset key.
    ///
    /// This key-code lookup checks no event phase, repeat, modifiers, focus or Capture.
    pub fn key_intent(&self, key: KeyCode) -> Option<SpatialIntent> {
        let is_delete = self.delete_keys_enabled && matches!(key, KeyCode::Delete | KeyCode::Backspace);
        let is_fit = self.fit_key == Some(key);
        let is_reset = self.reset_key == Some(key);

        (is_delete || is_fit || is_reset).then_some(SpatialIntent::KeyCommand(key))
    }
}

impl SpatialProjection {
    /// Delegates to [`Self::from_parts`] with empty item/hit/route/guide/overlay collections and the supplied policy.
    pub fn new(
        revision: SpatialProjectionRevision,
        viewport: Option<SpatialViewportState>,
        axis_orientation: Option<SpatialAxisOrientation>,
        coordinate_mode: SpatialCoordinateMode,
        visual_policy: SpatialVisualPolicy,
    ) -> Result<Self, SpatialProjectionError> {
        Self::from_parts(revision, viewport, axis_orientation, coordinate_mode, Vec::new(), Vec::new(), HashMap::new(), Vec::new(), Vec::new(), visual_policy)
    }

    /// Admits exactly AffineSurface with both camera/axes, or DomainMappedSurface with neither.
    ///
    /// Other presence combinations return `InvalidCoordinateModeAdmission`. Stores
    /// the supplied collections unchanged, without validating IDs, raw geometry or
    /// revision freshness, deduplicating items, constructing routes or observing a
    /// domain/session.
    pub fn from_parts(
        revision: SpatialProjectionRevision,
        viewport: Option<SpatialViewportState>,
        axis_orientation: Option<SpatialAxisOrientation>,
        coordinate_mode: SpatialCoordinateMode,
        items: Vec<SpatialItem>,
        hit_regions: Vec<SpatialHitRegion>,
        routes: HashMap<SpatialItemId, SpatialRoutePlan>,
        guides: Vec<SpatialGuidePlan>,
        overlays: Vec<SpatialOverlayPlan>,
        visual_policy: SpatialVisualPolicy,
    ) -> Result<Self, SpatialProjectionError> {
        let admitted = matches!(
            (coordinate_mode, viewport, axis_orientation),
            (SpatialCoordinateMode::AffineSurface, Some(_), Some(_)) | (SpatialCoordinateMode::DomainMappedSurface, None, None)
        );

        // Coordinate-mode admission is an exact presence pairing.
        if !admitted {
            return Err(SpatialProjectionError::InvalidCoordinateModeAdmission {
                coordinate_mode,
                viewport_present: viewport.is_some(),
                axis_orientation_present: axis_orientation.is_some(),
            });
        }

        Ok(Self {
            revision,
            viewport,
            axis_orientation,
            coordinate_mode,
            items,
            hit_regions,
            routes,
            guides,
            overlays,
            visual_policy,
        })
    }

    /// Copies the owner-supplied snapshot marker, without proving currentness.
    pub fn revision(&self) -> SpatialProjectionRevision {
        self.revision
    }

    /// Copies the optional camera retained by the closed coordinate mode.
    pub fn viewport(&self) -> Option<SpatialViewportState> {
        self.viewport
    }

    /// Copies optional explicit axes retained by the closed coordinate mode.
    pub fn axis_orientation(&self) -> Option<SpatialAxisOrientation> {
        self.axis_orientation
    }

    /// Copies the admitted coordinate mode.
    pub fn coordinate_mode(&self) -> SpatialCoordinateMode {
        self.coordinate_mode
    }

    /// Borrows stored items in source order.
    pub fn items(&self) -> &[SpatialItem] {
        &self.items
    }

    /// Borrows the global hit-region list; hit testing later matches exact item IDs.
    pub fn hit_regions(&self) -> &[SpatialHitRegion] {
        &self.hit_regions
    }

    /// Borrows supplied route plans keyed by item ID, without building or validating them.
    pub fn routes(&self) -> &HashMap<SpatialItemId, SpatialRoutePlan> {
        &self.routes
    }

    /// Borrows supplied standalone guide plans.
    pub fn guides(&self) -> &[SpatialGuidePlan] {
        &self.guides
    }

    /// Borrows supplied standalone overlay plans.
    pub fn overlays(&self) -> &[SpatialOverlayPlan] {
        &self.overlays
    }

    /// Borrows the stored visual policy.
    pub fn visual_policy(&self) -> &SpatialVisualPolicy {
        &self.visual_policy
    }

    /// Allocates item references sorted by ascending `(z_order, original_index)`, retaining source order on z ties.
    pub fn in_draw_order(&self) -> Vec<&SpatialItem> {
        let mut indexed: Vec<(usize, &SpatialItem)> = self.items.iter().enumerate().collect();
        indexed.sort_by_key(|(index, item)| (item.z_order, *index));

        indexed.into_iter().map(|(_, item)| item).collect()
    }

    /// Allocates references whose supplied item bounds or TextBounds primitives intersect the region.
    ///
    /// Other primitive extents are not recomputed for this query.
    pub fn in_region(&self, region: &WorldRect) -> Vec<&SpatialItem> {
        self.items.iter().filter(|item| spatial_item_intersects_region(item, region)).collect()
    }

    /// Copies all TextBounds in item/primitive order, without measuring text or deduplicating bounds.
    pub fn label_bounds(&self) -> Vec<WorldRect> {
        self.items
            .iter()
            .flat_map(|item| item.primitives.iter().filter_map(spatial_label_bounds))
            .collect()
    }

    /// Tests stored domain/surface coordinates without a viewport conversion or item-bounds coarse cull.
    ///
    /// Only regions whose ID matches a stored item are considered; orphan regions
    /// cannot hit. Higher priority wins, then higher z, then the later stored item.
    /// Remaining ties keep the first matching region. Raw hit-shape and path
    /// approximation rules apply; the result grants no input or domain authority.
    pub fn hit_test(&self, point: WorldPoint) -> Option<SpatialHit> {
        let mut best: Option<(SpatialHitPriority, i32, usize, SpatialItemId)> = None;
        // Match global regions by exact item ID, without an item-bounds coarse cull.
        for (index, item) in self.items.iter().enumerate() {
            for region in self.hit_regions.iter().filter(|region| region.id() == item.id) {
                let Some((id, priority)) = region.hit(point) else {
                    continue;
                };

                let candidate = (priority, item.z_order, index, id);
                if best.as_ref().is_none_or(|current| spatial_hit_candidate_beats(candidate, *current)) {
                    best = Some(candidate);
                }
            }
        }

        best.map(|(priority, z_order, _, id)| SpatialHit { id, priority, z_order })
    }

    /// Unions supplied item bounds and their TextBounds, without recomputing other primitive extents.
    ///
    /// No items returns `None`; standalone guides and overlays do not contribute.
    pub fn world_bounds(&self) -> Option<WorldRect> {
        self.items
            .iter()
            .flat_map(|item| std::iter::once(item.bounds).chain(item.primitives.iter().filter_map(spatial_label_bounds)))
            .reduce(|bounds, next| bounds.union(&next))
    }
}

// Only TextBounds feed label queries; other primitive extents are not measured here.
fn spatial_label_bounds(primitive: &SpatialPrimitive) -> Option<WorldRect> {
    match primitive {
        SpatialPrimitive::TextBounds(rect) => Some(*rect),
        _ => None,
    }
}

fn spatial_item_intersects_region(item: &SpatialItem, region: &WorldRect) -> bool {
    item.bounds.intersects(region) || item.primitives.iter().filter_map(spatial_label_bounds).any(|bounds| bounds.intersects(region))
}

/// Realizes the current grid as rounded logical-pixel line rectangles.
///
/// Disabled policy returns empty before further calculations. World spacing uses
/// `max(base_spacing, 1)`; spacing below `max(min_screen_spacing, 1)` suppresses
/// the grid rather than increasing its world step. Checked normalized world
/// bounds and floor/ceil indices extend each axis by one candidate at either end.
///
/// Lines iterate ascending world x, then ascending world y, classify major roles
/// with `max(major_every, 1)`, transform/round to one-pixel rectangles and apply
/// the existing one-pixel viewport margin. Arithmetic/range failures propagate.
/// No DPR conversion, drawing or line-count limit is added.
pub fn realize_spatial_grid(transform: SpatialTransform, policy: SpatialGridPolicy) -> Result<Vec<SpatialGridLine>, SpatialViewportError> {
    // Disabled mode exits before geometry or policy arithmetic.
    if !policy.enabled {
        return Ok(Vec::new());
    }

    let world_step = policy.base_spacing.max(1.0);
    let spacing = checked_pixel_f32(world_step * transform.viewport.pixels_per_world_unit)?;

    // Suppress dense lines instead of changing the world step.
    if spacing < policy.min_screen_spacing.max(1.0) {
        return Ok(Vec::new());
    }

    let viewport = transform.viewport_rect;
    let visible_bounds = transform.visible_world_bounds()?;
    let mut lines = Vec::new();
    let major_every = policy.major_every.max(1) as i64;

    let world_left = visible_bounds.x;
    let world_right = visible_bounds.x + visible_bounds.width;

    // The horizontal range edge must remain finite.
    if !world_right.is_finite() {
        return Err(SpatialViewportError::ArithmeticOverflow);
    }

    let first_x = spatial_grid_floor_index(world_left / world_step)?
        .checked_sub(1)
        .ok_or(SpatialViewportError::ArithmeticOverflow)?;
    let last_x = spatial_grid_ceil_index(world_right / world_step)?
        .checked_add(1)
        .ok_or(SpatialViewportError::ArithmeticOverflow)?;

    // Visit vertical candidates in ascending world x before horizontal lines.
    for grid_x in first_x..=last_x {
        let world_x = grid_x as f64 * world_step;

        // Each candidate world x must remain finite.
        if !world_x.is_finite() {
            return Err(SpatialViewportError::ArithmeticOverflow);
        }

        let (x, _) = transform.world_to_screen(WorldPoint::new(world_x, transform.viewport.world_center.y))?;
        let x = stable_spatial_grid_line(x);

        // Keep the existing one-logical-pixel viewport margin.
        if x < viewport.x - 1.0 || x > viewport.x + viewport.width + 1.0 {
            continue;
        }

        lines.push(SpatialGridLine {
            axis:           SpatialGuideAxis::Vertical,
            role:           if grid_x.rem_euclid(major_every) == 0 {
                SpatialGridLineRole::Major
            } else {
                SpatialGridLineRole::Minor
            },
            world_position: world_x,
            rect:           RectF::new(x, viewport.y, 1.0, viewport.height),
        });
    }

    let world_top = visible_bounds.y;
    let world_bottom = visible_bounds.y + visible_bounds.height;

    // The vertical range edge must remain finite.
    if !world_bottom.is_finite() {
        return Err(SpatialViewportError::ArithmeticOverflow);
    }

    let first_y = spatial_grid_floor_index(world_top / world_step)?
        .checked_sub(1)
        .ok_or(SpatialViewportError::ArithmeticOverflow)?;
    let last_y = spatial_grid_ceil_index(world_bottom / world_step)?
        .checked_add(1)
        .ok_or(SpatialViewportError::ArithmeticOverflow)?;

    // Visit horizontal candidates in ascending world y.
    for grid_y in first_y..=last_y {
        let world_y = grid_y as f64 * world_step;

        // Each candidate world y must remain finite.
        if !world_y.is_finite() {
            return Err(SpatialViewportError::ArithmeticOverflow);
        }

        let (_, y) = transform.world_to_screen(WorldPoint::new(transform.viewport.world_center.x, world_y))?;
        let y = stable_spatial_grid_line(y);

        // Keep the existing one-logical-pixel viewport margin.
        if y < viewport.y - 1.0 || y > viewport.y + viewport.height + 1.0 {
            continue;
        }

        lines.push(SpatialGridLine {
            axis:           SpatialGuideAxis::Horizontal,
            role:           if grid_y.rem_euclid(major_every) == 0 {
                SpatialGridLineRole::Major
            } else {
                SpatialGridLineRole::Minor
            },
            world_position: world_y,
            rect:           RectF::new(viewport.x, y, viewport.width, 1.0),
        });
    }

    Ok(lines)
}

fn spatial_grid_floor_index(value: f64) -> Result<i64, SpatialViewportError> {
    spatial_grid_index(value.floor())
}

fn spatial_grid_ceil_index(value: f64) -> Result<i64, SpatialViewportError> {
    spatial_grid_index(value.ceil())
}

fn spatial_grid_index(value: f64) -> Result<i64, SpatialViewportError> {
    if !value.is_finite() || value < i64::MIN as f64 || value >= i64::MAX as f64 {
        return Err(SpatialViewportError::ArithmeticOverflow);
    }

    Ok(value as i64)
}

/// Positions a raw overlay against its chosen logical viewport corner.
///
/// Uses only size width/height, adding raw padding and offset; size x/y are ignored. No validation, clipping or inside-viewport clamp occurs.
pub fn resolve_spatial_overlay_rect(viewport: RectF, plan: SpatialOverlayPlan) -> RectF {
    let width = plan.size.width;
    let height = plan.size.height;
    let left = viewport.x + plan.edge_padding + plan.offset.x;
    let right = viewport.x + viewport.width - plan.edge_padding - width + plan.offset.x;
    let top = viewport.y + plan.edge_padding + plan.offset.y;
    let bottom = viewport.y + viewport.height - plan.edge_padding - height + plan.offset.y;

    let (x, y) = match plan.anchor {
        SpatialOverlayAnchor::TopLeft => (left, top),
        SpatialOverlayAnchor::TopRight => (right, top),
        SpatialOverlayAnchor::BottomLeft => (left, bottom),
        SpatialOverlayAnchor::BottomRight => (right, bottom),
    };

    RectF::new(x, y, width, height)
}

/// Classifies Primary+Space before Primary+Shift before plain Primary; Auxiliary is Middle and Secondary is Disabled.
///
/// Control/Meta do not change this pure classification, which performs no input admission or Capture.
pub fn resolve_spatial_gesture_class(facts: SpatialGestureFacts) -> SpatialGestureClass {
    match facts.button {
        PointerButton::Primary if facts.space_pressed => SpatialGestureClass::SpacePrimaryDrag,
        PointerButton::Primary if facts.modifiers.shift => SpatialGestureClass::ShiftPrimaryDrag,
        PointerButton::Primary => SpatialGestureClass::PrimaryDrag,
        PointerButton::Auxiliary => SpatialGestureClass::MiddleDrag,
        PointerButton::Secondary => SpatialGestureClass::Disabled,
    }
}

/// Hit result data, without input or domain-execution authorization.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialHit {
    /// Selected projected item ID.
    pub id:       SpatialItemId,
    /// Winning hit precedence class.
    pub priority: SpatialHitPriority,
    /// Winning item's z value.
    pub z_order:  i32,
}

impl SpatialHitRegion {
    /// Copies the hit shape's item ID without testing geometry or validating membership.
    pub fn id(&self) -> SpatialItemId {
        match self {
            SpatialHitRegion::Rect { id, .. } | SpatialHitRegion::Circle { id, .. } | SpatialHitRegion::Path { id, .. } => *id,
        }
    }

    fn hit(&self, point: WorldPoint) -> Option<(SpatialItemId, SpatialHitPriority)> {
        match self {
            SpatialHitRegion::Rect { id, rect, priority } => rect.contains(point).then_some((*id, *priority)),
            SpatialHitRegion::Circle { id, center, radius, priority } => {
                let dx = point.x - center.x;
                let dy = point.y - center.y;
                (dx * dx + dy * dy <= radius * radius).then_some((*id, *priority))
            }
            SpatialHitRegion::Path { id, path, tolerance, priority } => spatial_path_hit_test(path, point, *tolerance).then_some((*id, *priority)),
        }
    }
}

impl CanvasSpatialBridge {
    /// Returns IncreasingPixels for both axes, matching the Canvas compatibility convention.
    pub const fn axis_orientation() -> SpatialAxisOrientation {
        SpatialAxisOrientation::new(SpatialDirection::IncreasingPixels, SpatialDirection::IncreasingPixels)
    }

    /// Builds an owned affine compatibility projection, ID map and retained logical target rectangle.
    ///
    /// Uses rect-aware camera conversion and fixed increasing axes, mirrors revision/bounds/z, clones hit data and starts with empty routes/guides/overlays. Opaque role/identity hashing is collision-unchecked; each converted region uses its containing item's spatial ID.
    pub fn from_canvas_projection(
        projection: &CanvasProjection,
        viewport: CanvasViewportState,
        viewport_rect: RectF,
        visual_policy: SpatialVisualPolicy,
    ) -> Result<Self, SpatialProjectionError> {
        let viewport = Self::spatial_viewport_state(viewport, viewport_rect)?;
        let (projection, canvas_entities) = Self::project_canvas(projection, Some(viewport), Some(Self::axis_orientation()), visual_policy)?;

        Ok(Self {
            projection,
            canvas_entities,
            viewport_rect,
        })
    }

    pub(crate) fn project_canvas(
        projection: &CanvasProjection,
        viewport: Option<SpatialViewportState>,
        axis_orientation: Option<SpatialAxisOrientation>,
        visual_policy: SpatialVisualPolicy,
    ) -> Result<(SpatialProjection, HashMap<SpatialItemId, CanvasEntityId>), SpatialProjectionError> {
        // Copy contributions without changing source Canvas data or installing observation.
        let mut canvas_entities = HashMap::new();
        let mut hit_regions = Vec::new();
        let mut items = Vec::new();

        for item in projection.iter() {
            // Derived IDs are inserted without collision detection.
            let id = spatial_item_id_for_canvas(item.id, canvas_role_discriminator(item));
            canvas_entities.insert(id, item.id);

            // Every region receives its containing item's derived ID.
            for region in &item.hit_regions {
                hit_regions.push(canvas_hit_region_to_spatial(region, id));
            }

            items.push(SpatialItem {
                id,
                role: canvas_item_role(item),
                bounds: item.bounds,
                z_order: item.z_order,
                primitives: canvas_item_primitives(item),
            });
        }

        let projection = SpatialProjection::from_parts(
            SpatialProjectionRevision(projection.revision().0),
            viewport,
            axis_orientation,
            SpatialCoordinateMode::AffineSurface,
            items,
            hit_regions,
            HashMap::new(),
            Vec::new(),
            Vec::new(),
            visual_policy,
        )?;

        Ok((projection, canvas_entities))
    }

    /// Converts Canvas origin/zoom to center-plus-scale using the explicit target width/height.
    ///
    /// Validates the rectangle first, then finite Canvas offsets, finite zoom and positive zoom. Center is offset plus half target extent divided by zoom; nonfinite derived math returns ArithmeticOverflow. Target x/y remain transform placement, not camera state.
    pub fn spatial_viewport_state(viewport: CanvasViewportState, viewport_rect: RectF) -> Result<SpatialViewportState, SpatialViewportError> {
        validate_spatial_viewport_rect(viewport_rect)?;
        let canvas = viewport.transform;

        // Canvas offsets must be finite before scale checks.
        if !canvas.offset_x.is_finite() || !canvas.offset_y.is_finite() {
            return Err(SpatialViewportError::NonFiniteWorldCenter);
        }

        // Canvas zoom must be finite before positivity.
        if !canvas.zoom.is_finite() {
            return Err(SpatialViewportError::NonFinitePixelsPerWorldUnit);
        }

        // Positive zoom supplies the shared uniform scale.
        if canvas.zoom <= 0.0 {
            return Err(SpatialViewportError::NonPositivePixelsPerWorldUnit);
        }

        let half_width = f64::from(viewport_rect.width) / (2.0 * canvas.zoom);
        let half_height = f64::from(viewport_rect.height) / (2.0 * canvas.zoom);
        let world_center = WorldPoint::new(canvas.offset_x + half_width, canvas.offset_y + half_height);

        // Reject nonfinite extent/center math before constructing the camera.
        if !half_width.is_finite() || !half_height.is_finite() || !world_center.x.is_finite() || !world_center.y.is_finite() {
            return Err(SpatialViewportError::ArithmeticOverflow);
        }

        SpatialViewportState::new(world_center, canvas.zoom)
    }

    /// Builds the rect-aware checked camera and a target transform with Canvas-compatible increasing axes.
    pub fn spatial_transform(viewport: CanvasViewportState, viewport_rect: RectF) -> Result<SpatialTransform, SpatialViewportError> {
        SpatialTransform::new(Self::spatial_viewport_state(viewport, viewport_rect)?, Self::axis_orientation(), viewport_rect)
    }

    /// Converts a checked spatial camera to Canvas state using this bridge's retained rectangle.
    pub fn canvas_viewport_state(&self, viewport: SpatialViewportState) -> Result<CanvasViewportState, SpatialViewportError> {
        Self::canvas_viewport_state_for_rect(viewport, self.viewport_rect)
    }

    /// Validates the explicit rectangle, then computes Canvas offsets as center minus half target extent divided by scale.
    ///
    /// Retains scale as zoom and rejects nonfinite derived extents/offsets; no camera clamp is added.
    pub fn canvas_viewport_state_for_rect(viewport: SpatialViewportState, viewport_rect: RectF) -> Result<CanvasViewportState, SpatialViewportError> {
        validate_spatial_viewport_rect(viewport_rect)?;

        let scale = viewport.pixels_per_world_unit;
        let half_width = f64::from(viewport_rect.width) / (2.0 * scale);
        let half_height = f64::from(viewport_rect.height) / (2.0 * scale);
        let transform = CanvasTransform {
            offset_x: viewport.world_center.x - half_width,
            offset_y: viewport.world_center.y - half_height,
            zoom:     scale,
        };

        // Guard derived extents and reconstructed Canvas offsets.
        if !half_width.is_finite() || !half_height.is_finite() || !transform.offset_x.is_finite() || !transform.offset_y.is_finite() {
            return Err(SpatialViewportError::ArithmeticOverflow);
        }

        Ok(CanvasViewportState { transform })
    }

    /// Performs the existing lossy compatibility conversion into passive spatial intents.
    ///
    /// Hit becomes Primary Press with default modifiers, an ID hashed from hit
    /// identity/priority and zero surface/screen coordinates. EmptyClick and
    /// EmptyContextMenu both become Primary Press without an item, keeping only the
    /// supplied world point and zero screen coordinates. These are not reconstructed
    /// native gesture, context-menu or Capture facts.
    ///
    /// Rubber-band rectangles pass through. Viewport changes use the retained target
    /// rectangle and can return a typed viewport error. No intent is applied here.
    pub fn spatial_intent_from_canvas(&self, value: CanvasIntent) -> Result<SpatialIntent, SpatialViewportError> {
        // Compatibility retains less information than original pointer/Capture facts.
        Ok(match value {
            CanvasIntent::Hit(hit) => SpatialIntent::Press(SpatialPointerFacts {
                modifiers:   Modifiers::default(),
                button:      PointerButton::Primary,
                item:        Some(spatial_item_id_for_canvas_hit(hit)),
                surface_pos: WorldPoint::new(0.0, 0.0),
                screen_pos:  Point::zero(),
            }),
            CanvasIntent::EmptyClick(point) | CanvasIntent::EmptyContextMenu(point) => SpatialIntent::Press(SpatialPointerFacts {
                modifiers:   Modifiers::default(),
                button:      PointerButton::Primary,
                item:        None,
                surface_pos: point,
                screen_pos:  Point::zero(),
            }),
            CanvasIntent::RubberBandChanged(rect) => SpatialIntent::RubberBandChanged(rect),
            CanvasIntent::RubberBandCommitted(rect) => SpatialIntent::RubberBandCommitted(rect),
            CanvasIntent::ViewportChanged(transform) => {
                SpatialIntent::ViewportChanged(Self::spatial_viewport_state(CanvasViewportState { transform }, self.viewport_rect)?)
            }
        })
    }

    /// Borrows the bridge's owned spatial projection, without refreshing its Canvas source.
    pub fn projection(&self) -> &SpatialProjection {
        &self.projection
    }

    /// Consumes the bridge and returns its owned projection.
    pub fn into_projection(self) -> SpatialProjection {
        self.projection
    }

    /// Copies the Canvas entity mapped to an opaque spatial ID, returning `None` when absent.
    pub fn canvas_entity(&self, id: SpatialItemId) -> Option<CanvasEntityId> {
        self.canvas_entities.get(&id).copied()
    }

    /// Returns the first matching ID in unspecified map traversal order, without a new uniqueness or liveness check.
    pub fn spatial_id_for_canvas(&self, entity: CanvasEntityId) -> Option<SpatialItemId> {
        self.canvas_entities
            .iter()
            .find_map(|(spatial_id, canvas_id)| (*canvas_id == entity).then_some(*spatial_id))
    }
}

impl From<HitPriority> for SpatialHitPriority {
    /// Maps Canvas Background/Frame/Wire/Node/Port/Overlay priorities to spatial Background/Container/Route/Item/Anchor/Overlay.
    fn from(value: HitPriority) -> Self {
        match value {
            HitPriority::Background => SpatialHitPriority::Background,
            HitPriority::Frame => SpatialHitPriority::Container,
            HitPriority::Wire => SpatialHitPriority::Route,
            HitPriority::Node => SpatialHitPriority::Item,
            HitPriority::Port => SpatialHitPriority::Anchor,
            HitPriority::Overlay => SpatialHitPriority::Overlay,
        }
    }
}

// Port identity overrides paint-category roles; other roles follow paint descriptors.
fn canvas_item_role(item: &crate::model::canvas::ProjectedCanvasItem) -> SpatialItemRole {
    match item.id {
        CanvasEntityId::Port { .. } => SpatialItemRole::Anchor,
        _ => match item.paint {
            CanvasPaintDescriptor::Wire(_) => SpatialItemRole::Route,
            CanvasPaintDescriptor::Frame(_) => SpatialItemRole::Container,
            CanvasPaintDescriptor::Annotation(_) => SpatialItemRole::Overlay,
            CanvasPaintDescriptor::None | CanvasPaintDescriptor::Node(_) | CanvasPaintDescriptor::Custom(_) => SpatialItemRole::Item,
        },
    }
}

fn canvas_item_primitives(item: &crate::model::canvas::ProjectedCanvasItem) -> Vec<SpatialPrimitive> {
    // Port IDs contribute only their supplied Circle hit geometry.
    if matches!(item.id, CanvasEntityId::Port { .. }) {
        return item
            .hit_regions
            .iter()
            .filter_map(|region| match region {
                CanvasHitRegion::Circle { center, radius, .. } => Some(SpatialPrimitive::Circle {
                    center: *center,
                    radius: *radius,
                }),
                _ => None,
            })
            .collect();
    }

    // Other descriptors retain existing paths or supplied item/text bounds.
    match item.paint {
        CanvasPaintDescriptor::Wire(_) => item
            .hit_regions
            .iter()
            .filter_map(|region| match region {
                CanvasHitRegion::Path { path, .. } => Some(SpatialPrimitive::Path(path.clone())),
                _ => None,
            })
            .collect(),
        CanvasPaintDescriptor::Frame(_) | CanvasPaintDescriptor::Node(_) => {
            vec![SpatialPrimitive::Rect(item.bounds), SpatialPrimitive::TextBounds(item.bounds)]
        }
        CanvasPaintDescriptor::Annotation(_) | CanvasPaintDescriptor::Custom(_) => {
            vec![SpatialPrimitive::TextBounds(item.bounds)]
        }
        CanvasPaintDescriptor::None => vec![SpatialPrimitive::Rect(item.bounds)],
    }
}

// The containing item ID replaces the region's original returned identity.
fn canvas_hit_region_to_spatial(region: &CanvasHitRegion, spatial_id: SpatialItemId) -> SpatialHitRegion {
    match region {
        CanvasHitRegion::Rect { rect, priority, .. } => SpatialHitRegion::Rect {
            id:       spatial_id,
            rect:     *rect,
            priority: (*priority).into(),
        },
        CanvasHitRegion::Circle { center, radius, priority, .. } => SpatialHitRegion::Circle {
            id:       spatial_id,
            center:   *center,
            radius:   *radius,
            priority: (*priority).into(),
        },
        CanvasHitRegion::Path { path, tolerance, priority, .. } => SpatialHitRegion::Path {
            id:        spatial_id,
            path:      path.clone(),
            tolerance: *tolerance,
            priority:  (*priority).into(),
        },
    }
}

fn canvas_role_discriminator(item: &crate::model::canvas::ProjectedCanvasItem) -> u16 {
    match item.id {
        CanvasEntityId::Port { .. } => hit_priority_discriminator(HitPriority::Port),
        _ => match item.paint {
            CanvasPaintDescriptor::Frame(_) => hit_priority_discriminator(HitPriority::Frame),
            CanvasPaintDescriptor::Wire(_) => hit_priority_discriminator(HitPriority::Wire),
            CanvasPaintDescriptor::Annotation(_) => hit_priority_discriminator(HitPriority::Overlay),
            CanvasPaintDescriptor::None | CanvasPaintDescriptor::Node(_) | CanvasPaintDescriptor::Custom(_) => hit_priority_discriminator(HitPriority::Node),
        },
    }
}

fn hit_priority_discriminator(priority: HitPriority) -> u16 {
    match priority {
        HitPriority::Background => 0,
        HitPriority::Frame => 1,
        HitPriority::Wire => 2,
        HitPriority::Node => 3,
        HitPriority::Port => 4,
        HitPriority::Overlay => 5,
    }
}

fn spatial_item_id_for_canvas_hit(hit: CanvasHit) -> SpatialItemId {
    spatial_item_id_for_canvas(hit.id, hit_priority_discriminator(hit.priority))
}

// Hash complete Canvas identity after its role; map insertion does not check collisions.
fn spatial_item_id_for_canvas(entity: CanvasEntityId, role_discriminator: u16) -> SpatialItemId {
    let mut value = 0xcbf29ce484222325u64;
    mix_u16(&mut value, role_discriminator);
    let identity = entity.stable_identity_parts();
    mix_u8(&mut value, identity.kind);
    for word in identity.words[..identity.word_count].iter().copied() {
        mix_u64(&mut value, word);
    }

    SpatialItemId(value)
}

fn mix_u8(hash: &mut u64, value: u8) {
    *hash ^= value as u64;
    *hash = hash.wrapping_mul(0x100000001b3);
}

fn mix_u16(hash: &mut u64, value: u16) {
    for byte in value.to_le_bytes() {
        mix_u8(hash, byte);
    }
}

fn mix_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        mix_u8(hash, byte);
    }
}

// IDs do not break ties; equal priority, z and item position retain the existing hit.
fn spatial_hit_candidate_beats(candidate: (SpatialHitPriority, i32, usize, SpatialItemId), current: (SpatialHitPriority, i32, usize, SpatialItemId)) -> bool {
    candidate.0 > current.0 || (candidate.0 == current.0 && (candidate.1 > current.1 || (candidate.1 == current.1 && candidate.2 > current.2)))
}

fn spatial_route_geometry(points: &[Point], axes: [SpatialRouteSegmentAxis; 3], head_anchor: Point, head_dir: RouteDirection) -> SpatialRouteGeometry {
    let empty = SpatialRouteSegment {
        from: Point::zero(),
        to:   Point::zero(),
        axis: SpatialRouteSegmentAxis::Freeform,
    };

    let mut segments = [empty; 3];
    let segment_count = points.len().saturating_sub(1).min(segments.len());
    for index in 0..segment_count {
        segments[index] = SpatialRouteSegment {
            from: points[index],
            to:   points[index + 1],
            axis: axes[index],
        };
    }

    SpatialRouteGeometry {
        segments,
        segment_count,
        head: SpatialRouteHead {
            anchor: head_anchor,
            dir:    head_dir,
        },
    }
}

// Horizontal classification precedes vertical, including degenerate point pairs.
fn spatial_route_segment_axis(from: Point, to: Point) -> SpatialRouteSegmentAxis {
    if (from.y - to.y).abs() <= f32::EPSILON {
        SpatialRouteSegmentAxis::Horizontal
    } else if (from.x - to.x).abs() <= f32::EPSILON {
        SpatialRouteSegmentAxis::Vertical
    } else {
        SpatialRouteSegmentAxis::Freeform
    }
}

fn stable_spatial_grid_line(value: f32) -> f32 {
    value.round()
}

fn spatial_path_hit_test(path: &Path, point: WorldPoint, tolerance: f64) -> bool {
    // Consecutive flattened points are used without reconstructing subpath restarts.
    let points = path.flatten();

    if points.len() < 2 {
        return false;
    }

    points.windows(2).any(|segment| {
        let a = WorldPoint::new(segment[0][0] as f64, segment[0][1] as f64);
        let b = WorldPoint::new(segment[1][0] as f64, segment[1][1] as f64);
        spatial_point_to_segment_distance(point, a, b) <= tolerance
    })
}

fn spatial_point_to_segment_distance(point: WorldPoint, a: WorldPoint, b: WorldPoint) -> f64 {
    let ab_x = b.x - a.x;
    let ab_y = b.y - a.y;
    let ap_x = point.x - a.x;
    let ap_y = point.y - a.y;
    let len_sq = ab_x * ab_x + ab_y * ab_y;

    // Degenerate segments use direct distance to the endpoint.
    if len_sq == 0.0 {
        return ((point.x - a.x).powi(2) + (point.y - a.y).powi(2)).sqrt();
    }

    let t = ((ap_x * ab_x + ap_y * ab_y) / len_sq).clamp(0.0, 1.0);
    let nearest = WorldPoint::new(a.x + ab_x * t, a.y + ab_y * t);

    ((point.x - nearest.x).powi(2) + (point.y - nearest.y).powi(2)).sqrt()
}
