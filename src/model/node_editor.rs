//! Explicit node-editor sessions, transaction proposals, search and action publication.
//!
//! HAL289, HAL290 and HAL291 describe connection interaction, editor sessions and
//! search. The graph document remains the mutation owner; this module stores
//! selection, previews and drafts, and returns intents or transaction requests
//! for their lawful owners to admit and apply.
//!
//! [`NodeFlowCoordinator`] is a model facade, not a Widget. Projection, input
//! Capture, action-subject settlement, rendering, execution and persistence keep
//! their existing external owners. Scalar fuzzy scoring delegates to the
//! canonical action registry while node-specific weighting stays here.

use std::collections::{HashMap, HashSet};

use crate::{
    core::{
        event::{BindingKey, Event, KeyCode, KeyEvent, PhysicalKeyCode},
        icon::IconId,
    },
    model::{
        canvas::{
            CanvasBackground, CanvasEntityId, CanvasProjection, CanvasViewportState, InfiniteCanvas, ProjectedCanvasItem, ProjectionRevision, WorldPoint,
            WorldRect,
        },
        node_graph::{
            GraphEntityId, GraphTransaction, NodeGraphDocument, NodeType, NodeTypeCatalog, PortCardinality, PortDefinition, PortDirection, PortTypeId,
            PortTypeRegistry,
        },
        node_graph_projection::{
            FrameProjection, FrameVisualState, NodeGraphProjection, NodeGraphProjectionConfig, NodeGraphProjectionError, NodeGraphProjectionState,
            NodeProjection, NodeVisualState, WireStyle, WireVisualState,
        },
        spatial::{SpatialGuideAxis, SpatialGuidePlan, SpatialGuideRole},
    },
    runtime::{
        actions::{ActionDefinition, ActionId, ActionKey, ActionRequest, Shortcut},
        binding_registry::{Binding, BindingLayer, BindingPriority, BindingRegistry, InputPattern},
    },
};

mod actions;

pub use actions::NodeFlowActionPublication;

/// Default frame padding for consumers creating a frame around selected nodes: `32`.
pub const DEFAULT_FRAME_PADDING: f64 = 32.0;

/// Raw session revision, with derived zero default.
///
/// Method-driven changes use ordinary integer increments; direct public-field edits bypass them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct SessionRevision(
    /// Raw session revision number, without observer or freshness authority.
    pub u64,
);

/// Owned editor selection, viewport and provisional interaction state.
///
/// Methods mutate session data and return proposals; they do not mutate a graph,
/// route input, acquire Capture or schedule a frame. Public fields remain raw:
/// direct writes can bypass method checks and revision updates. Derived `Clone`
/// copies the stored state, including revision and active previews.
#[derive(Debug, Clone)]
pub struct NodeEditorSession {
    /// Stored Canvas viewport state.
    pub viewport:     CanvasViewportState,
    /// Owned selection and anchor.
    pub selection:    SelectionSet,
    /// Requested editor tool, without input authority.
    pub active_tool:  NodeEditorTool,
    /// Optional move preview with captured frame memberships.
    pub drag:         Option<DragSession>,
    /// Optional frame-size preview.
    pub frame_resize: Option<FrameResizeSession>,
    /// Optional connection or reroute preview.
    pub wire_drag:    Option<WireDragSession>,
    /// Optional selection-band preview.
    pub rubber_band:  Option<RubberBandSession>,
    /// Optional node-search query and cursor.
    pub search:       Option<NodeSearchSession>,
    /// Optional title-edit draft.
    pub inline_edit:  Option<InlineEditSession>,
    /// Optional graph entity IDs into the current document, without copied graph data.
    pub clipboard:    Option<NodeClipboard>,
    /// Stored method-driven revision; raw public edits need not update it.
    pub revision:     SessionRevision,
}

/// Requested session tool; choosing it does not grant input or graph-mutation authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NodeEditorTool {
    /// Selection mode and the derived default.
    #[default]
    Select,
    /// Viewport-pan mode.
    Pan,
    /// Connection mode.
    Connect,
}

/// Owned selection values and anchor, without a document-liveness query.
///
/// Helpers accept only Node, Wire and Frame entities. Raw public storage can
/// contain duplicates or unsupported values; helper-specific filtering and
/// deduplication do not establish graph validity.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SelectionSet {
    /// Ordered raw selection values.
    pub entities: Vec<CanvasEntityId>,
    /// Stored selection anchor, maintained by each helper's existing rules.
    pub anchor:   Option<CanvasEntityId>,
}

/// Move preview with stable captured entity/member IDs and a raw additive delta.
///
/// Transaction construction later reads current document positions, not frozen original positions.
#[derive(Debug, Clone, PartialEq)]
pub struct DragSession {
    /// World point recorded when the drag began.
    pub anchor:         WorldPoint,
    /// Primary dragged Canvas entity.
    pub primary:        CanvasEntityId,
    /// Explicit selection captured for the drag.
    pub entities:       Vec<CanvasEntityId>,
    /// Raw additive world-coordinate movement.
    pub delta:          (f64, f64),
    /// Frame IDs and member-node IDs captured at drag start.
    pub frame_captures: Vec<FrameDragCapture>,
}

/// Raw alignment-snap and structural-guide policy for pure proposal helpers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlignmentSnapConfig {
    /// Enables candidate snapping; default `true`.
    pub enabled:                    bool,
    /// Inclusive correction tolerance in world units; default `8`.
    pub tolerance:                  f64,
    /// Includes rectangle edge positions; default `true`.
    pub snap_edges:                 bool,
    /// Includes rectangle centers; default `true`.
    pub snap_centers:               bool,
    /// Requests nearby nonactive guides; default `true`.
    pub structural_guides:          bool,
    /// Maximum structural guides emitted per axis; default `1`.
    pub structural_guides_per_axis: usize,
    /// Inclusive structural candidate radius; default `96`.
    pub structural_guide_radius:    f64,
}

impl Default for AlignmentSnapConfig {
    /// Enables edge/center snapping and structural guides with tolerance `8`, one guide per axis and radius `96`.
    fn default() -> Self {
        Self {
            enabled:                    true,
            tolerance:                  8.0,
            snap_edges:                 true,
            snap_centers:               true,
            structural_guides:          true,
            structural_guides_per_axis: 1,
            structural_guide_radius:    96.0,
        }
    }
}

/// Axis of a proposed world-coordinate alignment guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignmentGuideAxis {
    /// Fixed x position with a y span.
    Vertical,
    /// Fixed y position with an x span.
    Horizontal,
}

/// Whether a guide supplies the selected snap correction or nearby structural context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignmentGuideRole {
    /// Guide for the selected per-axis correction.
    ActiveSnap,
    /// Nearby guide that adds no snap correction.
    Structural,
}

/// Owned alignment-guide geometry, without rendering or model mutation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlignmentGuide {
    /// Guide orientation.
    pub axis:       AlignmentGuideAxis,
    /// Active-snap or structural role.
    pub role:       AlignmentGuideRole,
    /// Fixed x coordinate for Vertical, or y coordinate for Horizontal.
    pub position:   f64,
    /// Start y for Vertical, or start x for Horizontal.
    pub span_start: f64,
    /// End y for Vertical, or end x for Horizontal.
    pub span_end:   f64,
}

impl From<AlignmentGuide> for SpatialGuidePlan {
    /// Copies guide position/span and maps its axis and role to spatial guide vocabulary.
    fn from(value: AlignmentGuide) -> Self {
        let axis = match value.axis {
            AlignmentGuideAxis::Vertical => SpatialGuideAxis::Vertical,
            AlignmentGuideAxis::Horizontal => SpatialGuideAxis::Horizontal,
        };
        let role = match value.role {
            AlignmentGuideRole::ActiveSnap => SpatialGuideRole::Active,
            AlignmentGuideRole::Structural => SpatialGuideRole::Structural,
        };

        SpatialGuidePlan {
            axis,
            role,
            position: value.position,
            start: value.span_start,
            end: value.span_end,
        }
    }
}

/// Copies alignment guides into spatial plans in the supplied order, without applying or painting them.
pub fn spatial_guides_from_alignment_guides(guides: &[AlignmentGuide]) -> Vec<SpatialGuidePlan> {
    guides.iter().copied().map(SpatialGuidePlan::from).collect()
}

/// Proposed movement delta and derived guides returned by alignment snapping.
#[derive(Debug, Clone, PartialEq)]
pub struct AlignmentSnapResult {
    /// Requested delta plus the chosen per-axis corrections.
    pub delta:  (f64, f64),
    /// Active and structural guide proposals.
    pub guides: Vec<AlignmentGuide>,
}

/// Frame membership captured as IDs when a frame drag starts.
///
/// This stores no original positions or automatic membership refresh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameDragCapture {
    /// Captured frame ID.
    pub frame_id: u64,
    /// Member-node IDs copied from the supplied frame projection.
    pub node_ids: Vec<u64>,
}

/// Raw frame-resize preview; construction helpers check positive dimensions, not general finiteness.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameResizeSession {
    /// Target frame ID.
    pub frame_id:      u64,
    /// Size recorded at preview start.
    pub original_size: (f64, f64),
    /// Current proposed `(width, height)`.
    pub current_size:  (f64, f64),
}

/// Raw world-coordinate rubber-band preview, without selection application.
#[derive(Debug, Clone, PartialEq)]
pub struct RubberBandSession {
    /// Initial world point.
    pub start:    WorldPoint,
    /// Current world point.
    pub current:  WorldPoint,
    /// Whether selection-band commit should extend existing selection.
    pub additive: bool,
}

/// Owned title draft for a Canvas entity, without liveness or commit authority.
#[derive(Debug, Clone, PartialEq)]
pub struct InlineEditSession {
    /// Requested title target; normal helpers admit Node and Frame kinds.
    pub entity: CanvasEntityId,
    /// Proposed replacement title.
    pub draft:  String,
}

/// Session clipboard containing graph entity IDs, not copied graph records or OS clipboard data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeClipboard {
    /// References resolved against the current document when proposing paste.
    pub entities: Vec<GraphEntityId>,
}

/// Raw node/port/direction reference; payload construction does not resolve or validate it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PortEndpoint {
    /// Referenced graph node ID.
    pub node_id:   u64,
    /// Catalog port ID within that node type.
    pub port_id:   u32,
    /// Requested endpoint direction.
    pub direction: PortDirection,
}

/// Owned connection-drag preview, without a graph mutation or Capture claim.
#[derive(Debug, Clone, PartialEq)]
pub struct WireDragSession {
    /// Starting endpoint or reroute data.
    pub origin:       WireDragOrigin,
    /// Raw current world position.
    pub cursor:       WorldPoint,
    /// Optional candidate endpoint supplied by the owner.
    pub snapped_port: Option<PortEndpoint>,
}

/// Captured origin data for proposing a new connection or an existing-edge reroute.
#[derive(Debug, Clone, PartialEq)]
pub enum WireDragOrigin {
    /// A drag beginning from the supplied output endpoint.
    Output(PortEndpoint),
    /// An input-origin drag; `begin_wire_drag` uses this when no incoming reroute edge is found.
    Input(PortEndpoint),
    /// A reroute captured from an input's first matching current connection.
    Reroute {
        /// Captured old connection ID; later proposal construction does not require that edge still exist.
        connection_id:  u64,
        /// Captured output endpoint.
        output:         PortEndpoint,
        /// Input endpoint recorded at drag start.
        original_input: PortEndpoint,
    },
}

/// Caller-supplied dangling endpoint/type data used to filter node search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DanglingWireContext {
    /// Endpoint whose direction determines the candidate port side.
    pub endpoint:  PortEndpoint,
    /// Type supplied for directional registry compatibility filtering.
    pub port_type: PortTypeId,
}

/// Owned node-search display and port-type data, with caller-maintained frequency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeSearchEntry {
    /// Catalog type ID returned by a search choice.
    pub type_id:           u64,
    /// Searchable type name.
    pub name:              String,
    /// Searchable category and sort key.
    pub category:          String,
    /// Optional searchable description.
    pub description:       Option<String>,
    /// Input-list port types copied in catalog order.
    pub input_port_types:  Vec<PortTypeId>,
    /// Output-list port types copied in catalog order.
    pub output_port_types: Vec<PortTypeId>,
    /// Optional display icon.
    pub icon:              Option<IconId>,
    /// Caller-supplied frequency, used for empty-query ranking; no usage counter is updated here.
    pub frequency:         u32,
}

/// Optional search metadata supplied separately from the node catalog.
///
/// Derived `Default` has no description/icon and frequency zero.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NodeSearchMetadata {
    /// Optional searchable description.
    pub description: Option<String>,
    /// Optional display icon.
    pub icon:        Option<IconId>,
    /// Caller-maintained empty-query ranking frequency.
    pub frequency:   u32,
}

/// Raw open-search state; results are supplied or computed explicitly elsewhere.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeSearchSession {
    /// World position associated with a potential create request.
    pub position:       WorldPoint,
    /// Stored query text.
    pub query:          String,
    /// Raw result index, without universal normalization.
    pub selected_index: usize,
    /// Optional connection context for filtering and create-and-connect choice.
    pub dangling_wire:  Option<DanglingWireContext>,
}

/// Direction requested for an open search cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchCursorDelta {
    /// Decrements the index, wrapping zero to the caller's last result.
    Previous,
    /// Increments and reduces modulo the caller's result count.
    Next,
}

/// Selection and graph-work requests interpreted by their respective session/document owners.
///
/// Session handling does not turn graph-work variants into applied transactions.
#[derive(Debug, Clone, PartialEq)]
pub enum SelectionIntent {
    /// Replaces selection with one supported Canvas entity.
    Replace(CanvasEntityId),
    /// Toggles the first matching supported entity using current anchor rules.
    Toggle(CanvasEntityId),
    /// Requests all selectable entities in current projection order.
    SelectAll,
    /// Clears selection and its anchor.
    Clear,
    /// Commits a projection-bound selection band and clears the active band preview.
    RubberBandCommit {
        /// World-coordinate region used for the projection query.
        rect:     WorldRect,
        /// Whether hits extend rather than replace selection.
        additive: bool,
    },
    /// Starts a move preview, replacing selection when the supported primary was not selected.
    BeginMove {
        /// Recorded drag-start world point.
        anchor:  WorldPoint,
        /// Primary dragged entity.
        primary: CanvasEntityId,
    },
    /// Updates delta only when a move preview exists.
    UpdateMove {
        /// Raw additive world movement.
        delta: (f64, f64),
    },
    /// Clears the move preview.
    CancelMove,
    /// Clears the move preview; document movement must be proposed and applied separately.
    CommitMove,
    /// Graph-deletion request; session-only handling performs no deletion.
    DeleteSelected,
    /// Graph-duplication request; session-only handling performs no duplication.
    DuplicateSelected,
    /// Copies supported graph IDs into the session clipboard, without graph data or OS clipboard access.
    CopySelected,
    /// Graph-paste request; session-only handling performs no paste.
    PasteClipboard {
        /// Requested world anchor for a paste proposal.
        position: WorldPoint,
    },
    /// Copies supported graph IDs into the session clipboard; graph deletion remains separate.
    CutSelected,
}

/// Search-state and create-request intents, without automatic graph application.
#[derive(Debug, Clone, PartialEq)]
pub enum NodeSearchIntent {
    /// Opens a fresh query at index zero.
    Open {
        /// World position associated with a potential create request.
        position:      WorldPoint,
        /// Optional connection-filtering context.
        dangling_wire: Option<DanglingWireContext>,
    },
    /// Replaces query text and resets an open search cursor to zero.
    UpdateQuery(String),
    /// Requests movement using the supplied cursor direction and external result count.
    MoveCursor(SearchCursorDelta),
    /// Closes the current search.
    Close,
    /// Requests creation of a chosen catalog type.
    CommitCreate {
        /// Chosen catalog type ID.
        type_id:  u64,
        /// Requested graph-local position.
        position: WorldPoint,
    },
    /// Requests creation plus connection using the supplied dangling context.
    CommitCreateAndConnect {
        /// Chosen catalog type ID.
        type_id:       u64,
        /// Requested graph-local position.
        position:      WorldPoint,
        /// Connection context to interpret at the owning boundary.
        dangling_wire: DanglingWireContext,
    },
}

/// Session-state requests for the owner to apply, without input admission or document mutation.
#[derive(Debug, Clone, PartialEq)]
pub enum SessionIntent {
    /// A selection or related graph-work request.
    Selection(SelectionIntent),
    /// A search-state or create request.
    Search(NodeSearchIntent),
    /// Starts a selection-band preview.
    BeginRubberBand {
        /// Initial world point.
        start:    WorldPoint,
        /// Whether later commit should extend selection.
        additive: bool,
    },
    /// Updates an existing selection band.
    UpdateRubberBand {
        /// Current world point.
        current: WorldPoint,
    },
    /// Clears the selection-band preview.
    CancelRubberBand,
    /// Requests endpoint resolution and a connection-drag preview.
    BeginWireDrag {
        /// Starting raw endpoint.
        endpoint: PortEndpoint,
        /// Initial world cursor position.
        cursor:   WorldPoint,
    },
    /// Updates a current connection preview.
    UpdateWireDrag {
        /// Current world cursor position.
        cursor:       WorldPoint,
        /// Optional candidate endpoint.
        snapped_port: Option<PortEndpoint>,
    },
    /// Clears the connection preview.
    CancelWireDrag,
    /// Clears the frame-resize preview.
    CancelFrameResize,
    /// Clears the title draft.
    CancelInlineEdit,
    /// Requests replacement of session viewport state.
    SetViewport(CanvasViewportState),
    /// Requests a session tool, without granting input or graph authority.
    SetTool(NodeEditorTool),
}

/// Owner-facing editor requests; producing a value does not apply or authorize it.
#[derive(Debug, Clone)]
pub enum NodeEditorIntent {
    /// A session-state request.
    Session(SessionIntent),
    /// A graph transaction proposal for the document owner.
    Graph(GraphTransaction),
    /// A document-history undo request.
    Undo,
    /// A document-history redo request.
    Redo,
    /// An application-facing context-menu request.
    ContextMenu(NodeContextMenuRequest),
}

/// Context-menu request data, without opening a menu or resolving target permissions.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeContextMenuRequest {
    /// Requested world position.
    pub position: WorldPoint,
    /// Optional Canvas entity under consideration.
    pub target:   Option<CanvasEntityId>,
}

/// Chosen search result data, without closing search or creating graph content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeSearchCommit {
    /// A type chosen for ordinary node creation.
    Create {
        /// Chosen catalog type ID.
        type_id: u64,
    },
    /// A type chosen with the stored dangling-wire context.
    CreateAndConnect {
        /// Chosen catalog type ID.
        type_id:       u64,
        /// Stored context for later create-and-connect interpretation.
        dangling_wire: DanglingWireContext,
    },
}

/// Raw coordinator policy and consumer presentation settings, without automatic UI effects.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeFlowConfig {
    /// Applies the coordinator's explicit refusal matrix, including refusal of Copy as well as graph edits.
    pub read_only:           bool,
    /// Consumer minimap hint; default `true`.
    pub show_minimap:        bool,
    /// Projection wire-path style; default `Bezier`.
    pub wire_style:          WireStyle,
    /// Projection presentation hint; default `false`.
    pub show_arrowheads:     bool,
    /// Selects grid-based nudge units in the coordinator; default `true`.
    pub snap_to_grid:        bool,
    /// Consumer drop/search hint; default `true`.
    pub auto_search_on_drop: bool,
    /// Canvas background copied by `with_config`; default `Dots`.
    pub background:          CanvasBackground,
}

impl Default for NodeFlowConfig {
    /// Creates editable defaults with minimap/grid-snap/auto-search enabled, Bezier wires, no arrowheads and Dots background.
    fn default() -> Self {
        Self {
            read_only:           false,
            show_minimap:        true,
            wire_style:          WireStyle::Bezier,
            show_arrowheads:     false,
            snap_to_grid:        true,
            auto_search_on_drop: true,
            background:          CanvasBackground::Dots,
        }
    }
}

/// Model facade holding an InfiniteCanvas, local bindings, configuration and an intent queue.
///
/// It builds read-only projections and proposals, not a Widget or mount. Input
/// and command APIs require prior lawful admission; callers retain session,
/// document, subject-settlement and UI scheduling responsibilities. Intent
/// production does not authorize or execute domain work.
#[derive(Debug, Clone)]
pub struct NodeFlowCoordinator {
    canvas:   InfiniteCanvas,
    config:   NodeFlowConfig,
    bindings: BindingRegistry,
    intents:  Vec<NodeEditorIntent>,
}

/// Alias for the model [`NodeFlowCoordinator`], without a separate Widget or mounting API.
pub type NodeFlowView = NodeFlowCoordinator;

impl NodeFlowCoordinator {
    /// Creates a model canvas, default policy, a local registry with default bindings and an empty intent queue.
    pub fn new() -> Self {
        Self {
            canvas:   InfiniteCanvas::new(),
            config:   NodeFlowConfig::default(),
            bindings: node_flow_binding_registry(),
            intents:  Vec::new(),
        }
    }

    /// Copies the configured background into a cloned model canvas and replaces coordinator policy.
    pub fn with_config(mut self, config: NodeFlowConfig) -> Self {
        self.canvas = self.canvas.clone().with_background(config.background);
        self.config = config;
        self
    }

    /// Passes the requested viewport size to the stored model canvas.
    pub fn with_viewport_size(mut self, width: f64, height: f64) -> Self {
        self.canvas = self.canvas.with_viewport_size(width, height);
        self
    }

    /// Borrows the stored coordinator policy.
    pub fn config(&self) -> &NodeFlowConfig {
        &self.config
    }

    /// Borrows the stored model canvas without exposing session or Widget mutation.
    pub fn canvas(&self) -> &InfiniteCanvas {
        &self.canvas
    }

    /// Borrows the static twenty-two unit command definitions implemented by the ordinary intent reducer.
    pub fn action_definitions(&self) -> &'static [ActionDefinition] {
        &actions::DEFINITIONS
    }

    /// Mutably borrows this coordinator's scoped binding registry; changes remain local.
    pub fn action_bindings(&mut self) -> &mut BindingRegistry {
        &mut self.bindings
    }

    /// Returns the preferred local shortcut excluding logical Escape candidates.
    ///
    /// This display query does not admit input or settle Capture.
    pub fn action_shortcut(&self, action: ActionId) -> Option<Shortcut> {
        self.bindings
            .preferred_binding_where(action, |binding| {
                // Logical Escape is excluded here; Capture retirement belongs to input routing.
                binding.pattern.key != BindingKey::Logical(KeyCode::Escape)
            })
            .map(|binding| binding.shortcut())
    }

    /// Translates an already admitted KeyDown through the local binding table.
    ///
    /// KeyUp returns `None`; repeats use `PhysicalKeyCode::Unknown` for lookup. A
    /// match becomes a unit request, without routing Capture, qualifying a subject
    /// or authorizing execution.
    pub fn action_request_for_key(&self, key: &KeyEvent) -> Option<ActionRequest> {
        if !key.is_down {
            return None;
        }

        let physical = if key.is_repeat { PhysicalKeyCode::Unknown } else { key.physical_key };
        let action = self.bindings.lookup_key(key.key_code, physical, key.modifiers)?;

        Some(ActionKey::unit(action).request(()))
    }

    /// Builds a disposable graph projection from borrowed owner inputs and session-derived configuration/state.
    ///
    /// Projection errors are wrapped; no retained Widget or session is updated.
    pub fn build_node_graph_projection(&self, inputs: NodeFlowInputs<'_>) -> Result<NodeGraphProjection, NodeFlowBuildError> {
        NodeGraphProjection::build(
            inputs.document,
            inputs.catalog,
            inputs.port_registry,
            &inputs.session.projection_config(&self.config),
            &inputs.session.projection_state(inputs.execution_overlay),
        )
        .map_err(NodeFlowBuildError::Projection)
    }

    /// Builds the graph projection and clones its Canvas contribution, propagating wrapped projection errors.
    pub fn build_projection(&self, inputs: NodeFlowInputs<'_>) -> Result<CanvasProjection, NodeFlowBuildError> {
        Ok(self.build_node_graph_projection(inputs)?.canvas().clone())
    }

    /// Appends an intent unless the configured read-only matrix refuses it.
    ///
    /// Acceptance records queueing only. The matrix refuses Copy as well as Cut/Paste,
    /// graph edits/history and other edit requests; allowed view/selection/cancel
    /// requests retain their existing handling.
    pub fn emit_intent(&mut self, intent: NodeEditorIntent) -> NodeFlowIntentStatus {
        if self.config.read_only && !read_only_allows_intent(&intent) {
            return NodeFlowIntentStatus::RejectedReadOnly;
        }

        self.intents.push(intent);
        NodeFlowIntentStatus::Accepted
    }

    /// Takes the entire local intent vector in order, leaving it empty, without applying its requests.
    pub fn take_intents(&mut self) -> Vec<NodeEditorIntent> {
        std::mem::take(&mut self.intents)
    }

    /// Legacy bridge from admitted key events to queued editor proposals.
    ///
    /// Ignores non-key events, unresolved key requests and projection failures.
    /// Successful reduction appends through the read-only queue gate. This method
    /// does not establish routing, subject admission or action authorization.
    pub fn handle_event(&mut self, inputs: NodeFlowInputs<'_>, event: &Event) {
        let action_id = match event {
            Event::Key(key) => self.action_request_for_key(key).map(|request| request.id()),
            _ => None,
        };

        let Some(action_id) = action_id else {
            return;
        };

        // Only a successfully built owner projection can feed this reducer.
        let Ok(projection) = self.build_projection(inputs) else {
            return;
        };

        let intents = self.projected_action_intents(action_id, inputs.document, inputs.session, &projection);
        for intent in intents {
            let _ = self.emit_intent(intent);
        }
    }

    /// Reduces an admitted command using the owner's supplied current projection and session viewport center.
    ///
    /// It returns proposals and supplies no independent action-subject authorization.
    pub fn projected_action_intents(
        &mut self,
        action: ActionId,
        document: &NodeGraphDocument,
        session: &NodeEditorSession,
        projection: &CanvasProjection,
    ) -> Vec<NodeEditorIntent> {
        let viewport_center = self.canvas.viewport_center(&session.viewport);
        let grid_unit = self.node_flow_grid_unit();

        self.action_intents(
            action,
            NodeFlowActionContext {
                session,
                document,
                projection: Some(projection),
                pointer_position: None,
                viewport_center,
                grid_unit,
            },
        )
    }

    /// Proposes the model canvas's fit result on a copied session viewport, draining model canvas intents.
    ///
    /// Returns `None` when the canvas reports no change, including an empty projection.
    pub fn zoom_to_fit_intent(&mut self, session: &NodeEditorSession, projection: &CanvasProjection) -> Option<SessionIntent> {
        let mut viewport = session.viewport;
        let changed = self.canvas.zoom_to_fit(&mut viewport, projection);
        let _ = self.canvas.take_intents();
        changed.then_some(SessionIntent::SetViewport(viewport))
    }

    /// Fits a cloned one-item projection for the first matching Node item.
    ///
    /// Returns `None` when no such item exists or fitting reports no change.
    pub fn zoom_to_node_intent(&mut self, session: &NodeEditorSession, projection: &CanvasProjection, node_id: u64) -> Option<SessionIntent> {
        let item = projection.iter().find(|item| item.id == CanvasEntityId::Node(node_id))?.clone();
        let node_projection = projection_from_item(projection.revision(), item);
        self.zoom_to_fit_intent(session, &node_projection)
    }

    /// Copies the session viewport and sets its raw offsets to `pos.x` and `pos.y`.
    pub fn pan_to_intent(&self, session: &NodeEditorSession, pos: WorldPoint) -> SessionIntent {
        let mut viewport = session.viewport;
        viewport.transform.offset_x = pos.x;
        viewport.transform.offset_y = pos.y;
        SessionIntent::SetViewport(viewport)
    }

    /// Returns a default viewport request, ignoring the supplied session.
    pub fn reset_view_intent(&self, _session: &NodeEditorSession) -> SessionIntent {
        SessionIntent::SetViewport(CanvasViewportState::default())
    }

    /// Proposes direct zoom by `1.2` through the model canvas, draining its intents.
    ///
    /// This direct zoom does not preserve a cursor anchor.
    pub fn zoom_in_intent(&mut self, session: &NodeEditorSession) -> SessionIntent {
        self.zoom_by_intent(session, 1.2)
    }

    /// Proposes direct zoom by `1.0 / 1.2` through the model canvas, draining its intents.
    pub fn zoom_out_intent(&mut self, session: &NodeEditorSession) -> SessionIntent {
        self.zoom_by_intent(session, 1.0 / 1.2)
    }

    /// Pans a copied viewport through the model canvas and drains its internal intents.
    ///
    /// The returned session request is not applied here.
    pub fn pan_by_screen_delta_intent(&mut self, session: &NodeEditorSession, delta_x: f32, delta_y: f32) -> SessionIntent {
        let mut viewport = session.viewport;
        self.canvas.pan_by_screen_delta(&mut viewport, delta_x, delta_y);
        let _ = self.canvas.take_intents();
        SessionIntent::SetViewport(viewport)
    }

    /// Proposes current zoom times `factor` around the supplied screen point through the model canvas, then drains its intents.
    pub fn zoom_around_screen_point_intent(&mut self, session: &NodeEditorSession, factor: f64, screen_x: f32, screen_y: f32) -> SessionIntent {
        let mut viewport = session.viewport;
        let zoom = viewport.transform.zoom * factor;
        self.canvas.zoom_around_screen_point(&mut viewport, zoom, screen_x, screen_y);
        let _ = self.canvas.take_intents();
        SessionIntent::SetViewport(viewport)
    }

    /// Reduces a known command into ordered session, graph or history requests.
    ///
    /// Unknown commands return an empty vector; the final read-only filter can remove
    /// generated requests. Paste uses pointer position or viewport center; search
    /// opens at viewport center. Duplicate uses offset `(20, 20)`, while nudge uses
    /// `max(grid_unit, 1)` and fast nudge multiplies by `10`.
    ///
    /// Cut orders clipboard-session work before graph deletion; applying that sequence
    /// atomically remains external. Cancel targets only the highest-priority live
    /// interaction. This reducer does not replace publication authorization or
    /// current-owner settlement.
    pub fn action_intents(&mut self, action_id: ActionId, context: NodeFlowActionContext<'_>) -> Vec<NodeEditorIntent> {
        let position = context.pointer_position.unwrap_or(context.viewport_center);
        let grid_unit = context.grid_unit.max(1.0);
        let mut intents = Vec::new();

        match action_id {
            ActionId::NODE_FLOW_DELETE_SELECTED => {
                if let Some(transaction) = selection_delete_transaction(&context.session.selection) {
                    intents.push(NodeEditorIntent::Graph(transaction));
                }
            }
            ActionId::NODE_FLOW_SELECT_ALL => {
                intents.push(NodeEditorIntent::Session(SessionIntent::Selection(SelectionIntent::SelectAll)));
            }
            ActionId::NODE_FLOW_DUPLICATE_SELECTED => {
                if let Some(transaction) = selection_duplicate_transaction(&context.session.selection, (20.0, 20.0)) {
                    intents.push(NodeEditorIntent::Graph(transaction));
                }
            }
            ActionId::NODE_FLOW_COPY_SELECTED => {
                intents.push(NodeEditorIntent::Session(SessionIntent::Selection(SelectionIntent::CopySelected)));
            }
            ActionId::NODE_FLOW_PASTE => {
                if let Some(clipboard) = &context.session.clipboard {
                    if let Some(transaction) = clipboard_paste_transaction(context.document, clipboard, position) {
                        intents.push(NodeEditorIntent::Graph(transaction));
                    }
                }
            }
            ActionId::NODE_FLOW_CUT_SELECTED => {
                // Clipboard-session work precedes the separate graph-deletion request.
                intents.push(NodeEditorIntent::Session(SessionIntent::Selection(SelectionIntent::CutSelected)));
                if let Some(transaction) = selection_delete_transaction(&context.session.selection) {
                    intents.push(NodeEditorIntent::Graph(transaction));
                }
            }
            ActionId::NODE_FLOW_UNDO => intents.push(NodeEditorIntent::Undo),
            ActionId::NODE_FLOW_REDO => intents.push(NodeEditorIntent::Redo),
            ActionId::NODE_FLOW_OPEN_SEARCH => {
                intents.push(NodeEditorIntent::Session(SessionIntent::Search(NodeSearchIntent::Open {
                    position:      context.viewport_center,
                    dangling_wire: None,
                })));
            }
            ActionId::NODE_FLOW_CANCEL => {
                intents.extend(cancel_action_intents(context.session));
            }
            ActionId::NODE_FLOW_ZOOM_TO_FIT => {
                if let Some(projection) = context.projection {
                    if let Some(intent) = self.zoom_to_fit_intent(context.session, projection) {
                        intents.push(NodeEditorIntent::Session(intent));
                    }
                }
            }
            ActionId::NODE_FLOW_RESET_VIEW => {
                intents.push(NodeEditorIntent::Session(self.reset_view_intent(context.session)));
            }
            ActionId::NODE_FLOW_ZOOM_IN => {
                intents.push(NodeEditorIntent::Session(self.zoom_in_intent(context.session)));
            }
            ActionId::NODE_FLOW_ZOOM_OUT => {
                intents.push(NodeEditorIntent::Session(self.zoom_out_intent(context.session)));
            }
            ActionId::NODE_FLOW_NUDGE_LEFT => {
                push_nudge_intent(&mut intents, context.document, context.session, (-grid_unit, 0.0));
            }
            ActionId::NODE_FLOW_NUDGE_RIGHT => {
                push_nudge_intent(&mut intents, context.document, context.session, (grid_unit, 0.0));
            }
            ActionId::NODE_FLOW_NUDGE_UP => {
                push_nudge_intent(&mut intents, context.document, context.session, (0.0, -grid_unit));
            }
            ActionId::NODE_FLOW_NUDGE_DOWN => {
                push_nudge_intent(&mut intents, context.document, context.session, (0.0, grid_unit));
            }
            ActionId::NODE_FLOW_NUDGE_LEFT_FAST => {
                push_nudge_intent(&mut intents, context.document, context.session, (-grid_unit * 10.0, 0.0));
            }
            ActionId::NODE_FLOW_NUDGE_RIGHT_FAST => {
                push_nudge_intent(&mut intents, context.document, context.session, (grid_unit * 10.0, 0.0));
            }
            ActionId::NODE_FLOW_NUDGE_UP_FAST => {
                push_nudge_intent(&mut intents, context.document, context.session, (0.0, -grid_unit * 10.0));
            }
            ActionId::NODE_FLOW_NUDGE_DOWN_FAST => {
                push_nudge_intent(&mut intents, context.document, context.session, (0.0, grid_unit * 10.0));
            }
            _ => {}
        }

        if self.config.read_only {
            intents.retain(read_only_allows_intent);
        }

        intents
    }

    fn zoom_by_intent(&mut self, session: &NodeEditorSession, factor: f64) -> SessionIntent {
        let mut viewport = session.viewport;
        let zoom = viewport.transform.zoom * factor;
        self.canvas.zoom_to(&mut viewport, zoom);
        let _ = self.canvas.take_intents();
        SessionIntent::SetViewport(viewport)
    }

    fn node_flow_grid_unit(&self) -> f64 {
        if self.config.snap_to_grid { self.canvas.grid().base_spacing.max(1.0) } else { 1.0 }
    }
}

impl Default for NodeFlowCoordinator {
    /// Creates the default model coordinator as with [`Self::new`].
    fn default() -> Self {
        Self::new()
    }
}

/// Borrowed current owner inputs for explicit projection construction.
#[derive(Debug, Clone, Copy)]
pub struct NodeFlowInputs<'a> {
    /// Current graph document, borrowed read-only.
    pub document:          &'a NodeGraphDocument,
    /// Current editor session, borrowed read-only.
    pub session:           &'a NodeEditorSession,
    /// External node-type definitions.
    pub catalog:           &'a NodeTypeCatalog,
    /// External directional port-type compatibility.
    pub port_registry:     &'a PortTypeRegistry,
    /// Optional owner-supplied appearances, applied after selection states.
    pub execution_overlay: Option<&'a ExecutionOverlay>,
}

/// Caller-supplied appearance overlay, without execution, observation or automatic revision updates.
#[derive(Debug, Clone, Default)]
pub struct ExecutionOverlay {
    /// Node appearance overrides applied after selected states.
    pub node_states: HashMap<u64, NodeVisualState>,
    /// Wire appearance overrides applied after selected states.
    pub wire_states: HashMap<u64, WireVisualState>,
}

/// Owned session/proposal diagnostics, without `Display` or standard error trait implementations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeEditorSessionError {
    /// An endpoint node does not exist.
    UnknownNode {
        /// Missing graph node ID.
        node_id: u64,
    },
    /// An endpoint node's type is absent from the catalog.
    UnknownNodeType {
        /// Affected node ID.
        node_id: u64,
        /// Unresolved catalog type ID.
        type_id: u64,
    },
    /// The requested endpoint cannot be resolved in its selected catalog list.
    UnknownPort {
        /// Unresolved raw endpoint.
        endpoint: PortEndpoint,
    },
    /// An endpoint payload does not have the direction required by this proposal.
    InvalidDirection {
        /// Rejected raw endpoint.
        endpoint: PortEndpoint,
    },
    /// Directional registry compatibility rejects this endpoint pair.
    IncompatiblePorts {
        /// Proposed output endpoint.
        from: PortEndpoint,
        /// Proposed input endpoint.
        to:   PortEndpoint,
    },
    /// An update or commit was requested without an active wire drag.
    NoWireDrag,
}

/// Result of attempting to append an intent to the coordinator's local queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeFlowIntentStatus {
    /// The intent was queued, without application or execution.
    Accepted,
    /// The configured read-only matrix refused the intent.
    RejectedReadOnly,
}

/// Projection-construction failure wrapped by the coordinator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeFlowBuildError {
    /// The underlying node-graph projection diagnostic.
    Projection(NodeGraphProjectionError),
}

/// Borrowed owner data and raw coordinates used to reduce an admitted command to proposals.
#[derive(Debug, Clone, Copy)]
pub struct NodeFlowActionContext<'a> {
    /// Current editor session.
    pub session:          &'a NodeEditorSession,
    /// Current graph document.
    pub document:         &'a NodeGraphDocument,
    /// Optional current Canvas projection for projection-dependent commands.
    pub projection:       Option<&'a CanvasProjection>,
    /// Optional command position, preferred over viewport center where applicable.
    pub pointer_position: Option<WorldPoint>,
    /// Fallback world position for command proposals.
    pub viewport_center:  WorldPoint,
    /// Raw nudge unit; command reduction applies `max(1.0)` and fast commands multiply by `10`.
    pub grid_unit:        f64,
}

impl From<NodeGraphProjectionError> for NodeFlowBuildError {
    /// Wraps the projection diagnostic without changing it.
    fn from(value: NodeGraphProjectionError) -> Self {
        Self::Projection(value)
    }
}

fn node_flow_binding_registry() -> BindingRegistry {
    let mut registry = BindingRegistry::new();
    for binding in node_flow_default_bindings() {
        registry.add(binding);
    }
    registry
}

/// Creates the twenty-six local default bindings for twenty-two unit commands in their existing order.
///
/// The returned table supplies mappings, without Capture routing or action authorization.
pub fn node_flow_default_bindings() -> Vec<Binding> {
    vec![
        node_flow_key_binding(KeyCode::Delete, ActionId::NODE_FLOW_DELETE_SELECTED),
        node_flow_key_binding(KeyCode::Backspace, ActionId::NODE_FLOW_DELETE_SELECTED),
        node_flow_shortcut_binding(Shortcut::platform_command(KeyCode::Character('a'), false), ActionId::NODE_FLOW_SELECT_ALL),
        node_flow_shortcut_binding(Shortcut::platform_command(KeyCode::Character('d'), false), ActionId::NODE_FLOW_DUPLICATE_SELECTED),
        node_flow_shortcut_binding(Shortcut::platform_command(KeyCode::Character('c'), false), ActionId::NODE_FLOW_COPY_SELECTED),
        node_flow_shortcut_binding(Shortcut::platform_command(KeyCode::Character('v'), false), ActionId::NODE_FLOW_PASTE),
        node_flow_shortcut_binding(Shortcut::platform_command(KeyCode::Character('x'), false), ActionId::NODE_FLOW_CUT_SELECTED),
        node_flow_shortcut_binding(Shortcut::platform_command(KeyCode::Character('z'), false), ActionId::NODE_FLOW_UNDO),
        node_flow_shortcut_binding(Shortcut::platform_command(KeyCode::Character('y'), false), ActionId::NODE_FLOW_REDO),
        node_flow_shortcut_binding(Shortcut::platform_command(KeyCode::Character('z'), true), ActionId::NODE_FLOW_REDO),
        node_flow_key_binding(KeyCode::Tab, ActionId::NODE_FLOW_OPEN_SEARCH),
        node_flow_key_binding(KeyCode::Escape, ActionId::NODE_FLOW_CANCEL),
        node_flow_key_binding(KeyCode::Character('f'), ActionId::NODE_FLOW_ZOOM_TO_FIT),
        node_flow_key_binding(KeyCode::Home, ActionId::NODE_FLOW_RESET_VIEW),
        node_flow_key_binding(KeyCode::Character('0'), ActionId::NODE_FLOW_RESET_VIEW),
        node_flow_key_binding(KeyCode::Character('+'), ActionId::NODE_FLOW_ZOOM_IN),
        node_flow_key_binding(KeyCode::Character('='), ActionId::NODE_FLOW_ZOOM_IN),
        node_flow_key_binding(KeyCode::Character('-'), ActionId::NODE_FLOW_ZOOM_OUT),
        node_flow_key_binding(KeyCode::Left, ActionId::NODE_FLOW_NUDGE_LEFT),
        node_flow_key_binding(KeyCode::Right, ActionId::NODE_FLOW_NUDGE_RIGHT),
        node_flow_key_binding(KeyCode::Up, ActionId::NODE_FLOW_NUDGE_UP),
        node_flow_key_binding(KeyCode::Down, ActionId::NODE_FLOW_NUDGE_DOWN),
        node_flow_shift_key_binding(KeyCode::Left, ActionId::NODE_FLOW_NUDGE_LEFT_FAST),
        node_flow_shift_key_binding(KeyCode::Right, ActionId::NODE_FLOW_NUDGE_RIGHT_FAST),
        node_flow_shift_key_binding(KeyCode::Up, ActionId::NODE_FLOW_NUDGE_UP_FAST),
        node_flow_shift_key_binding(KeyCode::Down, ActionId::NODE_FLOW_NUDGE_DOWN_FAST),
    ]
}

fn node_flow_key_binding(key: KeyCode, action_id: ActionId) -> Binding {
    Binding {
        pattern: InputPattern::key_only(key),
        action_id,
        layer: BindingLayer::App,
        priority: BindingPriority::Normal,
        tag: Some("node_flow"),
    }
}

fn node_flow_shift_key_binding(key: KeyCode, action_id: ActionId) -> Binding {
    Binding {
        pattern: InputPattern {
            key:   key.into(),
            ctrl:  false,
            alt:   false,
            shift: true,
            meta:  false,
        },
        action_id,
        layer: BindingLayer::App,
        priority: BindingPriority::Normal,
        tag: Some("node_flow"),
    }
}

fn node_flow_shortcut_binding(shortcut: Shortcut, action_id: ActionId) -> Binding {
    Binding {
        pattern: InputPattern::from(&shortcut),
        action_id,
        layer: BindingLayer::App,
        priority: BindingPriority::Normal,
        tag: Some("node_flow"),
    }
}

impl Default for NodeEditorSession {
    /// Creates a default viewport, empty selection, Select tool, no active optional sessions/clipboard and revision zero.
    fn default() -> Self {
        Self {
            viewport:     CanvasViewportState::default(),
            selection:    SelectionSet::default(),
            active_tool:  NodeEditorTool::Select,
            drag:         None,
            frame_resize: None,
            wire_drag:    None,
            rubber_band:  None,
            search:       None,
            inline_edit:  None,
            clipboard:    None,
            revision:     SessionRevision::default(),
        }
    }
}

impl NodeEditorSession {
    /// Creates the default session state, as with [`Self::default`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies session selection/preview/clipboard effects and always increments revision.
    ///
    /// Graph-work variants do not mutate a graph here. Copy and Cut store supported
    /// graph IDs only. BeginMove starts with no frame captures; a separate frame-drag
    /// helper captures membership. Even ineffective requests increment revision.
    pub fn apply_selection_intent(&mut self, intent: SelectionIntent, projection: &CanvasProjection) {
        match intent {
            SelectionIntent::Replace(entity) => self.selection.replace(entity),
            SelectionIntent::Toggle(entity) => self.selection.toggle(entity),
            SelectionIntent::SelectAll => self.selection.select_all(projection),
            SelectionIntent::Clear => self.selection.clear(),
            SelectionIntent::RubberBandCommit { rect, additive } => {
                self.selection.rubber_band_commit(projection, rect, additive);
                self.rubber_band = None;
            }
            SelectionIntent::BeginMove { anchor, primary } => {
                let mut entities = self.selection.entities.clone();
                if !entities.contains(&primary) && is_selectable_entity(primary) {
                    entities = vec![primary];
                    self.selection.replace(primary);
                }

                self.drag = Some(DragSession {
                    anchor,
                    primary,
                    entities,
                    delta: (0.0, 0.0),
                    frame_captures: Vec::new(),
                });
            }
            SelectionIntent::UpdateMove { delta } => {
                if let Some(drag) = &mut self.drag {
                    drag.delta = delta;
                }
            }
            SelectionIntent::CancelMove | SelectionIntent::CommitMove => {
                self.drag = None;
            }
            SelectionIntent::CopySelected => {
                self.clipboard = Some(NodeClipboard {
                    entities: self.selection.graph_entities(),
                });
            }
            SelectionIntent::CutSelected => {
                self.clipboard = Some(NodeClipboard {
                    entities: self.selection.graph_entities(),
                });
            }
            SelectionIntent::DeleteSelected | SelectionIntent::DuplicateSelected | SelectionIntent::PasteClipboard { .. } => {}
        }

        // Every request advances revision, including graph-work no-ops in this handler.
        self.bump_revision();
    }

    /// Captures selected projected frames' member IDs once, sorts captures by frame ID and starts a zero-delta drag.
    ///
    /// If the primary was not selected, selection is replaced before its projected
    /// frame is checked. A `false` result can therefore leave changed selection
    /// without a revision increment. Success stores the captured IDs and bumps
    /// revision; later movement reads current document positions.
    pub fn begin_frame_drag(&mut self, anchor: WorldPoint, primary_frame_id: u64, frames: &[FrameProjection]) -> bool {
        let primary = CanvasEntityId::Frame(primary_frame_id);
        let mut entities = self.selection.entities.clone();

        // Selection can change before the later projected-frame availability check.
        if !entities.contains(&primary) {
            entities = vec![primary];
            self.selection.replace(primary);
        }

        // Capture supplied memberships once; the drag retains IDs rather than positions.
        let selected_frame_ids: HashSet<u64> = entities
            .iter()
            .filter_map(|entity| match *entity {
                CanvasEntityId::Frame(id) => Some(id),
                _ => None,
            })
            .collect();
        let mut frame_captures: Vec<FrameDragCapture> = frames
            .iter()
            .filter(|frame| selected_frame_ids.contains(&frame.id))
            .map(|frame| FrameDragCapture {
                frame_id: frame.id,
                node_ids: frame.contained_nodes.clone(),
            })
            .collect();
        frame_captures.sort_by_key(|capture| capture.frame_id);

        // The primary must be represented by the supplied projected frame captures.
        if !frame_captures.iter().any(|capture| capture.frame_id == primary_frame_id) {
            return false;
        }

        self.drag = Some(DragSession {
            anchor,
            primary,
            entities,
            delta: (0.0, 0.0),
            frame_captures,
        });
        self.bump_revision();

        true
    }

    /// Checks positive size, selects the frame ID and stores original/current size, then bumps revision.
    ///
    /// No node/frame liveness or general finite-value validation is performed.
    pub fn begin_frame_resize(&mut self, frame_id: u64, original_size: (f64, f64)) -> bool {
        if !valid_frame_size(original_size) {
            return false;
        }

        self.selection.replace(CanvasEntityId::Frame(frame_id));
        self.frame_resize = Some(FrameResizeSession {
            frame_id,
            original_size,
            current_size: original_size,
        });
        self.bump_revision();

        true
    }

    /// Replaces an active preview size and bumps revision when both components are positive.
    ///
    /// Returns `false` for invalid size or no active preview; equality is not filtered.
    pub fn update_frame_resize(&mut self, new_size: (f64, f64)) -> bool {
        // Size positivity is independent of active-preview presence.
        if !valid_frame_size(new_size) {
            return false;
        }

        // An update also requires an active preview.
        let Some(resize) = &mut self.frame_resize else {
            return false;
        };

        resize.current_size = new_size;
        self.bump_revision();

        true
    }

    /// Clears an existing frame-resize preview and bumps revision only when one was present.
    pub fn cancel_frame_resize(&mut self) {
        if self.frame_resize.take().is_some() {
            self.bump_revision();
        }
    }

    /// Takes the preview, proposes a transaction against the current document and bumps revision even when the proposal is `None`.
    pub fn commit_frame_resize(&mut self, document: &NodeGraphDocument) -> Option<GraphTransaction> {
        let resize = self.frame_resize.take()?;
        let transaction = frame_resize_transaction(document, &resize);
        self.bump_revision();

        transaction
    }

    /// Starts or replaces a band at `start` and bumps revision.
    pub fn begin_rubber_band(&mut self, start: WorldPoint, additive: bool) {
        self.rubber_band = Some(RubberBandSession {
            start,
            current: start,
            additive,
        });
        self.bump_revision();
    }

    /// Updates the current endpoint and bumps revision only when a band exists.
    pub fn update_rubber_band(&mut self, current: WorldPoint) {
        if let Some(rubber_band) = &mut self.rubber_band {
            rubber_band.current = current;
            self.bump_revision();
        }
    }

    /// Clears an existing band and bumps revision only when one was present.
    pub fn cancel_rubber_band(&mut self) {
        if self.rubber_band.take().is_some() {
            self.bump_revision();
        }
    }

    /// Resolves the catalog endpoint and stores a new connection or reroute preview.
    ///
    /// An output starts an output drag. An input uses the first matching current
    /// incoming connection in hash-map order for reroute, or starts an input drag
    /// when none matches. Success bumps revision without graph mutation.
    pub fn begin_wire_drag(
        &mut self,
        document: &NodeGraphDocument,
        catalog: &NodeTypeCatalog,
        endpoint: PortEndpoint,
        cursor: WorldPoint,
    ) -> Result<(), NodeEditorSessionError> {
        let definition = port_definition(document, catalog, endpoint)?;

        let origin = match definition.direction {
            PortDirection::Output => WireDragOrigin::Output(endpoint),
            PortDirection::Input => {
                let reroute_connection = document
                    .connections_for_port(endpoint.node_id, endpoint.port_id)
                    .into_iter()
                    .find(|connection| connection.to_node == endpoint.node_id && connection.to_port == endpoint.port_id);

                if let Some(connection) = reroute_connection {
                    WireDragOrigin::Reroute {
                        connection_id:  connection.id,
                        output:         PortEndpoint {
                            node_id:   connection.from_node,
                            port_id:   connection.from_port,
                            direction: PortDirection::Output,
                        },
                        original_input: endpoint,
                    }
                } else {
                    WireDragOrigin::Input(endpoint)
                }
            }
        };

        self.wire_drag = Some(WireDragSession {
            origin,
            cursor,
            snapped_port: None,
        });
        self.bump_revision();

        Ok(())
    }

    /// Stores the raw cursor and optional snapped endpoint, then bumps revision.
    ///
    /// Returns `NoWireDrag` when no connection preview exists.
    pub fn update_wire_drag(&mut self, cursor: WorldPoint, snapped_port: Option<PortEndpoint>) -> Result<(), NodeEditorSessionError> {
        let Some(wire_drag) = &mut self.wire_drag else {
            return Err(NodeEditorSessionError::NoWireDrag);
        };

        wire_drag.cursor = cursor;
        wire_drag.snapped_port = snapped_port;
        self.bump_revision();

        Ok(())
    }

    /// Takes the current drag before building a connection proposal.
    ///
    /// A proposal error leaves the drag consumed and returns before revision is
    /// bumped. A successful proposal result, including `None`, bumps revision.
    /// No graph transaction is applied here; no active drag returns `NoWireDrag`.
    pub fn commit_wire_drag(
        &mut self,
        document: &NodeGraphDocument,
        catalog: &NodeTypeCatalog,
        registry: &PortTypeRegistry,
        target: Option<PortEndpoint>,
    ) -> Result<Option<GraphTransaction>, NodeEditorSessionError> {
        let Some(wire_drag) = self.wire_drag.take() else {
            return Err(NodeEditorSessionError::NoWireDrag);
        };

        // The drag is already consumed if proposal validation returns an error.
        let transaction = wire_drag_transaction(document, catalog, registry, &wire_drag, target)?;

        self.bump_revision();

        Ok(transaction)
    }

    /// Clears an existing wire preview and bumps revision only when one was present.
    pub fn cancel_wire_drag(&mut self) {
        if self.wire_drag.take().is_some() {
            self.bump_revision();
        }
    }

    /// Starts or replaces search with an empty query, index zero and supplied position/connection context, then bumps revision.
    pub fn open_search(&mut self, position: WorldPoint, dangling_wire: Option<DanglingWireContext>) {
        self.search = Some(NodeSearchSession {
            position,
            query: String::new(),
            selected_index: 0,
            dangling_wire,
        });
        self.bump_revision();
    }

    /// Replaces an open query, resets its index to zero and bumps revision; a closed search is unchanged.
    pub fn update_search_query(&mut self, query: impl Into<String>) {
        if let Some(search) = &mut self.search {
            search.query = query.into();
            search.selected_index = 0;
            self.bump_revision();
        }
    }

    /// Moves an open cursor using the caller's current result count, then bumps revision.
    ///
    /// Zero results resets an open cursor to zero. Previous wraps zero; Next uses
    /// ordinary increment and modulo. Arbitrary invalid public indices are not
    /// universally normalized.
    pub fn move_search_cursor(&mut self, delta: SearchCursorDelta, result_count: usize) {
        if result_count == 0 {
            if let Some(search) = &mut self.search {
                search.selected_index = 0;
                self.bump_revision();
            }
            return;
        }

        if let Some(search) = &mut self.search {
            search.selected_index = match delta {
                SearchCursorDelta::Previous => search.selected_index.checked_sub(1).unwrap_or(result_count - 1),
                SearchCursorDelta::Next => (search.selected_index + 1) % result_count,
            };
            self.bump_revision();
        }
    }

    /// Clears an existing search and bumps revision only when one was present.
    pub fn close_search(&mut self) {
        if self.search.take().is_some() {
            self.bump_revision();
        }
    }

    /// Stores a title draft for Node or Frame kinds and bumps revision, without checking target liveness.
    ///
    /// Other entity kinds return `false`.
    pub fn begin_inline_edit(&mut self, entity: CanvasEntityId, draft: impl Into<String>) -> bool {
        if !matches!(entity, CanvasEntityId::Node(_) | CanvasEntityId::Frame(_)) {
            return false;
        }

        self.inline_edit = Some(InlineEditSession { entity, draft: draft.into() });
        self.bump_revision();

        true
    }

    /// Replaces an existing draft and bumps revision, returning `false` if no draft exists.
    pub fn update_inline_edit(&mut self, draft: impl Into<String>) -> bool {
        let Some(inline_edit) = &mut self.inline_edit else {
            return false;
        };

        inline_edit.draft = draft.into();
        self.bump_revision();

        true
    }

    /// Clears an existing title draft and bumps revision only when one was present.
    pub fn cancel_inline_edit(&mut self) {
        if self.inline_edit.take().is_some() {
            self.bump_revision();
        }
    }

    /// Takes the draft and proposes a changed-title transaction against the current document.
    ///
    /// Bumps revision even for a `None` proposal; no document mutation occurs.
    pub fn commit_inline_edit(&mut self, document: &NodeGraphDocument) -> Option<GraphTransaction> {
        let inline_edit = self.inline_edit.take()?;
        let transaction = inline_edit_transaction(document, &inline_edit);
        self.bump_revision();

        transaction
    }

    /// Reads the supplied results at the open search's raw index and returns the chosen create variant.
    ///
    /// Missing search/result returns `None`; it does not close search or create a node.
    pub fn commit_selected_search_result(&self, results: &[NodeSearchEntry]) -> Option<NodeSearchCommit> {
        let search = self.search.as_ref()?;
        let entry = results.get(search.selected_index)?;

        Some(match search.dangling_wire {
            Some(dangling_wire) => NodeSearchCommit::CreateAndConnect {
                type_id: entry.type_id,
                dangling_wire,
            },
            None => NodeSearchCommit::Create { type_id: entry.type_id },
        })
    }

    /// Builds fresh preview inputs using the session revision as salt.
    ///
    /// Captured frame/member offsets are followed by explicit drag offsets, selected
    /// appearances and the active resize override. Execution node/wire appearances
    /// are applied last and can replace selection appearance. External overlay
    /// changes do not automatically advance this session revision.
    pub fn projection_state(&self, execution: Option<&ExecutionOverlay>) -> NodeGraphProjectionState {
        let mut state = NodeGraphProjectionState::default();
        state.revision_salt = self.revision.0;

        if let Some(drag) = &self.drag {
            for capture in &drag.frame_captures {
                state.frame_offsets.insert(capture.frame_id, drag.delta);
                for node_id in &capture.node_ids {
                    state.node_offsets.insert(*node_id, drag.delta);
                }
            }

            // Explicit entities follow the captured frame-member offsets.
            for entity in &drag.entities {
                match *entity {
                    CanvasEntityId::Node(id) => {
                        state.node_offsets.insert(id, drag.delta);
                    }
                    CanvasEntityId::Frame(id) => {
                        state.frame_offsets.insert(id, drag.delta);
                    }
                    CanvasEntityId::Wire(_) | CanvasEntityId::Port { .. } | CanvasEntityId::Annotation(_) | CanvasEntityId::Custom(_) => {}
                }
            }
        }

        for entity in &self.selection.entities {
            match *entity {
                CanvasEntityId::Node(id) => {
                    state.node_states.insert(id, NodeVisualState::Selected);
                }
                CanvasEntityId::Wire(id) => {
                    state.wire_states.insert(id, WireVisualState::Selected);
                }
                CanvasEntityId::Frame(id) => {
                    state.frame_states.insert(id, FrameVisualState::Selected);
                }
                CanvasEntityId::Port { .. } | CanvasEntityId::Annotation(_) | CanvasEntityId::Custom(_) => {}
            }
        }

        // Resize appearance supersedes a selected frame's appearance.
        if let Some(resize) = &self.frame_resize {
            state.frame_size_overrides.insert(resize.frame_id, resize.current_size);
            state.frame_states.insert(resize.frame_id, FrameVisualState::Resizing);
        }

        // External execution appearances are applied last for nodes and wires.
        if let Some(execution) = execution {
            state.node_states.extend(execution.node_states.clone());
            state.wire_states.extend(execution.wire_states.clone());
        }

        state
    }

    /// Uses default projection geometry plus configured wire style and arrowhead hint, without mutating graph or session.
    pub fn projection_config(&self, config: &NodeFlowConfig) -> NodeGraphProjectionConfig {
        NodeGraphProjectionConfig {
            geometry:        NodeGraphProjectionConfig::default().geometry,
            wire_style:      config.wire_style,
            show_arrowheads: config.show_arrowheads,
        }
    }

    fn bump_revision(&mut self) {
        self.revision.0 += 1;
    }
}

impl SelectionSet {
    /// Replaces selection/anchor with one Node, Wire or Frame; unsupported kinds leave existing state unchanged.
    pub fn replace(&mut self, entity: CanvasEntityId) {
        if is_selectable_entity(entity) {
            self.entities = vec![entity];
            self.anchor = Some(entity);
        }
    }

    /// Removes the first matching supported value or appends it, updating the anchor by the current rules.
    ///
    /// Raw duplicates beyond the removed occurrence remain; unsupported kinds are ignored.
    pub fn toggle(&mut self, entity: CanvasEntityId) {
        if !is_selectable_entity(entity) {
            return;
        }

        if let Some(index) = self.entities.iter().position(|selected| *selected == entity) {
            self.entities.remove(index);
            if self.anchor == Some(entity) {
                self.anchor = self.entities.first().copied();
            }
        } else {
            self.entities.push(entity);
            self.anchor = Some(entity);
        }
    }

    /// Clears all selection values and the anchor.
    pub fn clear(&mut self) {
        self.entities.clear();
        self.anchor = None;
    }

    /// Copies selectable entities in projection order and anchors the first, without deduplication or document-liveness checks.
    pub fn select_all(&mut self, projection: &CanvasProjection) {
        self.entities = selectable_entities(projection);
        self.anchor = self.entities.first().copied();
    }

    /// Queries current projection bounds and replaces or extends selection with supported hits.
    ///
    /// Additive mode avoids adding existing values; replacement preserves returned order and duplicates. The first stored value becomes the anchor.
    pub fn rubber_band_commit(&mut self, projection: &CanvasProjection, rect: WorldRect, additive: bool) {
        let hits: Vec<CanvasEntityId> = projection
            .in_region(&rect)
            .into_iter()
            .map(|item| item.id)
            .filter(|entity| is_selectable_entity(*entity))
            .collect();

        // Additive mode skips existing values; replacement retains query order.
        if additive {
            for entity in hits {
                if !self.entities.contains(&entity) {
                    self.entities.push(entity);
                }
            }
        } else {
            self.entities = hits;
        }

        self.anchor = self.entities.first().copied();
    }

    /// Converts supported selection kinds to graph IDs, keeping first occurrences and skipping unsupported values.
    ///
    /// This performs no document-liveness query.
    pub fn graph_entities(&self) -> Vec<GraphEntityId> {
        // Preserve the first supported occurrence without borrowing graph data.
        let mut graph_entities = Vec::new();
        let mut seen = HashSet::new();
        for entity in &self.entities {
            let graph_entity = match *entity {
                CanvasEntityId::Node(id) => GraphEntityId::Node(id),
                CanvasEntityId::Wire(id) => GraphEntityId::Connection(id),
                CanvasEntityId::Frame(id) => GraphEntityId::Frame(id),
                CanvasEntityId::Port { .. } | CanvasEntityId::Annotation(_) | CanvasEntityId::Custom(_) => continue,
            };

            if seen.insert(graph_entity) {
                graph_entities.push(graph_entity);
            }
        }

        graph_entities
    }
}

#[derive(Debug, Clone, Copy)]
struct SnapCandidate {
    axis:            AlignmentGuideAxis,
    correction:      f64,
    target_position: f64,
    moving_rect:     WorldRect,
    target_rect:     WorldRect,
}

#[derive(Debug, Clone, Copy)]
struct StructuralGuideCandidate {
    axis:        AlignmentGuideAxis,
    position:    f64,
    distance:    f64,
    moving_rect: WorldRect,
    target_rect: WorldRect,
}

/// Returns a pure snap/guide proposal over the supplied world rectangles.
///
/// Disabled snapping, nonpositive tolerance or empty inputs returns the requested
/// delta without guides. Per axis, the first candidate with strictly least
/// absolute correction within inclusive tolerance wins. Structural guides exclude
/// active positions within `0.001`, keep nearest representatives, sort by distance
/// and apply the per-axis cap. Guide spans extend the combined extents by `24`
/// at each end. Raw floats are not generally validated; no model is mutated.
pub fn resolve_alignment_snap(moving: &[WorldRect], stationary: &[WorldRect], requested_delta: (f64, f64), config: AlignmentSnapConfig) -> AlignmentSnapResult {
    if !config.enabled || config.tolerance <= 0.0 || moving.is_empty() || stationary.is_empty() {
        return AlignmentSnapResult {
            delta:  requested_delta,
            guides: Vec::new(),
        };
    }

    let mut best_vertical: Option<SnapCandidate> = None;
    let mut best_horizontal: Option<SnapCandidate> = None;

    for moving_rect in moving {
        let translated = translate_rect(*moving_rect, requested_delta);
        for target_rect in stationary {
            for moving_x in snap_x_positions(translated, config) {
                for target_x in snap_x_positions(*target_rect, config) {
                    let correction = target_x - moving_x;
                    if correction.abs() <= config.tolerance {
                        update_snap_candidate(
                            &mut best_vertical,
                            SnapCandidate {
                                axis: AlignmentGuideAxis::Vertical,
                                correction,
                                target_position: target_x,
                                moving_rect: *moving_rect,
                                target_rect: *target_rect,
                            },
                        );
                    }
                }
            }

            for moving_y in snap_y_positions(translated, config) {
                for target_y in snap_y_positions(*target_rect, config) {
                    let correction = target_y - moving_y;
                    if correction.abs() <= config.tolerance {
                        update_snap_candidate(
                            &mut best_horizontal,
                            SnapCandidate {
                                axis: AlignmentGuideAxis::Horizontal,
                                correction,
                                target_position: target_y,
                                moving_rect: *moving_rect,
                                target_rect: *target_rect,
                            },
                        );
                    }
                }
            }
        }
    }

    let resolved_delta = (
        requested_delta.0 + best_vertical.map_or(0.0, |candidate| candidate.correction),
        requested_delta.1 + best_horizontal.map_or(0.0, |candidate| candidate.correction),
    );

    let mut guides = Vec::new();
    // Emit the chosen vertical correction, when present.
    if let Some(candidate) = best_vertical {
        guides.push(alignment_guide(candidate, resolved_delta, AlignmentGuideRole::ActiveSnap));
    }

    // Emit the horizontal correction independently.
    if let Some(candidate) = best_horizontal {
        guides.push(alignment_guide(candidate, resolved_delta, AlignmentGuideRole::ActiveSnap));
    }

    // Structural guides add context after active corrections are fixed.
    append_structural_guides(
        &mut guides,
        moving,
        stationary,
        resolved_delta,
        config,
        best_vertical.map(|candidate| candidate.target_position),
        best_horizontal.map(|candidate| candidate.target_position),
    );

    AlignmentSnapResult { delta: resolved_delta, guides }
}

fn update_snap_candidate(current: &mut Option<SnapCandidate>, candidate: SnapCandidate) {
    // Strict improvement retains the first candidate on equal corrections.
    let replace = current
        .as_ref()
        .map(|current| candidate.correction.abs() < current.correction.abs())
        .unwrap_or(true);

    if replace {
        *current = Some(candidate);
    }
}

fn append_structural_guides(
    guides: &mut Vec<AlignmentGuide>,
    moving: &[WorldRect],
    stationary: &[WorldRect],
    resolved_delta: (f64, f64),
    config: AlignmentSnapConfig,
    active_vertical: Option<f64>,
    active_horizontal: Option<f64>,
) {
    if !config.structural_guides || config.structural_guides_per_axis == 0 || config.structural_guide_radius <= 0.0 {
        return;
    }

    let mut vertical = Vec::new();
    let mut horizontal = Vec::new();

    for moving_rect in moving {
        let translated = translate_rect(*moving_rect, resolved_delta);
        let moving_x_positions = snap_x_positions(translated, config);
        let moving_y_positions = snap_y_positions(translated, config);

        for target_rect in stationary {
            for target_x in snap_x_positions(*target_rect, config) {
                // Active x positions do not receive a structural duplicate.
                if active_vertical.map_or(false, |position| same_guide_position(position, target_x)) {
                    continue;
                }

                // The nearest eligible x position must be within the configured radius.
                if let Some(distance) = nearest_position_distance(target_x, &moving_x_positions) {
                    if distance <= config.structural_guide_radius {
                        update_structural_candidate(
                            &mut vertical,
                            StructuralGuideCandidate {
                                axis: AlignmentGuideAxis::Vertical,
                                position: target_x,
                                distance,
                                moving_rect: *moving_rect,
                                target_rect: *target_rect,
                            },
                        );
                    }
                }
            }

            for target_y in snap_y_positions(*target_rect, config) {
                // Active y positions do not receive a structural duplicate.
                if active_horizontal.map_or(false, |position| same_guide_position(position, target_y)) {
                    continue;
                }

                // The nearest eligible y position must be within the configured radius.
                if let Some(distance) = nearest_position_distance(target_y, &moving_y_positions) {
                    if distance <= config.structural_guide_radius {
                        update_structural_candidate(
                            &mut horizontal,
                            StructuralGuideCandidate {
                                axis: AlignmentGuideAxis::Horizontal,
                                position: target_y,
                                distance,
                                moving_rect: *moving_rect,
                                target_rect: *target_rect,
                            },
                        );
                    }
                }
            }
        }
    }

    push_structural_guides(guides, &mut vertical, resolved_delta, config);
    push_structural_guides(guides, &mut horizontal, resolved_delta, config);
}

fn update_structural_candidate(candidates: &mut Vec<StructuralGuideCandidate>, candidate: StructuralGuideCandidate) {
    if let Some(existing) = candidates
        .iter_mut()
        .find(|existing| existing.axis == candidate.axis && same_guide_position(existing.position, candidate.position))
    {
        if candidate.distance < existing.distance {
            *existing = candidate;
        }
        return;
    }

    candidates.push(candidate);
}

fn push_structural_guides(
    guides: &mut Vec<AlignmentGuide>,
    candidates: &mut [StructuralGuideCandidate],
    resolved_delta: (f64, f64),
    config: AlignmentSnapConfig,
) {
    candidates.sort_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap_or(std::cmp::Ordering::Equal));

    for candidate in candidates.iter().take(config.structural_guides_per_axis) {
        guides.push(alignment_guide(
            SnapCandidate {
                axis:            candidate.axis,
                correction:      0.0,
                target_position: candidate.position,
                moving_rect:     candidate.moving_rect,
                target_rect:     candidate.target_rect,
            },
            resolved_delta,
            AlignmentGuideRole::Structural,
        ));
    }
}

fn nearest_position_distance(position: f64, positions: &[f64]) -> Option<f64> {
    positions
        .iter()
        .map(|candidate| (position - candidate).abs())
        .min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
}

fn same_guide_position(a: f64, b: f64) -> bool {
    (a - b).abs() <= 0.001
}

fn alignment_guide(candidate: SnapCandidate, resolved_delta: (f64, f64), role: AlignmentGuideRole) -> AlignmentGuide {
    let moving = translate_rect(candidate.moving_rect, resolved_delta);

    match candidate.axis {
        AlignmentGuideAxis::Vertical => AlignmentGuide {
            axis: candidate.axis,
            role,
            position: candidate.target_position,
            span_start: moving.y.min(candidate.target_rect.y) - 24.0,
            span_end: rect_bottom(moving).max(rect_bottom(candidate.target_rect)) + 24.0,
        },
        AlignmentGuideAxis::Horizontal => AlignmentGuide {
            axis: candidate.axis,
            role,
            position: candidate.target_position,
            span_start: moving.x.min(candidate.target_rect.x) - 24.0,
            span_end: rect_right(moving).max(rect_right(candidate.target_rect)) + 24.0,
        },
    }
}

fn translate_rect(rect: WorldRect, delta: (f64, f64)) -> WorldRect {
    WorldRect::new(rect.x + delta.0, rect.y + delta.1, rect.width, rect.height)
}

fn snap_x_positions(rect: WorldRect, config: AlignmentSnapConfig) -> Vec<f64> {
    let mut positions = Vec::with_capacity(3);
    // Include requested vertical-edge x positions before the center.
    if config.snap_edges {
        positions.push(rect.x);
        positions.push(rect_right(rect));
    }

    // Center candidates are independent of edge candidates.
    if config.snap_centers {
        positions.push(rect.center().x);
    }

    positions
}

fn snap_y_positions(rect: WorldRect, config: AlignmentSnapConfig) -> Vec<f64> {
    let mut positions = Vec::with_capacity(3);
    // Include requested horizontal-edge y positions before the center.
    if config.snap_edges {
        positions.push(rect.y);
        positions.push(rect_bottom(rect));
    }

    // Center candidates are independent of edge candidates.
    if config.snap_centers {
        positions.push(rect.center().y);
    }

    positions
}

fn rect_right(rect: WorldRect) -> f64 {
    rect.x + rect.width
}

fn rect_bottom(rect: WorldRect) -> f64 {
    rect.y + rect.height
}

impl NodeSearchEntry {
    /// Copies catalog names and port-type lists, taking the supplied description, icon and frequency metadata.
    pub fn from_node_type(node_type: &NodeType, metadata: NodeSearchMetadata) -> NodeSearchEntry {
        NodeSearchEntry {
            type_id:           node_type.type_id,
            name:              node_type.name.clone(),
            category:          node_type.category.clone(),
            description:       metadata.description,
            input_port_types:  node_type.input_ports.iter().map(|port| port.type_id).collect(),
            output_port_types: node_type.output_ports.iter().map(|port| port.type_id).collect(),
            icon:              metadata.icon,
            frequency:         metadata.frequency,
        }
    }
}

/// Copies catalog entries with supplied or default metadata, sorting category, name and type ID.
pub fn node_search_entries(catalog: &NodeTypeCatalog, metadata: &HashMap<u64, NodeSearchMetadata>) -> Vec<NodeSearchEntry> {
    let mut entries: Vec<NodeSearchEntry> = catalog
        .types()
        .map(|node_type| NodeSearchEntry::from_node_type(node_type, metadata.get(&node_type.type_id).cloned().unwrap_or_default()))
        .collect();

    // Apply display ordering independently of the catalog's hash traversal.
    entries.sort_by(|left, right| {
        left.category
            .cmp(&right.category)
            .then_with(|| left.name.cmp(&right.name))
            .then_with(|| left.type_id.cmp(&right.type_id))
    });

    entries
}

/// Filters dangling-wire compatibility and returns cloned ranked matches.
///
/// An exactly empty query sorts frequency descending, then category/name/type ID.
/// A nonempty query retains positive weighted fuzzy scores and sorts score
/// descending with those same tie keys. Matching uses Unicode lowercase without
/// trimming, canonical normalization or full case folding. No frequency counter,
/// selection or search session is updated.
pub fn search_node_entries(
    entries: &[NodeSearchEntry],
    query: &str,
    dangling_wire: Option<DanglingWireContext>,
    registry: &PortTypeRegistry,
) -> Vec<NodeSearchEntry> {
    // Filter endpoint compatibility before scoring and cloning each match.
    let mut results: Vec<(NodeSearchEntry, i32)> = entries
        .iter()
        .filter(|entry| dangling_wire.is_none_or(|wire| node_entry_accepts_dangling_wire(entry, wire, registry)))
        .filter_map(|entry| {
            if query.is_empty() {
                Some((entry.clone(), 1))
            } else {
                let score = node_search_score(query, entry);
                (score > 0).then_some((entry.clone(), score))
            }
        })
        .collect();

    // Empty-query frequency ranking is distinct from weighted fuzzy ranking.
    if query.is_empty() {
        results.sort_by(|(left, _), (right, _)| {
            right
                .frequency
                .cmp(&left.frequency)
                .then_with(|| left.category.cmp(&right.category))
                .then_with(|| left.name.cmp(&right.name))
                .then_with(|| left.type_id.cmp(&right.type_id))
        });
    } else {
        results.sort_by(|(left, left_score), (right, right_score)| {
            right_score
                .cmp(left_score)
                .then_with(|| left.category.cmp(&right.category))
                .then_with(|| left.name.cmp(&right.name))
                .then_with(|| left.type_id.cmp(&right.type_id))
        });
    }

    results.into_iter().map(|(entry, _)| entry).collect()
}

/// Checks whether a candidate has a compatible opposite-side port type.
///
/// Output context checks candidate inputs; input context checks candidate outputs,
/// using the registry's directional compatibility and the supplied type snapshot.
pub fn node_entry_accepts_dangling_wire(entry: &NodeSearchEntry, dangling_wire: DanglingWireContext, registry: &PortTypeRegistry) -> bool {
    match dangling_wire.endpoint.direction {
        PortDirection::Output => entry
            .input_port_types
            .iter()
            .any(|input_type| registry.are_compatible(dangling_wire.port_type, *input_type)),
        PortDirection::Input => entry
            .output_port_types
            .iter()
            .any(|output_type| registry.are_compatible(*output_type, dangling_wire.port_type)),
    }
}

/// Returns `2 * name_score + category_score + optional_description_score` using the canonical scalar fuzzy scorer.
///
/// Each field is matched separately with Unicode lowercase; no trimming, canonical normalization or ranking policy is added here.
pub fn node_search_score(query: &str, entry: &NodeSearchEntry) -> i32 {
    let name_score = fuzzy_score(query, &entry.name);
    let category_score = fuzzy_score(query, &entry.category);
    let description_score = entry.description.as_deref().map(|description| fuzzy_score(query, description)).unwrap_or(0);

    (name_score * 2) + category_score + description_score
}

/// Copies Node, Wire and Frame IDs in projection order, without deduplication or liveness checks.
pub fn selectable_entities(projection: &CanvasProjection) -> Vec<CanvasEntityId> {
    projection.iter().map(|item| item.id).filter(|entity| is_selectable_entity(*entity)).collect()
}

/// Tests only whether the Canvas entity kind is Node, Wire or Frame.
pub fn is_selectable_entity(entity: CanvasEntityId) -> bool {
    matches!(entity, CanvasEntityId::Node(_) | CanvasEntityId::Wire(_) | CanvasEntityId::Frame(_))
}

/// Converts Node/Wire/Frame identity to graph identity; other kinds return `None` without a liveness query.
pub fn entity_to_graph_entity(entity: CanvasEntityId) -> Option<GraphEntityId> {
    match entity {
        CanvasEntityId::Node(id) => Some(GraphEntityId::Node(id)),
        CanvasEntityId::Wire(id) => Some(GraphEntityId::Connection(id)),
        CanvasEntityId::Frame(id) => Some(GraphEntityId::Frame(id)),
        CanvasEntityId::Port { .. } | CanvasEntityId::Annotation(_) | CanvasEntityId::Custom(_) => None,
    }
}

/// Proposes deletion of supported stable-deduplicated IDs, without applying it.
///
/// Connection/frame removals retain selection order and precede the final node-removal batch. Returns `None`, one request or a compound by request count.
pub fn selection_delete_transaction(selection: &SelectionSet) -> Option<GraphTransaction> {
    let entities = selection.graph_entities();

    if entities.is_empty() {
        return None;
    }

    // Preserve edge/frame request order and batch node removals last.
    let mut node_ids = Vec::new();
    let mut transactions = Vec::new();
    for entity in entities {
        match entity {
            GraphEntityId::Node(id) => node_ids.push(id),
            GraphEntityId::Connection(id) => {
                transactions.push(GraphTransaction::RemoveConnection { connection_id: id });
            }
            GraphEntityId::Frame(id) => {
                transactions.push(GraphTransaction::RemoveFrame { frame_id: id });
            }
        }
    }

    if !node_ids.is_empty() {
        transactions.push(GraphTransaction::RemoveNodes { node_ids });
    }

    match transactions.len() {
        0 => None,
        1 => transactions.pop(),
        _ => Some(GraphTransaction::Compound(transactions)),
    }
}

/// Proposes duplication for a nonempty supported selection, retaining the supplied raw offset.
///
/// A connection-only selection still produces a request, which may later yield an empty graph delta.
pub fn selection_duplicate_transaction(selection: &SelectionSet, offset: (f64, f64)) -> Option<GraphTransaction> {
    let entities = selection.graph_entities();
    (!entities.is_empty()).then_some(GraphTransaction::DuplicateSelection { entities, offset })
}

/// Proposes a frame around selected nodes present in the supplied projection list.
///
/// Requires finite nonnegative padding and a positive resulting size. Frames/wires
/// and absent projected nodes supply no bounds. This creates no graph content until
/// the document owner applies the request.
pub fn create_frame_around_selection_transaction(
    selection: &SelectionSet,
    nodes: &[NodeProjection],
    padding: f64,
    title: impl Into<String>,
    color: (u8, u8, u8),
) -> Option<GraphTransaction> {
    // Padding must be finite and nonnegative before deriving frame bounds.
    if !padding.is_finite() || padding < 0.0 {
        return None;
    }

    let selected_node_ids: HashSet<u64> = selection
        .entities
        .iter()
        .filter_map(|entity| match *entity {
            CanvasEntityId::Node(id) => Some(id),
            _ => None,
        })
        .collect();

    if selected_node_ids.is_empty() {
        return None;
    }

    let mut bounds = None;
    for node in nodes.iter().filter(|node| selected_node_ids.contains(&node.id)) {
        let node_bounds = node.bounds();
        bounds = Some(match bounds {
            Some(existing) => union_world_rect(existing, node_bounds),
            None => node_bounds,
        });
    }

    let bounds = bounds?;
    let size = (bounds.width + padding * 2.0, bounds.height + padding * 2.0);

    // The resulting frame must retain positive dimensions.
    if !valid_frame_size(size) {
        return None;
    }

    Some(GraphTransaction::AddFrame {
        title: title.into(),
        position: (bounds.x - padding, bounds.y - padding),
        size,
        color,
    })
}

/// Proposes duplication anchored at the minimum current live node/frame origins.
///
/// No live origin returns `None`. The original clipboard ID list is preserved,
/// including references this helper has not universally validated.
pub fn clipboard_paste_transaction(document: &NodeGraphDocument, clipboard: &NodeClipboard, position: WorldPoint) -> Option<GraphTransaction> {
    let anchor = clipboard_anchor(document, &clipboard.entities)?;
    Some(GraphTransaction::DuplicateSelection {
        entities: clipboard.entities.clone(),
        offset:   (position.x - anchor.0, position.y - anchor.1),
    })
}

/// Proposes current node/frame positions plus the raw delta, skipping missing records and wires.
///
/// Frame moves precede an optional node batch; frame containment is not inferred and nothing is applied.
pub fn selection_nudge_transaction(document: &NodeGraphDocument, selection: &SelectionSet, delta: (f64, f64)) -> Option<GraphTransaction> {
    let mut transactions = Vec::new();
    let mut node_moves = Vec::new();

    for entity in selection.graph_entities() {
        match entity {
            GraphEntityId::Node(id) => {
                if let Some(node) = document.node(id) {
                    node_moves.push((id, (node.position.0 + delta.0, node.position.1 + delta.1)));
                }
            }
            GraphEntityId::Frame(id) => {
                if let Some(frame) = document.frame(id) {
                    transactions.push(GraphTransaction::MoveFrame {
                        frame_id: id,
                        new_pos:  (frame.position.0 + delta.0, frame.position.1 + delta.1),
                    });
                }
            }
            GraphEntityId::Connection(_) => {}
        }
    }

    if !node_moves.is_empty() {
        transactions.push(GraphTransaction::MoveNodes { moves: node_moves });
    }

    match transactions.len() {
        0 => None,
        1 => transactions.pop(),
        _ => Some(GraphTransaction::Compound(transactions)),
    }
}

/// Proposes movement from current document positions plus the stored drag delta.
///
/// Captured frames and member IDs are handled first, followed by explicit uncaptured nodes. Missing records are skipped; uncaptured Frame entities are not moved. Captures contain stable IDs, not frozen original positions.
pub fn move_drag_transaction(document: &NodeGraphDocument, drag: &DragSession) -> Option<GraphTransaction> {
    let mut transactions = Vec::new();
    let mut captured_node_ids = HashSet::new();

    for capture in &drag.frame_captures {
        let Some(frame) = document.frame(capture.frame_id) else {
            continue;
        };

        // Captured member IDs use positions from the current document.
        let node_moves: Vec<(u64, (f64, f64))> = capture
            .node_ids
            .iter()
            .filter_map(|node_id| {
                captured_node_ids.insert(*node_id);
                document
                    .node(*node_id)
                    .map(|node| (*node_id, (node.position.0 + drag.delta.0, node.position.1 + drag.delta.1)))
            })
            .collect();
        let new_pos = (frame.position.0 + drag.delta.0, frame.position.1 + drag.delta.1);

        if node_moves.is_empty() {
            transactions.push(GraphTransaction::MoveFrame {
                frame_id: capture.frame_id,
                new_pos,
            });
        } else {
            transactions.push(GraphTransaction::MoveFrameWithNodes {
                frame_id: capture.frame_id,
                new_pos,
                node_moves,
            });
        }
    }

    // Explicit node moves exclude IDs already covered by frame captures.
    let node_moves: Vec<(u64, (f64, f64))> = drag
        .entities
        .iter()
        .filter_map(|entity| match *entity {
            CanvasEntityId::Node(id) if !captured_node_ids.contains(&id) => document
                .node(id)
                .map(|node| (id, (node.position.0 + drag.delta.0, node.position.1 + drag.delta.1))),
            _ => None,
        })
        .collect();

    if !node_moves.is_empty() {
        transactions.push(GraphTransaction::MoveNodes { moves: node_moves });
    }

    match transactions.len() {
        0 => None,
        1 => transactions.pop(),
        _ => Some(GraphTransaction::Compound(transactions)),
    }
}

/// Proposes connection, replacement or removal from a drag and optional target.
///
/// Checks payload directions, catalog endpoints and directional compatibility.
/// Ordinary new connections return `None` for exact duplicates and can remove
/// sorted/deduplicated Single-port conflicts through Add/Replace/Compound requests.
///
/// Reroute accepts either target direction, returns `None` for unchanged endpoints
/// and proposes removal on an empty target; it does not require the captured old
/// edge still exist. Other empty targets return `None`. Final graph checks and
/// custom validation remain with the document owner; no request is applied here.
pub fn wire_drag_transaction(
    document: &NodeGraphDocument,
    catalog: &NodeTypeCatalog,
    registry: &PortTypeRegistry,
    wire_drag: &WireDragSession,
    target: Option<PortEndpoint>,
) -> Result<Option<GraphTransaction>, NodeEditorSessionError> {
    match (&wire_drag.origin, target) {
        (WireDragOrigin::Output(source), Some(target)) => connection_transaction(document, catalog, registry, *source, target),
        (WireDragOrigin::Input(input), Some(target)) => connection_transaction(document, catalog, registry, target, *input),
        (
            WireDragOrigin::Reroute {
                connection_id,
                output,
                original_input,
            },
            Some(target),
        ) => {
            let (from, to) = match target.direction {
                PortDirection::Output => (target, *original_input),
                PortDirection::Input => (*output, target),
            };

            // Resolve endpoints before comparing against the captured original pair.
            validate_connection_endpoints(document, catalog, registry, from, to)?;

            if from.node_id == output.node_id && from.port_id == output.port_id && to.node_id == original_input.node_id && to.port_id == original_input.port_id
            {
                Ok(None)
            } else {
                Ok(Some(GraphTransaction::ReplaceConnection {
                    old_connection_id: *connection_id,
                    from_node:         from.node_id,
                    from_port:         from.port_id,
                    to_node:           to.node_id,
                    to_port:           to.port_id,
                }))
            }
        }
        (WireDragOrigin::Reroute { connection_id, .. }, None) => Ok(Some(GraphTransaction::RemoveConnection { connection_id: *connection_id })),
        (WireDragOrigin::Output(_) | WireDragOrigin::Input(_), None) => Ok(None),
    }
}

/// Proposes a resize for a live frame with changed, positive dimensions.
///
/// Missing/equal/invalid cases return `None`; positivity is not a general finite-value check.
pub fn frame_resize_transaction(document: &NodeGraphDocument, resize: &FrameResizeSession) -> Option<GraphTransaction> {
    let frame = document.frame(resize.frame_id)?;

    if frame.size == resize.current_size || !valid_frame_size(resize.current_size) {
        return None;
    }

    Some(GraphTransaction::ResizeFrame {
        frame_id: resize.frame_id,
        new_size: resize.current_size,
    })
}

/// Proposes a changed title for an existing Node or Frame.
///
/// Missing targets, equal titles and other entity kinds return `None`; no document mutation occurs.
pub fn inline_edit_transaction(document: &NodeGraphDocument, inline_edit: &InlineEditSession) -> Option<GraphTransaction> {
    match inline_edit.entity {
        CanvasEntityId::Node(node_id) => {
            let node = document.node(node_id)?;
            (node.title != inline_edit.draft).then_some(GraphTransaction::SetNodeTitle {
                node_id,
                title: inline_edit.draft.clone(),
            })
        }
        CanvasEntityId::Frame(frame_id) => {
            let frame = document.frame(frame_id)?;
            (frame.title != inline_edit.draft).then_some(GraphTransaction::SetFrameTitle {
                frame_id,
                title: inline_edit.draft.clone(),
            })
        }
        CanvasEntityId::Wire(_) | CanvasEntityId::Port { .. } | CanvasEntityId::Annotation(_) | CanvasEntityId::Custom(_) => None,
    }
}

fn push_nudge_intent(intents: &mut Vec<NodeEditorIntent>, document: &NodeGraphDocument, session: &NodeEditorSession, delta: (f64, f64)) {
    if let Some(transaction) = selection_nudge_transaction(document, &session.selection, delta) {
        intents.push(NodeEditorIntent::Graph(transaction));
    }
}

fn clipboard_anchor(document: &NodeGraphDocument, entities: &[GraphEntityId]) -> Option<(f64, f64)> {
    let mut anchor: Option<(f64, f64)> = None;
    for entity in entities {
        let pos = match *entity {
            GraphEntityId::Node(id) => document.node(id).map(|node| node.position),
            GraphEntityId::Frame(id) => document.frame(id).map(|frame| frame.position),
            GraphEntityId::Connection(_) => None,
        };

        if let Some(pos) = pos {
            anchor = Some(match anchor {
                Some((x, y)) => (x.min(pos.0), y.min(pos.1)),
                None => pos,
            });
        }
    }

    anchor
}

fn cancel_action_intents(session: &NodeEditorSession) -> Vec<NodeEditorIntent> {
    use actions::NodeFlowCancellation as Cancel;
    let intent = match actions::cancellation(session) {
        Some(Cancel::Search(..)) => SessionIntent::Search(NodeSearchIntent::Close),
        Some(Cancel::InlineEdit(_)) => SessionIntent::CancelInlineEdit,
        Some(Cancel::Wire(_)) => SessionIntent::CancelWireDrag,
        Some(Cancel::RubberBand(_)) => SessionIntent::CancelRubberBand,
        Some(Cancel::Drag(..)) => SessionIntent::Selection(SelectionIntent::CancelMove),
        Some(Cancel::FrameResize(_)) => SessionIntent::CancelFrameResize,
        Some(Cancel::Selection) => SessionIntent::Selection(SelectionIntent::Clear),
        None => return Vec::new(),
    };

    vec![NodeEditorIntent::Session(intent)]
}

fn valid_frame_size(size: (f64, f64)) -> bool {
    size.0 > 0.0 && size.1 > 0.0
}

fn union_world_rect(left: WorldRect, right: WorldRect) -> WorldRect {
    let min_x = left.x.min(right.x);
    let min_y = left.y.min(right.y);
    let max_x = (left.x + left.width).max(right.x + right.width);
    let max_y = (left.y + left.height).max(right.y + right.height);
    WorldRect::new(min_x, min_y, max_x - min_x, max_y - min_y)
}

// This explicit matrix treats Copy as edit work while retaining view/selection/cancel cases.
fn read_only_allows_intent(intent: &NodeEditorIntent) -> bool {
    match intent {
        NodeEditorIntent::Session(session_intent) => match session_intent {
            SessionIntent::Selection(
                SelectionIntent::Replace(_)
                | SelectionIntent::Toggle(_)
                | SelectionIntent::SelectAll
                | SelectionIntent::Clear
                | SelectionIntent::RubberBandCommit { .. }
                | SelectionIntent::CancelMove,
            )
            | SessionIntent::BeginRubberBand { .. }
            | SessionIntent::UpdateRubberBand { .. }
            | SessionIntent::CancelRubberBand
            | SessionIntent::SetViewport(_) => true,
            SessionIntent::Selection(
                SelectionIntent::BeginMove { .. }
                | SelectionIntent::UpdateMove { .. }
                | SelectionIntent::CommitMove
                | SelectionIntent::DeleteSelected
                | SelectionIntent::DuplicateSelected
                | SelectionIntent::CopySelected
                | SelectionIntent::PasteClipboard { .. }
                | SelectionIntent::CutSelected,
            ) => false,
            SessionIntent::SetTool(NodeEditorTool::Select | NodeEditorTool::Pan) => true,
            SessionIntent::SetTool(NodeEditorTool::Connect) => false,
            SessionIntent::Search(NodeSearchIntent::Close) => true,
            SessionIntent::Search(_) => false,
            SessionIntent::CancelWireDrag | SessionIntent::CancelFrameResize | SessionIntent::CancelInlineEdit => true,
            SessionIntent::BeginWireDrag { .. } | SessionIntent::UpdateWireDrag { .. } => false,
        },
        NodeEditorIntent::ContextMenu(_) => true,
        NodeEditorIntent::Graph(_) | NodeEditorIntent::Undo | NodeEditorIntent::Redo => false,
    }
}

fn projection_from_item(revision: ProjectionRevision, item: ProjectedCanvasItem) -> CanvasProjection {
    CanvasProjection::new(revision, vec![item])
}

fn connection_transaction(
    document: &NodeGraphDocument,
    catalog: &NodeTypeCatalog,
    registry: &PortTypeRegistry,
    from: PortEndpoint,
    to: PortEndpoint,
) -> Result<Option<GraphTransaction>, NodeEditorSessionError> {
    validate_connection_endpoints(document, catalog, registry, from, to)?;

    // An existing exact endpoint pair requires no new graph request.
    if document.connections().any(|connection| {
        connection.from_node == from.node_id && connection.from_port == from.port_id && connection.to_node == to.node_id && connection.to_port == to.port_id
    }) {
        return Ok(None);
    }

    let from_definition = port_definition(document, catalog, from)?;
    let to_definition = port_definition(document, catalog, to)?;
    let mut conflicting_connection_ids = Vec::new();

    // Resolve conflicts on a Single output before inspecting the input.
    if from_definition.max_connections == PortCardinality::Single {
        conflicting_connection_ids.extend(
            document
                .connections_for_port(from.node_id, from.port_id)
                .into_iter()
                .filter(|connection| connection.from_node == from.node_id && connection.from_port == from.port_id)
                .map(|connection| connection.id),
        );
    }

    // Resolve Single-input conflicts independently of output cardinality.
    if to_definition.max_connections == PortCardinality::Single {
        conflicting_connection_ids.extend(
            document
                .connections_for_port(to.node_id, to.port_id)
                .into_iter()
                .filter(|connection| connection.to_node == to.node_id && connection.to_port == to.port_id)
                .map(|connection| connection.id),
        );
    }

    conflicting_connection_ids.sort_unstable();
    conflicting_connection_ids.dedup();

    let add = GraphTransaction::AddConnection {
        from_node: from.node_id,
        from_port: from.port_id,
        to_node:   to.node_id,
        to_port:   to.port_id,
    };

    let transaction = match conflicting_connection_ids.as_slice() {
        [] => add,
        [old_connection_id] => GraphTransaction::ReplaceConnection {
            old_connection_id: *old_connection_id,
            from_node:         from.node_id,
            from_port:         from.port_id,
            to_node:           to.node_id,
            to_port:           to.port_id,
        },
        _ => {
            let mut transactions = conflicting_connection_ids
                .into_iter()
                .map(|connection_id| GraphTransaction::RemoveConnection { connection_id })
                .collect::<Vec<_>>();
            transactions.push(add);
            GraphTransaction::Compound(transactions)
        }
    };

    Ok(Some(transaction))
}

fn validate_connection_endpoints(
    document: &NodeGraphDocument,
    catalog: &NodeTypeCatalog,
    registry: &PortTypeRegistry,
    from: PortEndpoint,
    to: PortEndpoint,
) -> Result<(), NodeEditorSessionError> {
    // The supplied source payload must be Output.
    if from.direction != PortDirection::Output {
        return Err(NodeEditorSessionError::InvalidDirection { endpoint: from });
    }

    // The supplied target payload must independently be Input.
    if to.direction != PortDirection::Input {
        return Err(NodeEditorSessionError::InvalidDirection { endpoint: to });
    }

    let from_definition = port_definition(document, catalog, from)?;
    let to_definition = port_definition(document, catalog, to)?;

    // Catalog lookup precedes directional registry compatibility.
    if !registry.are_compatible(from_definition.type_id, to_definition.type_id) {
        return Err(NodeEditorSessionError::IncompatiblePorts { from, to });
    }

    Ok(())
}

fn port_definition<'a>(
    document: &NodeGraphDocument,
    catalog: &'a NodeTypeCatalog,
    endpoint: PortEndpoint,
) -> Result<&'a PortDefinition, NodeEditorSessionError> {
    let node = document
        .node(endpoint.node_id)
        .ok_or(NodeEditorSessionError::UnknownNode { node_id: endpoint.node_id })?;

    let node_type = catalog.get(node.type_id).ok_or(NodeEditorSessionError::UnknownNodeType {
        node_id: node.id,
        type_id: node.type_id,
    })?;

    // Payload direction selects the catalog list without rewriting definitions.
    let ports = match endpoint.direction {
        PortDirection::Input => &node_type.input_ports,
        PortDirection::Output => &node_type.output_ports,
    };

    ports
        .iter()
        .find(|port| port.port_id == endpoint.port_id)
        .ok_or(NodeEditorSessionError::UnknownPort { endpoint })
}

// Share the canonical scalar matcher; node-specific aggregation remains in node_search_score.
fn fuzzy_score(query: &str, text: &str) -> i32 {
    crate::runtime::actions::ActionRegistry::fuzzy_score(query, text)
}
