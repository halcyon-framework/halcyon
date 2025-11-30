# **RFC-E-005 — Virtualized Chart Panels (High-Density Rendering Surfaces)**

**Author:** Halcyon Architect
**Version:** 1.0
**Status:** Draft
**Depends On:**

* E-001 Components
* E-003 Shader Components
* HAL-027 Batching
* HAL-029 Glyph Atlas
* HAL-066 Unified Glyph Raster Pipeline
* Future: HAL-028 Modular Pipelines

---

## **1. Purpose**

Define a specialized class of **virtualized, GPU-accelerated chart panels** capable of rendering:

* candlestick clusters
* OHLC bars
* depth histograms
* volume bars
* profile heatmaps
* line charts
* sparkline streams
* multi-layer overlays
* indicator lines
* grid lines, axes, labels

…at **very high data density** (50k–500k primitives per panel) with stable frame times.

These are not widgets, not ViewContainers.
They are **GPU surfaces with virtualization, LOD, and selective redraw**, optimized for real-time trading workloads.

---

## **2. Motivation**

Typical UI frameworks attempt to render charts as:

* thousands of individual rectangles
* thousands of line segments
* CPU-generated meshes
* naive per-element diffing

This does not scale.

The trading domain requires:

* stable 144–240 Hz
* streaming updates
* very large buffers
* partial redraw
* smooth scrolling and zoom
* consistent pixel-grid alignment
* minimal CPU load

E-005 introduces the architectural class designed for exactly this.

---

## **3. Definition: Virtualized Chart Panel**

A **Virtualized Chart Panel** is a GPU-driven component that:

1. receives a logical rect
2. maintains its own chart state (data slice + viewport)
3. uses one or more dedicated pipelines
4. virtualizes data (LOD, slice windows, frustum culling)
5. renders the visible subset only
6. updates efficiently when scrolling/zooming
7. supports overlaid chart layers
8. emits high-quality visuals without per-widget primitives

It is fundamentally a **GPU surface + data engine**, not a widget tree.

---

## **4. Core Architectural Properties**

### **4.1 Virtualization Window**

The component maintains an internal data range:

```
visible_start_index
visible_end_index
```

Only this window is passed to GPU buffers.

### **4.2 Level-of-Detail (LOD)**

LOD is mandatory:

* 1:1 pixel resolution
* 2:1 downsample
* 4:1 aggregated bins
* 8:1 coarse bins

LOD selection is automatic based on:

* px-per-candle
* zoom level
* rendering cost

### **4.3 GPU Geometry Buffers**

Each panel owns:

* static vertex buffers (background grid, axes)
* dynamic vertex buffers (candles, lines, histograms)
* dynamic instance buffers
* optional compute-generated buffers (for heatmaps)
* uniform buffers for viewport → NDC transforms

Buffers update via **overwrite ranges**, not full rebuilds.

### **4.4 Scroll/Zoom Model**

Viewport transforms include:

* price range
* time range
* pan offset
* zoom delta

Scrolling invalidates only the affected buffer ranges.

### **4.5 Partial Redraw Law**

Only redraw:

* the region that moved
* the region that changed
* the new data that entered the window

Never redraw entire panels.

---

## **5. Rendering Layers**

Every chart panel supports multiple layers:

1. **Background Grid Layer**
   thin lines, stable across zoom
2. **Main Data Layer**
   candles, bars, histograms
3. **Overlay Layer**
   indicator lines, moving averages
4. **Interaction Layer**
   cursor crosshair, selection markers
5. **Decorative Layer**
   volume shading, region highlights
6. **Label Layer**
   price labels, timestamps (HAL-066 glyphs)

Each layer is drawn using its dedicated shader or shared shader variant.

---

## **6. Pipelines Required**

### **6.1 Candle Pipeline**

Inputs:

* OHLC buffer
* color flags
* wick and body geometry
* pixel-grid snapping

Output:

* fully batched candle quads

### **6.2 Line Pipeline**

Inputs:

* polyline buffer
* smoothing
* color/width
* join type: miter/round/bevel

### **6.3 Histogram Pipeline**

Inputs:

* aggregated bins
* intensity
* color gradient

### **6.4 Heatmap Pipeline**

Compute-generated texture or instanced quads.

### **6.5 Label/Text Pipeline**

Directly uses HAL-066 text system.

---

## **7. Data Handling Model**

### **7.1 GPU-Resident Data**

Large arrays stored entirely in GPU memory:

```
prices[]
highs[]
lows[]
opens[]
closes[]
volumes[]
```

Slices are mapped into visible window.

### **7.2 CPU → GPU Update Rules**

Only push:

* new data at the right edge
* invalidated ranges during scroll
* zoom recalculated vertex ranges

Updates must be predictable:

```
OverWriteRange(start, end)
```

Never full rebuilds except at resize.

### **7.3 Incoming Data Stream**

Compatible with:

* tick streams
* per-candle updates
* OHLC aggregation
* orderbook snapshots (E-007)

---

## **8. Layout Rules**

A chart panel behaves as a pure visual component:

* measure() returns its desired size
* arrange() gives it rectangular bounds
* no children
* dblclick/scroll events get routed to it by widget tree

E-005 panels are not containers.

---

## **9. Interaction Rules**

Supports:

* scroll wheel => horizontal time pan
* Shift+scroll => vertical zoom
* mouse drag => pan
* double-click => reset zoom
* hover => crosshair
* select => region highlight

Interaction logic implemented inside the component, not widget.

---

## **10. Integration With ViewContainers (E-002)**

Chart panels may be embedded into:

* dashboards
* tab views
* split views
* scrollable surfaces
* tiled grids

ViewContainers control:

* activation
* transitions
* clip rects
* overlay regions

E-005 remains purely visual; E-002 governs structure.

---

## **11. Performance Requirements**

* must sustain 144–240 Hz
* must handle 25k+ visible candles without stutter
* must handle continuous streaming data
* all shaders must be single-pass where possible
* buffer updates <1 ms per frame
* GPU utilization smooth and predictable

---

## **12. Implementation Roadmap**

### **Phase 1**

* pipelines for candle, line, histogram
* simple LOD (1x, 2x)
* scroll/zoom model
* partial redraw logic

### **Phase 2**

* heatmap pipeline
* multi-layer rendering
* multi-buffer virtualization
* price/time label integration

### **Phase 3**

* indicator overlays
* advanced LOD (4x+, binning compute)
* region selection + shading
* crosshair overlays
