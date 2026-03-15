# RFC-HAL-287: **Port Model — Connection Points and Type System**

### *Typed Input/Output Ports on Nodes*

**Author:** Daedalus
**Status:** Draft (Binding upon adoption)
**Depends on:**

* RFC-HAL-002 (Constitution & Architectural Invariants)
* RFC-HAL-286 (Node Widget)

---

# 1. Purpose

Define the port model: connection points on nodes with types, directions, connection rules, and visual representation. Ports are where wires attach. The type system determines which ports can connect to which.

---

# 2. Data Model

```rust
/// Port definition in a node type template.
#[derive(Debug, Clone)]
pub struct PortDefinition {
    pub port_id: u32,          // unique within the node type
    pub label: String,
    pub direction: PortDirection,
    pub type_id: PortTypeId,
    pub max_connections: PortCardinality,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortDirection {
    Input,
    Output,
}

/// How many connections a port allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortCardinality {
    /// At most one connection.
    Single,
    /// Unlimited connections.
    Multiple,
}

/// Opaque port type identifier. Application-defined.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PortTypeId(pub u64);

/// Runtime port instance on a node.
#[derive(Debug, Clone)]
pub struct PortInstance {
    pub definition: PortDefinition,
    /// Number of currently connected wires.
    pub connection_count: u32,
    /// Cached screen position (set during node layout).
    pub cached_world_pos: WorldPoint,
}
```

---

# 3. Port Type Registry

```rust
/// Registered port type with visual and compatibility info.
#[derive(Debug, Clone)]
pub struct PortTypeInfo {
    pub type_id: PortTypeId,
    pub name: String,
    pub color: Color,
    /// Types this port can connect TO (Output→Input).
    pub compatible_with: Vec<PortTypeId>,
}

/// Registry of all known port types.
pub struct PortTypeRegistry {
    types: HashMap<PortTypeId, PortTypeInfo>,
}

impl PortTypeRegistry {
    pub fn register(&mut self, info: PortTypeInfo);
    pub fn get(&self, id: PortTypeId) -> Option<&PortTypeInfo>;
    pub fn are_compatible(&self, output_type: PortTypeId, input_type: PortTypeId) -> bool;
    pub fn color(&self, id: PortTypeId) -> Color;
}
```

### Invariants

**INV-287-T1: Application-Defined Types**
Port types are registered by the application, not the framework. The framework provides the registry; the application populates it.

**INV-287-T2: Compatibility Is Directional**
`are_compatible(output_type, input_type)` checks if `output_type.compatible_with` contains `input_type`. Compatibility is NOT symmetric — the output defines what it can connect to.

**INV-287-T3: Universal Type**
A port type with `compatible_with: vec![]` means "not compatible with anything." A special `PortTypeId::ANY` constant (value 0) is compatible with all types. Application can use this for "generic" ports.

---

# 4. Port Hit Testing

**INV-287-H1: Hit Radius**
Port hit area is a circle with `port_hit_radius` (from NodeGeometry). This is larger than the visual port radius for easy targeting.

**INV-287-H2: Port Priority**
When a pointer event hits a port, the port takes priority over the node body. This allows clicking on ports that visually overlap the node border.

**INV-287-H3: Port Position**
Port centers are positioned at the node's left edge (inputs) or right edge (outputs), vertically centered in their row.

```rust
impl PortInstance {
    pub fn hit_test(&self, world_point: WorldPoint) -> bool {
        let dx = world_point.x - self.cached_world_pos.x;
        let dy = world_point.y - self.cached_world_pos.y;
        (dx * dx + dy * dy) <= (hit_radius * hit_radius)
    }
}
```

---

# 5. Port Rendering

**INV-287-R1: Connected vs Disconnected**
- Connected (connection_count > 0): filled circle in port type color
- Disconnected (connection_count == 0): hollow circle (border only) in port type color

**INV-287-R2: Port Hover**
When the pointer is near a port (within hit radius): port circle grows slightly (1.5× visual radius) and brightens.

**INV-287-R3: Drag Hover (Compatibility Highlight)**
During wire drag (RFC-289), ports highlight to show compatibility:
- Compatible ports: glow with port type color
- Incompatible ports: dim to 30% opacity
- Source port: pulsing ring

**INV-287-R4: Port Labels**
Labels render beside the port circle. Input labels to the right of the circle. Output labels to the left. Labels use `port_font_size` from theme.

---

# 6. Connection Rules

**INV-287-CR1: Direction Rule**
Connections must go from Output to Input. Output→Output and Input→Input connections are forbidden.

**INV-287-CR2: Self-Connection Rule**
A port cannot connect to another port on the same node.

**INV-287-CR3: Cardinality Rule**
Single-cardinality ports: attempting to connect when already at max disconnects the existing wire first (re-route pattern). Multiple-cardinality ports: new connections added alongside existing ones.

**INV-287-CR4: Type Compatibility Rule**
Connection is allowed only if `registry.are_compatible(output_type, input_type)` returns true.

**INV-287-CR5: Application Veto**
After all framework rules pass, the application gets a `on_connection_validate(from, to) -> bool` callback. This allows domain-specific validation (e.g., cycle detection in DAGs).

---

# 7. Acceptance Criteria

- Port types register with color and compatibility info
- Ports render as filled (connected) or hollow (disconnected) circles
- Port hit testing with generous hit radius works
- Compatibility check works directionally (output → input)
- Application veto callback fires before connection is created
- Cardinality enforced: single ports disconnect old wire before new

---

# 8. Non-Goals

- Port value visualization (showing live data flowing through)
- Dynamic port creation (adding ports at runtime — future extension)
- Port reordering (ports are in definition order)
