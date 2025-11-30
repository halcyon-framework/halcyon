# **RFC-E-008 — Composition Helpers (Structural Glue for Complex GPU UI Surfaces)**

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
* HAL-027 SceneGraph Batching
* HAL-032 Hit-Test Acceleration
* HAL-066 Glyph Raster Pipeline

---

# **1. Purpose**

Define a **set of helper abstractions** that make it possible to reliably combine:

* large chart panels (E-005)
* dashboards (E-006)
* data-driven primitives (E-007)
* overlays
* transitions
* interactive layers
* multi-panel compositions
* hybrid GPU+text surfaces

…into coherent, maintainable, high-performance visual structures.

These helpers are *not widgets, not primitives, not dashboards*.
They are **structural glue**: rules, utilities, and internal models that ensure multiple complex GPU elements integrate without chaos.

This is the connective tissue between 001–007 and the final E-010 Dataflow Graph.

---

# **2. Why This RFC Exists**

Complex GPU UIs fail not because rendering is hard, but because the **integration** is messy:

* overlapping layers with inconsistent transforms
* bad clipping interactions
* flickering transitions
* mismatched z-order
* dashboard-aware primitives that break isolation
* incorrect panel-relative coordinates
* duplicated overlay logic
* manual crosshair and tooltip logic
* multi-panel sync where each piece reimplements half the same math

E-008 gives Halcyon a **common, unified model** for composition —
so that every higher-level surface behaves correctly without re-architecting.

---

# **3. Composition Helpers: Definition**

Composition Helpers are:

* internal utilities
* cross-cutting abstractions
* consistent math
* unified z-layer rules
* shared transform logic
* common overlay engines
* GPU resource helpers
* multi-panel stitching tools
* coordinated clip & mask logic

Goal: **make large GPU surfaces work together without boilerplate.**

---

# **4. Core Helpers (The 8 Pillars)**

## **4.1 Unified Coordinate Model Helper**

Bridges these coordinate spaces:

* local
* panel
* dashboard
* viewport
* absolute logical
* physical (GPU)
* NDC

Provides functions like:

```
local_to_panel()
panel_to_dashboard()
dashboard_to_ndc()
clip_to_scissor()
```

All E-005/006/007 distortions use the same math.

---

## **4.2 Z-Layer Stack Helper**

Single authority for depth ordering.

Z-layers:

```
0   background grid  
10  candles/histograms  
20  indicator primitives  
30  dashboard overlays  
40  tooltips  
50  selection regions  
60  modal overlays  
```

Guarantees deterministic composition across panels and dashboards.

---

## **4.3 Clip & Mask Helper**

Unifies:

* rectangular clip regions
* rounded clips
* mask intersections
* multi-layer overlap rules
* intersection with viewport

Ensures consistent clipping across panels, primitives, and overlays.

---

## **4.4 Viewport Transform Helper**

Provides:

* pan/zoom math
* mapping between time/price and pixel space
* smooth transform interpolation
* shared viewport objects across panels

Dashboard sync uses this helper exclusively.

---

## **4.5 Overlay Engine**

A small engine responsible for:

* crosshair
* selection highlight
* static/dynamic labels
* hover overlays
* interaction targets

Every panel and dashboard uses the same overlay logic.

---

## **4.6 Tooltip & Annotation Helper**

Handles:

* tooltip placement
* edge-aware screen snapping
* panel-relative label positioning
* multi-line text layout
* pointer tracking
* x/y price/time resolution

E-006 and E-007 rely heavily on this.

---

## **4.7 Frame Composition Helper**

Combines all sub-layers from:

* chart panels
* primitives
* dashboards
* overlays
* text layers
* popup layers

Into a consistent sorted render sequence passed to Batcher.

---

## **4.8 Multi-Panel Sync Helper**

Defines:

* sync groups
* shared cursor logic
* zoom/scroll propagation
* crosshair broadcast
* global selection ranges
* dataflow hook points (bridge to E-010)

This is how dashboards synchronize multiple chart surfaces.

---

# **5. Rendering Order Model**

This helper defines the global ordering across all surfaces:

```
Layer 0: background + dashboard chrome
Layer 1: panel backgrounds
Layer 2: chart primitives (E-005)
Layer 3: data-driven primitives (E-007)
Layer 4: indicators and overlays
Layer 5: labels + HUD elements
Layer 6: tooltips
Layer 7: modal overlays / transitions
```

This ordering is deterministic and enforced engine-wide.

---

# **6. Hit-Testing & Event Composition**

Composition helpers unify all E-002 + E-005 interaction:

* hit-test only against visible panel regions
* overlay hit-tests take priority over primitives
* cursor and crosshair interactions pass through helpers
* selection rectangles always map to chart panels intelligently
* dashboard-level interactions never bypass panel transforms

This ends madness like “some tooltips work here but not there.”

---

# **7. Zoom/Pan/Scroll Composition**

All zoom/pan/scroll math flows through:

```
zoom_model
pan_model
scroll_window
viewport_transform
```

This:

* prevents drift
* prevents mismatched scaling
* ensures panels inside dashboards stay aligned
* hooks into E-010 once dataflow comes online

---

# **8. Clip-Aware Text & Label Composition**

Labels must:

* clip properly
* align to pixel grid
* avoid overlap
* follow chart transforms
* escape to screen-space when needed

Composition helpers provide:

```
layout_label_in_panel()
layout_label_screen_space()
resolve_label_overlap()
```

---

# **9. Transitions Integration**

Supports:

* sliding panel transitions
* fading overlays
* cross-zoom transitions
* region highlight animations
* page switching (dashboard layer)

All transitions use unified timing (HAL-115).

---

# **10. GPU Resource Helpers**

Internal utilities managing:

* per-panel buffer reuse
* shared uniform buffers
* multi-panel instance buffers
* shared texture atlases
* intermediate textures (when needed)

These helpers reduce overhead and eliminate repeated boilerplate.

---

# **11. Composition Constraints**

To prevent chaos:

1. Panels cannot directly manipulate dashboard transform.
2. Primitives cannot clip outside panel.
3. Overlays cannot bypass z-layer rule.
4. Dashboard cannot mutate primitive geometry — only dataflow.
5. No component can reimplement coordinate mapping.
6. Label logic must be global, not per-panel.
7. Viewport transforms must stay atomic per panel.
8. Dashboard sync cannot override performance rules of E-005.

These constraints force architectural discipline.

---

# **12. Implementation Roadmap**

### **Phase 1: Core math + Z-layer**

* coordinate helpers
* z-layer system
* viewport helper

### **Phase 2: Overlays + tooltips**

* crosshair engine
* annotation system
* selection region

### **Phase 3: Multi-panel composition**

* dashboard sync helper
* multi-panel overlay logic
* clip/mask integration

### **Phase 4: Integration with E-010**

* dataflow origins
* dashboard-level binding
* dynamic composition rules
