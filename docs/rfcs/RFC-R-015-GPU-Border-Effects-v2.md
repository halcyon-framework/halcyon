# **RFC-R-015 — GPU Border Effects v2 (Inner/Outer/Double Stroke, Variable Width, Dash Patterns)**

**RFC-R-015**
**GPU Border Effects v2**
**Author:** Halcyon Architect
**Status:** Design – Not Implemented
**Version:** 1.0

**Depends On:**

* RFC-R-001 Clip Stack Rework
* RFC-R-002 GPU Clip Shaders & Rounded Masks
* RFC-R-003 GPU Path Rendering Primer
* RFC-R-010 Texture Filters & Pixel Grid Control
* RFC-R-011 GPU Blend Modes & Composite Operators
* RFC-R-012 GPU Gradients v2
* RFC-R-014 Shadow Engine v1

---

## Implementation Status

**Not implemented**

GPU border effects are not implemented.

---

**Implements:**
A complete GPU-based border/stroke engine supporting:

* outer/inner/center strokes
* double borders
* per-corner border radii
* per-edge border widths
* dash patterns
* join styles (miter, bevel, round)
* high-DPI mathematically exact edges
* animated border transitions (in/out, radius, width)

This replaces the primitive single-width border system.

---

# **1. Motivation**

Halcyon’s current border system is extremely limited:

* single-width
* outer-only
* no dashed borders
* no inner strokes
* no double borders
* limited radius control
* poor scaling under DPI
* no stroke joins

Modern UI frameworks support far more powerful border effects:

* Figma
* CSS (stroke + outline + border-image)
* SwiftUI
* Flutter

Halcyon must match and exceed these capabilities.

---

# **2. Border Specification**

```
pub enum BorderPlacement {
    Inside,
    Center,
    Outside,
}

pub enum BorderJoin {
    Miter,
    Bevel,
    Round,
}

pub struct BorderStroke {
    pub width: f32,
    pub color: Color,
    pub placement: BorderPlacement,
    pub join: BorderJoin,
    pub dash: Option<DashPattern>,
}
```

Double borders:

```
pub struct DoubleBorder {
    pub outer: BorderStroke,
    pub inner: BorderStroke,
}
```

Dash pattern:

```
pub struct DashPattern {
    pub segments: Vec<f32>,  // on/off lengths in logical pixels
    pub phase: f32,
}
```

Per-corner radii and per-edge widths are inherited from shape geometry.

---

# **3. GPU Representation**

Borders are **not** textured.
They are analytic, SDF-driven, and rendered in a single pass.

Each pixel evaluates:

```
d = sdf(shape, pos)
border_mask = distance_to_edge(d)
apply placement rules
apply dash pattern
apply color
```

No multi-pass strokes.
No CPU tessellation.

---

# **4. Placement Semantics**

### **Outer Stroke**

```
stroke spans [0, width] outside shape
```

### **Center Stroke**

```
stroke spans [-width/2, +width/2]
```

### **Inner Stroke**

```
stroke spans [-width, 0] inside shape
```

---

# **5. SDF-Based Stroke Evaluation**

For a signed distance `d`:

```
inside = d < 0
border_alpha = smoothstep(width_range based on placement)
```

Example for outer stroke:

```
alpha = 1.0 - smoothstep(0, width, d)
```

Inner stroke:

```
alpha = smoothstep(-width, 0, d)
```

Center stroke:

```
alpha = 1.0 - smoothstep(-width/2, +width/2, abs(d))
```

All anti-aliasing is analytic and DPI-stable.

---

# **6. Dash Pattern Application**

Let `l` be the arc-length along the shape boundary.

Dash mask:

```
period = sum(segments)
index = floor((l + phase) / period)
offset = (l + phase) % period
segment = segments[ offset index ]
mask = if offset < segment.on_length { 1 } else { 0 }
```

SDF gives us `d`.
We also need `u` — the local tangent param (0..perimeter).
This comes from the path parameterization layer (R-003).

Supported for:

* rectangles
* rounded rectangles
* circles / ellipses
* arbitrary paths

Dashing is pixel-perfect at any DPI.

---

# **7. Double Borders**

Render inner + outer strokes in the same shader:

```
alpha_outer = stroke_outer(d)
alpha_inner = stroke_inner(d)
color = mix(color_outer*alpha_outer, color_inner*alpha_inner, ...)
```

No extra passes.
No extra draw calls.

---

# **8. Border Joins**

### **Miter**

Analytically computed by SDF of joint region.

### **Bevel**

Use `max(abs(sdf_x), abs(sdf_y))`.

### **Round**

Circular radius interpolation.

All join types work for:

* convex
* concave
* mixed vertex types

---

# **9. GPU Pipeline**

### Vertex

Single quad per shape.

### Fragment

Evaluate:

1. SDF of shape
2. Stroke placement
3. Dash pattern
4. Join style mask
5. Color output

---

# **10. Clip Stack Integration**

Borders obey:

* clip rects
* rounded masks
* arbitrary path clips

Using R-001 + R-002.

Shadow and border order follows:

1. shadows
2. borders
3. fill
4. overlays

---

# **11. DPI & Fractional Pixel Behavior**

Because borders rely on analytic SDF:

* no pixel jitter
* no snapping needed
* width preserved across DPI scales
* dashed borders scale correctly (pattern scaled in logical units)

---

# **12. Testing Matrix**

### Shapes

* rects
* rounded rects
* circles
* arbitrary paths

### Border Types

* inner
* outer
* center
* dashed
* double border

### DPI

* 1.0
* 1.25
* 1.5
* 2.0
* 3.0

### Visual

* no aliasing
* dash phase animation smooth
* join corners correct

---

# **13. Implementation Plan**

### **Phase 1 — Stroke API**

* Extend ShapeMaterial to include `Vec<BorderStroke>`
* Add `DoubleBorder`

### **Phase 2 — SDF Border Shader**

* Integrate with existing path SDFs
* Implement placement logic

### **Phase 3 — Dash Patterns**

* Integrate tangent/arc-length param from R-003
* Add dash evaluation

### **Phase 4 — Joins**

* Implement miter/bevel/round
* Test concave shapes

### **Phase 5 — Integration**

* Hook into path pipeline
* Works with Clip Stack
* Works with Style Runtime

---

# **14. Future Work**

* border textures (nine-slice path strokes)
* neon/outer glow as a shader extension
* multi-layer strokes
* animated dash patterns
* vector-tiling patterns following path curvature
