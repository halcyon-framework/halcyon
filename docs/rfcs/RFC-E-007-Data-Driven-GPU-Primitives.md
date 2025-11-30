# **RFC-E-007 — Data-Driven GPU Primitives (Real-Time Structured Visual Units)**

**Author:** Halcyon Architect
**Version:** 1.0
**Status:** Draft
**Depends On:**

* E-001 Components
* E-003 Shader Components
* E-005 Virtualized Chart Panels
* E-006 Dashboard Components
* HAL-027 SceneGraph Batching
* HAL-066 Glyph Raster Pipeline
* Future: HAL-028 Modular Pipelines

---

# **1. Purpose**

Define a class of **GPU primitives whose geometry is directly derived from structured, streaming, high-frequency data** rather than widget state or static buffers.

These primitives sit between:

* **E-005** (big chart panels)
* **E-006** (dashboard structures)
* **E-010** (dataflow)

They are **atomic, GPU-accelerated visual units** that:

* live inside dashboards, chart panels, or standalone components
* update from live feeds (tick streams, indicators, analytics)
* push geometry to the GPU efficiently
* support partial rebuilds
* synchronize with viewport transforms
* maintain extremely low latency

This closes the gap between raw data and GPU output.

---

# **2. Why This Exists**

Traditional chart rendering uses:

* CPU-built meshes
* large batch rebuilds
* naive per-item updates
* per-candle “draw rect” logic
* slow multi-layer synchronizations

None of this scales for:

* real-time trading (5k–50k updates/min)
* multiple simultaneous charts
* high-density dashboards
* multi-layer indicator stacks
* GPU-centric rendering

E-007 introduces **GPU-first primitives** that can ingest structured data with minimal CPU overhead.

---

# **3. Architectural Definition**

A **Data-Driven GPU Primitive** is:

* a boxed component inside a chart panel or dashboard
* owning a GPU geometry buffer
* driven entirely by structured data, not widgets
* updated via OverwriteRange rules
* clipped by parent ViewContainer
* synchronized to viewport + time/price transforms
* rendered using one dedicated GPU pipeline (E-003)
* with deterministic update frequency (timing clock)

These primitives are not widgets, not containers, not charts —
they are **sub-chart render units**.

---

# **4. Primitive Categories**

### **4.1 IndicatorLinePrimitive**

GPU polyline updated from indicator data sources:

* moving average
* EMA
* VWAP
* RSI line
* trend lines
* channel boundaries

Supports:

* smoothing
* fixed or dynamic width
* color mapping

### **4.2 VolumeProfilePrimitive**

Side histogram mapped into price domain.

* bins maintained on CPU
* pushed to GPU selectively
* supports LOD
* supports heat-based coloring

### **4.3 OrderFlowPrimitive**

High-frequency data primitive:

* order book deltas
* liquidations
* high-volume bursts
* spread movements
* micro-price imbalances

Rendered as:

* lines
* pulses
* microbars
* blips
* color-coded markers

### **4.4 HeatCellPrimitive**

Perfect for dashboard tiles:

* tiny grid cell
* shader-driven intensity
* updated at high frequency
* used for mini-heatmaps or per-second metrics

### **4.5 MarkerPrimitive**

Lightweight event markers:

* trades
* fills
* alerts
* signal flags
* liquidation tags

Minimal geometry, maximal density.

---

# **5. GPU Pipeline Requirements**

All primitives must:

* register one pipeline
* declare instance or vertex format
* declare uniform buffer (view matrices)
* support OverwriteRange-only updates
* avoid full-buffer rebuilds
* handle large arrays efficiently
* use preallocated GPU buffers
* use multi-LOD (1x, 2x, 4x)

---

# **6. Buffering Rules**

### **6.1 Static Buffers**

Common across primitives:

* grid lines
* baseline textures
* indicator separators

### **6.2 Dynamic Buffers**

Per primitive:

* indicator values
* histogram bins
* event markers
* heat cell intensities
* order flow pulses

### **6.3 Buffer Lifecycle**

Each primitive must define:

```
init_buffers()
update_range(start, end)
resize_buffers(new_size)
clear_buffers()
```

### **6.4 Resize Strategy**

Never allocate per-frame.
Double-buffer size when exceeded.

---

# **7. Synchronization With Charts**

Primitive must register with chart panel:

```
chart_panel.register_primitive(primitive_id, &primitive)
```

Panel supplies:

* viewport transform
* time/price mapping
* clipped scroll window
* zoom levels
* LOD mode

Primitive updates only:

* visible slice
* data deltas
* new incoming data
* scroll gaps

---

# **8. Rendering Order With Panels**

Rendering stack inside a chart panel:

1. background grid
2. candle/ohlc layer
3. histogram layer
4. indicator primitives (E-007)
5. order flow primitives
6. event markers
7. overlays (crosshair, selections)

Dashboard-level overlays (from E-006) come after panel-level overlays.

---

# **9. Integration With Dashboards**

Dashboard can:

* activate/deactivate primitives
* group primitives across panels
* synchronize primitives via shared data sources
* apply dashboard-level transforms
* overlay primitives on non-chart panels (heat tiles, metrics)

Dashboards remain structural; primitives remain visual.

---

# **10. Interaction Model**

Primitives do **not** handle direct events.
Instead:

* chart panel interprets events
* passes relevant transforms
* dataflow layer (E-010) triggers data updates
* primitives update buffers accordingly

Examples:

* cursor x-position snaps to indicator values
* heatcell intensity responds to selection
* event markers highlight on click

---

# **11. Performance Targets**

* target update time: <0.25ms
* max instance count: 250k+
* tick-based update: 60–240 Hz
* no redundant geometry rebuild
* streaming-safe
* predictable GPU cost
* fully batched

Primitive updates must not exceed **10%** of the chart panel’s full frame budget.

---

# **12. Implementation Roadmap**

### **Phase 1: Core Primitives**

* IndicatorLinePrimitive
* MarkerPrimitive
* HeatCellPrimitive

### **Phase 2: Trading Primitives**

* OrderFlowPrimitive
* VolumeProfilePrimitive

### **Phase 3: Advanced**

* multi-layer primitives
* per-primitive animations
* shader-driven effects
* compute-driven heatmaps

### **Phase 4: Integration**

* connect to E-010 Dataflow layer
* dashboard-level primitive grouping
* global theme & color mapping
