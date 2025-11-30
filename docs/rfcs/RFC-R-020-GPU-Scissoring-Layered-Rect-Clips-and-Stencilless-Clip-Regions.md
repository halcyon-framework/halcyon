# **RFC-R-020 — GPU Scissoring, Layered Rect Clips & Stencilless Clip Regions**

**RFC-R-020**
**GPU Scissoring, Layered Rect Clips & Stencilless Clip Regions**
**Author:** Halcyon Architect
**Status:** Stage 1 Implemented
**Version:** 1.0

**Depends On:**

* RFC-R-001 Clip Stack Rework
* RFC-R-002 GPU Clip Shaders & Rounded Masks
* RFC-R-003 GPU Path Rendering Primer
* RFC-R-010 Texture Filters & Pixel Grid Control
* RFC-R-012 GPU Path Batching
* RFC-R-014 Layer Ordering v1

---

## Implementation Status

**Stage 1 Complete** (CPU-only scissor clipping)

Stage 1 implements unified CPU-side scissor clipping for all primitives:

* **Batcher clip stack**: Already correctly computes effective clip rect via intersection
* **Text clipping unified**: `TextQuad` now carries `clip_rect`, text rendered with per-clip-group scissor
* **Single scissor helper**: All primitives use `clip_rect_to_scissor()` in `wgpu_renderer.rs`
* **Shape primitives ready**: Carry correct clip metadata for future Stage 2+ rendering

**Files modified:**
* `src/core/scene.rs` - Added `clip_rect` field to `TextQuad`
* `src/renderer/wgpu_renderer.rs` - Unified text clipping path with scissor

**Not yet implemented (Stage 2+):**
* GPU clip stack / ClipNode scene types
* Non-rectangular clips / rounded mask clipping
* Multi-pass rendering for complex clip regions

---

**Implements:**
A high-performance, **stencil-free**, **depth-free**, **GPU scissor stack** for rectangular clips and layered cutouts.
The goal is:

* quick rectangular clipping
* no stencil buffer
* no per-primitive complex clip evaluation
* high batching retention
* unified clip pipeline for all layers (fill, stroke, textures, nine-patch, text)

This forms the foundation before more advanced clip primitives (R-021+) land.

---

# **1. Motivation**

Rectangular clips occur everywhere:

* scroll areas
* buttons
* panels
* nested lists
* code editors
* masked backgrounds
* area-select widgets
* tooltips / popovers

Stencil-based clipping is expensive and disrupts batching.
Full GPU mask evaluation (R-002) is overkill for simple rects.

We need a **fast, predictable, GPU-level scissor stack**.

---

# **2. Concepts**

## **2.1 Stencilless Clips**

All rect-only clips are resolved **on CPU** into a single **intersection rectangle** per layer pass.

This means:

* no per-clip GPU state change
* no nested GPU scissors
* no depth buffers
* one final scissor rect per draw batch

## **2.2 Layered Clip Stack**

Each layer inherits clip from its parent:

```
final_clip = intersection(parent_clip, local_clip)
```

Applied once when emitting draw commands.

---

# **3. Types**

```
pub struct ClipRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub struct ClipStack {
    stack: Vec<ClipRect>,
}
```

Operations:

```
push(clip)
pop()
current()  // returns intersection of all active clips
```

ClipRect always in **absolute logical coordinates**.

---

# **4. Renderer Integration**

## **4.1 CPU-Side Intersection**

Every time the renderer hits a Node::Clip:

1. intersect parent clip with local clip
2. push result
3. draw subtree
4. pop

## **4.2 GPU Scissor Command**

Single per-batch entry:

```
render_pass.set_scissor_rect(
    x_phys, y_phys,
    w_phys, h_phys
);
```

Coordinates in **physical** pixels, floored.

If batch contains different clips → batch split.

## **4.3 Batch Rules**

Batch is split **only when**:

* clip region changes
* render pipeline changes
* texture binding changes
* layer changes

Rect-only clips do **not** force atomic batching; they only segment where needed.

---

# **5. Interaction With Other Clip Types**

## **5.1 Rounded Clips (R-002)**

Rect clip → GPU scissor
Rounded clip → GPU mask shader (no scissor)

If both:

```
rounded_clip_rect ∧ scissor_rect → scissor applied first
```

## **5.2 Path-based Clips (R-003)**

Rect clip serves as coarse culling:

```
scissor = intersection(rect_clip, path_clip_bounds)
```

Path mask applied after.

---

# **6. Pixel Grid Rules**

Matches HAL pixel-grid spec:

* x, y floored
* w, h ceiled
* ensures coverage of all logical pixels
* prevents half-pixel artifact edges

```
phys_x = floor(logical_x * scale)
phys_y = floor(logical_y * scale)
phys_w = ceil(logical_w * scale)
phys_h = ceil(logical_h * scale)
```

Same formula used for all clips.

---

# **7. Testing Matrix**

### CPU Intersection:

* trivial overlaps
* non-overlapping rects → empty rect
* nested deep clip chains (10–100)

### GPU Scissor Behavior:

* fractional vs integer logical coords
* high-DPI (1.25×, 1.5×, 1.75×, 2×, 3×)
* animating clip rects (smooth resize)

### Batching:

* lists with hundreds of clipped children
* scroll view with moving viewport clips
* mixed rect + rounded + path clips
* transitions where clip changes mid-frame

---

# **8. Implementation Plan**

## **Phase 1 — CPU ClipStack**

* add stack
* add intersection logic
* ensure absolute logical coordinates

## **Phase 2 — Integrate into SceneGraph Traversal**

* Node::Clip updates current clip
* all children read current clip

## **Phase 3 — Renderer**

* pass clip region to batch builder
* split batches when necessary
* emit scissor rect before batch draw

## **Phase 4 — DPI & Transform**

* convert logical → physical
* ensure alignment with glyph-snap rules

## **Phase 5 — Optimization**

* small rect cache for repeated clips
* avoid redundant scissor commands

---

# **9. Future Extensions**

* Rounded-rect scissor fallback (fast-path for common rounded clips)
* Per-edge clip-repeat behavior for scrollbars
* Animated clipping masks
* Hierarchical clip-region culling for path rendering
