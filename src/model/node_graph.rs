//! Persistent graph data, catalogs and explicit document transactions.
//!
//! HAL293 assigns graph mutation and history to [`NodeGraphDocument`]; HAL287
//! defines the external port contracts, with connection interaction described by
//! HAL289. [`NodeGraph`] holds owned serializable data, while catalogs and the
//! port registry supply validation definitions.
//!
//! Callers submit [`GraphTransaction`] requests with a borrowed
//! [`GraphTransactionContext`]. Session selection, viewport state, rendering,
//! domain execution and file persistence belong to their respective consumers.

use std::{
    collections::{BTreeSet, HashMap, HashSet, VecDeque},
    sync::atomic::{AtomicU64, Ordering},
};

use serde::{Deserialize, Serialize};

use crate::core::paint::Color;

/// Default maximum number of retained undo entries: `100`.
pub const DEFAULT_MAX_UNDO_DEPTH: usize = 100;

/// Owns a graph, transaction revision, ID allocation and undo/redo history.
///
/// Use [`Self::apply`] for explicit mutations and [`Self::validate`] for a
/// separate graph-wide check. Successful requests produce one commit even when
/// their values are unchanged. Result errors leave the document's candidate
/// graph, allocator, revision and history uninstalled.
///
/// Fresh construction allocates a runtime lifetime; derived `Clone` copies that
/// lifetime and all other stored runtime state. Serialization copies graph data
/// only, without document or session state.
#[derive(Debug, Clone)]
pub struct NodeGraphDocument {
    graph:          NodeGraph,
    lifetime:       u64,
    revision:       GraphRevision,
    next_id:        u64,
    undo_stack:     Vec<GraphDelta>,
    redo_stack:     Vec<GraphDelta>,
    max_undo_depth: usize,
}

/// Raw document mutation revision; derived `Default` is zero.
///
/// The numeric value alone does not establish freshness or subscribe to changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct GraphRevision(
    /// Raw document revision number.
    pub u64,
);

/// Owned serializable graph content with immutable entity queries.
///
/// Public identity, name and metadata remain caller-controlled. Entity maps are
/// private and transactions are owned by [`NodeGraphDocument`]. This value
/// contains no editor selection, viewport, hover or execution state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeGraph {
    /// Caller-supplied graph identifier.
    pub id:       u64,
    /// Caller-supplied graph name.
    pub name:     String,
    nodes:        HashMap<u64, GraphNode>,
    connections:  HashMap<u64, GraphConnection>,
    frames:       HashMap<u64, GraphFrame>,
    /// Application-maintained metadata; document edits do not update it automatically.
    pub metadata: GraphMetadata,
}

/// Raw owned node data; public fields do not enforce catalog or geometry validity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GraphNode {
    /// Node identifier, expected to agree with its graph map key.
    pub id:         u64,
    /// Node type identifier resolved against the external catalog.
    pub type_id:    u64,
    /// Raw graph-local `(x, y)` position, without a finite-value check.
    pub position:   (f64, f64),
    /// Stored display title.
    pub title:      String,
    /// Stored collapsed state.
    pub collapsed:  bool,
    /// Application-defined named values, without framework schema validation.
    pub parameters: HashMap<String, ParameterValue>,
}

/// Owned directed edge identified by source and target node/port pairs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphConnection {
    /// Connection identifier, expected to agree with its graph map key.
    pub id:        u64,
    /// Source node identifier.
    pub from_node: u64,
    /// Source port identifier within that node's catalog type.
    pub from_port: u32,
    /// Target node identifier.
    pub to_node:   u64,
    /// Target port identifier within that node's catalog type.
    pub to_port:   u32,
}

/// Typed entity references used by explicit selection duplication requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GraphEntityId {
    /// A node identifier.
    Node(u64),
    /// A connection identifier; selection alone does not cause a standalone edge copy.
    Connection(u64),
    /// A frame identifier, without implicit selection of contained nodes.
    Frame(u64),
}

/// Raw owned frame annotation with geometry and appearance data.
///
/// A frame stores no node membership; movement and removal do not infer containment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GraphFrame {
    /// Frame identifier, expected to agree with its graph map key.
    pub id:          u64,
    /// Stored frame title.
    pub title:       String,
    /// Optional application-maintained description.
    pub description: Option<String>,
    /// Stored RGB byte components.
    pub color:       (u8, u8, u8),
    /// Raw graph-local `(x, y)` position.
    pub position:    (f64, f64),
    /// Raw `(width, height)`; transaction and deserialization shape checks require both components greater than zero.
    pub size:        (f64, f64),
    /// Stored collapsed state.
    pub collapsed:   bool,
}

/// Application-maintained serializable graph metadata.
///
/// No automatic timestamp update, version migration or custom-field interpretation occurs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphMetadata {
    /// Optional opaque creation timestamp string.
    pub created_at:  Option<String>,
    /// Optional opaque modification timestamp string.
    pub modified_at: Option<String>,
    /// Application-maintained version number; default is `1`.
    pub version:     u32,
    /// Application-defined string metadata.
    pub custom:      HashMap<String, String>,
}

/// Opaque application parameter payloads; the framework supplies no evaluator, schema or coercion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ParameterValue {
    /// A Boolean value.
    Bool(bool),
    /// A signed 64-bit integer.
    Int(i64),
    /// A raw 64-bit floating-point value.
    Float(f64),
    /// An owned string.
    String(String),
    /// Four color byte components in `(r, g, b, a)` order.
    Color(u8, u8, u8, u8),
    /// Two raw floating-point components.
    Vec2(f64, f64),
    /// Three raw floating-point components.
    Vec3(f64, f64, f64),
    /// An application-defined enumeration index.
    Enum(u32),
    /// Opaque application bytes.
    Custom(Vec<u8>),
}

/// External node-type definitions keyed by type identifier.
///
/// Registration replaces the stored definition and increments a raw revision,
/// including replacements. It does not validate port uniqueness, directions or
/// geometry, and does not observe or mutate a graph.
#[derive(Debug, Clone)]
pub struct NodeTypeCatalog {
    types:    HashMap<u64, NodeType>,
    revision: CatalogRevision,
}

/// Catalog-owned node defaults, port definitions and presentation capabilities.
///
/// These values describe nodes; they do not execute application work.
#[derive(Debug, Clone)]
pub struct NodeType {
    /// Catalog key used to resolve this node type.
    pub type_id:       u64,
    /// Type display name.
    pub name:          String,
    /// Application-defined catalog category.
    pub category:      String,
    /// Title copied by `AddNode` when its requested title is `None`.
    pub default_title: String,
    /// Presentation color supplied to consumers.
    pub default_color: Color,
    /// Ordered input-port definitions; callers must supply appropriate directions and unique per-node IDs.
    pub input_ports:   Vec<PortDefinition>,
    /// Ordered output-port definitions sharing the node's port-ID namespace.
    pub output_ports:  Vec<PortDefinition>,
    /// Presentation capability supplied to consumers.
    pub resizable:     bool,
    /// Presentation capability supplied to consumers.
    pub collapsible:   bool,
}

/// Raw catalog registration revision; derived `Default` is zero.
///
/// Consumers compare revisions explicitly; this value provides no observer or freshness guarantee.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct CatalogRevision(
    /// Raw catalog revision number.
    pub u64,
);

/// Catalog-owned port identity, direction, type and connection limit.
///
/// HAL287 requires IDs to be stable and unique within a node. Public construction
/// and catalog registration leave those obligations with the caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortDefinition {
    /// Stable identifier unique across this node type's input and output ports.
    pub port_id:         u32,
    /// Port display label.
    pub label:           String,
    /// Declared endpoint direction.
    pub direction:       PortDirection,
    /// Raw registry type identifier.
    pub type_id:         PortTypeId,
    /// Incident-connection limit used by document validation.
    pub max_connections: PortCardinality,
}

/// Declared port direction; valid connections run from `Output` to `Input`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PortDirection {
    /// Accepts incoming connections.
    Input,
    /// Supplies outgoing connections.
    Output,
}

/// Connection limit checked for each endpoint by document validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortCardinality {
    /// Allows at most one incident connection at this node/port ID.
    Single,
    /// Applies no cardinality cap in the current validator.
    Multiple,
}

/// Raw port-type identifier; `0` is the compatibility wildcard [`Self::ANY`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PortTypeId(
    /// Raw type identifier; zero denotes the wildcard.
    pub u64,
);

impl PortTypeId {
    /// Wildcard type accepted on either side of a compatibility check.
    pub const ANY: Self = Self(0);
}

/// Registry-owned display data and directional compatibility for one port type.
#[derive(Debug, Clone)]
pub struct PortTypeInfo {
    /// Registry key replaced by registration.
    pub type_id:         PortTypeId,
    /// Port-type display name.
    pub name:            String,
    /// Color returned to presentation consumers.
    pub color:           Color,
    /// Input type IDs accepted when this record is the output type; equality is not added implicitly.
    pub compatible_with: Vec<PortTypeId>,
}

/// External port-type registry with explicit registration and directional compatibility queries.
///
/// Registration creates no revision, observer or graph mutation.
#[derive(Debug, Clone, Default)]
pub struct PortTypeRegistry {
    types: HashMap<PortTypeId, PortTypeInfo>,
}

/// Explicit request applied by [`NodeGraphDocument`] to candidate graph data.
///
/// A successful outer request creates one revision and one undo entry. Compound
/// children execute in supplied order within that request. No implicit
/// graph-wide validation, cycle policy, domain execution or persistence is added.
#[derive(Debug, Clone)]
pub enum GraphTransaction {
    /// Adds a catalog-typed node with raw position, empty parameters and `collapsed = false`.
    AddNode {
        /// Required catalog type ID.
        type_id:  u64,
        /// Raw absolute graph-local position.
        position: (f64, f64),
        /// Explicit title, or `None` to copy the catalog's default title.
        title:    Option<String>,
    },
    /// Removes one node and every connection incident to it.
    RemoveNode {
        /// Existing node ID.
        node_id: u64,
    },
    /// Removes nodes in first-occurrence order after stable ID deduplication.
    ///
    /// Missing IDs fail the request; an empty list yields an empty compound delta.
    RemoveNodes {
        /// Node IDs to remove.
        node_ids: Vec<u64>,
    },
    /// Assigns absolute node positions, keeping first ID order and the last position for duplicates.
    ///
    /// All referenced nodes are checked before mutation. Positions are not normalized.
    MoveNodes {
        /// Pairs of existing node IDs and requested absolute positions.
        moves: Vec<(u64, (f64, f64))>,
    },
    /// Replaces an existing node's title without equality filtering.
    SetNodeTitle {
        /// Existing node ID.
        node_id: u64,
        /// Replacement title.
        title:   String,
    },
    /// Replaces an existing node's collapsed state.
    SetNodeCollapsed {
        /// Existing node ID.
        node_id:   u64,
        /// Replacement collapsed state.
        collapsed: bool,
    },
    /// Inserts or replaces one node parameter without catalog schema validation.
    SetParameter {
        /// Existing node ID.
        node_id: u64,
        /// Parameter map key.
        key:     String,
        /// Replacement opaque application value.
        value:   ParameterValue,
    },
    /// Allocates and validates a directed connection before inserting it in the candidate.
    ///
    /// Connection checks do not reject cycles.
    AddConnection {
        /// Existing source node ID.
        from_node: u64,
        /// Source port ID, required to resolve as `Output`.
        from_port: u32,
        /// Existing target node ID.
        to_node:   u64,
        /// Target port ID, required to resolve as `Input`.
        to_port:   u32,
    },
    /// Removes one existing connection.
    RemoveConnection {
        /// Existing connection ID.
        connection_id: u64,
    },
    /// Removes the old edge before validating its replacement in the same candidate.
    ///
    /// The resulting compound delta records removal then addition; the removed edge
    /// no longer occupies endpoint cardinality during replacement validation.
    ReplaceConnection {
        /// Existing edge to remove.
        old_connection_id: u64,
        /// Replacement source node ID.
        from_node:         u64,
        /// Replacement source port ID.
        from_port:         u32,
        /// Replacement target node ID.
        to_node:           u64,
        /// Replacement target port ID.
        to_port:           u32,
    },
    /// Adds a frame with no description and `collapsed = false`.
    ///
    /// Both size components must be greater than zero; no finite-value check is added.
    AddFrame {
        /// Initial title.
        title:    String,
        /// Raw absolute graph-local position.
        position: (f64, f64),
        /// Requested `(width, height)`.
        size:     (f64, f64),
        /// Stored RGB byte components.
        color:    (u8, u8, u8),
    },
    /// Removes only the frame; no contained-node membership is inferred.
    RemoveFrame {
        /// Existing frame ID.
        frame_id: u64,
    },
    /// Replaces an existing frame's title.
    SetFrameTitle {
        /// Existing frame ID.
        frame_id: u64,
        /// Replacement title.
        title:    String,
    },
    /// Assigns a frame position without moving nodes.
    MoveFrame {
        /// Existing frame ID.
        frame_id: u64,
        /// Raw absolute graph-local frame position.
        new_pos:  (f64, f64),
    },
    /// Moves a frame and explicitly supplied nodes to absolute positions.
    ///
    /// Node moves use first ID order and latest position. All node IDs are checked
    /// before frame lookup; containment and relative translation are not inferred.
    MoveFrameWithNodes {
        /// Existing frame ID.
        frame_id:   u64,
        /// Raw absolute frame position.
        new_pos:    (f64, f64),
        /// Existing node IDs with their requested absolute positions.
        node_moves: Vec<(u64, (f64, f64))>,
    },
    /// Assigns frame size after checking both components are greater than zero.
    ResizeFrame {
        /// Existing frame ID.
        frame_id: u64,
        /// Requested `(width, height)`, without a finite-value check.
        new_size: (f64, f64),
    },
    /// Replaces an existing frame's collapsed state.
    SetFrameCollapsed {
        /// Existing frame ID.
        frame_id:  u64,
        /// Replacement collapsed state.
        collapsed: bool,
    },
    /// Copies explicitly selected nodes and frames with new IDs and a raw position offset.
    ///
    /// Selected connection IDs must exist. Edges are copied only when both endpoint
    /// nodes are selected, including internal edges not explicitly listed; standalone
    /// edges and boundary edges are not copied. Frames do not add contained nodes.
    /// The result is a compound delta, including for an empty selection.
    DuplicateSelection {
        /// Typed explicit entity IDs; node/frame duplicates keep their first occurrence.
        entities: Vec<GraphEntityId>,
        /// Raw `(x, y)` offset added to copied node and frame positions.
        offset:   (f64, f64),
    },
    /// An ordered batch of requests producing one nested compound delta and outer commit.
    ///
    /// Every compound must be nonempty; children do not invoke the application validator separately.
    Compound(Vec<GraphTransaction>),
}

/// Borrowed external definitions and optional application veto for one request.
///
/// The validator runs once against the pretransaction graph and complete original
/// request, before built-in execution. Compound children use the same definitions
/// without further application-validator calls.
#[derive(Clone, Copy)]
pub struct GraphTransactionContext<'a> {
    /// Catalog used to resolve node types and endpoint port definitions.
    pub catalog:       &'a NodeTypeCatalog,
    /// Registry used for directional endpoint type compatibility.
    pub port_registry: &'a PortTypeRegistry,
    /// Optional outer-request veto, invoked before built-in execution.
    pub validator:     Option<&'a dyn GraphValidator>,
}

/// Application veto consulted by [`NodeGraphDocument::apply`] before built-in execution.
///
/// The callback receives the original request and pretransaction graph once,
/// including for a compound. Undo and redo do not call it. Returning an error
/// rejects the request; this interface does not catch panics or undo external
/// callback side effects.
pub trait GraphValidator {
    /// Checks the complete original request against the pretransaction graph and borrowed definitions.
    ///
    /// Returns `Ok(())` to continue built-in execution or a [`GraphError`] to reject
    /// the request before candidate execution. Built-in checks have not yet run.
    fn validate_transaction(
        &self,
        graph: &NodeGraph,
        transaction: &GraphTransaction,
        catalog: &NodeTypeCatalog,
        registry: &PortTypeRegistry,
    ) -> Result<(), GraphError>;
}

/// Owned revision and delta returned by a successful document request.
///
/// This records an in-memory commit, without durable persistence or external side-effect completion.
#[derive(Debug, Clone, PartialEq)]
pub struct GraphCommit {
    /// Document revision after this successful request.
    pub revision: GraphRevision,
    /// Forward/inverse data stored for this request's history entry.
    pub delta:    GraphDelta,
}

/// Owned forward and inverse history data for document mutations.
///
/// Undo replays inverse data in reverse compound order; redo replays forward data
/// in child order. Neither path reruns catalog or application validation. Deltas
/// are in-memory history, not a persistence format or external transaction log.
#[derive(Debug, Clone, PartialEq)]
pub enum GraphDelta {
    /// A newly added node, removed by inverse replay.
    AddNode {
        /// Complete added node value.
        node: GraphNode,
    },
    /// A removed node and its incident edges, restored together by inverse replay.
    RemoveNode {
        /// Complete removed node value.
        node:        GraphNode,
        /// Removed incident edges sorted by connection ID.
        connections: Vec<GraphConnection>,
    },
    /// Old and new positions for a normalized single-node move.
    MoveNode {
        /// Moved node ID.
        id:      u64,
        /// Position before the request.
        old_pos: (f64, f64),
        /// Position after the request.
        new_pos: (f64, f64),
    },
    /// Normalized multi-node moves, also used for an empty move list.
    MoveNodes {
        /// Tuples of `(node_id, old_position, new_position)` in first-occurrence ID order.
        moves: Vec<(u64, (f64, f64), (f64, f64))>,
    },
    /// Previous and replacement node titles.
    SetNodeTitle {
        /// Changed node ID.
        id:        u64,
        /// Title before the request.
        old_title: String,
        /// Title after the request.
        new_title: String,
    },
    /// Previous and replacement node collapsed flags.
    SetNodeCollapsed {
        /// Changed node ID.
        id:  u64,
        /// Collapsed flag before the request.
        old: bool,
        /// Collapsed flag after the request.
        new: bool,
    },
    /// A node parameter assignment with presence-aware inverse data.
    SetParameter {
        /// Changed node ID.
        node_id: u64,
        /// Assigned parameter map key.
        key:     String,
        /// Previous payload, or `None` if the key was absent.
        old:     Option<ParameterValue>,
        /// Assigned payload.
        new:     ParameterValue,
    },
    /// A newly added edge, removed by inverse replay.
    AddConnection {
        /// Complete added connection value.
        connection: GraphConnection,
    },
    /// A removed edge, restored by inverse replay.
    RemoveConnection {
        /// Complete removed connection value.
        connection: GraphConnection,
    },
    /// A newly added frame, removed by inverse replay.
    AddFrame {
        /// Complete added frame value.
        frame: GraphFrame,
    },
    /// A removed frame, restored without inferred node membership.
    RemoveFrame {
        /// Complete removed frame value.
        frame: GraphFrame,
    },
    /// Previous and replacement frame titles.
    SetFrameTitle {
        /// Changed frame ID.
        id:        u64,
        /// Title before the request.
        old_title: String,
        /// Title after the request.
        new_title: String,
    },
    /// Previous and replacement frame positions.
    MoveFrame {
        /// Moved frame ID.
        id:      u64,
        /// Frame position before the request.
        old_pos: (f64, f64),
        /// Frame position after the request.
        new_pos: (f64, f64),
    },
    /// A frame move and explicit absolute node moves recorded together.
    MoveFrameWithNodes {
        /// Moved frame ID.
        frame_id:      u64,
        /// Frame position before the request.
        frame_old_pos: (f64, f64),
        /// Frame position after the request.
        frame_new_pos: (f64, f64),
        /// Tuples of `(node_id, old_position, new_position)` in normalized first-occurrence order.
        node_moves:    Vec<(u64, (f64, f64), (f64, f64))>,
    },
    /// Previous and replacement frame sizes.
    ResizeFrame {
        /// Resized frame ID.
        id:       u64,
        /// Size before the request.
        old_size: (f64, f64),
        /// Size after the request.
        new_size: (f64, f64),
    },
    /// Previous and replacement frame collapsed flags.
    SetFrameCollapsed {
        /// Changed frame ID.
        id:  u64,
        /// Collapsed flag before the request.
        old: bool,
        /// Collapsed flag after the request.
        new: bool,
    },
    /// Nested history entries replayed forward in stored order and inversely in reverse order.
    Compound(Vec<GraphDelta>),
}

/// Structured transaction, graph-validation and serialized-shape failures.
///
/// These are owned diagnostic values, without `Display` or standard error trait implementations.
#[derive(Debug, Clone, PartialEq)]
pub enum GraphError {
    /// An edge references a missing endpoint node.
    DanglingConnection {
        /// Edge being checked.
        connection_id: u64,
        /// Missing endpoint node ID.
        missing_node:  u64,
    },
    /// An endpoint port ID cannot be found in its node type.
    UnknownPort {
        /// Endpoint node ID.
        node_id: u64,
        /// Unresolved port ID.
        port_id: u32,
    },
    /// An edge does not resolve from `Output` to `Input`.
    DirectionMismatch {
        /// Edge with incompatible endpoint directions.
        connection_id: u64,
    },
    /// Directional registry compatibility rejects an endpoint pair.
    TypeMismatch {
        /// Edge being checked.
        connection_id: u64,
        /// Resolved source port type.
        output_type:   PortTypeId,
        /// Resolved target port type.
        input_type:    PortTypeId,
    },
    /// Kahn sorting leaves positive-indegree nodes, potentially including downstream blocked nodes.
    CycleDetected {
        /// Sorted residual node IDs; not a minimal cycle or strongly connected component.
        involved_nodes: Vec<u64>,
    },
    /// Another edge uses the same directed endpoint tuple.
    DuplicateConnection {
        /// Source `(node_id, port_id)` pair.
        from: (u64, u32),
        /// Target `(node_id, port_id)` pair.
        to:   (u64, u32),
    },
    /// A node type cannot be resolved in the supplied catalog.
    UnknownNodeType {
        /// Affected node ID, or `0` when `AddNode` fails before ID allocation.
        node_id: u64,
        /// Unresolved catalog type ID.
        type_id: u64,
    },
    /// Adding the checked edge would exceed an endpoint's incident-connection limit.
    CardinalityViolation {
        /// Endpoint node ID.
        node_id: u64,
        /// Endpoint port ID.
        port_id: u32,
        /// Allowed incident count, currently `1` for `Single`.
        max:     u32,
        /// Computed incident count including the checked edge.
        actual:  u32,
    },
    /// A requested node ID does not exist.
    UnknownNode {
        /// Missing node ID.
        node_id: u64,
    },
    /// A requested connection ID does not exist.
    UnknownConnection {
        /// Missing connection ID.
        connection_id: u64,
    },
    /// A requested frame ID does not exist.
    UnknownFrame {
        /// Missing frame ID.
        frame_id: u64,
    },
    /// An edge connects a node to itself.
    SelfConnection {
        /// Shared endpoint node ID.
        node_id: u64,
    },
    /// At least one size component fails the greater-than-zero check.
    InvalidFrameSize {
        /// Rejected `(width, height)`.
        size: (f64, f64),
    },
    /// A compound request has no children.
    EmptyCompound,
    /// An entity map key disagrees with its stored record ID.
    InvalidSerializedGraph {
        /// Description of the first observed key/ID mismatch.
        reason: String,
    },
}

/// Residual-node diagnostic returned when topological sorting cannot consume every node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleError {
    /// Sorted positive-indegree node IDs, including any downstream nodes blocked by cycles.
    pub involved_nodes: Vec<u64>,
}

/// Serializable graph content alias, excluding document history, revision, allocator, lifetime and session state.
///
/// This alias defines no file API, migration or serialization encoding.
pub type SerializableGraph = NodeGraph;

impl NodeGraph {
    /// Creates empty entity maps with the supplied raw ID/name and default metadata.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            nodes: HashMap::new(),
            connections: HashMap::new(),
            frames: HashMap::new(),
            metadata: GraphMetadata::default(),
        }
    }

    /// Borrows a node by map key, returning `None` when absent.
    pub fn node(&self, id: u64) -> Option<&GraphNode> {
        self.nodes.get(&id)
    }

    /// Borrows a connection by map key, returning `None` when absent.
    pub fn connection(&self, id: u64) -> Option<&GraphConnection> {
        self.connections.get(&id)
    }

    /// Borrows a frame by map key, returning `None` when absent.
    pub fn frame(&self, id: u64) -> Option<&GraphFrame> {
        self.frames.get(&id)
    }

    /// Borrows all nodes in unspecified hash-map order.
    pub fn nodes(&self) -> impl Iterator<Item = &GraphNode> {
        self.nodes.values()
    }

    /// Borrows all connections in unspecified hash-map order.
    pub fn connections(&self) -> impl Iterator<Item = &GraphConnection> {
        self.connections.values()
    }

    /// Borrows all frames in unspecified hash-map order.
    pub fn frames(&self) -> impl Iterator<Item = &GraphFrame> {
        self.frames.values()
    }
}

impl Default for GraphMetadata {
    /// Creates absent timestamps, version `1` and an empty custom map.
    fn default() -> Self {
        Self {
            created_at:  None,
            modified_at: None,
            version:     1,
            custom:      HashMap::new(),
        }
    }
}

impl NodeTypeCatalog {
    /// Creates an empty catalog at revision zero.
    pub fn new() -> Self {
        Self {
            types:    HashMap::new(),
            revision: CatalogRevision(0),
        }
    }

    /// Inserts or replaces the definition at its `type_id` and increments revision.
    ///
    /// Port uniqueness, directions and geometry are not validated. Revision uses
    /// ordinary integer increment; registration does not notify graph consumers.
    pub fn register(&mut self, node_type: NodeType) {
        self.types.insert(node_type.type_id, node_type);
        self.revision.0 += 1;
    }

    /// Borrows a stored definition, returning `None` for an unknown type ID.
    pub fn get(&self, type_id: u64) -> Option<&NodeType> {
        self.types.get(&type_id)
    }

    /// Copies the current registration revision for explicit consumer comparison.
    pub fn revision(&self) -> CatalogRevision {
        self.revision
    }

    /// Borrows catalog definitions in unspecified hash-map order.
    pub fn types(&self) -> impl Iterator<Item = &NodeType> {
        self.types.values()
    }
}

impl Default for NodeTypeCatalog {
    /// Creates an empty catalog at revision zero, as with [`Self::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl PortTypeRegistry {
    /// Creates an empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or replaces the record at its `type_id`, without validation, revision or notification.
    pub fn register(&mut self, info: PortTypeInfo) {
        self.types.insert(info.type_id, info);
    }

    /// Borrows a registered record, returning `None` for an unknown ID.
    pub fn get(&self, id: PortTypeId) -> Option<&PortTypeInfo> {
        self.types.get(&id)
    }

    /// Checks the output record's directional acceptance of the input type.
    ///
    /// [`PortTypeId::ANY`] on either side succeeds even without a registry entry.
    /// Otherwise the output record must list the input ID in `compatible_with`.
    /// The relation is not symmetric; equal non-wildcard IDs have no implicit match.
    pub fn are_compatible(&self, output_type: PortTypeId, input_type: PortTypeId) -> bool {
        if output_type == PortTypeId::ANY || input_type == PortTypeId::ANY {
            return true;
        }

        self.types.get(&output_type).is_some_and(|info| info.compatible_with.contains(&input_type))
    }

    /// Returns a registered display color, or `Color::TRANSPARENT` for an unknown ID.
    pub fn color(&self, id: PortTypeId) -> Color {
        self.types.get(&id).map(|info| info.color).unwrap_or(Color::TRANSPARENT)
    }
}

impl NodeGraphDocument {
    /// Creates an empty named graph with revision zero, empty history and the default undo limit.
    ///
    /// Runtime initialization and its panic conditions are those of [`Self::from_graph`].
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self::from_graph(NodeGraph::new(id, name))
    }

    /// Wraps supplied graph data with a fresh runtime lifetime, revision zero and empty history.
    ///
    /// The next ID is one above the maximum entity map key, and the undo limit is
    /// [`DEFAULT_MAX_UNDO_DEPTH`]. This constructor performs no serialized-shape,
    /// catalog, endpoint or cycle validation; callers retain supplied-data validity.
    ///
    /// # Panics
    ///
    /// Panics when the checked runtime lifetime counter is exhausted. Computing the
    /// next ID uses ordinary addition, which can overflow for a maximum `u64` key.
    pub fn from_graph(graph: NodeGraph) -> Self {
        static NEXT_LIFETIME: AtomicU64 = AtomicU64::new(1);
        let next_id = next_id_after_graph(&graph);

        Self {
            graph,
            lifetime: NEXT_LIFETIME
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |value| value.checked_add(1))
                .expect("node document lifetime exhausted"),
            revision: GraphRevision(0),
            next_id,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_undo_depth: DEFAULT_MAX_UNDO_DEPTH,
        }
    }

    /// Replaces the undo limit and trims only the current undo stack.
    ///
    /// A zero limit clears undo history; excess entries are dropped oldest first.
    /// Revision and redo history are unchanged.
    pub fn with_max_undo_depth(mut self, max_undo_depth: usize) -> Self {
        self.max_undo_depth = max_undo_depth;
        self.truncate_undo_stack();
        self
    }

    /// Borrows the current graph without granting mutable entity-map access.
    pub fn graph(&self) -> &NodeGraph {
        &self.graph
    }

    pub(crate) fn lifetime(&self) -> u64 {
        self.lifetime
    }

    /// Copies the mutation revision, incremented once by each successful apply, undo or redo.
    pub fn revision(&self) -> GraphRevision {
        self.revision
    }

    /// Executes one request against cloned graph and allocator candidates, then installs a successful result.
    ///
    /// The optional application validator sees the pretransaction graph and whole
    /// original request once, before built-in execution. Compound children execute
    /// in order without another callback or an implicit graph-wide validation pass.
    ///
    /// On `Ok`, installs the candidate graph/allocator, increments revision once,
    /// records one delta, trims undo and clears redo. Equal-value and empty bulk
    /// requests still commit. On a returned `Err`, these document lanes remain
    /// unchanged. This does not catch panics, arithmetic overflow or allocation
    /// failure, nor roll back arbitrary external callback side effects.
    pub fn apply(&mut self, transaction: GraphTransaction, context: GraphTransactionContext<'_>) -> Result<GraphCommit, GraphError> {
        // Returned errors leave these graph and allocator candidates uninstalled.
        let mut graph = self.graph.clone();
        let mut next_id = self.next_id;
        let delta = execute_transaction(&mut graph, &mut next_id, &transaction, context)?;

        // Install one successful result and record one outer history entry.
        self.graph = graph;
        self.next_id = next_id;
        self.revision.0 += 1;
        self.undo_stack.push(delta.clone());
        self.truncate_undo_stack();
        self.redo_stack.clear();

        Ok(GraphCommit {
            revision: self.revision,
            delta,
        })
    }

    /// Borrows the current node by map key, returning `None` when absent.
    pub fn node(&self, id: u64) -> Option<&GraphNode> {
        self.graph.node(id)
    }

    /// Borrows the current connection by map key, returning `None` when absent.
    pub fn connection(&self, id: u64) -> Option<&GraphConnection> {
        self.graph.connection(id)
    }

    /// Borrows the current frame by map key, returning `None` when absent.
    pub fn frame(&self, id: u64) -> Option<&GraphFrame> {
        self.graph.frame(id)
    }

    /// Collects edges incident to either side of `node_id`, in unspecified hash-map order.
    pub fn connections_for_node(&self, node_id: u64) -> Vec<&GraphConnection> {
        self.graph
            .connections
            .values()
            .filter(|connection| connection.from_node == node_id || connection.to_node == node_id)
            .collect()
    }

    /// Collects edges incident to the node/port pair on either endpoint, in unspecified hash-map order.
    pub fn connections_for_port(&self, node_id: u64, port_id: u32) -> Vec<&GraphConnection> {
        self.graph
            .connections
            .values()
            .filter(|connection| {
                (connection.from_node == node_id && connection.from_port == port_id) || (connection.to_node == node_id && connection.to_port == port_id)
            })
            .collect()
    }

    /// Borrows current nodes in unspecified hash-map order.
    pub fn nodes(&self) -> impl Iterator<Item = &GraphNode> {
        self.graph.nodes()
    }

    /// Borrows current connections in unspecified hash-map order.
    pub fn connections(&self) -> impl Iterator<Item = &GraphConnection> {
        self.graph.connections()
    }

    /// Borrows current frames in unspecified hash-map order.
    pub fn frames(&self) -> impl Iterator<Item = &GraphFrame> {
        self.graph.frames()
    }

    /// Replays the latest inverse delta without catalog or application validation.
    ///
    /// Returns `false` without changes when undo history is empty. Otherwise moves
    /// the delta to redo, increments revision once and keeps the next ID at least
    /// its prior value and one above reconstructed map keys. Compound inverses run
    /// in reverse child order.
    pub fn undo(&mut self) -> bool {
        let Some(delta) = self.undo_stack.pop() else {
            return false;
        };

        apply_delta_inverse(&mut self.graph, &delta);
        self.next_id = next_id_after_graph(&self.graph).max(self.next_id);
        self.redo_stack.push(delta);
        self.revision.0 += 1;

        true
    }

    /// Replays the latest forward delta without catalog or application validation.
    ///
    /// Returns `false` without changes when redo history is empty. Otherwise moves
    /// the delta to undo, applies its depth limit, increments revision once and keeps
    /// the next ID at least its prior value and one above reconstructed map keys.
    /// Compound children replay in stored order.
    pub fn redo(&mut self) -> bool {
        let Some(delta) = self.redo_stack.pop() else {
            return false;
        };

        apply_delta_forward(&mut self.graph, &delta);
        self.next_id = next_id_after_graph(&self.graph).max(self.next_id);
        self.undo_stack.push(delta);
        self.truncate_undo_stack();
        self.revision.0 += 1;

        true
    }

    /// Reports whether an inverse history entry is currently available.
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    /// Reports whether a forward history entry is currently available.
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// Collects current graph errors using the supplied external definitions.
    ///
    /// Checks unknown node types, the first failure for each connection, a separate
    /// duplicate-endpoint scan and topological-sort failure. Hash-map traversal can
    /// affect diagnostic order. This does not invoke an application validator or
    /// validate all positions, frame geometry, metadata or map-key/record-ID agreement.
    pub fn validate(&self, catalog: &NodeTypeCatalog, registry: &PortTypeRegistry) -> Vec<GraphError> {
        validate_graph(&self.graph, catalog, registry)
    }

    /// Returns a Kahn ordering, or sorted residual positive-indegree IDs on failure.
    ///
    /// Edges with absent endpoint nodes are ignored here. Initial ready IDs and each
    /// outgoing list are sorted; newly ready nodes are appended, not globally
    /// reprioritized by ID. Residual IDs may include downstream nodes blocked by
    /// cycles. The result is not an execution or dataflow schedule.
    pub fn topological_sort(&self) -> Result<Vec<u64>, CycleError> {
        topological_sort_graph(&self.graph)
    }

    /// Reports whether [`Self::topological_sort`] leaves nodes unprocessed.
    ///
    /// This shares that method's treatment of dangling endpoints.
    pub fn has_cycles(&self) -> bool {
        self.topological_sort().is_err()
    }

    /// Clones graph content only, excluding document history, revision, allocator, lifetime and session state.
    pub fn to_serializable(&self) -> SerializableGraph {
        self.graph.clone()
    }

    /// Checks entity map-key/record-ID agreement and positive frame size, then creates fresh runtime state.
    ///
    /// Returns the first shape failure in current map order. It does not validate
    /// catalog types, ports, dangling edges or cycles, migrate metadata, or perform
    /// file I/O. Runtime initialization and its panic conditions are those of
    /// [`Self::from_graph`].
    pub fn from_serializable(data: SerializableGraph) -> Result<Self, GraphError> {
        validate_serialized_shape(&data)?;
        Ok(Self::from_graph(data))
    }

    fn truncate_undo_stack(&mut self) {
        // A zero limit retains no inverse history.
        if self.max_undo_depth == 0 {
            self.undo_stack.clear();
            return;
        }

        let overflow = self.undo_stack.len().saturating_sub(self.max_undo_depth);
        if overflow > 0 {
            self.undo_stack.drain(0..overflow);
        }
    }
}

fn execute_transaction(
    graph: &mut NodeGraph,
    next_id: &mut u64,
    transaction: &GraphTransaction,
    context: GraphTransactionContext<'_>,
) -> Result<GraphDelta, GraphError> {
    // The optional application veto precedes built-in candidate execution.
    if let Some(validator) = context.validator {
        validator.validate_transaction(graph, transaction, context.catalog, context.port_registry)?;
    }

    execute_transaction_unvalidated(graph, next_id, transaction, context)
}

fn execute_transaction_unvalidated(
    graph: &mut NodeGraph,
    next_id: &mut u64,
    transaction: &GraphTransaction,
    context: GraphTransactionContext<'_>,
) -> Result<GraphDelta, GraphError> {
    match transaction {
        GraphTransaction::AddNode { type_id, position, title } => add_node(graph, next_id, context.catalog, *type_id, *position, title.clone()),
        GraphTransaction::RemoveNode { node_id } => remove_node(graph, *node_id),
        GraphTransaction::RemoveNodes { node_ids } => {
            let mut deltas = Vec::new();
            for node_id in stable_unique_ids(node_ids.iter().copied()) {
                deltas.push(remove_node(graph, node_id)?);
            }

            Ok(GraphDelta::Compound(deltas))
        }
        GraphTransaction::MoveNodes { moves } => move_nodes(graph, moves),
        GraphTransaction::SetNodeTitle { node_id, title } => {
            let node = graph.nodes.get_mut(node_id).ok_or(GraphError::UnknownNode { node_id: *node_id })?;
            let old_title = node.title.clone();
            node.title = title.clone();

            Ok(GraphDelta::SetNodeTitle {
                id: *node_id,
                old_title,
                new_title: title.clone(),
            })
        }
        GraphTransaction::SetNodeCollapsed { node_id, collapsed } => {
            let node = graph.nodes.get_mut(node_id).ok_or(GraphError::UnknownNode { node_id: *node_id })?;
            let old = node.collapsed;
            node.collapsed = *collapsed;

            Ok(GraphDelta::SetNodeCollapsed {
                id: *node_id,
                old,
                new: *collapsed,
            })
        }
        GraphTransaction::SetParameter { node_id, key, value } => {
            let node = graph.nodes.get_mut(node_id).ok_or(GraphError::UnknownNode { node_id: *node_id })?;
            let old = node.parameters.insert(key.clone(), value.clone());

            Ok(GraphDelta::SetParameter {
                node_id: *node_id,
                key: key.clone(),
                old,
                new: value.clone(),
            })
        }
        GraphTransaction::AddConnection {
            from_node,
            from_port,
            to_node,
            to_port,
        } => add_connection(graph, next_id, context.catalog, context.port_registry, *from_node, *from_port, *to_node, *to_port),
        GraphTransaction::RemoveConnection { connection_id } => remove_connection(graph, *connection_id),
        GraphTransaction::ReplaceConnection {
            old_connection_id,
            from_node,
            from_port,
            to_node,
            to_port,
        } => {
            let remove_delta = remove_connection(graph, *old_connection_id)?;
            let add_delta = add_connection(graph, next_id, context.catalog, context.port_registry, *from_node, *from_port, *to_node, *to_port)?;

            Ok(GraphDelta::Compound(vec![remove_delta, add_delta]))
        }
        GraphTransaction::AddFrame { title, position, size, color } => add_frame(graph, next_id, title.clone(), *position, *size, *color),
        GraphTransaction::RemoveFrame { frame_id } => {
            let frame = graph.frames.remove(frame_id).ok_or(GraphError::UnknownFrame { frame_id: *frame_id })?;
            Ok(GraphDelta::RemoveFrame { frame })
        }
        GraphTransaction::SetFrameTitle { frame_id, title } => {
            let frame = graph.frames.get_mut(frame_id).ok_or(GraphError::UnknownFrame { frame_id: *frame_id })?;
            let old_title = frame.title.clone();
            frame.title = title.clone();

            Ok(GraphDelta::SetFrameTitle {
                id: *frame_id,
                old_title,
                new_title: title.clone(),
            })
        }
        GraphTransaction::MoveFrame { frame_id, new_pos } => {
            let frame = graph.frames.get_mut(frame_id).ok_or(GraphError::UnknownFrame { frame_id: *frame_id })?;
            let old_pos = frame.position;
            frame.position = *new_pos;

            Ok(GraphDelta::MoveFrame {
                id: *frame_id,
                old_pos,
                new_pos: *new_pos,
            })
        }
        GraphTransaction::MoveFrameWithNodes { frame_id, new_pos, node_moves } => move_frame_with_nodes(graph, *frame_id, *new_pos, node_moves),
        GraphTransaction::ResizeFrame { frame_id, new_size } => {
            validate_frame_size(*new_size)?;
            let frame = graph.frames.get_mut(frame_id).ok_or(GraphError::UnknownFrame { frame_id: *frame_id })?;
            let old_size = frame.size;
            frame.size = *new_size;

            Ok(GraphDelta::ResizeFrame {
                id: *frame_id,
                old_size,
                new_size: *new_size,
            })
        }
        GraphTransaction::SetFrameCollapsed { frame_id, collapsed } => {
            let frame = graph.frames.get_mut(frame_id).ok_or(GraphError::UnknownFrame { frame_id: *frame_id })?;
            let old = frame.collapsed;
            frame.collapsed = *collapsed;

            Ok(GraphDelta::SetFrameCollapsed {
                id: *frame_id,
                old,
                new: *collapsed,
            })
        }
        GraphTransaction::DuplicateSelection { entities, offset } => duplicate_selection(graph, next_id, entities, *offset),
        GraphTransaction::Compound(transactions) => {
            if transactions.is_empty() {
                return Err(GraphError::EmptyCompound);
            }

            let mut deltas = Vec::with_capacity(transactions.len());
            for transaction in transactions {
                deltas.push(execute_transaction_unvalidated(graph, next_id, transaction, context)?);
            }

            Ok(GraphDelta::Compound(deltas))
        }
    }
}

fn add_node(
    graph: &mut NodeGraph,
    next_id: &mut u64,
    catalog: &NodeTypeCatalog,
    type_id: u64,
    position: (f64, f64),
    title: Option<String>,
) -> Result<GraphDelta, GraphError> {
    let node_type = catalog.get(type_id).ok_or(GraphError::UnknownNodeType { node_id: 0, type_id })?;

    let node = GraphNode {
        id: allocate_id(next_id),
        type_id,
        position,
        title: title.unwrap_or_else(|| node_type.default_title.clone()),
        collapsed: false,
        parameters: HashMap::new(),
    };

    graph.nodes.insert(node.id, node.clone());

    Ok(GraphDelta::AddNode { node })
}

fn remove_node(graph: &mut NodeGraph, node_id: u64) -> Result<GraphDelta, GraphError> {
    let node = graph.nodes.remove(&node_id).ok_or(GraphError::UnknownNode { node_id })?;

    // Retain every incident edge for inverse replay, ordered by edge ID.
    let connection_ids: Vec<u64> = graph
        .connections
        .values()
        .filter(|connection| connection.from_node == node_id || connection.to_node == node_id)
        .map(|connection| connection.id)
        .collect();
    let mut connections = Vec::with_capacity(connection_ids.len());
    for connection_id in connection_ids {
        if let Some(connection) = graph.connections.remove(&connection_id) {
            connections.push(connection);
        }
    }

    connections.sort_by_key(|connection| connection.id);

    Ok(GraphDelta::RemoveNode { node, connections })
}

fn move_nodes(graph: &mut NodeGraph, moves: &[(u64, (f64, f64))]) -> Result<GraphDelta, GraphError> {
    // Keep first ID order and latest requested positions, then resolve every node.
    let moves = stable_latest_node_moves(moves);
    for (node_id, _) in &moves {
        if !graph.nodes.contains_key(node_id) {
            return Err(GraphError::UnknownNode { node_id: *node_id });
        }
    }

    // Apply positions only after the complete normalized ID set has resolved.
    let mut delta_moves = Vec::with_capacity(moves.len());
    for (node_id, new_pos) in moves {
        let node = graph.nodes.get_mut(&node_id).expect("validated node exists");
        let old_pos = node.position;
        node.position = new_pos;
        delta_moves.push((node_id, old_pos, new_pos));
    }

    if delta_moves.len() == 1 {
        let (id, old_pos, new_pos) = delta_moves[0];
        Ok(GraphDelta::MoveNode { id, old_pos, new_pos })
    } else {
        Ok(GraphDelta::MoveNodes { moves: delta_moves })
    }
}

fn add_connection(
    graph: &mut NodeGraph,
    next_id: &mut u64,
    catalog: &NodeTypeCatalog,
    registry: &PortTypeRegistry,
    from_node: u64,
    from_port: u32,
    to_node: u64,
    to_port: u32,
) -> Result<GraphDelta, GraphError> {
    let connection = GraphConnection {
        id: allocate_id(next_id),
        from_node,
        from_port,
        to_node,
        to_port,
    };

    validate_connection(graph, &connection, catalog, registry)?;

    graph.connections.insert(connection.id, connection.clone());

    Ok(GraphDelta::AddConnection { connection })
}

fn remove_connection(graph: &mut NodeGraph, connection_id: u64) -> Result<GraphDelta, GraphError> {
    let connection = graph
        .connections
        .remove(&connection_id)
        .ok_or(GraphError::UnknownConnection { connection_id })?;

    Ok(GraphDelta::RemoveConnection { connection })
}

fn add_frame(
    graph: &mut NodeGraph,
    next_id: &mut u64,
    title: String,
    position: (f64, f64),
    size: (f64, f64),
    color: (u8, u8, u8),
) -> Result<GraphDelta, GraphError> {
    validate_frame_size(size)?;

    let frame = GraphFrame {
        id: allocate_id(next_id),
        title,
        description: None,
        color,
        position,
        size,
        collapsed: false,
    };

    graph.frames.insert(frame.id, frame.clone());

    Ok(GraphDelta::AddFrame { frame })
}

fn move_frame_with_nodes(graph: &mut NodeGraph, frame_id: u64, frame_new_pos: (f64, f64), node_moves: &[(u64, (f64, f64))]) -> Result<GraphDelta, GraphError> {
    // Node IDs are resolved before looking up or mutating the frame.
    let node_moves = stable_latest_node_moves(node_moves);
    for (node_id, _) in &node_moves {
        if !graph.nodes.contains_key(node_id) {
            return Err(GraphError::UnknownNode { node_id: *node_id });
        }
    }

    let frame = graph.frames.get_mut(&frame_id).ok_or(GraphError::UnknownFrame { frame_id })?;
    let frame_old_pos = frame.position;
    frame.position = frame_new_pos;

    let mut delta_node_moves = Vec::with_capacity(node_moves.len());
    for (node_id, new_pos) in node_moves {
        let node = graph.nodes.get_mut(&node_id).expect("validated node exists");
        let old_pos = node.position;
        node.position = new_pos;
        delta_node_moves.push((node_id, old_pos, new_pos));
    }

    Ok(GraphDelta::MoveFrameWithNodes {
        frame_id,
        frame_old_pos,
        frame_new_pos,
        node_moves: delta_node_moves,
    })
}

fn duplicate_selection(graph: &mut NodeGraph, next_id: &mut u64, entities: &[GraphEntityId], offset: (f64, f64)) -> Result<GraphDelta, GraphError> {
    let node_ids: Vec<u64> = stable_unique_ids(entities.iter().filter_map(|entity| match entity {
        GraphEntityId::Node(node_id) => Some(*node_id),
        _ => None,
    }));
    let frame_ids: Vec<u64> = stable_unique_ids(entities.iter().filter_map(|entity| match entity {
        GraphEntityId::Frame(frame_id) => Some(*frame_id),
        _ => None,
    }));
    let explicitly_selected_connections: HashSet<u64> = entities
        .iter()
        .filter_map(|entity| match entity {
            GraphEntityId::Connection(connection_id) => Some(*connection_id),
            _ => None,
        })
        .collect();

    // Resolve selected nodes before allocating any copies.
    for node_id in &node_ids {
        if !graph.nodes.contains_key(node_id) {
            return Err(GraphError::UnknownNode { node_id: *node_id });
        }
    }

    // Resolve explicit frames without inferring contained-node membership.
    for frame_id in &frame_ids {
        if !graph.frames.contains_key(frame_id) {
            return Err(GraphError::UnknownFrame { frame_id: *frame_id });
        }
    }

    // Even selected edges that will not be copied must name existing edges.
    for connection_id in &explicitly_selected_connections {
        if !graph.connections.contains_key(connection_id) {
            return Err(GraphError::UnknownConnection { connection_id: *connection_id });
        }
    }

    let selected_nodes: HashSet<u64> = node_ids.iter().copied().collect();
    let mut node_map = HashMap::new();
    let mut deltas = Vec::new();

    // Copy nodes first so internal edges can remap both endpoint IDs.
    for node_id in node_ids {
        let original = graph.nodes.get(&node_id).expect("validated node exists");
        let mut node = original.clone();
        node.id = allocate_id(next_id);
        node.position = (node.position.0 + offset.0, node.position.1 + offset.1);
        node_map.insert(node_id, node.id);
        graph.nodes.insert(node.id, node.clone());
        deltas.push(GraphDelta::AddNode { node });
    }

    // Frame copies are independent annotations, offset like the selected nodes.
    for frame_id in frame_ids {
        let original = graph.frames.get(&frame_id).expect("validated frame exists");
        let mut frame = original.clone();
        frame.id = allocate_id(next_id);
        frame.position = (frame.position.0 + offset.0, frame.position.1 + offset.1);
        graph.frames.insert(frame.id, frame.clone());
        deltas.push(GraphDelta::AddFrame { frame });
    }

    // Copy only edges wholly between selected nodes, in original edge-ID order.
    let mut connections: Vec<GraphConnection> = graph
        .connections
        .values()
        .filter(|connection| {
            selected_nodes.contains(&connection.from_node)
                && selected_nodes.contains(&connection.to_node)
                && (explicitly_selected_connections.is_empty()
                    || explicitly_selected_connections.contains(&connection.id)
                    || selected_nodes.contains(&connection.from_node) && selected_nodes.contains(&connection.to_node))
        })
        .cloned()
        .collect();
    connections.sort_by_key(|connection| connection.id);

    for original in connections {
        let connection = GraphConnection {
            id:        allocate_id(next_id),
            from_node: node_map[&original.from_node],
            from_port: original.from_port,
            to_node:   node_map[&original.to_node],
            to_port:   original.to_port,
        };
        graph.connections.insert(connection.id, connection.clone());
        deltas.push(GraphDelta::AddConnection { connection });
    }

    Ok(GraphDelta::Compound(deltas))
}

fn validate_graph(graph: &NodeGraph, catalog: &NodeTypeCatalog, registry: &PortTypeRegistry) -> Vec<GraphError> {
    let mut errors = Vec::new();

    // Catalog failures are collected separately from per-edge validation.
    for node in graph.nodes.values() {
        if catalog.get(node.type_id).is_none() {
            errors.push(GraphError::UnknownNodeType {
                node_id: node.id,
                type_id: node.type_id,
            });
        }
    }

    // Keep both each edge's first failure and the independent duplicate-pair scan.
    let mut endpoint_pairs = HashSet::new();
    for connection in graph.connections.values() {
        if let Err(error) = validate_connection(graph, connection, catalog, registry) {
            errors.push(error);
        }

        let pair = ((connection.from_node, connection.from_port), (connection.to_node, connection.to_port));
        if !endpoint_pairs.insert(pair) {
            errors.push(GraphError::DuplicateConnection { from: pair.0, to: pair.1 });
        }
    }

    // Cycle diagnostics are a separate graph-wide pass.
    if let Err(error) = topological_sort_graph(graph) {
        errors.push(GraphError::CycleDetected {
            involved_nodes: error.involved_nodes,
        });
    }

    errors
}

fn validate_connection(graph: &NodeGraph, connection: &GraphConnection, catalog: &NodeTypeCatalog, registry: &PortTypeRegistry) -> Result<(), GraphError> {
    // Resolve source then target nodes before inspecting their catalog definitions.
    let from_node = graph.nodes.get(&connection.from_node).ok_or(GraphError::DanglingConnection {
        connection_id: connection.id,
        missing_node:  connection.from_node,
    })?;
    let to_node = graph.nodes.get(&connection.to_node).ok_or(GraphError::DanglingConnection {
        connection_id: connection.id,
        missing_node:  connection.to_node,
    })?;

    // The endpoints must refer to distinct nodes.
    if connection.from_node == connection.to_node {
        return Err(GraphError::SelfConnection { node_id: connection.from_node });
    }

    // Resolve both catalog definitions before endpoint port lookup.
    let from_type = catalog.get(from_node.type_id).ok_or(GraphError::UnknownNodeType {
        node_id: from_node.id,
        type_id: from_node.type_id,
    })?;
    let to_type = catalog.get(to_node.type_id).ok_or(GraphError::UnknownNodeType {
        node_id: to_node.id,
        type_id: to_node.type_id,
    })?;

    // Each lookup uses the first matching ID across input ports, then output ports.
    let from_port = find_port(from_type, connection.from_port).ok_or(GraphError::UnknownPort {
        node_id: connection.from_node,
        port_id: connection.from_port,
    })?;
    let to_port = find_port(to_type, connection.to_port).ok_or(GraphError::UnknownPort {
        node_id: connection.to_node,
        port_id: connection.to_port,
    })?;

    // Resolved endpoints must run from Output to Input.
    if from_port.direction != PortDirection::Output || to_port.direction != PortDirection::Input {
        return Err(GraphError::DirectionMismatch { connection_id: connection.id });
    }

    // Type compatibility is directional from the output record.
    if !registry.are_compatible(from_port.type_id, to_port.type_id) {
        return Err(GraphError::TypeMismatch {
            connection_id: connection.id,
            output_type:   from_port.type_id,
            input_type:    to_port.type_id,
        });
    }

    // Exclude the checked edge's own ID when looking for duplicate endpoints.
    for existing in graph.connections.values() {
        if existing.id != connection.id
            && existing.from_node == connection.from_node
            && existing.from_port == connection.from_port
            && existing.to_node == connection.to_node
            && existing.to_port == connection.to_port
        {
            return Err(GraphError::DuplicateConnection {
                from: (connection.from_node, connection.from_port),
                to:   (connection.to_node, connection.to_port),
            });
        }
    }

    // Count source cardinality before target cardinality.
    validate_cardinality(graph, connection.from_node, from_port, connection.id)?;
    validate_cardinality(graph, connection.to_node, to_port, connection.id)?;

    Ok(())
}

fn validate_cardinality(graph: &NodeGraph, node_id: u64, port: &PortDefinition, pending_connection_id: u64) -> Result<(), GraphError> {
    let max = match port.max_connections {
        PortCardinality::Single => 1,
        PortCardinality::Multiple => return Ok(()),
    };

    // Count either endpoint at this node/port ID, then include the checked edge.
    let actual = graph
        .connections
        .values()
        .filter(|connection| {
            connection.id != pending_connection_id
                && ((connection.from_node == node_id && connection.from_port == port.port_id)
                    || (connection.to_node == node_id && connection.to_port == port.port_id))
        })
        .count() as u32
        + 1;

    if actual > max {
        Err(GraphError::CardinalityViolation {
            node_id,
            port_id: port.port_id,
            max,
            actual,
        })
    } else {
        Ok(())
    }
}

// Port IDs share one namespace; the current lookup prefers the input list.
fn find_port(node_type: &NodeType, port_id: u32) -> Option<&PortDefinition> {
    node_type
        .input_ports
        .iter()
        .chain(node_type.output_ports.iter())
        .find(|port| port.port_id == port_id)
}

fn topological_sort_graph(graph: &NodeGraph) -> Result<Vec<u64>, CycleError> {
    let mut indegree: HashMap<u64, usize> = graph.nodes.keys().map(|id| (*id, 0)).collect();
    let mut outgoing: HashMap<u64, Vec<u64>> = HashMap::new();

    // Dangling endpoints are ignored by this ordering pass.
    for connection in graph.connections.values() {
        if graph.nodes.contains_key(&connection.from_node) && graph.nodes.contains_key(&connection.to_node) {
            *indegree.entry(connection.to_node).or_insert(0) += 1;
            outgoing.entry(connection.from_node).or_default().push(connection.to_node);
        }
    }

    // Sort only the initial ready queue; newly ready nodes append during traversal.
    let mut ready: VecDeque<u64> = indegree.iter().filter_map(|(node_id, degree)| (*degree == 0).then_some(*node_id)).collect();
    ready.make_contiguous().sort_unstable();

    let mut sorted = Vec::with_capacity(graph.nodes.len());
    while let Some(node_id) = ready.pop_front() {
        sorted.push(node_id);

        if let Some(targets) = outgoing.get(&node_id) {
            let mut targets = targets.clone();
            targets.sort_unstable();
            for target in targets {
                let degree = indegree.get_mut(&target).expect("target node has indegree");
                *degree -= 1;
                if *degree == 0 {
                    ready.push_back(target);
                }
            }
        }
    }

    if sorted.len() == graph.nodes.len() {
        Ok(sorted)
    } else {
        let mut involved_nodes: Vec<u64> = indegree.into_iter().filter_map(|(node_id, degree)| (degree > 0).then_some(node_id)).collect();
        involved_nodes.sort_unstable();
        Err(CycleError { involved_nodes })
    }
}

// Forward history replay uses stored data without rerunning current validators.
fn apply_delta_forward(graph: &mut NodeGraph, delta: &GraphDelta) {
    match delta {
        GraphDelta::AddNode { node } => {
            graph.nodes.insert(node.id, node.clone());
        }
        GraphDelta::RemoveNode { node, connections } => {
            graph.nodes.remove(&node.id);
            for connection in connections {
                graph.connections.remove(&connection.id);
            }
        }
        GraphDelta::MoveNode { id, new_pos, .. } => {
            if let Some(node) = graph.nodes.get_mut(id) {
                node.position = *new_pos;
            }
        }
        GraphDelta::MoveNodes { moves } => {
            for (id, _, new_pos) in moves {
                if let Some(node) = graph.nodes.get_mut(id) {
                    node.position = *new_pos;
                }
            }
        }
        GraphDelta::SetNodeTitle { id, new_title, .. } => {
            if let Some(node) = graph.nodes.get_mut(id) {
                node.title = new_title.clone();
            }
        }
        GraphDelta::SetNodeCollapsed { id, new, .. } => {
            if let Some(node) = graph.nodes.get_mut(id) {
                node.collapsed = *new;
            }
        }
        GraphDelta::SetParameter { node_id, key, new, .. } => {
            if let Some(node) = graph.nodes.get_mut(node_id) {
                node.parameters.insert(key.clone(), new.clone());
            }
        }
        GraphDelta::AddConnection { connection } => {
            graph.connections.insert(connection.id, connection.clone());
        }
        GraphDelta::RemoveConnection { connection } => {
            graph.connections.remove(&connection.id);
        }
        GraphDelta::AddFrame { frame } => {
            graph.frames.insert(frame.id, frame.clone());
        }
        GraphDelta::RemoveFrame { frame } => {
            graph.frames.remove(&frame.id);
        }
        GraphDelta::SetFrameTitle { id, new_title, .. } => {
            if let Some(frame) = graph.frames.get_mut(id) {
                frame.title = new_title.clone();
            }
        }
        GraphDelta::MoveFrame { id, new_pos, .. } => {
            if let Some(frame) = graph.frames.get_mut(id) {
                frame.position = *new_pos;
            }
        }
        GraphDelta::MoveFrameWithNodes {
            frame_id,
            frame_new_pos,
            node_moves,
            ..
        } => {
            if let Some(frame) = graph.frames.get_mut(frame_id) {
                frame.position = *frame_new_pos;
            }

            for (node_id, _, new_pos) in node_moves {
                if let Some(node) = graph.nodes.get_mut(node_id) {
                    node.position = *new_pos;
                }
            }
        }
        GraphDelta::ResizeFrame { id, new_size, .. } => {
            if let Some(frame) = graph.frames.get_mut(id) {
                frame.size = *new_size;
            }
        }
        GraphDelta::SetFrameCollapsed { id, new, .. } => {
            if let Some(frame) = graph.frames.get_mut(id) {
                frame.collapsed = *new;
            }
        }
        GraphDelta::Compound(deltas) => {
            for delta in deltas {
                apply_delta_forward(graph, delta);
            }
        }
    }
}

// Inverse history restores stored values and reverses compound child order.
fn apply_delta_inverse(graph: &mut NodeGraph, delta: &GraphDelta) {
    match delta {
        GraphDelta::AddNode { node } => {
            graph.nodes.remove(&node.id);

            let connection_ids: Vec<u64> = graph
                .connections
                .values()
                .filter(|connection| connection.from_node == node.id || connection.to_node == node.id)
                .map(|connection| connection.id)
                .collect();

            for connection_id in connection_ids {
                graph.connections.remove(&connection_id);
            }
        }
        GraphDelta::RemoveNode { node, connections } => {
            graph.nodes.insert(node.id, node.clone());
            for connection in connections {
                graph.connections.insert(connection.id, connection.clone());
            }
        }
        GraphDelta::MoveNode { id, old_pos, .. } => {
            if let Some(node) = graph.nodes.get_mut(id) {
                node.position = *old_pos;
            }
        }
        GraphDelta::MoveNodes { moves } => {
            for (id, old_pos, _) in moves {
                if let Some(node) = graph.nodes.get_mut(id) {
                    node.position = *old_pos;
                }
            }
        }
        GraphDelta::SetNodeTitle { id, old_title, .. } => {
            if let Some(node) = graph.nodes.get_mut(id) {
                node.title = old_title.clone();
            }
        }
        GraphDelta::SetNodeCollapsed { id, old, .. } => {
            if let Some(node) = graph.nodes.get_mut(id) {
                node.collapsed = *old;
            }
        }
        GraphDelta::SetParameter { node_id, key, old, .. } => {
            if let Some(node) = graph.nodes.get_mut(node_id) {
                if let Some(old) = old {
                    node.parameters.insert(key.clone(), old.clone());
                } else {
                    node.parameters.remove(key);
                }
            }
        }
        GraphDelta::AddConnection { connection } => {
            graph.connections.remove(&connection.id);
        }
        GraphDelta::RemoveConnection { connection } => {
            graph.connections.insert(connection.id, connection.clone());
        }
        GraphDelta::AddFrame { frame } => {
            graph.frames.remove(&frame.id);
        }
        GraphDelta::RemoveFrame { frame } => {
            graph.frames.insert(frame.id, frame.clone());
        }
        GraphDelta::SetFrameTitle { id, old_title, .. } => {
            if let Some(frame) = graph.frames.get_mut(id) {
                frame.title = old_title.clone();
            }
        }
        GraphDelta::MoveFrame { id, old_pos, .. } => {
            if let Some(frame) = graph.frames.get_mut(id) {
                frame.position = *old_pos;
            }
        }
        GraphDelta::MoveFrameWithNodes {
            frame_id,
            frame_old_pos,
            node_moves,
            ..
        } => {
            if let Some(frame) = graph.frames.get_mut(frame_id) {
                frame.position = *frame_old_pos;
            }

            for (node_id, old_pos, _) in node_moves {
                if let Some(node) = graph.nodes.get_mut(node_id) {
                    node.position = *old_pos;
                }
            }
        }
        GraphDelta::ResizeFrame { id, old_size, .. } => {
            if let Some(frame) = graph.frames.get_mut(id) {
                frame.size = *old_size;
            }
        }
        GraphDelta::SetFrameCollapsed { id, old, .. } => {
            if let Some(frame) = graph.frames.get_mut(id) {
                frame.collapsed = *old;
            }
        }
        GraphDelta::Compound(deltas) => {
            for delta in deltas.iter().rev() {
                apply_delta_inverse(graph, delta);
            }
        }
    }
}

fn validate_serialized_shape(graph: &NodeGraph) -> Result<(), GraphError> {
    // Check map/record identity in separate entity passes; frames also require positive size.
    for (id, node) in &graph.nodes {
        if *id != node.id {
            return Err(GraphError::InvalidSerializedGraph {
                reason: format!("node map key {} does not match node id {}", id, node.id),
            });
        }
    }

    for (id, connection) in &graph.connections {
        if *id != connection.id {
            return Err(GraphError::InvalidSerializedGraph {
                reason: format!("connection map key {} does not match connection id {}", id, connection.id),
            });
        }
    }

    for (id, frame) in &graph.frames {
        if *id != frame.id {
            return Err(GraphError::InvalidSerializedGraph {
                reason: format!("frame map key {} does not match frame id {}", id, frame.id),
            });
        }

        // Shape admission checks positivity, without imposing finite geometry.
        validate_frame_size(frame.size)?;
    }

    Ok(())
}

fn validate_frame_size(size: (f64, f64)) -> Result<(), GraphError> {
    if size.0 > 0.0 && size.1 > 0.0 { Ok(()) } else { Err(GraphError::InvalidFrameSize { size }) }
}

fn allocate_id(next_id: &mut u64) -> u64 {
    let id = *next_id;
    *next_id += 1;
    id
}

// Allocation follows map keys, using the existing ordinary maximum-plus-one arithmetic.
fn next_id_after_graph(graph: &NodeGraph) -> u64 {
    graph
        .nodes
        .keys()
        .chain(graph.connections.keys())
        .chain(graph.frames.keys())
        .copied()
        .max()
        .unwrap_or(0)
        + 1
}

// Deduplicate membership without disturbing the caller's first-occurrence order.
fn stable_unique_ids(ids: impl Iterator<Item = u64>) -> Vec<u64> {
    let mut seen = BTreeSet::new();
    ids.filter(|id| seen.insert(*id)).collect()
}

// Keep each ID's first slot while replacing its position on later occurrences.
fn stable_latest_node_moves(moves: &[(u64, (f64, f64))]) -> Vec<(u64, (f64, f64))> {
    let mut index_by_id: HashMap<u64, usize> = HashMap::new();
    let mut normalized: Vec<(u64, (f64, f64))> = Vec::new();
    for (node_id, position) in moves {
        if let Some(index) = index_by_id.get(node_id).copied() {
            normalized[index].1 = *position;
        } else {
            index_by_id.insert(*node_id, normalized.len());
            normalized.push((*node_id, *position));
        }
    }

    normalized
}
