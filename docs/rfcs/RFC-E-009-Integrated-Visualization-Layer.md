# **RFC-E-009 — Integrated Visualization Layer (Unified High-Level Rendering Surface)**

**Author:** Halcyon Architect
**Version:** 1.0
**Status:** Draft
**Depends On:**

* E-001 Components
* E-002 ViewContainers
* E-003 Shader Components
* E-005 Virtualized Chart Panels
* E-006 Dashboard Components
* E-007 Data-Driven GPU Primitives
* E-008 Composition Helpers
* HAL-027 SceneGraph Batching
* HAL-032 Hit-Test Acceleration
* HAL-066 Glyph Raster Pipeline
* HAL-115 Timing/Animation Clock

---

# **1. Purpose**

This RFC defines the **Integrated Visualization Layer** — the *single conceptual surface* where all GPU panels, dashboards, primitives, overlays, and text elements converge into a unified rendering model.

E-009 is the architectural point where:

* panels (E-005)
* dashboards (E-006)
* GPU primitives (E-007)
* composition helpers (E-008)
* layout + event routing
* timing + transitions

…are fused into a single abstraction that the renderer and dataflow graph (E-010) can operate on cleanly.

This layer is **not a widget**, **not a container**, and **not a chart system**.
It is the *interface between the world of components and the world of rendering+dataflow*.

E-009 is the last structural RFC before the dataflow graph (E-010).

---

# **2. Why an Integrated Layer Is Required**

As complexity grows, multiple independent subsystems appear:

* charts that scroll and zoom
* dashboards that arrange many panels
* primitives that update from data
* tooltips and overlays that float above
* event routing that goes through several transforms
* transitions that play across multiple components
* GPU resources shared across dozens of elements

Without one integration layer:

* inconsistencies appear
* different subsystems disagree on transforms
* overlays misalign
* z-order is unstable
* hit-testing becomes unreliable
* sync logic becomes duplicated
* the renderer receives ambiguous instructions

E-009 establishes the **single source of truth** for:

* what exists
* where it is
* how it renders
* how it interacts
* how it synchronizes
* how it updates
* how the renderer consumes it

---

# **3. Core Concept: Unified Visualization Tree**

E-009 defines a new tree parallel to the widget tree:

**The Visualization Tree**.

Widget tree = structural
Visualization tree = render-ready

Each node in the visualization tree represents:

* a chart panel
* a dashboard panel
* a GPU primitive stack
* overlays
* tooltips
* hud elements
* text labels
* interaction layers

Visualization nodes store **absolute geometry**, **z-layer**, **clip**, and **render tasks**.

This tree is the direct input to batching + GPU submission.

---

# **4. Visualization Node Types**

### **4.1 VizPanelNode**

Represents any GPU panel:

* ChartPanel (E-005)
* SparklinePanel
* VolumePanel
* HeatmapPanel

Contains:

* dynamic geometry buffers
* viewport transforms
* LOD state
* pipeline references

### **4.2 VizDashboardNode**

Wraps a dashboard:

* panel layout
* sync groups
* interaction models
* routing zones

### **4.3 VizPrimitiveNode**

GPU primitives from E-007:

* polyline
* histogram
* heatcells
* markers

Managed inside panels or dashboards.

### **4.4 VizOverlayNode**

Crosshair, tooltips, selection rectangles, region highlights.

### **4.5 VizTextNode**

Glyph quads with absolute positioning.

---

# **5. Node Lifecycle Model**

Every visualization node follows:

```
prepare()
update()
compose()
render()
```

### **5.1 prepare()**

Calculate transforms, LOD, visible slices.

### **5.2 update()**

Push new data → GPU buffer updates.

### **5.3 compose()**

Emit intermediate render tasks:

* draw_quad
* draw_instanced
* draw_text
* set_clip
* set_pipeline

### **5.4 render()**

Renderer consumes tasks in sorted order via SceneGraph batching.

---

# **6. Integration With Widget Tree**

Widgets produce layout and events.
VizTree produces GPU tasks.

Binding between them:

```
widget_node ↔ visualization_node
```

Rules:

* every GPU component creates a VizNode
* viewcontainers create hierarchical VizNodes
* hit-test results route to widget node
* visualization is always downstream from widget geometry

Widget → Viz→ Renderer.
Viz never mutates widget tree.

---

# **7. Composition Pipeline**

This is where E-008 helpers apply.

Composition pipeline steps:

1. collect GPU panels
2. collect primitives
3. collect overlays
4. apply z-layer rules
5. apply clip rules
6. apply transform mapping
7. assemble render tasks
8. feed batcher

This pipeline is deterministic and non-negotiable.

---

# **8. Render Task Model**

A render task is a concrete GPU instruction:

```
RenderTask::SetPipeline(PipelineId)
RenderTask::SetClip(Rect)
RenderTask::DrawInstanced { buffer, count }
RenderTask::DrawQuads { verts, count }
RenderTask::DrawText { glyphs }
RenderTask::PushZLayer(u32)
RenderTask::PopZLayer
```

VizTree nodes emit tasks in order; composition merges them.

---

# **9. Event Routing Integration**

E-009 defines exact routing sequence:

1. pointer event enters widget tree
2. widget determines which panel it belongs to
3. panel determines crosshair/hover/selection
4. dashboard receives sync signals
5. primitives receive update triggers
6. VizTree updates relevant nodes
7. next frame composes new render tasks

This makes interactions with multi-panel dashboards predictable.

---

# **10. Timing + Transitions**

All transitions integrate through:

* HAL-115 timing clock
* E-002 transitions
* visualization tasks derived per frame
* transitions applied in compose()
* node-specific anim states stored in VizNodes

Examples:

* panel slide
* dashboard page flip
* tooltip fade
* blinking selection
* crosshair highlight

Everything ties into the same time source.

---

# **11. Visualization Constraints**

To prevent chaos:

1. visualization nodes cannot exist without a widget owner
2. visualization nodes cannot alter widget geometry
3. z-layer is global, deterministic, and additive
4. pipeline IDs must be final — no dynamic pipeline mutation
5. clip = rectangular unless pipeline explicitly supports masks
6. primitives cannot exceed panel bounds
7. composition must be O(N)
8. no recursion in rendering
9. no data updates in render path
10. no GPU rebuilds after compose()

This locks the entire system into a predictable flow.

---

# **12. Integration With Dataflow (E-010)**

E-009 is the last structural piece before the Dataflow Graph.

The VizTree acts as:

* sink for dataflow updates
* source for renderer updates

Dataflow out → Viz update
Viz out → render tasks

E-010 uses the VizTree as its execution target.

---

# **13. Implementation Roadmap**

### **Phase 1 — Basic VizTree**

* viz node types
* geometry/overlay/text nodes
* transform + clip integration

### **Phase 2 — Composition Engine**

* collect, sort, flatten
* z-layer stack
* task generation

### **Phase 3 — Renderer Integration**

* map tasks to batcher
* per-frame update flow
* verify no perf regressions

### **Phase 4 — Dashboard Integration**

* multi-panel viz nodes
* sync logic
* overlay propagation

### **Phase 5 — Primitives Integration**

* indicator primitives
* histogram primitives
* heatcell primitives

### **Phase 6 — Hook up to E-010**

* dataflow triggers
* hotspot updates
* graph→viz frame scheduling
