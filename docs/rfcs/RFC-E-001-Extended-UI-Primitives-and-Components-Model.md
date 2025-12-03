# **RFC-E-001 — Extended UI Primitives & Component Model (E-Series Foundation)**

**Author:** Halcyon Architect
**Date:** 2025-11-30
**Status:** Draft
**Scope:** Rendering, Widget System, Extended UI Engine
**Depends On:**

* RFC-HAL-005 Scene Graph
* RFC-HAL-024 Unified Coordinate Model
* RFC-HAL-027 SceneGraph Batching
* RFC-HAL-085 Shader Suite v1
* RFC-HAL-066 Unified Glyph Raster Pipeline (optional)

---

# **1. Purpose**

Halcyon requires a rendering model capable of hosting complex, GPU-driven visual modules that:

* are **not widgets** (they do not participate in layout or input routing)
* are **not raw render primitives** (they contain internal state/render logic)
* are **not screens or windows**
* may appear **inside** widgets, lists, dashboards, or custom UI regions
* may require **animations, transforms, custom pipelines, or offscreen rendering**

These modules are called **Components**.

Components allow Halcyon to represent:

* charts (candles, bar charts, heatmaps, histograms)
* gauges (dials, radial meters, sweep indicators)
* complex visuals (waveforms, oscilloscopes, radials, arcs)
* shader-driven surfaces (procedural backgrounds, glows, masks)
* dashboard modules (indicators, KPIs, real-time signals)
* non-rectangular visuals (rings, wedges, arcs, SDF shapes)

Widgets remain minimal.
Components carry the visual complexity.

---

# **2. Definitions**

### **2.1 Component**

A **Component** is a rectangular GPU-rendered module that:

* is **owned** by a widget
* has a **fixed rect** defined by the widget’s layout
* has a **render()** callback invoked during widget painting
* may contain **internal state**
* may run **local animations** (timer-driven)
* may perform **offscreen rendering**
* may use **custom pipelines, shaders, or primitives**

Components do **not**:

* participate in layout
* receive raw input events
* exist as nodes in the widget tree
* own children or sub-widgets
* have margins, padding, or style

A Component is **purely visual**.

---

### **2.2 Primitive**

A **Primitive** is a low-level GPU-renderable object forming a Component’s internal geometry.

Primitives include:

* Rect
* RoundedRect (SDF)
* Arc
* Ring
* Wedge
* LineStrip
* Polyline
* PathSegment
* RadialFill
* SweepFill
* ImageQuad
* TextRunQuad
* ShaderSurface (WGSL-backed render surface)

Primitives are **batched** through HAL-027.

Components are built from primitives.

---

# **3. Component Structure**

### **3.1 Required Fields**

Every Component defines:

```
struct Component {
    id: ComponentId,
    bounds: RectF,
    state: ComponentState,
}
```

### **3.2 Required Callbacks**

#### **measure(&self, constraints) → Size**

Optional. Defaults to “use widget size”.
Used only by Components that influence widget content (rare).

#### **render(&self, cx: &mut RenderContext)**

Mandatory.
Emits primitives or invokes pipelines.

#### **tick(&mut self, dt: f32)**

Optional.
Used for animations, oscillators, gauges, etc.

---

# **4. Renderer Integration**

### **4.1 Rendering Flow**

1. Widget layout sets the component’s `bounds`.
2. Widget’s `paint()` invokes `component.render(&mut cx)`.
3. Component uses `RenderContext` to emit primitives.
4. Primitives join the batching pipeline.
5. Batcher groups them (RFC-HAL-027).
6. Shader Suite renders them (RFC-HAL-085).

No additional widget tree traversal occurs.

---

### **4.2 Offscreen Support**

Components may request:

* an offscreen texture
* an offscreen render pass
* an internal FBO reuse pool

For:

* blur effects
* glow rings
* path masks
* multi-sample smoothing
* pixel grids
* shader passes
* cached tiles
* oscillating signals

Offscreen usage is optional but standardized.

---

# **5. Component Lifecycle**

### **5.1 Init**

Widget instantiates component with initial state.

### **5.2 Layout**

Widget’s layout assigns `bounds`.

### **5.3 Tick**

Called by the global animation clock if component registers animations.

### **5.4 Render**

Called during the widget’s `paint()` phase.

### **5.5 Destroy**

Widget drops component.

---

# **6. Interaction Model**

Components do not receive input directly.

A widget hosting a component may:

* capture pointer events
* interpret them
* pass *semantic* events to the component (e.g., “hovered index”, “drag delta”)
* update the component’s state accordingly

No raw event routing is done to components.

Components stay visually focused.

---

# **7. Example Component Types**

The RFC defines the following **foundation component classes**:

### **7.1 Chart Components**

* CandleClusterComponent
* HistogramComponent
* LineSeriesComponent
* HeatmapComponent
* VolumeProfileComponent

### **7.2 Gauge Components**

* RadialGaugeComponent
* SweepMeterComponent
* ArcGaugeComponent
* RingMeterComponent
* NeedleGaugeComponent

### **7.3 Visualizer Components**

* OscilloscopeComponent
* SparklineComponent
* WaveformComponent
* SpectrumBarsComponent

### **7.4 Decorative Components**

* ShaderSurfaceComponent (WGSL program)
* GlowHaloComponent
* GradientRingComponent
* AnimatedBackgroundComponent
* ParticleSurfaceComponent (optional future)

This list is non-exhaustive.

---

# **8. Scene Graph Representation**

Components do **not** appear in the primary SceneGraph.

Instead, their primitives appear as part of their parent widget’s **flat paint list**.

Flow:

```
Widget → Component → Primitives → Batcher → GPU
```

Component boundaries are not scene graph nodes.

---

# **9. Constraints**

1. Components must not allocate GPU resources per frame except via the renderer’s managed pools.
2. Components must not mutate global renderer state.
3. Components must not issue their own render passes unless explicitly requested via RenderContext.
4. Components must not trigger layout recalculation.
5. Components must not perform CPU-heavy mapping inside `render()`.

---

# **10. Future Extensions**

Future E-Series RFCs may define:

* **E-002 ViewContainers** (composite multi-view surfaces)
* **E-003 Advanced Chart Components**
* **E-004 Shader-Driven Components**
* **E-005 Dashboard & Monitoring Modules**
* **E-006 Component Animation Model**
* **E-007 High-Frequency Data Components**
* **E-008 Virtualized Component Lists**

---

# **11. Summary**

Components provide Halcyon with a structured, GPU-optimized way to embed advanced visual modules **inside** the UI without polluting the widget system.

The model:

* keeps widgets simple
* enables complex visuals
* integrates cleanly with the renderer
* supports animation
* supports offscreen passes
* supports custom pipelines
* scales to charts, gauges, dashboards, and trading modules
