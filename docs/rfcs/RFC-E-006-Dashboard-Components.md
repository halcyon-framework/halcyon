# **RFC-E-006 — Dashboard Components (Composable Multi-Panel Trading Surfaces)**

**Author:** Halcyon Architect
**Version:** 1.0
**Status:** Draft
**Depends On:**

* E-001 Components
* E-002 ViewContainers
* E-003 Shader Components
* E-005 Virtualized Chart Panels
* HAL-027 SceneGraph Batching
* HAL-033 Input Fusion Layer
* HAL-066 Unified Glyph Raster Pipeline

---

# **1. Purpose**

Define **dashboard-level components**: multi-panel, highly composable visual surfaces combining:

* multiple virtualized charts
* real-time indicators
* gauges, sparkline tiles
* aggregated metric boxes
* scrollable or paged information blocks
* mixed GPU + text widgets
* synchronized cursors, zoom states, selections
* user-driven layout (drag, resize, snap grids)

This RFC establishes the architectural class that sits **above** E-005 (individual chart panels) and **below** E-010 (dataflow).

Dashboards are not widgets and not simple containers — they are **structural composites with synchronization logic**.

---

# **2. What a Dashboard Component Is**

A Dashboard Component is:

* a **ViewContainer** with advanced composition rules
* a **structural root** for chart panels
* a **synchronization hub** for viewports, crosshairs, and data sources
* a **layout manager** for tiled GPU components
* an **interaction surface** for grid/zoom/cursor behavior
* a **mount point** for indicator overlays and metric tiles

Dashboards bridge structure (E-002) and GPU surfaces (E-005).

---

# **3. Dashboard Types**

### **3.1 Static Dashboard**

Fixed layout:

* 1 big chart
* 2–4 small panels below
* fixed metric tiles
* minimal interaction

### **3.2 Tiled Dashboard**

Resizable, grid-like:

* panels can be dragged
* panels can snap
* weighted or fixed grid columns
* adjustable heights

### **3.3 Layered Dashboard**

Panels overlap, transparency allowed:

* depth-based stacking
* region highlights
* overlays for indicators or heatmaps

### **3.4 Multi-Page Dashboard**

Horizontal or vertical “pages”:

* navigation arrows
* swipe transitions
* view-level transitions from E-002

---

# **4. Dashboard Anatomy**

A dashboard is composed of:

1. **Root Dashboard Container**

    * defines grid, layout rules, page behavior

2. **Panels**

    * ChartPanel (E-005)
    * MetricBox (E-001)
    * GaugeComponent (E-001/E-003 mix)
    * SparklineComponent (GPU surface)
    * Text blocks (HAL-066)

3. **Synchronizer**

    * shared viewport transforms
    * crosshair alignment
    * unified timestamp/price mapping
    * zoom/scroll propagation

4. **Overlay Layer**

    * tooltips
    * selection regions
    * pointer indicators
    * hover shading

5. **Interaction Bus**

    * mouse events
    * keyboard shortcuts
    * gestures (scroll/pinch)

---

# **5. Dashboard Layout Model**

Driven by an internal **DashboardLayoutEngine**, not the standard Flex or Grid.

### Supports:

* **explicit grid:**
  rows × cols
* **weighted cells:**
  ratio-driven sizing
* **free-form tiling:**
  arbitrary panel sizes
* **snap-to-grid:**
  for user-driven rearrange
* **min/max panel bounds**
* **panel overlap allowed** (layered dashboards)

Panels have metadata:

```
panel_id
row, col
row_span, col_span
z_layer
```

Layout calculates:

```
RectF absolute_rect
clip_rect
panel_transform
```

---

# **6. Synchronization Model**

### **6.1 Unified Viewport Model**

Each panel has:

```
time_range
price_range
pan_offset
zoom_level
```

Dashboards may synchronize:

* time axis across selected panels
* price axis (optional)
* crosshair position
* data cursor position

### **6.2 Sync Groups**

Panels join sync groups:

```
time_sync_group
price_sync_group
cursor_sync_group
```

Each group applies:

* broadcast zoom
* broadcast scroll
* shared pointer position

---

# **7. Interaction Rules**

Dashboard intercepts:

* scroll wheel (zoom)
* Shift+scroll (pan)
* Ctrl+scroll (zoom Y)
* drag to reposition panel
* double-click reset
* hover for crosshair
* region selection (click-drag)

Interaction routing respects:

* panel z-layers
* overlay priority
* panel bounds
* clip rects

---

# **8. Rendering Model**

### **8.1 Render Order**

1. panel backgrounds
2. chart layers
3. overlay indicators
4. text labels
5. dashboard overlays (cursor, selection)

Each panel renders into:

* direct main pass (simple)
  or
* offscreen texture (complex)

### **8.2 Batch Integration**

Dashboard acts as a **Batch Root**:

* each panel registers draw tasks
* tasks are fed to batcher
* layer ordering controlled by z_layer
* dashboard overlays appended last

---

# **9. Dashboard Components (Atomic Units)**

### **9.1 ChartPanel**

(E-005) standard chart surface.

### **9.2 MetricBox**

Text + GPU accent visualization.
Examples:

* percentage change
* P&L box
* volume spike indicator
* volatility score

### **9.3 GaugeComponent**

Circular/dial gauge with shader needle.
Examples:

* market speed
* latency meter
* risk meter
* imbalance gauge

### **9.4 SparklineComponent**

Tiny line chart via GPU.
Rendered using line pipeline.

### **9.5 StateTile**

Simple condition-based tile:
color-coded + text
(useful for conditions like "trend", "risk", "open orders")

---

# **10. Dashboard Animations**

Dashboards integrate E-002 transitions:

* slide panels
* fade panels
* animate panel zoom
* animate panel movement
* ripple highlight when panel receives new data
* tab-like page transitions

Animations follow the global timing clock.

---

# **11. Performance Targets**

* sub-1ms layout cost
* panel-level GPU updates only
* low-overhead synchronization
* crosshair updates <0.1ms
* 60–240 Hz stable
* minimal overdraw
* memory reuse for buffers
* no full-screen redraw

---

# **12. Implementation Roadmap**

### **Phase 1: Core container**

* dashboard container with grid/tile layout
* static composition of chart panels
* sync model MVP (time axis only)
* crosshair broadcast

### **Phase 2: Interaction**

* drag/resize panels
* snap grid
* region selection
* indicator overlays

### **Phase 3: Advanced dashboards**

* multi-page dashboards
* layered dashboards
* offscreen multi-layer rendering
* zoom/scroll sync groups
* axis label synchronization

### **Phase 4: Integration**

* dataflow bindings (E-010)
* dashboard templates
* multi-dashboard workspaces
* viewport transitions
