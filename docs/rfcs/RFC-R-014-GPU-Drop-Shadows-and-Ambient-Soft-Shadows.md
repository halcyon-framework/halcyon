# **RFC-R-014 — GPU Drop Shadows & Ambient Soft Shadows (Shadow Engine v1)**

**RFC-R-014**
**GPU Drop Shadows & Ambient Soft Shadows (Shadow Engine v1)**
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

---

## Implementation Status

**Not implemented**

GPU drop shadows and ambient soft shadows are not implemented.

---

**Implements:**
A complete GPU shadow system for Halcyon, supporting:

* drop shadows (offset, blur radius, color)
* inner shadows
* ambient soft shadows (non-directional multi-sample)
* physically-inspired penumbra falloff
* high-DPI stability
* correct masking for rounded rectangles and arbitrary paths

This establishes the baseline for future real-time soft shadows and dynamic lighting.

---

# **1. Motivation**

Halcyon currently lacks proper shadows:

* no soft drop shadows
* no inner shadows
* no ambient shadows
* no penumbra falloff
* no separation between geometry and shadow mask
* no GPU-accelerated blur pipeline

UI without high-quality shadows feels flat, cheap, and “drawn with crayons.”

We need design-tool-grade shadows identical to:

* Figma
* Sketch
* macOS AppKit
* iOS UIKit

---

# **2. Shadow Types**

```
pub enum ShadowKind {
    Drop,
    Inner,
    Ambient,
}
```

All shadows share:

```
struct ShadowParams {
    color: vec4<f32>,
    radius: f32,       // blur radius
    spread: f32,       // inward/outward growth
    offset: vec2<f32>, // for Drop only
    opacity: f32,
}
```

---

# **3. Rendering Model**

Shadow rendering uses:

* a **signed distance field** (SDF) per shape (rect, rounded rect, path)
* a **blur/softening function** applied in-screen-space
* **per-pixel evaluation** in the fragment shader

No offscreen buffers unless spread or radius exceed safe limits.

This matches Figma-style shadows with extremely high DPI stability.

---

# **4. SDF-Based Shadow Generation**

Halcyon already uses SDFs for:

* rounded corners
* masks
* path rendering (R-003)

Shadows reuse the same SDF:

```
distance = sdf(shape, pos + offset);
soft_alpha = exp(-distance^2 / (2 * sigma^2))
```

### Shadow blur radius → sigma

```
sigma = radius * 0.5
```

Spread modifies the signed distance before blur.

The result:

* crisp inner edge
* soft exponential falloff
* smooth penumbra
* high-DPI scaling without pixel jitter

---

# **5. Drop Shadow**

### Parameters:

* offset = shape offset
* spread = optional dilation
* radius = blur radius

### Shader:

```
let d = sdf(shape, pos - offset) - spread;
let a = exp(-d*d / (2*sigma*sigma));
out_color = shadow_color * a;
```

Blend: **Normal composite with alpha** (R-011).

Clipped strictly by the shape’s clip region (R-001).

---

# **6. Inner Shadow**

Inner shadows invert the SDF:

```
let d = -sdf(shape, pos) - spread;
let a = exp(-d*d / (2*sigma*sigma));
```

This creates correctly softened inner rim shadows for:

* cards
* modals
* buttons
* material surfaces

---

# **7. Ambient Soft Shadows**

Ambient shadows simulate “contact shadows”:

no offset, large radius, low opacity.

### Shader:

```
let d = sdf(shape, pos);
let a = exp(-d*d / (2*sigma*sigma));
```

This creates realistic, soft grounding shadows similar to Apple’s “NSShadow” defaults.

---

# **8. GPU Path Integration**

Applies to all shapes:

* rectangles
* rounded rectangles
* ellipses
* arbitrary Bézier paths (flattened into SDF tiles per R-003)

Shadows share the same pipeline as path masks:

1. compute SDF
2. evaluate blur
3. composite via R-011
4. obey clip stack via R-001 & R-002

No divergence in logic.

---

# **9. High-DPI Behavior**

Because SDFs are mathematical and not texture-based:

* shadow softness scales correctly with DPI
* alpha edge remains stable
* no pixel jitter during animation
* consistent appearance on macOS (2x), Windows (1.25–2.5x), Linux, and WebGPU

---

# **10. Performance Model**

All shadows are **single-pass** fragment operations.

No Gaussian blur textures.
No separable kernels.
No multi-pass shaders.

Cost: **O(N fragments)** fully parallel.

Works smoothly even on integrated GPUs.

---

# **11. Clip Stack & Masks**

Shadows obey:

* clip rects
* rounded rect masks
* arbitrary clip paths

Shadow fragments outside the active clip region simply **discard**.

No extra passes.

---

# **12. Testing Matrix**

### Shape Coverage

* rect
* rounded rect
* ellipse
* arbitrary path
* large radius (>64px)
* small radius (<4px)

### DPI

* 1.0x
* 1.25x
* 1.5x
* 2.0x
* 3.0x

### Comparison

* match Figma reference
* match iOS/macOS shadow semantics

### Edge Cases

* zero radius
* negative spread
* fractional spreads
* fractional offsets

---

# **13. Implementation Plan**

### **Phase 1 — ShadowParams + Material Integration**

* Add ShadowKind, ShadowParams
* Add `shadows: Vec<ShadowParams>` to Paint

### **Phase 2 — SDF Shadow Shader**

* Implement Drop, Inner, Ambient
* Integrate with R-011 compositing
* Integrate with R-002 clip shaders

### **Phase 3 — Path + Rounded Mask Integration**

* Pass SDF functions through material pipeline
* Support spread and radius manipulation

### **Phase 4 — Renderer Explosion Tests**

* Multiply shadows by clip masks
* Animation jitter test
* DPI correctness test

---

# **14. Future Work (v2)**

* multi-layer shadows with varying spreads
* colored ambient occlusion
* bent normals for 3D-like shadows
* dynamic light source shadows
* shadow-caster interactions (R-020 lighting system)
