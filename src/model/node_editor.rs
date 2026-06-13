use std::collections::{HashMap, HashSet};

use crate::core::icon::IconId;
use crate::model::canvas::{
    CanvasBackground, CanvasEntityId, CanvasProjection, CanvasViewportState, InfiniteCanvas,
    ProjectedCanvasItem, ProjectionRevision, WorldPoint, WorldRect,
};
use crate::model::node_graph::{
    GraphEntityId, GraphTransaction, NodeGraphDocument, NodeType, NodeTypeCatalog, PortDefinition,
    PortDirection, PortTypeId, PortTypeRegistry,
};
use crate::model::node_graph_projection::{
    FrameVisualState, NodeGraphProjection, NodeGraphProjectionConfig, NodeGraphProjectionError,
    NodeGraphProjectionState, NodeVisualState, WireStyle, WireVisualState,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct SessionRevision(pub u64);

#[derive(Debug, Clone)]
pub struct NodeEditorSession {
    pub viewport: CanvasViewportState,
    pub selection: SelectionSet,
    pub active_tool: NodeEditorTool,
    pub drag: Option<DragSession>,
    pub wire_drag: Option<WireDragSession>,
    pub rubber_band: Option<RubberBandSession>,
    pub search: Option<NodeSearchSession>,
    pub inline_edit: Option<InlineEditSession>,
    pub clipboard: Option<NodeClipboard>,
    pub revision: SessionRevision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NodeEditorTool {
    #[default]
    Select,
    Pan,
    Connect,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SelectionSet {
    pub entities: Vec<CanvasEntityId>,
    pub anchor: Option<CanvasEntityId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DragSession {
    pub anchor: WorldPoint,
    pub primary: CanvasEntityId,
    pub entities: Vec<CanvasEntityId>,
    pub delta: (f64, f64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RubberBandSession {
    pub start: WorldPoint,
    pub current: WorldPoint,
    pub additive: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InlineEditSession {
    pub entity: CanvasEntityId,
    pub draft: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeClipboard {
    pub entities: Vec<GraphEntityId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PortEndpoint {
    pub node_id: u64,
    pub port_id: u32,
    pub direction: PortDirection,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WireDragSession {
    pub origin: WireDragOrigin,
    pub cursor: WorldPoint,
    pub snapped_port: Option<PortEndpoint>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WireDragOrigin {
    Output(PortEndpoint),
    Input(PortEndpoint),
    Reroute {
        connection_id: u64,
        output: PortEndpoint,
        original_input: PortEndpoint,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DanglingWireContext {
    pub endpoint: PortEndpoint,
    pub port_type: PortTypeId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeSearchEntry {
    pub type_id: u64,
    pub name: String,
    pub category: String,
    pub description: Option<String>,
    pub input_port_types: Vec<PortTypeId>,
    pub output_port_types: Vec<PortTypeId>,
    pub icon: Option<IconId>,
    pub frequency: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NodeSearchMetadata {
    pub description: Option<String>,
    pub icon: Option<IconId>,
    pub frequency: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodeSearchSession {
    pub position: WorldPoint,
    pub query: String,
    pub selected_index: usize,
    pub dangling_wire: Option<DanglingWireContext>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchCursorDelta {
    Previous,
    Next,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SelectionIntent {
    Replace(CanvasEntityId),
    Toggle(CanvasEntityId),
    SelectAll,
    Clear,
    RubberBandCommit {
        rect: WorldRect,
        additive: bool,
    },
    BeginMove {
        anchor: WorldPoint,
        primary: CanvasEntityId,
    },
    UpdateMove {
        delta: (f64, f64),
    },
    CommitMove,
    DeleteSelected,
    DuplicateSelected,
    CopySelected,
    PasteClipboard {
        position: WorldPoint,
    },
    CutSelected,
}

#[derive(Debug, Clone, PartialEq)]
pub enum NodeSearchIntent {
    Open {
        position: WorldPoint,
        dangling_wire: Option<DanglingWireContext>,
    },
    UpdateQuery(String),
    MoveCursor(SearchCursorDelta),
    Close,
    CommitCreate {
        type_id: u64,
        position: WorldPoint,
    },
    CommitCreateAndConnect {
        type_id: u64,
        position: WorldPoint,
        dangling_wire: DanglingWireContext,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum SessionIntent {
    Selection(SelectionIntent),
    Search(NodeSearchIntent),
    BeginWireDrag {
        endpoint: PortEndpoint,
        cursor: WorldPoint,
    },
    UpdateWireDrag {
        cursor: WorldPoint,
        snapped_port: Option<PortEndpoint>,
    },
    CancelWireDrag,
    SetViewport(CanvasViewportState),
    SetTool(NodeEditorTool),
}

#[derive(Debug, Clone)]
pub enum NodeEditorIntent {
    Session(SessionIntent),
    Graph(GraphTransaction),
    Undo,
    Redo,
    ContextMenu(NodeContextMenuRequest),
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodeContextMenuRequest {
    pub position: WorldPoint,
    pub target: Option<CanvasEntityId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeSearchCommit {
    Create {
        type_id: u64,
    },
    CreateAndConnect {
        type_id: u64,
        dangling_wire: DanglingWireContext,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodeFlowConfig {
    pub read_only: bool,
    pub show_minimap: bool,
    pub wire_style: WireStyle,
    pub show_arrowheads: bool,
    pub snap_to_grid: bool,
    pub auto_search_on_drop: bool,
    pub background: CanvasBackground,
}

impl Default for NodeFlowConfig {
    fn default() -> Self {
        Self {
            read_only: false,
            show_minimap: true,
            wire_style: WireStyle::Bezier,
            show_arrowheads: false,
            snap_to_grid: true,
            auto_search_on_drop: true,
            background: CanvasBackground::Dots,
        }
    }
}

#[derive(Debug, Clone)]
pub struct NodeFlowCoordinator {
    canvas: InfiniteCanvas,
    config: NodeFlowConfig,
    intents: Vec<NodeEditorIntent>,
}

impl NodeFlowCoordinator {
    pub fn new() -> Self {
        Self {
            canvas: InfiniteCanvas::new(),
            config: NodeFlowConfig::default(),
            intents: Vec::new(),
        }
    }

    pub fn with_config(mut self, config: NodeFlowConfig) -> Self {
        self.canvas = self.canvas.clone().with_background(config.background);
        self.config = config;
        self
    }

    pub fn with_viewport_size(mut self, width: f64, height: f64) -> Self {
        self.canvas = self.canvas.with_viewport_size(width, height);
        self
    }

    pub fn config(&self) -> &NodeFlowConfig {
        &self.config
    }

    pub fn canvas(&self) -> &InfiniteCanvas {
        &self.canvas
    }

    pub fn build_node_graph_projection(
        &self,
        inputs: NodeFlowInputs<'_>,
    ) -> Result<NodeGraphProjection, NodeFlowBuildError> {
        NodeGraphProjection::build(
            inputs.document,
            inputs.catalog,
            inputs.port_registry,
            &inputs.session.projection_config(&self.config),
            &inputs.session.projection_state(inputs.execution_overlay),
        )
        .map_err(NodeFlowBuildError::Projection)
    }

    pub fn build_projection(
        &self,
        inputs: NodeFlowInputs<'_>,
    ) -> Result<CanvasProjection, NodeFlowBuildError> {
        Ok(self.build_node_graph_projection(inputs)?.canvas().clone())
    }

    pub fn emit_intent(&mut self, intent: NodeEditorIntent) -> NodeFlowIntentStatus {
        if self.config.read_only && !read_only_allows_intent(&intent) {
            return NodeFlowIntentStatus::RejectedReadOnly;
        }

        self.intents.push(intent);
        NodeFlowIntentStatus::Accepted
    }

    pub fn take_intents(&mut self) -> Vec<NodeEditorIntent> {
        std::mem::take(&mut self.intents)
    }

    pub fn zoom_to_fit_intent(
        &mut self,
        session: &NodeEditorSession,
        projection: &CanvasProjection,
    ) -> Option<SessionIntent> {
        let mut viewport = session.viewport;
        let changed = self.canvas.zoom_to_fit(&mut viewport, projection);
        let _ = self.canvas.take_intents();
        changed.then_some(SessionIntent::SetViewport(viewport))
    }

    pub fn zoom_to_node_intent(
        &mut self,
        session: &NodeEditorSession,
        projection: &CanvasProjection,
        node_id: u64,
    ) -> Option<SessionIntent> {
        let item = projection
            .iter()
            .find(|item| item.id == CanvasEntityId::Node(node_id))?
            .clone();
        let node_projection = projection_from_item(projection.revision(), item);
        self.zoom_to_fit_intent(session, &node_projection)
    }

    pub fn pan_to_intent(&self, session: &NodeEditorSession, pos: WorldPoint) -> SessionIntent {
        let mut viewport = session.viewport;
        viewport.transform.offset_x = pos.x;
        viewport.transform.offset_y = pos.y;
        SessionIntent::SetViewport(viewport)
    }

    pub fn reset_view_intent(&self, _session: &NodeEditorSession) -> SessionIntent {
        SessionIntent::SetViewport(CanvasViewportState::default())
    }
}

impl Default for NodeFlowCoordinator {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct NodeFlowInputs<'a> {
    pub document: &'a NodeGraphDocument,
    pub session: &'a NodeEditorSession,
    pub catalog: &'a NodeTypeCatalog,
    pub port_registry: &'a PortTypeRegistry,
    pub execution_overlay: Option<&'a ExecutionOverlay>,
}

#[derive(Debug, Clone, Default)]
pub struct ExecutionOverlay {
    pub node_states: HashMap<u64, NodeVisualState>,
    pub wire_states: HashMap<u64, WireVisualState>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeEditorSessionError {
    UnknownNode {
        node_id: u64,
    },
    UnknownNodeType {
        node_id: u64,
        type_id: u64,
    },
    UnknownPort {
        endpoint: PortEndpoint,
    },
    InvalidDirection {
        endpoint: PortEndpoint,
    },
    IncompatiblePorts {
        from: PortEndpoint,
        to: PortEndpoint,
    },
    NoWireDrag,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeFlowIntentStatus {
    Accepted,
    RejectedReadOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeFlowBuildError {
    Projection(NodeGraphProjectionError),
}

impl From<NodeGraphProjectionError> for NodeFlowBuildError {
    fn from(value: NodeGraphProjectionError) -> Self {
        Self::Projection(value)
    }
}

impl Default for NodeEditorSession {
    fn default() -> Self {
        Self {
            viewport: CanvasViewportState::default(),
            selection: SelectionSet::default(),
            active_tool: NodeEditorTool::Select,
            drag: None,
            wire_drag: None,
            rubber_band: None,
            search: None,
            inline_edit: None,
            clipboard: None,
            revision: SessionRevision::default(),
        }
    }
}

impl NodeEditorSession {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn apply_selection_intent(
        &mut self,
        intent: SelectionIntent,
        projection: &CanvasProjection,
    ) {
        match intent {
            SelectionIntent::Replace(entity) => self.selection.replace(entity),
            SelectionIntent::Toggle(entity) => self.selection.toggle(entity),
            SelectionIntent::SelectAll => self.selection.select_all(projection),
            SelectionIntent::Clear => self.selection.clear(),
            SelectionIntent::RubberBandCommit { rect, additive } => {
                self.selection
                    .rubber_band_commit(projection, rect, additive);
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
                });
            }
            SelectionIntent::UpdateMove { delta } => {
                if let Some(drag) = &mut self.drag {
                    drag.delta = delta;
                }
            }
            SelectionIntent::CommitMove => {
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
            SelectionIntent::DeleteSelected
            | SelectionIntent::DuplicateSelected
            | SelectionIntent::PasteClipboard { .. } => {}
        }
        self.bump_revision();
    }

    pub fn begin_rubber_band(&mut self, start: WorldPoint, additive: bool) {
        self.rubber_band = Some(RubberBandSession {
            start,
            current: start,
            additive,
        });
        self.bump_revision();
    }

    pub fn update_rubber_band(&mut self, current: WorldPoint) {
        if let Some(rubber_band) = &mut self.rubber_band {
            rubber_band.current = current;
            self.bump_revision();
        }
    }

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
                    .find(|connection| {
                        connection.to_node == endpoint.node_id
                            && connection.to_port == endpoint.port_id
                    });

                if let Some(connection) = reroute_connection {
                    WireDragOrigin::Reroute {
                        connection_id: connection.id,
                        output: PortEndpoint {
                            node_id: connection.from_node,
                            port_id: connection.from_port,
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

    pub fn update_wire_drag(
        &mut self,
        cursor: WorldPoint,
        snapped_port: Option<PortEndpoint>,
    ) -> Result<(), NodeEditorSessionError> {
        let Some(wire_drag) = &mut self.wire_drag else {
            return Err(NodeEditorSessionError::NoWireDrag);
        };
        wire_drag.cursor = cursor;
        wire_drag.snapped_port = snapped_port;
        self.bump_revision();
        Ok(())
    }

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

        let transaction = match (&wire_drag.origin, target) {
            (WireDragOrigin::Output(source), Some(target)) => Some(connection_transaction(
                document, catalog, registry, *source, target,
            )?),
            (WireDragOrigin::Input(input), Some(target)) => Some(connection_transaction(
                document, catalog, registry, target, *input,
            )?),
            (
                WireDragOrigin::Reroute {
                    connection_id,
                    output,
                    ..
                },
                Some(target),
            ) => {
                validate_connection_endpoints(document, catalog, registry, *output, target)?;
                Some(GraphTransaction::ReplaceConnection {
                    old_connection_id: *connection_id,
                    from_node: output.node_id,
                    from_port: output.port_id,
                    to_node: target.node_id,
                    to_port: target.port_id,
                })
            }
            (WireDragOrigin::Reroute { connection_id, .. }, None) => {
                Some(GraphTransaction::RemoveConnection {
                    connection_id: *connection_id,
                })
            }
            (WireDragOrigin::Output(_) | WireDragOrigin::Input(_), None) => None,
        };

        self.bump_revision();
        Ok(transaction)
    }

    pub fn cancel_wire_drag(&mut self) {
        if self.wire_drag.take().is_some() {
            self.bump_revision();
        }
    }

    pub fn open_search(
        &mut self,
        position: WorldPoint,
        dangling_wire: Option<DanglingWireContext>,
    ) {
        self.search = Some(NodeSearchSession {
            position,
            query: String::new(),
            selected_index: 0,
            dangling_wire,
        });
        self.bump_revision();
    }

    pub fn update_search_query(&mut self, query: impl Into<String>) {
        if let Some(search) = &mut self.search {
            search.query = query.into();
            search.selected_index = 0;
            self.bump_revision();
        }
    }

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
                SearchCursorDelta::Previous => search
                    .selected_index
                    .checked_sub(1)
                    .unwrap_or(result_count - 1),
                SearchCursorDelta::Next => (search.selected_index + 1) % result_count,
            };
            self.bump_revision();
        }
    }

    pub fn close_search(&mut self) {
        if self.search.take().is_some() {
            self.bump_revision();
        }
    }

    pub fn commit_selected_search_result(
        &self,
        results: &[NodeSearchEntry],
    ) -> Option<NodeSearchCommit> {
        let search = self.search.as_ref()?;
        let entry = results.get(search.selected_index)?;
        Some(match search.dangling_wire {
            Some(dangling_wire) => NodeSearchCommit::CreateAndConnect {
                type_id: entry.type_id,
                dangling_wire,
            },
            None => NodeSearchCommit::Create {
                type_id: entry.type_id,
            },
        })
    }

    pub fn projection_state(
        &self,
        execution: Option<&ExecutionOverlay>,
    ) -> NodeGraphProjectionState {
        let mut state = NodeGraphProjectionState::default();
        state.revision_salt = self.revision.0;

        if let Some(drag) = &self.drag {
            for entity in &drag.entities {
                if let CanvasEntityId::Node(id) = *entity {
                    state.node_offsets.insert(id, drag.delta);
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
                CanvasEntityId::Port { .. }
                | CanvasEntityId::Annotation(_)
                | CanvasEntityId::Custom(_) => {}
            }
        }

        if let Some(execution) = execution {
            state.node_states.extend(execution.node_states.clone());
            state.wire_states.extend(execution.wire_states.clone());
        }

        state
    }

    pub fn projection_config(&self, config: &NodeFlowConfig) -> NodeGraphProjectionConfig {
        NodeGraphProjectionConfig {
            geometry: NodeGraphProjectionConfig::default().geometry,
            wire_style: config.wire_style,
            show_arrowheads: config.show_arrowheads,
        }
    }

    fn bump_revision(&mut self) {
        self.revision.0 += 1;
    }
}

impl SelectionSet {
    pub fn replace(&mut self, entity: CanvasEntityId) {
        if is_selectable_entity(entity) {
            self.entities = vec![entity];
            self.anchor = Some(entity);
        }
    }

    pub fn toggle(&mut self, entity: CanvasEntityId) {
        if !is_selectable_entity(entity) {
            return;
        }

        if let Some(index) = self
            .entities
            .iter()
            .position(|selected| *selected == entity)
        {
            self.entities.remove(index);
            if self.anchor == Some(entity) {
                self.anchor = self.entities.first().copied();
            }
        } else {
            self.entities.push(entity);
            self.anchor = Some(entity);
        }
    }

    pub fn clear(&mut self) {
        self.entities.clear();
        self.anchor = None;
    }

    pub fn select_all(&mut self, projection: &CanvasProjection) {
        self.entities = selectable_entities(projection);
        self.anchor = self.entities.first().copied();
    }

    pub fn rubber_band_commit(
        &mut self,
        projection: &CanvasProjection,
        rect: WorldRect,
        additive: bool,
    ) {
        let hits: Vec<CanvasEntityId> = projection
            .in_region(&rect)
            .into_iter()
            .map(|item| item.id)
            .filter(|entity| is_selectable_entity(*entity))
            .collect();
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

    pub fn graph_entities(&self) -> Vec<GraphEntityId> {
        let mut graph_entities = Vec::new();
        let mut seen = HashSet::new();
        for entity in &self.entities {
            let graph_entity = match *entity {
                CanvasEntityId::Node(id) => GraphEntityId::Node(id),
                CanvasEntityId::Wire(id) => GraphEntityId::Connection(id),
                CanvasEntityId::Frame(id) => GraphEntityId::Frame(id),
                CanvasEntityId::Port { .. }
                | CanvasEntityId::Annotation(_)
                | CanvasEntityId::Custom(_) => continue,
            };
            if seen.insert(graph_entity) {
                graph_entities.push(graph_entity);
            }
        }
        graph_entities
    }
}

impl NodeSearchEntry {
    pub fn from_node_type(node_type: &NodeType, metadata: NodeSearchMetadata) -> NodeSearchEntry {
        NodeSearchEntry {
            type_id: node_type.type_id,
            name: node_type.name.clone(),
            category: node_type.category.clone(),
            description: metadata.description,
            input_port_types: node_type
                .input_ports
                .iter()
                .map(|port| port.type_id)
                .collect(),
            output_port_types: node_type
                .output_ports
                .iter()
                .map(|port| port.type_id)
                .collect(),
            icon: metadata.icon,
            frequency: metadata.frequency,
        }
    }
}

pub fn node_search_entries(
    catalog: &NodeTypeCatalog,
    metadata: &HashMap<u64, NodeSearchMetadata>,
) -> Vec<NodeSearchEntry> {
    let mut entries: Vec<NodeSearchEntry> = catalog
        .types()
        .map(|node_type| {
            NodeSearchEntry::from_node_type(
                node_type,
                metadata
                    .get(&node_type.type_id)
                    .cloned()
                    .unwrap_or_default(),
            )
        })
        .collect();
    entries.sort_by(|left, right| {
        left.category
            .cmp(&right.category)
            .then_with(|| left.name.cmp(&right.name))
            .then_with(|| left.type_id.cmp(&right.type_id))
    });
    entries
}

pub fn search_node_entries(
    entries: &[NodeSearchEntry],
    query: &str,
    dangling_wire: Option<DanglingWireContext>,
    registry: &PortTypeRegistry,
) -> Vec<NodeSearchEntry> {
    let mut results: Vec<(NodeSearchEntry, i32)> = entries
        .iter()
        .filter(|entry| {
            dangling_wire.is_none_or(|wire| node_entry_accepts_dangling_wire(entry, wire, registry))
        })
        .filter_map(|entry| {
            if query.is_empty() {
                Some((entry.clone(), 1))
            } else {
                let score = node_search_score(query, entry);
                (score > 0).then_some((entry.clone(), score))
            }
        })
        .collect();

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

pub fn node_entry_accepts_dangling_wire(
    entry: &NodeSearchEntry,
    dangling_wire: DanglingWireContext,
    registry: &PortTypeRegistry,
) -> bool {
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

pub fn node_search_score(query: &str, entry: &NodeSearchEntry) -> i32 {
    let name_score = fuzzy_score(query, &entry.name);
    let category_score = fuzzy_score(query, &entry.category);
    let description_score = entry
        .description
        .as_deref()
        .map(|description| fuzzy_score(query, description))
        .unwrap_or(0);
    (name_score * 2) + category_score + description_score
}

pub fn selectable_entities(projection: &CanvasProjection) -> Vec<CanvasEntityId> {
    projection
        .iter()
        .map(|item| item.id)
        .filter(|entity| is_selectable_entity(*entity))
        .collect()
}

pub fn is_selectable_entity(entity: CanvasEntityId) -> bool {
    matches!(
        entity,
        CanvasEntityId::Node(_) | CanvasEntityId::Wire(_) | CanvasEntityId::Frame(_)
    )
}

pub fn entity_to_graph_entity(entity: CanvasEntityId) -> Option<GraphEntityId> {
    match entity {
        CanvasEntityId::Node(id) => Some(GraphEntityId::Node(id)),
        CanvasEntityId::Wire(id) => Some(GraphEntityId::Connection(id)),
        CanvasEntityId::Frame(id) => Some(GraphEntityId::Frame(id)),
        CanvasEntityId::Port { .. } | CanvasEntityId::Annotation(_) | CanvasEntityId::Custom(_) => {
            None
        }
    }
}

pub fn selection_delete_transaction(selection: &SelectionSet) -> Option<GraphTransaction> {
    let entities = selection.graph_entities();
    if entities.is_empty() {
        return None;
    }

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

pub fn selection_duplicate_transaction(
    selection: &SelectionSet,
    offset: (f64, f64),
) -> Option<GraphTransaction> {
    let entities = selection.graph_entities();
    (!entities.is_empty()).then_some(GraphTransaction::DuplicateSelection { entities, offset })
}

pub fn move_drag_transaction(
    document: &NodeGraphDocument,
    drag: &DragSession,
) -> Option<GraphTransaction> {
    let moves: Vec<(u64, (f64, f64))> = drag
        .entities
        .iter()
        .filter_map(|entity| match *entity {
            CanvasEntityId::Node(id) => document.node(id).map(|node| {
                (
                    id,
                    (
                        node.position.0 + drag.delta.0,
                        node.position.1 + drag.delta.1,
                    ),
                )
            }),
            _ => None,
        })
        .collect();
    (!moves.is_empty()).then_some(GraphTransaction::MoveNodes { moves })
}

fn read_only_allows_intent(intent: &NodeEditorIntent) -> bool {
    match intent {
        NodeEditorIntent::Session(session_intent) => match session_intent {
            SessionIntent::Selection(_) | SessionIntent::SetViewport(_) => true,
            SessionIntent::SetTool(NodeEditorTool::Select | NodeEditorTool::Pan) => true,
            SessionIntent::SetTool(NodeEditorTool::Connect) => false,
            SessionIntent::Search(NodeSearchIntent::Close) => true,
            SessionIntent::Search(_) => false,
            SessionIntent::CancelWireDrag => true,
            SessionIntent::BeginWireDrag { .. } | SessionIntent::UpdateWireDrag { .. } => false,
        },
        NodeEditorIntent::ContextMenu(_) => true,
        NodeEditorIntent::Graph(_) | NodeEditorIntent::Undo | NodeEditorIntent::Redo => false,
    }
}

fn projection_from_item(
    revision: ProjectionRevision,
    item: ProjectedCanvasItem,
) -> CanvasProjection {
    CanvasProjection::new(revision, vec![item])
}

fn connection_transaction(
    document: &NodeGraphDocument,
    catalog: &NodeTypeCatalog,
    registry: &PortTypeRegistry,
    from: PortEndpoint,
    to: PortEndpoint,
) -> Result<GraphTransaction, NodeEditorSessionError> {
    validate_connection_endpoints(document, catalog, registry, from, to)?;
    Ok(GraphTransaction::AddConnection {
        from_node: from.node_id,
        from_port: from.port_id,
        to_node: to.node_id,
        to_port: to.port_id,
    })
}

fn validate_connection_endpoints(
    document: &NodeGraphDocument,
    catalog: &NodeTypeCatalog,
    registry: &PortTypeRegistry,
    from: PortEndpoint,
    to: PortEndpoint,
) -> Result<(), NodeEditorSessionError> {
    if from.direction != PortDirection::Output {
        return Err(NodeEditorSessionError::InvalidDirection { endpoint: from });
    }
    if to.direction != PortDirection::Input {
        return Err(NodeEditorSessionError::InvalidDirection { endpoint: to });
    }

    let from_definition = port_definition(document, catalog, from)?;
    let to_definition = port_definition(document, catalog, to)?;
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
        .ok_or(NodeEditorSessionError::UnknownNode {
            node_id: endpoint.node_id,
        })?;
    let node_type = catalog
        .get(node.type_id)
        .ok_or(NodeEditorSessionError::UnknownNodeType {
            node_id: node.id,
            type_id: node.type_id,
        })?;
    let ports = match endpoint.direction {
        PortDirection::Input => &node_type.input_ports,
        PortDirection::Output => &node_type.output_ports,
    };
    ports
        .iter()
        .find(|port| port.port_id == endpoint.port_id)
        .ok_or(NodeEditorSessionError::UnknownPort { endpoint })
}

fn fuzzy_score(query: &str, text: &str) -> i32 {
    if query.is_empty() {
        return 1;
    }

    let query_lower = query.to_lowercase();
    let text_lower = text.to_lowercase();

    if text_lower.starts_with(&query_lower) {
        return 300;
    }

    if text_lower.contains(&query_lower) {
        return 150;
    }

    let query_chars: Vec<char> = query_lower.chars().collect();
    let text_chars: Vec<char> = text_lower.chars().collect();

    let mut score = 0;
    let mut text_idx = 0;
    let mut last_match_idx = 0;

    for (query_idx, q_char) in query_chars.iter().enumerate() {
        let mut found = false;
        while text_idx < text_chars.len() {
            if text_chars[text_idx] == *q_char {
                found = true;
                if query_idx > 0 {
                    let gap = text_idx - last_match_idx - 1;
                    if gap > 6 {
                        return 0;
                    }
                    score += 1;
                }
                score += 10;
                last_match_idx = text_idx;
                text_idx += 1;
                break;
            }
            text_idx += 1;
        }

        if !found {
            return 0;
        }
    }

    score
}
