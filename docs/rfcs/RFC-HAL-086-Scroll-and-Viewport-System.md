# **RFC-HAL-086 — Scroll & Viewport System (Unified Scroll Model v1)**

**RFC-HAL-086**
**Scroll & Viewport System (Unified Scroll Model v1)**
**Author:** Halcyon Architect
**Status:** Design – Not Implemented
**Version:** 1.0

**Depends On:**

* RFC-HAL-005 Scene Graph
* RFC-HAL-008 Layout Engine
* RFC-HAL-009 Event Routing v2
* RFC-HAL-024 Unified Coordinate Model
* RFC-HAL-033 Input Fusion Layer
* RFC-HAL-036 Input Coalescing
* RFC-HAL-074 Style Runtime Engine
* RFC-HAL-075 Style Property Indexing & Layout Stability
* RFC-HAL-076 StyleCache v2
* RFC-HAL-079 Unified Event Flow v3
* RFC-HAL-080 The Halcyon Interaction Engine
* RFC-HAL-081 The Halcyon Compositor v1
* RFC-HAL-084 RenderGraph v2
* RFC-HAL-041 Unified Timing & Animation Clock

---

## Implementation Status

**Partial Implementation (ScrollContainer Model)**

The full unified scroll and viewport system described in this RFC is not yet implemented.
However, a pragmatic `ScrollContainer` model provides working scroll functionality:

### Implemented (ScrollContainer v1)

- **Stage 1**: `ScrollContainer` struct with content_size, viewport_size, scroll offsets
- **Stage 2**: `LayoutResult` with viewport-aware layout protocol
- **Stage 3**: Dual-offset state machine (target vs visual offsets, exponential smoothing)
- **Stage 4**: Global Animation Tick integration
  - `WidgetTree::update_scroll_animations(dt_secs)` called in frame loop
  - Runs after event routing, before layout/scene build
  - `ScrollArea` event handlers only set target offset; visual smoothing is centralized
  - Compliant with RFC-041/042 timing model
- **Stage 5**: ScrollableViewport rewriter in layout phase (SUPERSEDED by Stage 7)
  - `LayoutResult` extended with `viewport_size` and `scroll_offset` fields
  - `WidgetNode` stores `layout_scroll_offset` from layout result
  - `ScrollArea::layout()` reports scroll info via `LayoutResult::scroll()`
  - ~~`compute_absolute_positions()` applies scroll offset to shift children~~ (removed in Stage 7)
  - ~~Children of scroll containers have `absolute_xy` shifted by visual scroll offset~~ (removed in Stage 7)
- **Stage 6**: Scroll viewport clipping
  - `ScrollArea.clip_bounds()` returns viewport rect for clipping
  - `paint_node()` wraps scroll container children in `ClipNode` via `begin_clip()`
  - `Batcher.flatten_node()` processes `ClipNode` with `push_clip()`/`pop_clip()`
  - Primitives inside scroll containers capture `ClipState` at insertion time
  - Renderer applies scissor rect via `clip_rect_to_scissor()` during batch rendering
  - Content outside viewport is clipped at GPU level via scissor test
- **Stage 7**: ScrollNode integration into SceneGraph
  - `SceneNode::Scroll(ScrollNode)` added to scene graph
  - `ScrollNode` wraps children with translation offset
  - `SceneBuilder::begin_scroll()`/`end_scroll()` create scroll transforms
  - `paint_node()` wraps scroll container children in `ScrollNode` (inside `ClipNode`)
  - `Batcher` maintains scroll offset stack (`push_scroll`/`pop_scroll`)
  - All `add_*` methods apply `current_scroll_offset` to primitive positions
  - `compute_absolute_positions()` and `compute_absolute_paint_rects()` NO LONGER apply scroll
  - Scroll transforms are now canonical scene graph nodes, not layout hacks

### Not Yet Implemented

- Full `ScrollModel` with velocity and physics
- Nested scroll resolution
- Declarative overflow styles
- Scrollbar model separate from view

---

**Implements:**
A unified **Scroll & Viewport** system:

1. ScrollModel (offset, velocity, bounds)
2. ScrollNode in SceneGraph
3. Nested scrolling semantics
4. Momentum/inertial scroll using timing clock
5. Viewport clipping rules
6. Declarative overflow styles
7. Scrollbar model (no visuals)

---

## **1. Motivation**

Currently scrolling is:

* ad-hoc per widget
* incomplete
* not formally bound to coordinate model or compositor

But modern UI is scroll-first:

* timelines
* chat views
* lists
* nested panels

Halcyon needs a canonical scroll model that is:

* deterministic
* nested-aware
* animation-capable

---

## **2. Goals**

### **2.1 Primary**

* Single ScrollModel for all scroll containers
* ScrollNode in SceneGraph with viewport + content rect
* Nested scroll resolution (inner vs outer)
* Momentum scrolling using unified timing clock
* Precise integration with clip stack and RenderGraph

### **2.2 Secondary**

* Declarative style properties for overflow, behavior, scrollbar presence
* Scrollbars as a view onto ScrollModel

---

## **3. ScrollModel**

```rust
pub struct ScrollModel {
    pub offset_x: f32,
    pub offset_y: f32,

    pub max_x: f32,
    pub max_y: f32,

    pub velocity_x: f32,
    pub velocity_y: f32,

    pub overscroll_x: f32,
    pub overscroll_y: f32,

    pub is_active: bool,    // currently receiving direct input
    pub is_momentum: bool,  // currently decaying
}
```

### **3.1 Rules**

* Offsets in **logical** space (RFC-024)
* Offsets clamped to [0, max] when not overscrolling
* Velocity updated on scroll input, decays via friction model
* Overscroll is temporary and damped

---

## **4. SceneGraph Integration**

### **4.1 ScrollNode**

```rust
pub struct ScrollNode {
    pub viewport: RectF,     // where content is visible
    pub content_size: SizeF, // full content logical size
    pub model: ScrollModel,
}
```

### **4.2 Coordinate Behavior**

* viewport in parent’s logical coordinates
* content rendered as if at `-model.offset` within viewport
* hit-testing transforms pointer by +offset before testing children

### **4.3 Clip Interaction**

ScrollNode implicitly pushes:

* clip rect == viewport
* translation == (-offset_x, -offset_y)

Renderer sees:

1. push_clip(viewport)
2. translate(-offset_x, -offset_y)
3. draw children
4. pop_clip()

---

## **5. Input & Event Flow**

### **5.1 ScrollEvent**

```rust
pub enum ScrollPhase {
    Start,
    Update,
    End,
    Momentum,
}

pub struct ScrollEvent {
    pub delta_x: f32,
    pub delta_y: f32,
    pub phase: ScrollPhase,
    pub device: ScrollDevice, // Wheel, Touch, Trackpad
}
```

### **5.2 Event Routing**

* Unified Event Flow v3 (079) resolves which ScrollNode(s) receive events
* ScrollNodes handle direct deltas first
* Remaining delta may bubble to parent scrolls if a node hits bounds

---

## **6. Nested Scrolling Semantics**

### **6.1 Rule**

1. Start from the deepest ScrollNode under pointer
2. Apply delta to its ScrollModel
3. Clamp offset
4. If delta still remains and child is at bound → propagate upward
5. Repeat until delta is consumed or root reached

### **6.2 Example**

Scrolling a list inside a panel:

* inner list scrolls first
* when top/bottom reached, outer panel starts scrolling

---

## **7. Momentum & Timing**

Use `RFC-HAL-041` timings.

### **7.1 Velocity Update**

On `ScrollPhase::Update`:

```rust
velocity_x = update_velocity(velocity_x, delta_x, dt);
velocity_y = update_velocity(velocity_y, delta_y, dt);
```

On `ScrollPhase::End`:

* `is_momentum = true` if |velocity| > threshold

### **7.2 Tick Integration**

Each frame:

```rust
if model.is_momentum {
    apply_friction(&mut model, dt);
    integrate_offset(&mut model, dt);
    clamp_and_handle_overscroll(&mut model);
}
```

If velocity < epsilon and no overscroll → `is_momentum = false`.

---

## **8. Declarative Style Integration**

### **8.1 Properties**

```text
overflow: Clip | ScrollX | ScrollY | ScrollXY
scroll-behavior: Instant | Smooth
scrollbar: None | Auto | Always
scroll-snap: None | Start | Center | End
```

### **8.2 Behavior**

* overflow determines whether ScrollNode is created for a widget
* ScrollModel size is determined from `content_size - viewport_size`
* `scroll-behavior: Smooth` uses an animation to target offset
* `scroll-snap` snaps final momentum to nearest anchor positions

---

## **9. Scrollbars (Model Only)**

### **9.1 State**

```rust
pub struct ScrollbarState {
    pub track_rect: RectF,
    pub thumb_rect: RectF,
    pub visible: bool,
}
```

Model calculated from:

* viewport size
* content size
* current offset

Scrollbar visuals are widget-level and theme-level, not part of HAL.

---

## **10. Renderer & RenderGraph Integration**

### **10.1 CPU Side**

ScrollNode → emits:

* a ClipNode (viewport)
* a TransformNode (-offset)
* nested children

### **10.2 GPU Side**

RenderGraph v2 just sees:

* clip command
* draw commands with transformed vertices

No special scroll passes; it’s all baked into transforms.

---

## **11. Testing Matrix**

**ScrollModel**

* clamping with various content sizes
* overscroll and damping
* momentum decay timing

**Nested Scroll**

* inner-only scroll
* handoff to outer scroll at bounds
* diagonally scrolling content

**Rendering**

* clipped content correctness
* fractional offsets (no visual tearing)
* scroll + layout transitions compatibility

---

## **12. Implementation Plan**

### **Phase 1 — ScrollModel Core**

* type definition
* clamping, velocity, friction

### **Phase 2 — SceneGraph ScrollNode**

* viewport + content rect
* offset-based transform
* clip integration

### **Phase 3 — Event Integration**

* ScrollEvent
* nested scroll resolution logic

### **Phase 4 — Style-Level Wiring**

* map `overflow` and friends to ScrollNode creation
* plug into layout engine for content size

### **Phase 5 — Scrollbars**

* model state computation
* example widgets for scrollbars

### **Phase 6 — Examples & Tests**

* scrolling list demo
* chat-style log view
* nested scroll playground

---

## **13. Implementation Notes**

* Scroll & Viewport are required for all serious UIs.
* This RFC must be implemented before “fancy” scroll-linked animations or physics.
* R-series GPU work assumes ScrollNode semantics are stable.
