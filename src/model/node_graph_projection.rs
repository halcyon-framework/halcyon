//! Disposable node-graph geometry, Canvas contributions and spatial intent translation.
//!
//! HAL286, HAL288 and HAL292 describe nodes, wires and frames. This module reads
//! [`NodeGraphDocument`], external catalogs and caller-supplied preview inputs
//! into [`NodeGraphProjection`], preserving document and session ownership.
//!
//! Projection builds do not validate or mutate the graph, observe future changes,
//! schedule a frame, execute domain work or submit rendering. Canvas/spatial
//! bridges retain their own coordinate, identity and routing contracts.

use std::collections::{HashMap, HashSet};

use crate::{
    core::{
        math::{Point, RectF},
        paint::Color,
    },
    engines::route_geometry::{RouteDirection, RouteEndpoint, RouteParams, route_right_angle},
    model::{
        canvas::{
            CanvasEntityId, CanvasHit, CanvasHitRegion, CanvasIntent, CanvasPaintDescriptor, CanvasProjection, CanvasViewportState, HitPriority,
            ProjectedCanvasItem, ProjectionRevision, WorldPoint, WorldRect,
        },
        node_graph::{GraphConnection, GraphFrame, NodeGraphDocument, NodeType, NodeTypeCatalog, PortDefinition, PortDirection, PortTypeRegistry},
        spatial::{
            CanvasSpatialBridge, SpatialAdapter, SpatialAxisOrientation, SpatialHitPriority, SpatialIntent, SpatialItemId, SpatialProjection,
            SpatialProjectionError, SpatialRoutePlan, SpatialViewportState, SpatialVisualPolicy,
        },
    },
    renderer::path::Path,
};

const DEFAULT_NODE_WIDTH: f64 = 180.0;
const DEFAULT_TITLE_BAR_HEIGHT: f64 = 32.0;
const DEFAULT_PORT_ROW_HEIGHT: f64 = 24.0;
const DEFAULT_BODY_HEIGHT: f64 = 0.0;
const DEFAULT_PORT_RADIUS: f64 = 5.0;
const DEFAULT_PORT_HIT_RADIUS: f64 = 10.0;
const DEFAULT_WIRE_HIT_TOLERANCE: f64 = 5.0;
const FRAME_Z_ORDER: i32 = 0;
const WIRE_Z_ORDER: i32 = 50;
const EMPHASIZED_WIRE_Z_ORDER: i32 = 90;
const NODE_Z_ORDER: i32 = 100;
const PORT_Z_ORDER: i32 = 110;

/// Disposable derived nodes, wires, frames and a private Canvas projection.
///
/// Builds read graph/catalog authority and explicit preview inputs without
/// mutating them. Nodes, wires and frames are sorted by ID after their respective
/// construction stages; nodes assigned to collapsed frames and their incident
/// wires are omitted. Immutable queries do not refresh this snapshot.
///
/// The stored revision combines only document revision, catalog revision and a
/// caller salt with saturating arithmetic. It is not a unique fingerprint of all
/// geometry, configuration or registry inputs.
#[derive(Debug, Clone)]
pub struct NodeGraphProjection {
    revision: ProjectionRevision,
    nodes:    Vec<NodeProjection>,
    wires:    Vec<WireProjection>,
    frames:   Vec<FrameProjection>,
    canvas:   CanvasProjection,
}

/// Stateless session marker for node-graph spatial projection.
///
/// The adapter ignores this marker; editor state and input capture remain external.
#[derive(Debug, Clone, Copy, Default)]
pub struct NodeGraphProjectionSession;

/// Stateless adapter from a read-only graph projection to spatial data and Canvas intents.
///
/// Translation produces intent values only. It does not own selection, mutate the
/// document, acquire input authority or execute application work.
#[derive(Debug, Clone, Copy, Default)]
pub struct NodeGraphSpatialAdapter;

/// Node snapshot with catalog ports and a size cached at construction.
///
/// Position includes the caller's additive offset; collapse hides body height but
/// retains port rows. Changing public fields on a clone neither updates the
/// private size cache nor changes the graph.
#[derive(Debug, Clone)]
pub struct NodeProjection {
    /// Source graph node ID.
    pub id:          u64,
    /// Catalog type ID.
    pub type_id:     u64,
    /// Graph position plus the supplied additive node offset.
    pub position:    WorldPoint,
    /// Title copied from the graph.
    pub title:       String,
    /// Default color copied from the catalog type.
    pub color:       Color,
    /// Collapsed flag copied from the graph.
    pub collapsed:   bool,
    /// Caller-requested appearance, or `NodeVisualState::Default`.
    pub state:       NodeVisualState,
    /// Input-list projections in catalog order, placed on the left.
    pub inputs:      Vec<PortProjection>,
    /// Output-list projections in catalog order, placed on the right.
    pub outputs:     Vec<PortProjection>,
    /// Configured body height, or zero when collapsed.
    pub body_height: f64,
    cached_size:     (f64, f64),
}

/// Requested node appearance; these values do not compute execution state or animation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NodeVisualState {
    /// Ordinary appearance and the derived default.
    #[default]
    Default,
    /// Requested hover appearance.
    Hovered,
    /// Requested selection appearance.
    Selected,
    /// Requested error appearance.
    Error,
    /// Requested running appearance, without graph execution.
    Running,
    /// Requested completed appearance.
    Completed,
}

/// Catalog port snapshot with current projected position and incident-edge count.
#[derive(Debug, Clone)]
pub struct PortProjection {
    /// Source graph node ID.
    pub node_id:          u64,
    /// Cloned catalog definition; layout does not rewrite its declared direction.
    pub definition:       PortDefinition,
    /// Count of document edges incident to either side of this node/port ID, narrowed to `u32`.
    pub connection_count: u32,
    /// Row center on the side selected by its input/output catalog list.
    pub world_pos:        WorldPoint,
    /// Registry color, or transparent when the type is absent.
    pub color:            Color,
}

/// Visible edge snapshot with resolved endpoint positions and a generated path.
#[derive(Debug, Clone)]
pub struct WireProjection {
    /// Source graph connection ID.
    pub id:        u64,
    /// Source node ID.
    pub from_node: u64,
    /// Source port ID.
    pub from_port: u32,
    /// Target node ID.
    pub to_node:   u64,
    /// Target port ID.
    pub to_port:   u32,
    /// Optional display color; this builder stores `Some` of the output port's registry color.
    pub color:     Option<Color>,
    /// Configured path style.
    pub style:     WireStyle,
    /// Caller-requested appearance, or `WireVisualState::Default`.
    pub state:     WireVisualState,
    /// Resolved output-port position.
    pub from_pos:  WorldPoint,
    /// Resolved input-port position.
    pub to_pos:    WorldPoint,
    /// Generated `f32` path; no obstacle avoidance or graph mutation is performed.
    pub path:      Path,
}

/// Path style used by [`wire_path`]; spatial route plans are a separate derived contribution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WireStyle {
    /// Cubic curve style and the derived default; backward edges use two cubics.
    #[default]
    Bezier,
    /// One straight segment.
    Straight,
    /// Three orthogonal segments through the midpoint x coordinate.
    RightAngle,
}

/// Requested wire appearance, also selecting the current Canvas z band.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WireVisualState {
    /// Ordinary appearance at z50 and the derived default.
    #[default]
    Default,
    /// Hover emphasis at z90.
    Hovered,
    /// Selection emphasis at z90.
    Selected,
    /// Critical emphasis at z90, without computed execution status.
    Critical,
    /// Preview appearance in the ordinary z50 band.
    Preview,
    /// Dimmed appearance in the ordinary z50 band.
    Dimmed,
}

/// Frame snapshot with geometry and recomputed node membership.
///
/// Bounds retain their full size when collapsed. Membership is assigned from
/// inclusive node-center containment on each build; the smallest-area containing
/// frame wins, with equal-area ties following the pre-sort frame traversal.
/// There is no nesting or drag-time membership freeze in this builder.
#[derive(Debug, Clone)]
pub struct FrameProjection {
    /// Source graph frame ID.
    pub id:              u64,
    /// Title copied from the graph.
    pub title:           String,
    /// Optional description copied from the graph.
    pub description:     Option<String>,
    /// Graph RGB bytes converted to an opaque sRGB color.
    pub color:           Color,
    /// Graph position plus the supplied additive frame offset.
    pub position:        WorldPoint,
    /// Graph size or the supplied absolute size override.
    pub size:            (f64, f64),
    /// Collapsed flag copied from the graph; it does not shrink bounds.
    pub collapsed:       bool,
    /// Sorted node IDs assigned exclusively to this frame by the current geometric membership pass.
    pub contained_nodes: Vec<u64>,
    /// Caller-requested appearance, or `FrameVisualState::Default`.
    pub state:           FrameVisualState,
}

/// Requested frame appearance; it does not itself resize or select a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FrameVisualState {
    /// Ordinary appearance and the derived default.
    #[default]
    Default,
    /// Requested hover appearance.
    Hovered,
    /// Requested selection appearance.
    Selected,
    /// Requested resize appearance, without geometry mutation.
    Resizing,
}

/// Raw projection dimensions and hit tolerances, without finite or positive-value validation.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeGraphProjectionGeometry {
    /// Cached node width; default `180`.
    pub node_width:         f64,
    /// Title height preceding port rows; default `32`.
    pub title_bar_height:   f64,
    /// Vertical port-row step; default `24`.
    pub port_row_height:    f64,
    /// Additional uncollapsed body height; default `0`.
    pub body_height:        f64,
    /// Visual-radius hint, default `5`; this builder does not use it for hit circles.
    pub port_radius:        f64,
    /// Radius of separate port hit circles; default `10`.
    pub port_hit_radius:    f64,
    /// Path-hit tolerance and endpoint-bounds expansion; default `5`.
    pub wire_hit_tolerance: f64,
}

impl Default for NodeGraphProjectionGeometry {
    /// Creates width/title/row/body defaults `180`/`32`/`24`/`0`, port radii `5`/`10` and wire tolerance `5`.
    fn default() -> Self {
        Self {
            node_width:         DEFAULT_NODE_WIDTH,
            title_bar_height:   DEFAULT_TITLE_BAR_HEIGHT,
            port_row_height:    DEFAULT_PORT_ROW_HEIGHT,
            body_height:        DEFAULT_BODY_HEIGHT,
            port_radius:        DEFAULT_PORT_RADIUS,
            port_hit_radius:    DEFAULT_PORT_HIT_RADIUS,
            wire_hit_tolerance: DEFAULT_WIRE_HIT_TOLERANCE,
        }
    }
}

/// Raw geometry, path style and presentation hints for an explicit projection build.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeGraphProjectionConfig {
    /// Unvalidated dimensions and hit tolerances.
    pub geometry:        NodeGraphProjectionGeometry,
    /// Style used to generate visible wire paths.
    pub wire_style:      WireStyle,
    /// Presentation hint; this builder adds no arrowhead geometry.
    pub show_arrowheads: bool,
}

impl Default for NodeGraphProjectionConfig {
    /// Creates default geometry, `WireStyle::Bezier` and `show_arrowheads = false`.
    fn default() -> Self {
        Self {
            geometry:        NodeGraphProjectionGeometry::default(),
            wire_style:      WireStyle::Bezier,
            show_arrowheads: false,
        }
    }
}

/// Owner-supplied preview offsets, appearance requests and revision salt.
///
/// Derived `Default` supplies zero salt and six empty maps. Missing IDs are
/// ignored by the relevant build loops. These inputs are snapshot values,
/// without editor authority, observation or document mutation.
#[derive(Debug, Clone, Default)]
pub struct NodeGraphProjectionState {
    /// Caller salt added saturatingly to the projection revision; it is not a complete input fingerprint.
    pub revision_salt:        u64,
    /// Additive `(x, y)` offsets keyed by node ID.
    pub node_offsets:         HashMap<u64, (f64, f64)>,
    /// Additive `(x, y)` offsets keyed by frame ID.
    pub frame_offsets:        HashMap<u64, (f64, f64)>,
    /// Absolute `(width, height)` overrides keyed by frame ID.
    pub frame_size_overrides: HashMap<u64, (f64, f64)>,
    /// Requested appearances keyed by node ID.
    pub node_states:          HashMap<u64, NodeVisualState>,
    /// Requested appearances keyed by connection ID.
    pub wire_states:          HashMap<u64, WireVisualState>,
    /// Requested appearances keyed by frame ID.
    pub frame_states:         HashMap<u64, FrameVisualState>,
}

/// Owned projection diagnostics, without `Display` or standard error trait implementations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeGraphProjectionError {
    /// A graph node's type is absent from the supplied catalog.
    UnknownNodeType {
        /// Affected node ID.
        node_id: u64,
        /// Unresolved catalog type ID.
        type_id: u64,
    },
    /// Diagnostic vocabulary for an absent connection node.
    ///
    /// Current construction helpers report `UnknownPort` for unresolved visible endpoints.
    MissingConnectionNode {
        /// Affected connection ID.
        connection_id: u64,
        /// Missing endpoint node ID.
        node_id:       u64,
    },
    /// A visible endpoint cannot be found under its required node/port/direction key.
    UnknownPort {
        /// Affected connection ID.
        connection_id: u64,
        /// Endpoint node ID.
        node_id:       u64,
        /// Unresolved port ID.
        port_id:       u32,
        /// Required endpoint direction used for lookup.
        direction:     PortDirection,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PortKey {
    node_id:   u64,
    port_id:   u32,
    direction: PortDirection,
}

impl NodeGraphProjection {
    /// Builds a disposable snapshot using default geometry/configuration and empty preview state.
    ///
    /// This delegates to [`Self::build`] without validating or mutating the document.
    pub fn from_document(document: &NodeGraphDocument, catalog: &NodeTypeCatalog, registry: &PortTypeRegistry) -> Result<Self, NodeGraphProjectionError> {
        Self::build(document, catalog, registry, &NodeGraphProjectionConfig::default(), &NodeGraphProjectionState::default())
    }

    /// Derives nodes, current frame membership, visible wires and Canvas items from explicit inputs.
    ///
    /// Node construction reports the first unknown catalog type encountered. Frame
    /// membership then hides nodes assigned to collapsed frames; their ports and
    /// incident wires are omitted. Visible endpoint lookup can return
    /// [`NodeGraphProjectionError::UnknownPort`]. This is not a full graph-validation pass.
    ///
    /// The revision is `document_revision * 31 + catalog_revision + revision_salt`,
    /// with saturating operations. Configuration, geometry, registry and map contents
    /// are not independently fingerprinted; callers own salt and rebuild discipline.
    /// No observer, frame scheduling or source mutation is installed.
    pub fn build(
        document: &NodeGraphDocument,
        catalog: &NodeTypeCatalog,
        registry: &PortTypeRegistry,
        config: &NodeGraphProjectionConfig,
        state: &NodeGraphProjectionState,
    ) -> Result<Self, NodeGraphProjectionError> {
        let revision = ProjectionRevision(
            document
                .revision()
                .0
                .saturating_mul(31)
                .saturating_add(catalog.revision().0)
                .saturating_add(state.revision_salt),
        );

        let mut nodes = build_node_projections(document, catalog, registry, config, state)?;
        nodes.sort_by_key(|node| node.id);

        // Build current frame geometry and membership before hiding any nodes.
        let mut frames = build_frame_projections(document, &nodes, state);
        frames.sort_by_key(|frame| frame.id);

        // Only assigned members of collapsed frames disappear.
        let hidden_nodes = collapsed_frame_nodes(&frames);
        let nodes: Vec<NodeProjection> = nodes.into_iter().filter(|node| !hidden_nodes.contains(&node.id)).collect();

        // Resolve wires only through the remaining visible port snapshots.
        let port_lookup = build_port_lookup(&nodes);
        let mut wires = build_wire_projections(document, &port_lookup, &hidden_nodes, registry, config, state)?;
        wires.sort_by_key(|wire| wire.id);

        let mut items = Vec::new();
        append_frame_items(&mut items, &frames);
        append_wire_items(&mut items, &wires, &config.geometry);
        append_node_items(&mut items, &nodes, &config.geometry);

        let canvas = CanvasProjection::new(revision, items);

        Ok(Self {
            revision,
            nodes,
            wires,
            frames,
            canvas,
        })
    }

    /// Copies the stored saturating revision marker, without proving complete input freshness.
    pub fn revision(&self) -> ProjectionRevision {
        self.revision
    }

    /// Borrows visible nodes sorted by source node ID.
    pub fn nodes(&self) -> &[NodeProjection] {
        &self.nodes
    }

    /// Borrows visible ports in node-ID order, visiting each node's input list before its output list.
    pub fn ports(&self) -> impl Iterator<Item = &PortProjection> {
        self.nodes.iter().flat_map(|node| node.inputs.iter().chain(node.outputs.iter()))
    }

    /// Borrows visible wires sorted by connection ID.
    pub fn wires(&self) -> &[WireProjection] {
        &self.wires
    }

    /// Borrows frames sorted by frame ID, including collapsed frames.
    pub fn frames(&self) -> &[FrameProjection] {
        &self.frames
    }

    /// Borrows the stored Canvas contribution, without submitting paint or input effects.
    ///
    /// Frames use z0 and a full-bounds rectangular hit region, including the interior.
    /// Ordinary wires use z50, emphasized wires z90, nodes z100 and ports z110.
    /// Wire hits retain paths and configured tolerance; their bounds use only the
    /// endpoint AABB plus tolerance and need not enclose a backward curve. Node hits
    /// use rectangles and separate port hits use circles.
    pub fn canvas(&self) -> &CanvasProjection {
        &self.canvas
    }

    /// Builds a [`CanvasSpatialBridge`] from the supplied viewport, allocated rectangle and visual policy.
    ///
    /// Rect-aware origin/center conversion remains with the bridge helper.
    /// Construction errors propagate without changing this projection or editor state.
    pub fn spatial_bridge(
        &self,
        viewport: CanvasViewportState,
        viewport_rect: RectF,
        visual_policy: SpatialVisualPolicy,
    ) -> Result<CanvasSpatialBridge, SpatialProjectionError> {
        CanvasSpatialBridge::from_canvas_projection(&self.canvas, viewport, viewport_rect, visual_policy)
    }

    /// Projects Canvas data with optional viewport/orientation and the supplied visual policy.
    ///
    /// Retains the projected records while supplying graph-specific route plans for
    /// nonbackward `RightAngle` wires. Bezier, Straight and backward RightAngle wires
    /// retain their Canvas path/items without an added route plan here. Errors from
    /// projection and reconstruction propagate; no graph or session mutation occurs.
    pub fn spatial_projection(
        &self,
        viewport: Option<SpatialViewportState>,
        axis_orientation: Option<SpatialAxisOrientation>,
        visual_policy: SpatialVisualPolicy,
    ) -> Result<SpatialProjection, SpatialProjectionError> {
        let (projection, canvas_entities) = CanvasSpatialBridge::project_canvas(&self.canvas, viewport, axis_orientation, visual_policy)?;

        SpatialProjection::from_parts(
            projection.revision(),
            projection.viewport(),
            projection.axis_orientation(),
            projection.coordinate_mode(),
            projection.items().to_vec(),
            projection.hit_regions().to_vec(),
            node_graph_spatial_routes(&self.wires, &canvas_entities),
            projection.guides().to_vec(),
            projection.overlays().to_vec(),
            projection.visual_policy().clone(),
        )
    }
}

fn node_graph_spatial_routes(wires: &[WireProjection], canvas_entities: &HashMap<SpatialItemId, CanvasEntityId>) -> HashMap<SpatialItemId, SpatialRoutePlan> {
    let mut routes = HashMap::new();
    for wire in wires {
        // Only supported wire geometry contributes a route plan.
        let Some(route) = node_graph_wire_route_plan(wire) else {
            continue;
        };

        // Resolve the wire's Canvas identity through this bridge's current map.
        let entity = CanvasEntityId::Wire(wire.id);
        let Some(spatial_id) = canvas_entities
            .iter()
            .find_map(|(spatial_id, canvas_id)| (*canvas_id == entity).then_some(*spatial_id))
        else {
            continue;
        };

        routes.insert(spatial_id, route);
    }

    routes
}

fn node_graph_wire_route_plan(wire: &WireProjection) -> Option<SpatialRoutePlan> {
    match wire.style {
        WireStyle::RightAngle => {
            // Backward wires retain their Canvas path without an added route plan.
            if wire.to_pos.x < wire.from_pos.x {
                return None;
            }

            let stub = ((wire.to_pos.x - wire.from_pos.x) * 0.5) as f32;
            let from = RouteEndpoint {
                point: Point::new(wire.from_pos.x as f32, wire.from_pos.y as f32),
                dir:   RouteDirection::Right,
            };
            let to = RouteEndpoint {
                point: Point::new(wire.to_pos.x as f32, wire.to_pos.y as f32),
                dir:   RouteDirection::Left,
            };

            Some(SpatialRoutePlan::RightAngle(route_right_angle(from, to, RouteParams { stub, head_length: 0.0 })))
        }
        WireStyle::Bezier | WireStyle::Straight => None,
    }
}

impl SpatialAdapter for NodeGraphSpatialAdapter {
    /// Disposable read-only node-graph projection.
    type DomainSnapshot = NodeGraphProjection;
    /// Stateless marker ignored during projection.
    type SessionSnapshot = NodeGraphProjectionSession;
    /// Caller-supplied spatial visual policy.
    type PolicyInput = SpatialVisualPolicy;
    /// Canvas/spatial identity and viewport bridge used for intent translation.
    type Context = CanvasSpatialBridge;
    /// Canvas intent value for the external owner to interpret.
    type DomainIntent = CanvasIntent;

    /// Copies optional viewport/orientation, clones the visual policy and delegates to the domain snapshot.
    ///
    /// The session marker is ignored; the adapter installs no state or observation.
    fn build_projection(
        &self,
        domain: &Self::DomainSnapshot,
        _session: &Self::SessionSnapshot,
        viewport: Option<&SpatialViewportState>,
        orientation: Option<&SpatialAxisOrientation>,
        policy: &Self::PolicyInput,
    ) -> Result<SpatialProjection, SpatialProjectionError> {
        domain.spatial_projection(viewport.copied(), orientation.copied(), policy.clone())
    }

    /// Translates supported spatial facts into Canvas intent values without applying them.
    ///
    /// A Press with an item uses that presence only as a gate: it re-hit-tests the
    /// bridge projection at `facts.surface_pos`, resolves Canvas identity and derives
    /// hit priority from that identity. It does not trust the supplied item ID.
    /// A Press without an item emits `EmptyClick` at the supplied position.
    ///
    /// Rubber-band rectangles pass through. Viewport changes convert through the
    /// bridge and return `None` on conversion failure. Hover, drag and key-command
    /// intents return `None`; no selection, context-menu action or graph command is
    /// executed.
    fn translate_intent(&self, intent: &SpatialIntent, context: &Self::Context) -> Option<Self::DomainIntent> {
        match intent {
            SpatialIntent::Press(facts) => match facts.item {
                Some(_) => {
                    let hit = context.projection().hit_test(facts.surface_pos)?;
                    let entity = context.canvas_entity(hit.id)?;

                    Some(CanvasIntent::Hit(CanvasHit {
                        id:       entity,
                        priority: node_graph_hit_priority(entity, hit.priority),
                        z_order:  hit.z_order,
                    }))
                }
                None => Some(CanvasIntent::EmptyClick(facts.surface_pos)),
            },
            SpatialIntent::RubberBandChanged(rect) => Some(CanvasIntent::RubberBandChanged(*rect)),
            SpatialIntent::RubberBandCommitted(rect) => Some(CanvasIntent::RubberBandCommitted(*rect)),
            SpatialIntent::ViewportChanged(viewport) => {
                let canvas_viewport = context.canvas_viewport_state(*viewport).ok()?;
                Some(CanvasIntent::ViewportChanged(canvas_viewport.transform))
            }
            SpatialIntent::HoverChanged { .. }
            | SpatialIntent::DragStarted(_)
            | SpatialIntent::DragUpdated { .. }
            | SpatialIntent::DragCommitted(_)
            | SpatialIntent::DragCanceled
            | SpatialIntent::KeyCommand(_) => None,
        }
    }
}

impl NodeProjection {
    /// Returns the cached construction size; public-field edits do not recompute it.
    pub fn size(&self) -> (f64, f64) {
        self.cached_size
    }

    /// Combines the current public position with the cached construction size.
    pub fn bounds(&self) -> WorldRect {
        WorldRect::new(self.position.x, self.position.y, self.cached_size.0, self.cached_size.1)
    }

    /// Returns the center of [`Self::bounds`], using the current position and cached size.
    pub fn center(&self) -> WorldPoint {
        self.bounds().center()
    }
}

impl FrameProjection {
    /// Uses the current public position and size without shrinking a collapsed frame.
    pub fn bounds(&self) -> WorldRect {
        WorldRect::new(self.position.x, self.position.y, self.size.0, self.size.1)
    }
}

// Concrete Canvas entity identity owns priority; only annotation/custom IDs use fallback.
fn node_graph_hit_priority(entity: CanvasEntityId, fallback: SpatialHitPriority) -> HitPriority {
    match entity {
        CanvasEntityId::Node(_) => HitPriority::Node,
        CanvasEntityId::Port { .. } => HitPriority::Port,
        CanvasEntityId::Wire(_) => HitPriority::Wire,
        CanvasEntityId::Frame(_) => HitPriority::Frame,
        CanvasEntityId::Annotation(_) | CanvasEntityId::Custom(_) => match fallback {
            SpatialHitPriority::Background => HitPriority::Background,
            SpatialHitPriority::Container => HitPriority::Frame,
            SpatialHitPriority::Route => HitPriority::Wire,
            SpatialHitPriority::Item | SpatialHitPriority::Anchor => HitPriority::Node,
            SpatialHitPriority::Overlay => HitPriority::Overlay,
        },
    }
}

/// Builds a raw `f32` wire path from the supplied world endpoints and style.
///
/// Forward Bezier uses one cubic with half of `max(abs(delta_x), 50)` as the
/// horizontal control offset. Backward Bezier uses two cubics through midpoint x
/// and midpoint y plus `100`. Straight uses one line; RightAngle uses three
/// orthogonal segments about midpoint x, retaining degenerate vertices.
///
/// Coordinates narrow from `f64` to `f32`. This helper performs no finite-value
/// validation, obstacle avoidance, graph mutation or rendering submission.
pub fn wire_path(style: WireStyle, from: WorldPoint, to: WorldPoint) -> Path {
    match style {
        WireStyle::Bezier => bezier_wire_path(from, to),
        WireStyle::Straight => straight_wire_path(from, to),
        WireStyle::RightAngle => right_angle_wire_path(from, to),
    }
}

fn build_node_projections(
    document: &NodeGraphDocument,
    catalog: &NodeTypeCatalog,
    registry: &PortTypeRegistry,
    config: &NodeGraphProjectionConfig,
    state: &NodeGraphProjectionState,
) -> Result<Vec<NodeProjection>, NodeGraphProjectionError> {
    let mut projections = Vec::new();
    // Resolve each node type before deriving its preview geometry.
    for graph_node in document.nodes() {
        let node_type = catalog.get(graph_node.type_id).ok_or(NodeGraphProjectionError::UnknownNodeType {
            node_id: graph_node.id,
            type_id: graph_node.type_id,
        })?;

        let offset = state.node_offsets.get(&graph_node.id).copied().unwrap_or((0.0, 0.0));
        projections.push(project_node(
            document,
            registry,
            node_type,
            graph_node.id,
            (graph_node.position.0 + offset.0, graph_node.position.1 + offset.1),
            graph_node.title.clone(),
            graph_node.collapsed,
            *state.node_states.get(&graph_node.id).unwrap_or(&NodeVisualState::Default),
            &config.geometry,
        ));
    }

    Ok(projections)
}

fn project_node(
    document: &NodeGraphDocument,
    registry: &PortTypeRegistry,
    node_type: &NodeType,
    node_id: u64,
    position: (f64, f64),
    title: String,
    collapsed: bool,
    state: NodeVisualState,
    geometry: &NodeGraphProjectionGeometry,
) -> NodeProjection {
    let port_rows = node_type.input_ports.len().max(node_type.output_ports.len()) as f64;
    let body_height = if collapsed { 0.0 } else { geometry.body_height };
    let height = geometry.title_bar_height + port_rows * geometry.port_row_height + body_height;
    let position = WorldPoint::new(position.0, position.1);

    let inputs = project_ports(document, registry, node_id, &node_type.input_ports, position, PortDirection::Input, geometry);
    let outputs = project_ports(document, registry, node_id, &node_type.output_ports, position, PortDirection::Output, geometry);

    NodeProjection {
        id: node_id,
        type_id: node_type.type_id,
        position,
        title,
        color: node_type.default_color,
        collapsed,
        state,
        inputs,
        outputs,
        body_height,
        cached_size: (geometry.node_width, height),
    }
}

// Placement follows the input/output list, while the cloned definition keeps its own direction.
fn project_ports(
    document: &NodeGraphDocument,
    registry: &PortTypeRegistry,
    node_id: u64,
    ports: &[PortDefinition],
    node_position: WorldPoint,
    direction: PortDirection,
    geometry: &NodeGraphProjectionGeometry,
) -> Vec<PortProjection> {
    ports
        .iter()
        .enumerate()
        .map(|(index, definition)| {
            let x = match direction {
                PortDirection::Input => node_position.x,
                PortDirection::Output => node_position.x + geometry.node_width,
            };
            let y = node_position.y + geometry.title_bar_height + (index as f64 + 0.5) * geometry.port_row_height;

            PortProjection {
                node_id,
                definition: definition.clone(),
                connection_count: document.connections_for_port(node_id, definition.port_id).len() as u32,
                world_pos: WorldPoint::new(x, y),
                color: registry.color(definition.type_id),
            }
        })
        .collect()
}

fn build_port_lookup(nodes: &[NodeProjection]) -> HashMap<PortKey, &PortProjection> {
    // Keys use declared directions; a later duplicate key replaces the earlier snapshot.
    let mut lookup = HashMap::new();
    for node in nodes {
        for port in node.inputs.iter().chain(node.outputs.iter()) {
            lookup.insert(
                PortKey {
                    node_id:   port.node_id,
                    port_id:   port.definition.port_id,
                    direction: port.definition.direction,
                },
                port,
            );
        }
    }

    lookup
}

fn build_wire_projections(
    document: &NodeGraphDocument,
    ports: &HashMap<PortKey, &PortProjection>,
    hidden_nodes: &HashSet<u64>,
    registry: &PortTypeRegistry,
    config: &NodeGraphProjectionConfig,
    state: &NodeGraphProjectionState,
) -> Result<Vec<WireProjection>, NodeGraphProjectionError> {
    let mut wires = Vec::new();
    for connection in document.connections() {
        // Hide incident wires before resolving either visible endpoint.
        if hidden_nodes.contains(&connection.from_node) || hidden_nodes.contains(&connection.to_node) {
            continue;
        }

        let from = resolve_connection_port(connection, connection.from_node, connection.from_port, PortDirection::Output, ports)?;
        let to = resolve_connection_port(connection, connection.to_node, connection.to_port, PortDirection::Input, ports)?;
        let wire_state = *state.wire_states.get(&connection.id).unwrap_or(&WireVisualState::Default);
        let color = Some(registry.color(from.definition.type_id));
        let path = wire_path(config.wire_style, from.world_pos, to.world_pos);

        wires.push(WireProjection {
            id: connection.id,
            from_node: connection.from_node,
            from_port: connection.from_port,
            to_node: connection.to_node,
            to_port: connection.to_port,
            color,
            style: config.wire_style,
            state: wire_state,
            from_pos: from.world_pos,
            to_pos: to.world_pos,
            path,
        });
    }

    Ok(wires)
}

fn resolve_connection_port<'a>(
    connection: &GraphConnection,
    node_id: u64,
    port_id: u32,
    direction: PortDirection,
    ports: &HashMap<PortKey, &'a PortProjection>,
) -> Result<&'a PortProjection, NodeGraphProjectionError> {
    ports
        .get(&PortKey { node_id, port_id, direction })
        .copied()
        .ok_or(NodeGraphProjectionError::UnknownPort {
            connection_id: connection.id,
            node_id,
            port_id,
            direction,
        })
}

fn build_frame_projections(document: &NodeGraphDocument, nodes: &[NodeProjection], state: &NodeGraphProjectionState) -> Vec<FrameProjection> {
    let mut frames: Vec<FrameProjection> = document.frames().map(|frame| project_frame(frame, state)).collect();
    assign_contained_nodes(&mut frames, nodes);
    frames
}

fn project_frame(frame: &GraphFrame, state: &NodeGraphProjectionState) -> FrameProjection {
    let offset = state.frame_offsets.get(&frame.id).copied().unwrap_or((0.0, 0.0));
    let size = state.frame_size_overrides.get(&frame.id).copied().unwrap_or(frame.size);

    FrameProjection {
        id: frame.id,
        title: frame.title.clone(),
        description: frame.description.clone(),
        color: Color::from_srgb(frame.color.0 as f32 / 255.0, frame.color.1 as f32 / 255.0, frame.color.2 as f32 / 255.0, 1.0),
        position: WorldPoint::new(frame.position.0 + offset.0, frame.position.1 + offset.1),
        size,
        collapsed: frame.collapsed,
        contained_nodes: Vec::new(),
        state: *state.frame_states.get(&frame.id).unwrap_or(&FrameVisualState::Default),
    }
}

fn assign_contained_nodes(frames: &mut [FrameProjection], nodes: &[NodeProjection]) {
    // Recompute inclusive center membership; stable area sorting retains frame traversal ties.
    for node in nodes {
        let center = node.center();
        let mut containing_frames: Vec<(usize, f64)> = frames
            .iter()
            .enumerate()
            .filter_map(|(index, frame)| {
                let bounds = frame.bounds();
                bounds.contains(center).then_some((index, frame.size.0 * frame.size.1))
            })
            .collect();

        containing_frames.sort_by(|left, right| left.1.total_cmp(&right.1));
        if let Some((index, _)) = containing_frames.first() {
            frames[*index].contained_nodes.push(node.id);
        }
    }

    // Sort assigned member IDs without introducing an ID-based frame tie-break.
    for frame in frames {
        frame.contained_nodes.sort_unstable();
    }
}

fn collapsed_frame_nodes(frames: &[FrameProjection]) -> HashSet<u64> {
    frames
        .iter()
        .filter(|frame| frame.collapsed)
        .flat_map(|frame| frame.contained_nodes.iter().copied())
        .collect()
}

// Frames contribute full-bounds Rect hits, including their interiors.
fn append_frame_items(items: &mut Vec<ProjectedCanvasItem>, frames: &[FrameProjection]) {
    for frame in frames {
        let bounds = frame.bounds();

        items.push(ProjectedCanvasItem {
            id: CanvasEntityId::Frame(frame.id),
            bounds,
            z_order: FRAME_Z_ORDER,
            hit_regions: vec![CanvasHitRegion::Rect {
                id:       CanvasEntityId::Frame(frame.id),
                rect:     bounds,
                priority: HitPriority::Frame,
            }],
            paint: CanvasPaintDescriptor::Frame(frame.id),
        });
    }
}

fn append_wire_items(items: &mut Vec<ProjectedCanvasItem>, wires: &[WireProjection], geometry: &NodeGraphProjectionGeometry) {
    for wire in wires {
        let bounds = wire_bounds(wire.from_pos, wire.to_pos, geometry.wire_hit_tolerance);
        // Only hover, selection and critical states enter the emphasized z band.
        let z_order = match wire.state {
            WireVisualState::Hovered | WireVisualState::Selected | WireVisualState::Critical => EMPHASIZED_WIRE_Z_ORDER,
            WireVisualState::Default | WireVisualState::Preview | WireVisualState::Dimmed => WIRE_Z_ORDER,
        };

        items.push(ProjectedCanvasItem {
            id: CanvasEntityId::Wire(wire.id),
            bounds,
            z_order,
            hit_regions: vec![CanvasHitRegion::Path {
                id:        CanvasEntityId::Wire(wire.id),
                path:      wire.path.clone(),
                tolerance: geometry.wire_hit_tolerance,
                priority:  HitPriority::Wire,
            }],
            paint: CanvasPaintDescriptor::Wire(wire.id),
        });
    }
}

fn append_node_items(items: &mut Vec<ProjectedCanvasItem>, nodes: &[NodeProjection], geometry: &NodeGraphProjectionGeometry) {
    for node in nodes {
        let bounds = node.bounds();

        items.push(ProjectedCanvasItem {
            id: CanvasEntityId::Node(node.id),
            bounds,
            z_order: NODE_Z_ORDER,
            hit_regions: vec![CanvasHitRegion::Rect {
                id:       CanvasEntityId::Node(node.id),
                rect:     bounds,
                priority: HitPriority::Node,
            }],
            paint: CanvasPaintDescriptor::Node(node.id),
        });

        for port in node.inputs.iter().chain(node.outputs.iter()) {
            let id = CanvasEntityId::Port {
                node_id:   port.node_id,
                port_id:   port.definition.port_id,
                direction: port.definition.direction,
            };
            let bounds = circle_bounds(port.world_pos, geometry.port_hit_radius);

            items.push(ProjectedCanvasItem {
                id,
                bounds,
                z_order: PORT_Z_ORDER,
                hit_regions: vec![CanvasHitRegion::Circle {
                    id,
                    center: port.world_pos,
                    radius: geometry.port_hit_radius,
                    priority: HitPriority::Port,
                }],
                paint: CanvasPaintDescriptor::Node(node.id),
            });
        }
    }
}

fn bezier_wire_path(from: WorldPoint, to: WorldPoint) -> Path {
    // Backward links use the existing midpoint-y-plus-100 two-cubic detour.
    if to.x < from.x {
        return backward_bezier_wire_path(from, to);
    }

    let dx = (to.x - from.x).abs().max(50.0) * 0.5;
    let mut path = Path::new();
    path.move_to(from.x as f32, from.y as f32);
    path.cubic_to((from.x + dx) as f32, from.y as f32, (to.x - dx) as f32, to.y as f32, to.x as f32, to.y as f32);
    path
}

fn backward_bezier_wire_path(from: WorldPoint, to: WorldPoint) -> Path {
    let mid_y = (from.y + to.y) * 0.5 + 100.0;
    let dx = (from.x - to.x).abs().max(50.0) * 0.5;
    let mid_x = (from.x + to.x) * 0.5;

    let mut path = Path::new();
    path.move_to(from.x as f32, from.y as f32);
    path.cubic_to((from.x + dx) as f32, from.y as f32, (mid_x + dx) as f32, mid_y as f32, mid_x as f32, mid_y as f32);
    path.cubic_to((mid_x - dx) as f32, mid_y as f32, (to.x - dx) as f32, to.y as f32, to.x as f32, to.y as f32);
    path
}

fn straight_wire_path(from: WorldPoint, to: WorldPoint) -> Path {
    let mut path = Path::new();
    path.move_to(from.x as f32, from.y as f32);
    path.line_to(to.x as f32, to.y as f32);
    path
}

fn right_angle_wire_path(from: WorldPoint, to: WorldPoint) -> Path {
    let mid_x = (from.x + to.x) * 0.5;

    let mut path = Path::new();
    path.move_to(from.x as f32, from.y as f32);
    path.line_to(mid_x as f32, from.y as f32);
    path.line_to(mid_x as f32, to.y as f32);
    path.line_to(to.x as f32, to.y as f32);
    path
}

// These raw endpoint bounds need not enclose a backward Bezier detour.
fn wire_bounds(from: WorldPoint, to: WorldPoint, tolerance: f64) -> WorldRect {
    let min_x = from.x.min(to.x) - tolerance;
    let min_y = from.y.min(to.y) - tolerance;
    let max_x = from.x.max(to.x) + tolerance;
    let max_y = from.y.max(to.y) + tolerance;
    WorldRect::new(min_x, min_y, max_x - min_x, max_y - min_y)
}

fn circle_bounds(center: WorldPoint, radius: f64) -> WorldRect {
    WorldRect::new(center.x - radius, center.y - radius, radius * 2.0, radius * 2.0)
}
