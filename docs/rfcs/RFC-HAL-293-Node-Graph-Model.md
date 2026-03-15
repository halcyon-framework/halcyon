# RFC-HAL-293: **Node Graph Model — Data Structure and Serialization**

### *Pure Data Model for Node Graphs with Undo/Redo and Validation*

**Author:** Daedalus
**Status:** Draft (Binding upon adoption)
**Depends on:**

* RFC-HAL-002 (Constitution & Architectural Invariants)
* RFC-HAL-287 (Port Model)

---

# 1. Purpose

Define the pure data model for a node graph: nodes, connections, frames, and metadata. This model is independent of rendering — it can exist without a canvas, be serialized/deserialized, validated, and manipulated programmatically. The visual layer (RFC-294) projects this model onto the canvas.

---

# 2. Graph Data Structure

```rust
pub struct NodeGraph {
    pub id: u64,
    pub name: String,
    /// All nodes in the graph.
    nodes: HashMap<u64, GraphNode>,
    /// All connections.
    connections: HashMap<u64, GraphConnection>,
    /// All frames.
    frames: HashMap<u64, GraphFrame>,
    /// Metadata.
    pub metadata: GraphMetadata,
    /// Next available ID.
    next_id: u64,
    /// Undo/redo stack.
    undo_stack: Vec<GraphDelta>,
    redo_stack: Vec<GraphDelta>,
}

pub struct GraphNode {
    pub id: u64,
    pub type_id: u64,
    pub position: (f64, f64),
    pub title: String,
    pub collapsed: bool,
    /// Per-node parameter values (opaque to the framework).
    pub parameters: HashMap<String, ParameterValue>,
}

pub struct GraphConnection {
    pub id: u64,
    pub from_node: u64,
    pub from_port: u32,
    pub to_node: u64,
    pub to_port: u32,
}

pub struct GraphFrame {
    pub id: u64,
    pub title: String,
    pub description: Option<String>,
    pub color: (u8, u8, u8),
    pub position: (f64, f64),
    pub size: (f64, f64),
}

pub struct GraphMetadata {
    pub created_at: Option<String>,
    pub modified_at: Option<String>,
    pub version: u32,
    pub custom: HashMap<String, String>,
}
```

### Parameter Values

```rust
#[derive(Debug, Clone, PartialEq)]
pub enum ParameterValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    Color(u8, u8, u8, u8),
    Vec2(f64, f64),
    Vec3(f64, f64, f64),
    Enum(u32),
    Custom(Vec<u8>),  // opaque application data
}
```

---

# 3. Graph Operations

All mutations go through methods that produce `GraphDelta` entries for undo/redo.

```rust
impl NodeGraph {
    // === Node Operations ===
    pub fn add_node(&mut self, type_id: u64, position: (f64, f64)) -> u64;
    pub fn remove_node(&mut self, node_id: u64);
    pub fn move_node(&mut self, node_id: u64, new_pos: (f64, f64));
    pub fn set_node_title(&mut self, node_id: u64, title: String);
    pub fn set_node_collapsed(&mut self, node_id: u64, collapsed: bool);
    pub fn set_parameter(&mut self, node_id: u64, key: &str, value: ParameterValue);

    // === Connection Operations ===
    pub fn add_connection(&mut self, from_node: u64, from_port: u32, to_node: u64, to_port: u32) -> Result<u64, ConnectionError>;
    pub fn remove_connection(&mut self, connection_id: u64);

    // === Frame Operations ===
    pub fn add_frame(&mut self, title: String, position: (f64, f64), size: (f64, f64)) -> u64;
    pub fn remove_frame(&mut self, frame_id: u64);
    pub fn move_frame(&mut self, frame_id: u64, new_pos: (f64, f64));
    pub fn resize_frame(&mut self, frame_id: u64, new_size: (f64, f64));

    // === Bulk Operations ===
    pub fn remove_nodes(&mut self, ids: &[u64]);  // also removes connected wires
    pub fn duplicate_nodes(&mut self, ids: &[u64], offset: (f64, f64)) -> Vec<(u64, u64)>;
    pub fn move_nodes(&mut self, ids: &[u64], dx: f64, dy: f64);

    // === Query ===
    pub fn node(&self, id: u64) -> Option<&GraphNode>;
    pub fn connection(&self, id: u64) -> Option<&GraphConnection>;
    pub fn connections_for_node(&self, node_id: u64) -> Vec<&GraphConnection>;
    pub fn connections_for_port(&self, node_id: u64, port_id: u32) -> Vec<&GraphConnection>;
    pub fn nodes(&self) -> impl Iterator<Item = &GraphNode>;
    pub fn connections(&self) -> impl Iterator<Item = &GraphConnection>;
    pub fn frames(&self) -> impl Iterator<Item = &GraphFrame>;

    // === Undo/Redo ===
    pub fn undo(&mut self) -> bool;
    pub fn redo(&mut self) -> bool;
    pub fn can_undo(&self) -> bool;
    pub fn can_redo(&self) -> bool;

    // === Validation ===
    pub fn validate(&self, registry: &PortTypeRegistry) -> Vec<GraphError>;
    pub fn topological_sort(&self) -> Result<Vec<u64>, CycleError>;
    pub fn has_cycles(&self) -> bool;
}
```

---

# 4. Undo/Redo

### Delta Model

```rust
#[derive(Debug, Clone)]
pub enum GraphDelta {
    AddNode { node: GraphNode },
    RemoveNode { node: GraphNode, connections: Vec<GraphConnection> },
    MoveNode { id: u64, old_pos: (f64, f64), new_pos: (f64, f64) },
    MoveNodes { moves: Vec<(u64, (f64, f64), (f64, f64))> },
    SetNodeTitle { id: u64, old_title: String, new_title: String },
    SetNodeCollapsed { id: u64, old: bool, new: bool },
    SetParameter { node_id: u64, key: String, old: Option<ParameterValue>, new: ParameterValue },
    AddConnection { connection: GraphConnection },
    RemoveConnection { connection: GraphConnection },
    AddFrame { frame: GraphFrame },
    RemoveFrame { frame: GraphFrame },
    MoveFrame { id: u64, old_pos: (f64, f64), new_pos: (f64, f64) },
    ResizeFrame { id: u64, old_size: (f64, f64), new_size: (f64, f64) },
    /// Compound delta: multiple operations as one undo step.
    Compound(Vec<GraphDelta>),
}
```

### Invariants

**INV-293-U1: Every Mutation Produces a Delta**
Every `pub` mutation method on `NodeGraph` pushes a `GraphDelta` to the undo stack and clears the redo stack.

**INV-293-U2: Compound Operations**
Bulk operations (duplicate, remove multiple nodes) produce a single `Compound` delta so they undo as one step.

**INV-293-U3: Cascading Deltas**
Removing a node also removes all its connections. The delta captures both the node AND the connections, so undo restores everything.

**INV-293-U4: Move Coalescing**
Multiple `move_node` calls during a single drag operation are coalesced into one delta (old position at drag start, new position at drag end). Not one delta per mouse move event.

**INV-293-U5: Undo Stack Limit**
Configurable maximum undo depth (default 100). Oldest deltas are dropped when the limit is exceeded.

---

# 5. Serialization

**INV-293-S1: Serde-Compatible**
`GraphNode`, `GraphConnection`, `GraphFrame`, `GraphMetadata`, and `ParameterValue` all derive `serde::Serialize` and `serde::Deserialize`.

**INV-293-S2: Format-Agnostic**
The framework provides the serde derives. The application chooses the format (JSON, MessagePack, CBOR, etc.).

**INV-293-S3: Export/Import**
```rust
impl NodeGraph {
    pub fn to_serializable(&self) -> SerializableGraph;
    pub fn from_serializable(data: SerializableGraph) -> Self;
}
```

**INV-293-S4: Version Field**
`GraphMetadata.version` allows forward-compatible schema evolution. Applications can migrate old graph formats.

---

# 6. Validation

```rust
#[derive(Debug)]
pub enum GraphError {
    DanglingConnection { connection_id: u64, missing_node: u64 },
    TypeMismatch { connection_id: u64, output_type: PortTypeId, input_type: PortTypeId },
    CycleDetected { involved_nodes: Vec<u64> },
    DuplicateConnection { from: (u64, u32), to: (u64, u32) },
    UnknownNodeType { node_id: u64, type_id: u64 },
    CardinalityViolation { node_id: u64, port_id: u32, max: u32, actual: u32 },
}
```

**INV-293-V1: Validate on Demand**
Validation is NOT automatic. The application calls `graph.validate()` when needed (e.g., before execution, after load).

**INV-293-V2: Topological Sort**
`topological_sort()` returns nodes in execution order for DAGs. Returns `CycleError` if the graph has cycles.

---

# 7. Subgraph Extraction (Future Extension)

**INV-293-SG1: Extract Subgraph**
Select a set of nodes → extract as a reusable subgraph. Internal connections are preserved. External connections become exposed ports on the subgraph's boundary.

This is deferred to a future RFC. The data model supports it (a subgraph is a `NodeGraph` with additional "boundary port" metadata), but the interaction and rendering are complex.

---

# 8. Acceptance Criteria

- Add/remove/move nodes and connections
- Undo reverses the last operation exactly
- Redo re-applies after undo
- Compound operations (duplicate, bulk delete) undo as one step
- Removing a node removes all its connections (and undo restores all)
- Move coalescing: drag produces one undo step
- Serialization round-trips: `to_serializable → serialize → deserialize → from_serializable` produces equivalent graph
- `validate()` detects dangling connections, type mismatches, cycles
- `topological_sort()` returns correct execution order for DAGs
- `has_cycles()` detects cycles

---

# 9. Non-Goals

- Execution engine (running the graph — application layer)
- Live data flow (passing values through connections — application layer)
- Graph diffing (comparing two versions of a graph — future)
- Collaborative editing (multi-user concurrent edits — future)
- Subgraph composition (future extension, §7)
