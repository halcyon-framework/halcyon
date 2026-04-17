# SPEC-HAL-294: **Node Flow Editor — Top-Level Composition Widget**

### *The Assembled Node Graph Editor Widget*

**Author:** Daedalus
**Status:** Draft (Binding upon adoption)
**Depends on:**

* SPEC-HAL-002 (Constitution & Architectural Invariants)
* SPEC-HAL-284 (Infinite Canvas)
* SPEC-HAL-285 (Canvas Item Protocol)
* SPEC-HAL-286 (Node Widget)
* SPEC-HAL-287 (Port Model)
* SPEC-HAL-288 (Wire Rendering)
* SPEC-HAL-289 (Connection Interaction)
* SPEC-HAL-290 (Node Selection and Multi-Select)
* SPEC-HAL-291 (Node Search / Quick Add)
* SPEC-HAL-292 (Frame and Comment Group)
* SPEC-HAL-293 (Node Graph Model)

---

# 1. Purpose

Define the top-level widget that composes all node graph subsystems into a single embeddable editor. This is the public API surface that applications interact with — the only widget they need to instantiate.

The NodeFlowEditor owns the canvas, the graph model, the visual state, and the interaction orchestration. Applications provide a node type catalog and receive callbacks when the graph changes.

---

# 2. Widget Architecture

```rust
pub struct NodeFlowEditor {
    id: WidgetInternalId,
    /// The underlying canvas.
    canvas: InfiniteCanvas,
    /// The graph data model (pure data, serializable).
    graph: NodeGraph,
    /// Node type catalog (application-provided).
    catalog: NodeTypeCatalog,
    /// Port type registry (application-provided).
    port_registry: PortTypeRegistry,
    /// Visual instances (projected from graph model).
    node_visuals: HashMap<u64, NodeInstance>,
    wire_visuals: Vec<WireDescriptor>,
    frame_visuals: HashMap<u64, FrameInstance>,
    /// Interaction state.
    interaction: InteractionState,
    /// Search overlay state.
    search_overlay: Option<NodeSearchOverlay>,
    /// Configuration.
    config: NodeFlowConfig,
    /// Callbacks.
    callbacks: NodeFlowCallbacks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InteractionState {
    #[default]
    Idle,
    Panning,
    DraggingNodes { anchor: WorldPoint },
    DraggingWire { from_node: u64, from_port: u32, is_output: bool },
    RubberBandSelecting { start: WorldPoint },
    ResizingFrame { frame_id: u64, edge: ResizeEdge },
    InlineEditing { target_id: u64 },
}
```

---

# 3. Configuration

```rust
pub struct NodeFlowConfig {
    /// Whether the editor is read-only (view only, no editing).
    pub read_only: bool,
    /// Whether to show the minimap.
    pub show_minimap: bool,
    /// Wire style.
    pub wire_style: WireStyle,
    /// Whether to show arrowheads on wires.
    pub show_arrowheads: bool,
    /// Whether grid snapping is enabled.
    pub snap_to_grid: bool,
    /// Whether to allow cycles in the graph.
    pub allow_cycles: bool,
    /// Whether dropping a wire on empty space opens node search.
    pub auto_search_on_drop: bool,
    /// Maximum undo depth.
    pub max_undo_depth: usize,
    /// Background style.
    pub background: CanvasBackground,
}
```

---

# 4. Builder API

```rust
NodeFlowEditor::new()
    .with_catalog(catalog)
    .with_port_registry(registry)
    .with_graph(existing_graph)  // or starts with empty graph
    .with_config(NodeFlowConfig {
        read_only: false,
        show_minimap: true,
        wire_style: WireStyle::Bezier,
        snap_to_grid: true,
        allow_cycles: false,
        auto_search_on_drop: true,
        ..Default::default()
    })
    .on_graph_changed(|graph| { /* auto-save, execute, etc. */ })
    .on_node_selected(|node_id| { /* show properties panel */ })
    .on_connection_created(|from, to| { /* validate, trigger execution */ })
    .on_connection_removed(|wire_id| { /* update execution */ })
```

---

# 5. Model-Visual Synchronization

**INV-294-MV1: Graph Is Source of Truth**
The `NodeGraph` (SPEC-293) is the authoritative data model. `node_visuals`, `wire_visuals`, and `frame_visuals` are projections of the graph model for rendering.

**INV-294-MV2: Projection on Change**
When the graph changes (add/remove/move node, add/remove connection), the visual layer is updated to match. This is a one-way projection: graph → visuals. Visual state (hover, animation) does not flow back to the graph.

**INV-294-MV3: Visual-Only State**
Some state is visual-only and does NOT live in the graph model:
- Hover state
- Selection state (selection is ephemeral, not serialized)
- Animation progress
- Collapsed state is in BOTH model and visual (it persists in the graph)

**INV-294-MV4: Bulk Sync**
When loading a graph (`set_graph()`), all visuals are rebuilt from scratch. When modifying incrementally, only affected visuals are updated.

---

# 6. Event Orchestration

The NodeFlowEditor is the single event handler. It dispatches events based on interaction state:

```
Event arrives (pointer, key)
├── If search overlay is open → dispatch to search overlay
├── If inline editing → dispatch to text input
├── If dragging wire → update preview wire, check port snapping
├── If dragging nodes → update positions, grid snap
├── If rubber band → update selection rectangle
├── Else → standard dispatch:
│   ├── Hit test: port? → start wire drag
│   ├── Hit test: node title? → start node drag (or double-click rename)
│   ├── Hit test: node body? → start node drag
│   ├── Hit test: wire? → select wire
│   ├── Hit test: frame border? → select/drag/resize frame
│   ├── Hit test: empty space? → start rubber band (or pan)
│   └── Keyboard:
│       ├── Delete → delete selected
│       ├── Ctrl+A → select all
│       ├── Ctrl+D → duplicate selected
│       ├── Ctrl+C/V/X → copy/paste/cut
│       ├── Ctrl+Z/Y → undo/redo
│       ├── Tab → open node search
│       ├── F → zoom to fit
│       └── Escape → deselect / close overlay / cancel drag
```

---

# 7. Keyboard Shortcuts

| Key | Action |
|-----|--------|
| Delete / Backspace | Delete selected items |
| Ctrl+A | Select all |
| Ctrl+D | Duplicate selected |
| Ctrl+C | Copy selected |
| Ctrl+V | Paste |
| Ctrl+X | Cut |
| Ctrl+Z | Undo |
| Ctrl+Y / Ctrl+Shift+Z | Redo |
| Tab | Open node search at viewport center |
| Escape | Deselect all / close overlay / cancel drag |
| F | Zoom to fit all items |
| Home / 0 | Reset view (zoom=1, center) |
| +/= | Zoom in |
| - | Zoom out |
| Arrows | Nudge selected items (1 grid unit) |
| Shift+Arrows | Nudge selected items (10 grid units) |
| Space+Drag | Pan canvas |
| Middle-click+Drag | Pan canvas |
| Ctrl+Scroll | Zoom |

---

# 8. Read-Only Mode

**INV-294-RO1: View Only**
When `config.read_only == true`:
- All editing interactions are disabled (no drag-to-connect, no move, no delete, no add)
- Selection still works (for inspection)
- Pan and zoom still work
- Context menus show only "view" options
- Node search is disabled
- Undo/redo is disabled

Useful for documentation, code review, debugging visualization.

---

# 9. Execution Visualization

**INV-294-EV1: Active Node Highlighting**
The application can mark nodes as "currently executing":

```rust
editor.set_node_state(node_id, NodeVisualState::Running);
editor.set_node_state(node_id, NodeVisualState::Completed);
editor.set_node_state(node_id, NodeVisualState::Error);
```

This updates the visual state without modifying the graph model.

**INV-294-EV2: Wire Flow Animation (Future)**
Future: animated dots on wires showing data flow during execution. Uses the `time_seconds` shader uniform. Deferred.

---

# 10. Public API

```rust
impl NodeFlowEditor {
    // === Graph Access ===
    pub fn graph(&self) -> &NodeGraph;
    pub fn graph_mut(&mut self) -> &mut NodeGraph;
    pub fn set_graph(&mut self, graph: NodeGraph);

    // === Visual State ===
    pub fn set_node_state(&mut self, node_id: u64, state: NodeVisualState);
    pub fn selected_nodes(&self) -> Vec<u64>;
    pub fn selected_connections(&self) -> Vec<u64>;

    // === View Control ===
    pub fn zoom_to_fit(&mut self);
    pub fn zoom_to_node(&mut self, node_id: u64);
    pub fn pan_to(&mut self, pos: WorldPoint);
    pub fn reset_view(&mut self);
    pub fn current_transform(&self) -> &CanvasTransform;

    // === Catalog ===
    pub fn set_catalog(&mut self, catalog: NodeTypeCatalog);
    pub fn set_port_registry(&mut self, registry: PortTypeRegistry);
}
```

---

# 11. Acceptance Criteria

- Empty editor renders with grid background and minimap
- Adding nodes from search overlay places them on canvas
- Dragging from port to port creates connections with bezier wires
- Multi-select with rubber band, move as group
- Delete removes selected nodes and their connections, undoable
- Ctrl+Z/Y undoes/redoes all operations
- Read-only mode prevents all editing but allows pan/zoom/select
- `set_graph()` loads and displays an existing graph
- `graph().to_serializable()` round-trips correctly
- Execution visualization: `set_node_state(Running)` highlights the node
- All keyboard shortcuts from §7 work
- Zoom-to-fit frames all nodes

---

# 12. Non-Goals

- Graph execution engine (application runs the graph)
- Live value display on wires (future extension)
- Custom node body widgets (v1 uses paint callbacks, not child widgets)
- Multi-graph tabs (application composes multiple editors)
- Collaborative real-time editing (future)
- Plugin system for custom interactions (future)
