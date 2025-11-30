# **RFC-E-002 — ViewContainer Model (Composite UI Surfaces & Animated Transitions)**

**Author:** Halcyon Architect
**Date:** 2025-11-30
**Status:** Draft
**Scope:** Widget System, Rendering, Navigation, Animation
**Depends On:**

* RFC-HAL-005 Scene Graph
* RFC-HAL-024 Unified Coordinate Model
* RFC-HAL-027 SceneGraph Batching
* RFC-HAL-032 Hit-Test Acceleration
* RFC-HAL-033 Input Fusion Layer
* RFC-HAL-041 Unified Timing & Animation Clock
* RFC-E-001 Extended UI Primitives & Component Model
* RFC-HAL-085 Shader Suite v1

---

# **1. Purpose**

Halcyon requires a mid-level abstraction between *widgets* and *full screens* to support:

* tab views
* navigation stacks
* multi-step forms
* drawers
* side panels
* lists and treelists with virtualization
* sliding transitions
* fade transitions
* stacked / overlapping surfaces
* modal regions
* animated region swaps
* composite content panes
* dynamically swapped view hierarchies

Widgets alone cannot support this: layout-bound, no transform, no offscreen.
Renderer alone cannot: no UI semantics, no navigation rules.

This abstraction is called a **ViewContainer**.

A ViewContainer holds its own widget subtree and manages **how that subtree is displayed, transformed, animated, and transitioned**.

---

# **2. Definitions**

## **2.1 ViewContainer**

A **ViewContainer** is a composite UI surface with:

* its own **rect**
* its own **local transform** (translate/scale/rotate/alpha)
* its own **clip**
* its own **animation timeline**
* its own **offscreen render surface** (optional)
* its own **internal widget subtree**

A ViewContainer is **not**:

* a widget
* a component
* a screen
* a window
* a scenegraph node

It is a **logical grouping of UI arranged by a container**, with its own rendering behavior.

---

## **2.2 ViewSurface**

A **ViewSurface** is the ViewContainer’s GPU-side representation:

* optional offscreen texture
* optional multi-pass effects
* composited into parent
* transformed as a whole
* clipped as a whole

The ViewContainer controls *how* the ViewSurface is rendered.

---

## **2.3 ViewContainer Types**

Halcyon provides several canonical ViewContainer types:

* **StaticContainer** — a single child (no transitions)
* **SwitchContainer** — one active child with transitions
* **StackContainer** — push/pop navigation surfaces
* **ListContainer** — large scrollable/virtualized content
* **TreeContainer** — hierarchical content with expand/collapse
* **OverlayContainer** — floating layers (modals, drawers)
* **CarouselContainer** — sliding or rotating item sets

Each type has rules for:

* child activation
* child rendering
* child transitions
* offscreen usage
* input and scrolling

---

# **3. Structure**

A ViewContainer does not appear in the widget tree.
Instead, a widget *hosts* a ViewContainer:

```
struct ContainerWidget {
    container: ViewContainer,
}
```

The container is responsible for managing:

* children widget trees
* layout of children (internal)
* transitions
* scrolling
* virtualization
* transforms
* opacity
* clipping
* surface rendering

Widgets only serve as frame-boundaries.

---

# **4. Rendering Model**

## **4.1 Two-Phase Rendering**

1. **Offscreen Phase (optional)**
   The container renders its entire widget subtree into a surface.

2. **Composite Phase**
   The offscreen surface is transformed and composited onto the parent scene graph.

If offscreen is disabled (simple containers), children render directly into the parent.

---

## **4.2 Transform Model**

Each ViewContainer has:

```
struct ViewTransform {
    translation: Vec2,
    scale: Vec2,
    rotation: f32,
    alpha: f32,
}
```

Transform is applied to the full surface.

Used for:

* sliding transitions
* page swipes
* modal fade/scale
* side-drawer animations
* carousel rotation
* list overscroll effects

---

## **4.3 Clipping**

A ViewContainer’s surface has its own clip:

* local clip to bounds
* optional rounded-rect clip
* optional mask clip (future)
* parental clip propagation

---

# **5. Input Model**

ViewContainers do **not** receive raw input events.
Widgets inside the container receive input normally after coordinate conversion.

The ViewContainer may:

* intercept input for gestures (swipe, drag, pull)
* intercept input for navigation interactions (back, forward)
* manage scrolling/virtualization
* manage hit-test proxying (widget IDs mapped through container transform)

Coordinate conversion:

```
physical → logical → container → child widget local
```

Hit-test respects:

* container’s transform
* container’s clip
* scroll offsets
* scissor/rounded clip from renderer

---

# **6. Layout Model**

Inside a ViewContainer:

* children form a local widget subtree
* layout occurs in *container-local logical coordinates*
* container’s host widget gives a single `Size`

Containers may provide additional internal layout systems:

* vertical/horizontal list layout
* virtualization layout
* tree indentation layout
* grid layout
* tab-bar + content layout

This layout is separate from Halcyon’s global layout engine.

---

# **7. Transition System**

Each container type defines its own **Transition** enum.

Example for SwitchContainer:

```
enum ViewTransition {
    None,
    SlideLeft,
    SlideRight,
    Fade,
    Scale,
}
```

A transition is implemented by:

* two offscreen surfaces (old / new)
* two transform timelines
* timeline curves
* composite passes applying transforms

A transition never involves moving individual widgets.
Only surfaces move.

This avoids layout jitter and produces game-level smoothness.

---

# **8. Virtualization Model (ListContainer, TreeContainer)**

For large datasets, ViewContainers can enable:

* cell reuse
* predictive layout
* viewport-local painting
* incremental updates
* recycling scroll items
* lazy instantiation
* stable IDs for hit-testing

Virtualization is a responsibility of the **container**, not the widget tree.

Widgets inside the container behave normally.

---

# **9. Offscreen Pass Rules**

A ViewContainer may request:

* OffscreenColor(Format::RGBA8)
* OffscreenMSAA(n)
* OffscreenDepthStencil
* MultiPass(Vec<Subpass>)
* Temporary Region Cache

Offscreen resources are managed by renderer pools.

Containers must not allocate textures per frame.

---

# **10. Scene Graph Integration**

A ViewContainer introduces **no new SceneGraph nodes**.

Instead, it emits a **single composite primitive**:

```
Primitive::Surface {
    texture_id,
    transform,
    clip,
    z_layer,
}
```

If offscreen is disabled, it emits nothing — children primitives get batched normally.

The container is conceptually invisible to the scene graph.

---

# **11. Threading & Performance Constraints**

* Children of ViewContainers may not block the main thread for layout.
* Transitions must not cause global layout recalculation.
* ViewContainers may only recompute layout inside themselves.
* Offscreen surfaces must reuse textures via pooling.
* Animation ticks are driven by RFC-HAL-041 timeline.
* Large containers must use virtualization.

---

# **12. Example Containers**

### **12.1 SwitchContainer**

Used for tabs, wizard steps, segmented controls.

Behavior:

* 1 active child
* transitions between children
* local transform animations
* offscreen surfaces used for smooth sliding

### **12.2 StackContainer**

Used for navigation stacks (push/pop).

Behavior:

* push(new_view) → slide in
* pop() → slide out
* history preserved
* offscreen layers stack

### **12.3 ListContainer**

Used for large lists.

Behavior:

* virtualization
* scroll physics
* overscroll effects
* incremental insertion/removal animations
* container-level transform for scrolling

### **12.4 TreeContainer**

Used for trees and hierarchical data.

Behavior:

* node expand/collapse
* animated indentation
* virtualization for deep trees

### **12.5 OverlayContainer**

Used for drawers/modals.

Behavior:

* dimming layer
* scaling/panning
* offscreen + blending
* multi-surface composition

---

# **13. Summary**

ViewContainers introduce the missing architectural tier between Widgets and the Renderer:

* host full widget subtrees
* apply transforms, alpha, clipping
* use optional offscreen surfaces
* drive transitions and navigation
* support scrolling and virtualization
* enable complex UI constructs (TabView, TreeView, ListView, Drawer, Modal, etc.)

This abstraction is critical for building advanced UIs and dashboard-like experiences with Halcyon.
