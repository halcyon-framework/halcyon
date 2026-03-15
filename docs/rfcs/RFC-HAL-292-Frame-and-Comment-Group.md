# RFC-HAL-292: **Frame and Comment Group — Visual Containers**

### *Colored Rectangles for Visual Organization of Node Clusters*

**Author:** Daedalus
**Status:** Draft (Binding upon adoption)
**Depends on:**

* RFC-HAL-002 (Constitution & Architectural Invariants)
* RFC-HAL-284 (Infinite Canvas)
* RFC-HAL-285 (Canvas Item Protocol)

---

# 1. Purpose

Define visual container rectangles that group nodes for organizational clarity. These are the "Comment" boxes in Unreal Blueprints, "Frame" nodes in Blender, or group boxes in other node editors. They provide visual context — color-coded regions with titles — without affecting the graph's logical structure.

---

# 2. Data Model

```rust
pub struct FrameInstance {
    pub id: u64,
    pub title: String,
    pub description: Option<String>,
    pub color: Color,
    pub position: WorldPoint,
    pub size: (f64, f64),
    pub selected: bool,
    /// IDs of nodes considered "inside" this frame.
    pub contained_nodes: Vec<u64>,
    pub collapsed: bool,
}
```

---

# 3. Containment Model

**INV-292-CM1: Spatial Containment**
A node is "inside" a frame if its center falls within the frame's world rect. Containment is recalculated when nodes or frames move.

**INV-292-CM2: Move Propagation**
Moving a frame moves all contained nodes by the same delta. The nodes travel with the frame.

**INV-292-CM3: No Forced Containment**
Nodes can be moved out of a frame by dragging them beyond the frame's bounds. No snapping or trapping.

**INV-292-CM4: No Nesting**
Frames do not nest inside other frames for v1. A node can only be in one frame at a time (the smallest enclosing frame, spatially).

**INV-292-CM5: Containment Update**
Containment is recalculated after any move operation completes (pointer up), not during drag. This avoids flickering during drag.

---

# 4. Interaction

**INV-292-I1: Create Frame**
Application-triggered: "Create Frame Around Selection" action. Creates a frame sized to encompass all selected nodes with padding. Also available via right-click context menu.

**INV-292-I2: Resize Frame**
Drag frame edges/corners to resize. Pointer changes to resize cursor when hovering edges.

**INV-292-I3: Move Frame**
Drag frame title bar → move frame + all contained nodes.

**INV-292-I4: Select Frame**
Click on frame background (not on a node inside it) → select the frame. Shift+click for additive.

**INV-292-I5: Double-Click Title**
Double-click on frame title → inline rename. Same pattern as node title rename (RFC-286).

**INV-292-I6: Delete Frame**
Delete key on selected frame → remove the frame. Contained nodes are NOT deleted — only the frame itself.

**INV-292-I7: Collapse**
Collapse a frame → contained nodes are hidden. The frame shrinks to title bar only. Expand restores.

---

# 5. Rendering

**INV-292-R1: Z-Order**
Frames render BEHIND nodes and wires. Default z_order = 10 (nodes at 100, wires at 50).

**INV-292-R2: Background**
Semi-transparent fill in the frame's color (15-25% opacity). Border in frame color at full opacity, 1px.

**INV-292-R3: Title Bar**
Title text at the top of the frame, outside or inside the top edge. Uses frame color as a solid background strip behind the title text.

**INV-292-R4: Description**
Optional description text below the title, in `typography.muted` color. Only visible at sufficient zoom.

**INV-292-R5: Selected**
Selected frame: border thickens to 2px, `accents.primary` border color.

**INV-292-R6: Resize Handles**
Small squares at corners and midpoints of edges when frame is selected. Visible only when hovered or selected.

**INV-292-R7: Level of Detail**
At low zoom: frame renders as a colored rectangle with title only. Description hidden. At very low zoom: just a colored rectangle, no text.

---

# 6. CanvasItem Implementation

```rust
impl CanvasItem for FrameInstance {
    fn id(&self) -> u64 { self.id }
    fn position(&self) -> WorldPoint { self.position }
    fn set_position(&mut self, pos: WorldPoint) { self.position = pos; }
    fn size(&self) -> (f64, f64) { self.size }
    fn z_order(&self) -> i32 { 10 }  // behind everything
    fn paint(&self, cx: &mut CanvasPaintContext) { /* §5 */ }
    fn hit_test(&self, p: WorldPoint) -> bool {
        // Only hit on the border/title area, NOT the interior
        // (so clicks on empty space inside the frame still hit the canvas,
        //  and clicks on nodes inside the frame hit the nodes)
        self.is_on_border_or_title(p)
    }
    fn is_selected(&self) -> bool { self.selected }
    fn set_selected(&mut self, s: bool) { self.selected = s; }
    fn item_type_name(&self) -> &'static str { "Frame" }
}
```

**INV-292-HT1: Border-Only Hit Test**
Frames are hit-testable only on their border, title bar, and resize handles. Clicking inside a frame's empty interior hits the canvas (for panning, rubber band selection, etc.), not the frame.

---

# 7. Acceptance Criteria

- Create frame around selected nodes with auto-sizing
- Moving frame moves all contained nodes
- Resize by dragging edges/corners
- Frame renders behind nodes and wires
- Click on frame border/title selects the frame
- Click inside frame (not on a node) passes through to canvas
- Delete frame preserves contained nodes
- Inline rename on double-click title
- Collapse hides contained nodes

---

# 8. Non-Goals

- Nested frames (future extension)
- Auto-resize to fit contents as nodes move (future — "sticky" frames)
- Frame-level port aggregation (exposing internal ports on the frame border — that's subgraph/group nodes, RFC-293)
- Logical grouping affecting execution (frames are purely visual)
