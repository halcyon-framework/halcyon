//! World coordinates, explicit viewport configuration and disposable canvas projections.
//!
//! HAL284/HAL285 keep viewport/document/session ownership outside this model helper.
//! [`InfiniteCanvas`] mutates only a supplied viewport and buffers raw intents; it is not
//! a Widget, native input router, domain graph, selection owner or painter. Projection
//! suppliers retain stable semantic identity, unique item occurrence and revision/rebuild
//! obligations. Raw public records and constructors do not automatically validate them.

use crate::{core::paint::Color, model::node_graph::PortDirection, renderer::path::Path};

/// Default minimum configured zoom, 0.1.
pub const DEFAULT_MIN_ZOOM: f64 = 0.1;
/// Default maximum configured zoom, 10.0.
pub const DEFAULT_MAX_ZOOM: f64 = 10.0;
/// Per-edge local viewport padding used by fit, 32 units.
pub const DEFAULT_ZOOM_TO_FIT_PADDING: f64 = 32.0;

/// A raw two-dimensional world-space point with no finiteness validation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldPoint {
    /// Raw world x coordinate.
    pub x: f64,
    /// Raw world y coordinate.
    pub y: f64,
}

/// Raw world-space origin and extents.
///
/// Public construction checks neither finiteness nor nonnegative/normalized dimensions.
/// Callers must supply usable geometry for their intended operations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldRect {
    /// Raw horizontal origin.
    pub x:      f64,
    /// Raw vertical origin.
    pub y:      f64,
    /// Raw horizontal extent; no nonnegative constraint is enforced.
    pub width:  f64,
    /// Raw vertical extent; no nonnegative constraint is enforced.
    pub height: f64,
}

/// A uniform world-to-viewport-local mapping anchored at the local origin.
///
/// Offsets are the world coordinates mapped to local zero. Under the conventional positive
/// zoom, increasing y maps downward. Public raw zoom/offsets are not validated; there is no
/// native screen origin, DPI conversion, axis flip or spatial-camera transform here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasTransform {
    /// World x coordinate mapped to the local horizontal origin.
    pub offset_x: f64,
    /// World y coordinate mapped to the local vertical origin.
    pub offset_y: f64,
    /// Raw uniform scale; positive finite nonzero usability is a caller obligation.
    pub zoom:     f64,
}

/// Caller-owned viewport state, separate from the disposable projected content.
///
/// Canvas helpers explicitly update this value; no hidden persistent transform is installed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasViewportState {
    /// Raw viewport-local transform retained by the external owner.
    pub transform: CanvasTransform,
}

/// Raw grid configuration, without an active snap operation or document/selection ownership.
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasGrid {
    /// Whether a consumer should display the grid.
    pub enabled:      bool,
    /// Raw world-space base spacing used by adaptive spacing.
    pub base_spacing: f64,
    /// Raw subdivision factor; adaptive spacing uses at least two.
    pub subdivisions: u32,
    /// Requested snapping configuration; storing it does not snap geometry.
    pub snap_enabled: bool,
    /// Requested major-grid color.
    pub color_major:  Color,
    /// Requested minor-grid color.
    pub color_minor:  Color,
}

/// A passive background-style choice; this model paints none of the styles itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasBackground {
    /// Selects solid background styling.
    Solid,
    /// Selects dot styling.
    Dots,
    /// Selects line-grid styling.
    Lines,
    /// Selects cross-dot styling.
    CrossDots,
}

/// Coordinate/configuration helper with stored viewport size and buffered intents.
///
/// It retains no projected items, domain graph, selection or persistent viewport transform.
/// Pan/zoom methods explicitly mutate the caller's viewport and append notifications.
/// It is not a Widget/input router or an automatic model/renderer authority.
#[derive(Debug, Clone)]
pub struct InfiniteCanvas {
    min_zoom:      f64,
    max_zoom:      f64,
    grid:          CanvasGrid,
    background:    CanvasBackground,
    viewport_size: (f64, f64),
    intents:       Vec<CanvasIntent>,
}

/// Semantic entity identity split across six existing namespaces.
///
/// Source owners must retain stable semantic IDs and unique item occurrences per projection.
/// This raw enum neither allocates identities nor validates membership, uniqueness or revision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CanvasEntityId {
    /// A node namespace value.
    Node(u64),
    /// A port identity combining its node, port value and actual direction.
    Port {
        /// Source node value participating in port identity.
        node_id:   u64,
        /// Raw port value within that node.
        port_id:   u32,
        /// Input/output direction participating in identity.
        direction: PortDirection,
    },
    /// A wire namespace value.
    Wire(u64),
    /// A frame namespace value.
    Frame(u64),
    /// An annotation namespace value.
    Annotation(u64),
    /// A consumer-defined namespace value.
    Custom(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CanvasEntityIdentityParts {
    pub(crate) kind:       u8,
    pub(crate) words:      [u64; 3],
    pub(crate) word_count: usize,
}

impl CanvasEntityId {
    // Preserve namespace tags, complete identity words and Input=1/Output=2 direction encoding.
    pub(crate) fn stable_identity_parts(self) -> CanvasEntityIdentityParts {
        match self {
            CanvasEntityId::Node(id) => CanvasEntityIdentityParts {
                kind:       1,
                words:      [id, 0, 0],
                word_count: 1,
            },
            CanvasEntityId::Port { node_id, port_id, direction } => CanvasEntityIdentityParts {
                kind:       2,
                words:      [
                    node_id,
                    port_id as u64,
                    match direction {
                        PortDirection::Input => 1,
                        PortDirection::Output => 2,
                    },
                ],
                word_count: 3,
            },
            CanvasEntityId::Wire(id) => CanvasEntityIdentityParts {
                kind:       3,
                words:      [id, 0, 0],
                word_count: 1,
            },
            CanvasEntityId::Frame(id) => CanvasEntityIdentityParts {
                kind:       4,
                words:      [id, 0, 0],
                word_count: 1,
            },
            CanvasEntityId::Annotation(id) => CanvasEntityIdentityParts {
                kind:       5,
                words:      [id, 0, 0],
                word_count: 1,
            },
            CanvasEntityId::Custom(id) => CanvasEntityIdentityParts {
                kind:       6,
                words:      [id, 0, 0],
                word_count: 1,
            },
        }
    }
}

/// Owned disposable view data supplied by the document/session projection owner.
///
/// Public fields are projection-builder data, not a mutable domain-object API. After
/// consumption, CanvasProjection exposes borrowed read-only items. The source must rebuild
/// projection data when its document/session revision changes and preserve stable unique
/// item identity; raw records do not enforce those obligations.
#[derive(Debug, Clone)]
pub struct ProjectedCanvasItem {
    /// Source-owned stable item identity; uniqueness is a supplier obligation.
    pub id:          CanvasEntityId,
    /// Raw world bounds used for region queries, union and fit.
    pub bounds:      WorldRect,
    /// Item draw order and the secondary hit ordering key.
    pub z_order:     i32,
    /// Owned regions whose returned IDs may differ from this containing item ID.
    pub hit_regions: Vec<CanvasHitRegion>,
    /// Consumer paint-dispatch data, without executing a painter.
    pub paint:       CanvasPaintDescriptor,
}

/// World-space hit geometry with an independent returned entity ID and priority.
///
/// The region ID need not equal its containing item's ID. Raw geometry is not validated;
/// projection hit testing considers regions without an item-bounds coarse cull.
#[derive(Debug, Clone)]
pub enum CanvasHitRegion {
    /// Uses the rectangle's inclusive containment comparisons.
    Rect {
        /// Identity returned when this region wins.
        id:       CanvasEntityId,
        /// Raw world rectangle.
        rect:     WorldRect,
        /// Hit priority for this rectangle.
        priority: HitPriority,
    },
    /// Uses squared distance at most raw radius squared, without a nonnegative-radius check.
    Circle {
        /// Identity returned when this region wins.
        id:       CanvasEntityId,
        /// Raw world center.
        center:   WorldPoint,
        /// Raw world radius; no nonnegative/finite check runs.
        radius:   f64,
        /// Hit priority for this circle.
        priority: HitPriority,
    },
    /// Uses current Path flattening and consecutive polyline-segment distances.
    ///
    /// It is not a fill-area, analytic-curve, isolated-subpath or exact-stroke test. Flattening
    /// allocates; backend failure currently logs and returns empty, and fewer than two points
    /// cannot hit.
    Path {
        /// Identity returned when this region wins.
        id:        CanvasEntityId,
        /// Owned path flattened by the existing backend.
        path:      Path,
        /// Raw world-space distance tolerance, without normalization.
        tolerance: f64,
        /// Hit priority for this polyline test.
        priority:  HitPriority,
    },
}

/// Ascending hit categories; higher priority takes precedence over item z order.
///
/// Declaration order is Background, Frame, Wire, Node, Port, Overlay. These are hit
/// classification values, not focus/capture/modal authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HitPriority {
    /// Lowest background hit category.
    Background,
    /// Frame hit category above Background.
    Frame,
    /// Wire hit category above Frame.
    Wire,
    /// Node hit category above Wire.
    Node,
    /// Port hit category above Node.
    Port,
    /// Highest hit category, without conferring overlay/input ownership.
    Overlay,
}

/// Passive consumer paint-dispatch tags with raw identity values.
///
/// They neither own domain objects nor invoke render callbacks or validate identities.
#[derive(Debug, Clone)]
pub enum CanvasPaintDescriptor {
    /// No item paint dispatch is requested; the item still participates in model bounds.
    None,
    /// Node paint-dispatch data by raw ID.
    Node(u64),
    /// Wire paint-dispatch data by raw ID.
    Wire(u64),
    /// Frame paint-dispatch data by raw ID.
    Frame(u64),
    /// Annotation paint-dispatch data by raw ID.
    Annotation(u64),
    /// Consumer-defined paint-dispatch data by raw ID.
    Custom(u64),
}

/// Raw caller-owned projection revision marker, with derived Default zero.
///
/// It neither allocates/increments revisions nor proves freshness or installs updates.
/// The source owner supplies revision meaning and rebuilds disposable projections.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ProjectionRevision(
    /// Raw revision value, without freshness or generation validation.
    pub u64,
);

/// Read-only disposable projection owned as exact revision plus private item storage.
///
/// Construction validates neither IDs nor geometry. Document/session owners supply stable
/// unique item identity and rebuild on revision changes; this value is no live observer
/// or mutable domain-object interface.
#[derive(Debug, Clone)]
pub struct CanvasProjection {
    revision: ProjectionRevision,
    items:    Vec<ProjectedCanvasItem>,
}

/// Chosen region identity/priority plus its containing item's z order, without mutation authority.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasHit {
    /// Returned region ID, which can differ from its containing item ID.
    pub id:       CanvasEntityId,
    /// Winning region's hit category.
    pub priority: HitPriority,
    /// Winning region's containing-item z order.
    pub z_order:  i32,
}

/// Raw buffered hit/viewport/rubber-band data for external owner interpretation.
///
/// These values grant no domain mutation or permission and trigger no automatic UI effect.
#[derive(Debug, Clone, PartialEq)]
pub enum CanvasIntent {
    /// A supplied hit result; hit-test methods do not enqueue it automatically.
    Hit(CanvasHit),
    /// A caller-reported empty-canvas world point, without an emptiness proof.
    EmptyClick(WorldPoint),
    /// A caller-reported context-menu world point, without input admission.
    EmptyContextMenu(WorldPoint),
    /// A raw intermediate world rectangle.
    RubberBandChanged(WorldRect),
    /// A raw final world rectangle; domain selection effects remain external.
    RubberBandCommitted(WorldRect),
    /// A raw transform notification; equal values are not automatically coalesced.
    ViewportChanged(CanvasTransform),
}

impl WorldPoint {
    /// Copies both raw components without validation or normalization.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

impl WorldRect {
    /// Copies the raw origin/extents without validation or normalization.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { x, y, width, height }
    }

    /// Tests inclusive comparisons against the origin and origin-plus-extents on both axes.
    ///
    /// No separate emptiness, sign or finiteness check runs.
    pub fn contains(&self, p: WorldPoint) -> bool {
        p.x >= self.x && p.x <= self.x + self.width && p.y >= self.y && p.y <= self.y + self.height
    }

    /// Tests four strict opposing-edge comparisons, without rejecting empty or negative extents.
    ///
    /// Equality between opposing edges fails those comparisons. This is a raw predicate,
    /// not rectangle validation or a guarantee of positive overlap for unchecked inputs.
    pub fn intersects(&self, other: &WorldRect) -> bool {
        self.x < other.x + other.width && self.x + self.width > other.x && self.y < other.y + other.height && self.y + self.height > other.y
    }

    /// Combines minimum origins and maximum origin-plus-extents using ordinary floating-point operations.
    ///
    /// It does not first normalize or validate either input rectangle.
    pub fn union(&self, other: &WorldRect) -> WorldRect {
        let min_x = self.x.min(other.x);
        let min_y = self.y.min(other.y);
        let max_x = (self.x + self.width).max(other.x + other.width);
        let max_y = (self.y + self.height).max(other.y + other.height);

        WorldRect::new(min_x, min_y, max_x - min_x, max_y - min_y)
    }

    /// Adds half the raw extents to the origin without validation.
    pub fn center(&self) -> WorldPoint {
        WorldPoint::new(self.x + self.width * 0.5, self.y + self.height * 0.5)
    }
}

impl CanvasTransform {
    /// Constructs offsets zero and zoom one.
    pub const fn identity() -> Self {
        Self {
            offset_x: 0.0,
            offset_y: 0.0,
            zoom:     1.0,
        }
    }

    /// Subtracts world offsets, multiplies by raw uniform zoom and narrows each result to `f32`.
    ///
    /// The returned coordinates are viewport-local, not native/global screen coordinates.
    /// No range, precision or finiteness validation is added.
    pub fn world_to_screen(&self, point: WorldPoint) -> (f32, f32) {
        (((point.x - self.offset_x) * self.zoom) as f32, ((point.y - self.offset_y) * self.zoom) as f32)
    }

    /// Divides incoming local `f32` coordinates by raw zoom and adds world offsets.
    ///
    /// Zero/non-finite zoom is not rejected; callers must supply a usable transform.
    pub fn screen_to_world(&self, screen_x: f32, screen_y: f32) -> WorldPoint {
        WorldPoint::new(screen_x as f64 / self.zoom + self.offset_x, screen_y as f64 / self.zoom + self.offset_y)
    }
}

impl Default for CanvasTransform {
    /// Returns [`Self::identity`].
    fn default() -> Self {
        Self::identity()
    }
}

impl Default for CanvasViewportState {
    /// Constructs a viewport with the identity transform.
    fn default() -> Self {
        Self {
            transform: CanvasTransform::identity(),
        }
    }
}

impl Default for CanvasGrid {
    /// Enables a base-20 grid with five subdivisions and snapping disabled.
    ///
    /// Major/minor colors are linear white with alpha 0.16/0.06 respectively.
    fn default() -> Self {
        Self {
            enabled:      true,
            base_spacing: 20.0,
            subdivisions: 5,
            snap_enabled: false,
            color_major:  Color::from_linear(1.0, 1.0, 1.0, 0.16),
            color_minor:  Color::from_linear(1.0, 1.0, 1.0, 0.06),
        }
    }
}

impl InfiniteCanvas {
    /// Constructs zoom limits 0.1..10, default grid, Dots background and size `(1.0, 1.0)`.
    ///
    /// The intent buffer is empty; the caller retains ownership of its viewport state.
    pub fn new() -> Self {
        Self {
            min_zoom:      DEFAULT_MIN_ZOOM,
            max_zoom:      DEFAULT_MAX_ZOOM,
            grid:          CanvasGrid::default(),
            background:    CanvasBackground::Dots,
            viewport_size: (1.0, 1.0),
            intents:       Vec::new(),
        }
    }

    /// Replaces grid configuration without mutating a viewport or emitting an intent.
    pub fn with_grid(mut self, grid: CanvasGrid) -> Self {
        self.grid = grid;
        self
    }

    /// Replaces background style without painting or emitting an intent.
    pub fn with_background(mut self, background: CanvasBackground) -> Self {
        self.background = background;
        self
    }

    /// Asserts the ordered positive zoom policy, then stores it for later clamping.
    ///
    /// The checks are `min_zoom > 0.0` followed by `max_zoom >= min_zoom`, without a separate
    /// finiteness check. No previously supplied transform is changed.
    ///
    /// # Panics
    /// Panics when either comparison fails.
    pub fn with_zoom_range(mut self, min_zoom: f64, max_zoom: f64) -> Self {
        assert!(min_zoom > 0.0, "min_zoom must be positive");
        assert!(max_zoom >= min_zoom, "max_zoom must be >= min_zoom");

        self.min_zoom = min_zoom;
        self.max_zoom = max_zoom;
        self
    }

    /// Stores each viewport dimension after applying `max(1.0)`.
    ///
    /// Does not alter a viewport transform, emit an intent or query native window geometry.
    pub fn with_viewport_size(mut self, width: f64, height: f64) -> Self {
        self.viewport_size = (width.max(1.0), height.max(1.0));
        self
    }

    /// Borrows the stored raw grid configuration.
    pub fn grid(&self) -> &CanvasGrid {
        &self.grid
    }

    /// Copies the stored background-style choice.
    pub fn background(&self) -> CanvasBackground {
        self.background
    }

    /// Sets the supplied viewport offsets to a raw world point and appends ViewportChanged.
    ///
    /// An unchanged point still emits; no domain state is changed.
    pub fn pan_to(&mut self, viewport: &mut CanvasViewportState, point: WorldPoint) {
        viewport.transform.offset_x = point.x;
        viewport.transform.offset_y = point.y;
        self.emit_viewport_changed(viewport.transform);
    }

    /// Subtracts local screen deltas divided by `viewport.transform.zoom.max(f64::EPSILON)`.
    ///
    /// Updates the supplied offsets and appends ViewportChanged even for unchanged results.
    /// No extra finite-value or domain validation runs.
    pub fn pan_by_screen_delta(&mut self, viewport: &mut CanvasViewportState, delta_x: f32, delta_y: f32) {
        let zoom = viewport.transform.zoom.max(f64::EPSILON);
        viewport.transform.offset_x -= delta_x as f64 / zoom;
        viewport.transform.offset_y -= delta_y as f64 / zoom;
        self.emit_viewport_changed(viewport.transform);
    }

    /// Clamps requested zoom to the configured interval and appends ViewportChanged.
    ///
    /// It does not preserve a cursor/center location by itself or reject values through an
    /// additional validation layer; ordinary floating-point clamp behavior applies.
    pub fn zoom_to(&mut self, viewport: &mut CanvasViewportState, zoom: f64) {
        viewport.transform.zoom = self.clamp_zoom(zoom);
        self.emit_viewport_changed(viewport.transform);
    }

    /// Reads the old transform's world point, clamps new zoom, then adjusts offsets around that local point.
    ///
    /// For usable caller geometry this keeps the local point fixed. Raw invalid transforms
    /// are not refused. Appends one ViewportChanged after the explicit viewport update.
    pub fn zoom_around_screen_point(&mut self, viewport: &mut CanvasViewportState, zoom: f64, screen_x: f32, screen_y: f32) {
        // Resolve the anchor using the old transform before applying the new clamped zoom.
        let fixed_world = viewport.transform.screen_to_world(screen_x, screen_y);
        let zoom = self.clamp_zoom(zoom);

        viewport.transform.zoom = zoom;
        viewport.transform.offset_x = fixed_world.x - screen_x as f64 / zoom;
        viewport.transform.offset_y = fixed_world.y - screen_y as f64 / zoom;
        self.emit_viewport_changed(viewport.transform);
    }

    /// Fits all projected item bounds into the stored viewport size and emits one change.
    ///
    /// Returns `false` without viewport mutation/emission when there are no item bounds.
    /// Otherwise each available dimension is `max(viewport - 2 * 32, 1)`, a positive extent
    /// uses its axis ratio and a nonpositive extent uses max zoom. The smaller fit is clamped,
    /// then offsets center the bounds. Returns `true` after emitting, without selecting entities
    /// or using native/global coordinates. Geometry is not validated here.
    pub fn zoom_to_fit(&mut self, viewport: &mut CanvasViewportState, projection: &CanvasProjection) -> bool {
        let Some(bounds) = projection.world_bounds() else {
            return false;
        };

        let available_width = (self.viewport_size.0 - DEFAULT_ZOOM_TO_FIT_PADDING * 2.0).max(1.0);
        let available_height = (self.viewport_size.1 - DEFAULT_ZOOM_TO_FIT_PADDING * 2.0).max(1.0);
        let fit_width = if bounds.width > 0.0 { available_width / bounds.width } else { self.max_zoom };
        let fit_height = if bounds.height > 0.0 { available_height / bounds.height } else { self.max_zoom };
        let zoom = self.clamp_zoom(fit_width.min(fit_height));
        let center = bounds.center();

        viewport.transform.zoom = zoom;
        viewport.transform.offset_x = center.x - self.viewport_size.0 * 0.5 / zoom;
        viewport.transform.offset_y = center.y - self.viewport_size.1 * 0.5 / zoom;
        self.emit_viewport_changed(viewport.transform);

        true
    }

    /// Writes exact identity and appends ViewportChanged even when already at identity.
    ///
    /// Identity zoom one is used even if it lies outside a custom configured zoom interval.
    pub fn reset_view(&mut self, viewport: &mut CanvasViewportState) {
        viewport.transform = CanvasTransform::identity();
        self.emit_viewport_changed(viewport.transform);
    }

    /// Delegates world-to-local conversion to the supplied viewport transform.
    pub fn world_to_screen(&self, viewport: &CanvasViewportState, point: WorldPoint) -> (f32, f32) {
        viewport.transform.world_to_screen(point)
    }

    /// Delegates local-to-world conversion to the supplied viewport transform.
    pub fn screen_to_world(&self, viewport: &CanvasViewportState, screen_x: f32, screen_y: f32) -> WorldPoint {
        viewport.transform.screen_to_world(screen_x, screen_y)
    }

    /// Converts half the stored viewport size, narrowed to `f32`, through the supplied transform.
    pub fn viewport_center(&self, viewport: &CanvasViewportState) -> WorldPoint {
        viewport
            .transform
            .screen_to_world((self.viewport_size.0 * 0.5) as f32, (self.viewport_size.1 * 0.5) as f32)
    }

    /// Delegates the already-world-space point directly to the supplied projection.
    ///
    /// The viewport argument is unused. It returns a hit without appending CanvasIntent::Hit
    /// or performing domain mutation.
    pub fn hit_test(&self, _viewport: &CanvasViewportState, projection: &CanvasProjection, world_point: WorldPoint) -> Option<CanvasHit> {
        projection.hit_test(world_point)
    }

    /// Appends a caller-reported empty-click world point, without checking emptiness or applying effects.
    pub fn emit_empty_click(&mut self, point: WorldPoint) {
        self.intents.push(CanvasIntent::EmptyClick(point));
    }

    /// Appends a caller-reported empty-context-menu world point without input admission or effects.
    pub fn emit_empty_context_menu(&mut self, point: WorldPoint) {
        self.intents.push(CanvasIntent::EmptyContextMenu(point));
    }

    /// Appends the raw world-space rubber-band update in call order.
    pub fn emit_rubber_band_changed(&mut self, rect: WorldRect) {
        self.intents.push(CanvasIntent::RubberBandChanged(rect));
    }

    /// Appends the raw final rubber-band rectangle; the owner decides selection/domain effects.
    pub fn emit_rubber_band_committed(&mut self, rect: WorldRect) {
        self.intents.push(CanvasIntent::RubberBandCommitted(rect));
    }

    /// Moves out the whole intent Vec and leaves a new empty buffer.
    ///
    /// No callbacks, wakeup, bounded queue, deduplication/coalescing, acknowledgement or model
    /// commit occurs; the external owner interprets the returned data.
    pub fn take_intents(&mut self) -> Vec<CanvasIntent> {
        std::mem::take(&mut self.intents)
    }

    /// Computes world grid spacing using two ordered grow-then-shrink loops.
    ///
    /// Starts at `max(base_spacing, 1)`, multiplies by `max(subdivisions, 2)` until local pixel
    /// spacing reaches 8, then divides until it is at most 80. The loops are not repeated
    /// jointly; coarse factors can leave the final spacing below 8. No input validation or
    /// iteration bound is imposed. Callers must provide usable finite positive scales;
    /// there is no universal finite-result or termination guarantee.
    pub fn adaptive_grid_spacing(&self, zoom: f64) -> f64 {
        let mut spacing = self.grid.base_spacing.max(1.0);
        let screen_min = 8.0;
        let screen_max = 80.0;

        // Grow first, then shrink; the two stages are not repeated to converge jointly.
        while spacing * zoom < screen_min {
            spacing *= self.grid.subdivisions.max(2) as f64;
        }

        while spacing * zoom > screen_max {
            spacing /= self.grid.subdivisions.max(2) as f64;
        }

        spacing
    }

    fn emit_viewport_changed(&mut self, transform: CanvasTransform) {
        self.intents.push(CanvasIntent::ViewportChanged(transform));
    }

    fn clamp_zoom(&self, zoom: f64) -> f64 {
        zoom.clamp(self.min_zoom, self.max_zoom)
    }
}

impl Default for InfiniteCanvas {
    /// Returns the same default configuration and empty intent buffer as [`Self::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl CanvasProjection {
    /// Consumes the exact supplied revision and item Vec without validation, deduplication or sorting.
    pub fn new(revision: ProjectionRevision, items: Vec<ProjectedCanvasItem>) -> Self {
        Self { revision, items }
    }

    /// Copies the stored raw revision marker without a freshness check.
    pub fn revision(&self) -> ProjectionRevision {
        self.revision
    }

    /// Borrows items in their original projection order.
    pub fn iter(&self) -> impl Iterator<Item = &ProjectedCanvasItem> {
        self.items.iter()
    }

    /// Allocates borrowed references sorted by ascending item z order, then original index.
    ///
    /// Equal-z items retain original order; the stored projection is not reordered.
    pub fn in_draw_order(&self) -> Vec<&ProjectedCanvasItem> {
        // Sort borrowed references, preserving the stored projection order.
        let mut indexed: Vec<(usize, &ProjectedCanvasItem)> = self.items.iter().enumerate().collect();
        indexed.sort_by_key(|(index, item)| (item.z_order, *index));
        indexed.into_iter().map(|(_, item)| item).collect()
    }

    /// Allocates item references whose raw bounds pass strict rectangle intersection, in original order.
    ///
    /// This queries item bounds, not hit regions or actual paint visibility.
    pub fn in_region(&self, region: &WorldRect) -> Vec<&ProjectedCanvasItem> {
        self.items.iter().filter(|item| item.bounds.intersects(region)).collect()
    }

    /// Scans all items and regions for the highest-priority hit, without a bounds coarse cull.
    ///
    /// Ties prefer higher item z order, then the later item index. Regions tied on all three
    /// keys retain the first encountered hit. The returned ID comes from the region, not
    /// necessarily the item. Path tests allocate flattened points and may log backend failure.
    /// No item/domain mutation or automatic hit intent is produced.
    pub fn hit_test(&self, point: WorldPoint) -> Option<CanvasHit> {
        let mut best: Option<(HitPriority, i32, usize, CanvasEntityId)> = None;

        // Every region participates; there is no item-bounds coarse cull.
        for (index, item) in self.items.iter().enumerate() {
            for region in &item.hit_regions {
                let Some((id, priority)) = region.hit(point) else {
                    continue;
                };

                let candidate = (priority, item.z_order, index, id);
                if best.as_ref().is_none_or(|current| hit_candidate_beats(candidate, *current)) {
                    best = Some(candidate);
                }
            }
        }

        best.map(|(priority, z_order, _, id)| CanvasHit { id, priority, z_order })
    }

    /// Unions every item bound, returning `None` only when there are no items.
    ///
    /// No paint-style/visibility filtering or geometry validation is performed.
    pub fn world_bounds(&self) -> Option<WorldRect> {
        self.items.iter().map(|item| item.bounds).reduce(|bounds, next| bounds.union(&next))
    }
}

impl CanvasHitRegion {
    fn hit(&self, point: WorldPoint) -> Option<(CanvasEntityId, HitPriority)> {
        match self {
            CanvasHitRegion::Rect { id, rect, priority } => rect.contains(point).then_some((*id, *priority)),
            CanvasHitRegion::Circle { id, center, radius, priority } => {
                let dx = point.x - center.x;
                let dy = point.y - center.y;
                (dx * dx + dy * dy <= radius * radius).then_some((*id, *priority))
            }
            CanvasHitRegion::Path { id, path, tolerance, priority } => path_hit_test(path, point, *tolerance).then_some((*id, *priority)),
        }
    }
}

// Exact ties retain the existing region; only priority, item z and item index decide.
fn hit_candidate_beats(candidate: (HitPriority, i32, usize, CanvasEntityId), current: (HitPriority, i32, usize, CanvasEntityId)) -> bool {
    candidate.0 > current.0 || (candidate.0 == current.0 && (candidate.1 > current.1 || (candidate.1 == current.1 && candidate.2 > current.2)))
}

fn path_hit_test(path: &Path, point: WorldPoint, tolerance: f64) -> bool {
    // Flatten once; consecutive windows preserve the backend's cross-subpath point sequence.
    let points = path.flatten();
    if points.len() < 2 {
        return false;
    }

    points.windows(2).any(|segment| {
        let a = WorldPoint::new(segment[0][0] as f64, segment[0][1] as f64);
        let b = WorldPoint::new(segment[1][0] as f64, segment[1][1] as f64);
        point_to_segment_distance(point, a, b) <= tolerance
    })
}

fn point_to_segment_distance(point: WorldPoint, a: WorldPoint, b: WorldPoint) -> f64 {
    let ab_x = b.x - a.x;
    let ab_y = b.y - a.y;
    let ap_x = point.x - a.x;
    let ap_y = point.y - a.y;
    let len_sq = ab_x * ab_x + ab_y * ab_y;

    // A degenerate segment is measured from its single endpoint.
    if len_sq == 0.0 {
        return ((point.x - a.x).powi(2) + (point.y - a.y).powi(2)).sqrt();
    }

    let t = ((ap_x * ab_x + ap_y * ab_y) / len_sq).clamp(0.0, 1.0);
    let nearest = WorldPoint::new(a.x + ab_x * t, a.y + ab_y * t);
    ((point.x - nearest.x).powi(2) + (point.y - nearest.y).powi(2)).sqrt()
}
