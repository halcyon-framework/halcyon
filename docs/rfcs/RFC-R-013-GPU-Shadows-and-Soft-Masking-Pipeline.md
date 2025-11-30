# **RFC-R-013 — GPU Shadows & Soft Masking Pipeline**

**RFC-R-013**
**GPU Shadows & Soft Masking Pipeline**
**Author:** Halcyon Architect
**Status:** Design – Not Implemented
**Version:** 1.0

**Depends On:**

* RFC-R-001 Clip Stack Rework
* RFC-R-002 GPU Clip Shaders & Rounded Masks
* RFC-R-003 GPU Path Rendering Primer
* RFC-R-010 Texture Filters & Pixel Grid Control

---

## Implementation Status

**Not implemented**

GPU shadows and soft masking pipeline are not implemented.

---

**Implements:**
A unified GPU shadow/mask pipeline based on **SDF distance transforms**, supporting shadow rendering for all vector geometry, rounded-rects, clipped contents, and text.
No offscreen blur passes.
No multi-pass Gaussian filters.
All shadows produced in a **single shader pass** via analytical SDF evaluation.

---

## **1. Motivation**

Traditional UI shadow pipelines rely on:

* multiple offscreen render targets
* Gaussian blur passes
* large textures
* expensive composite steps
* blurry edges at high DPI
* no support for clipped shadows without FBO ping-ponging

Halcyon requires a **real-time, single-pass, scalable, vector-accurate** shadow system.

SDF-based soft shadows solve this.

---

## **2. Goals**

### **Primary**

* Single-pass GPU shadow generation
* Based on **distance field expansion**
* Works for **any shape** described by an SDF:

    * rect
    * round-rect
    * circle
    * ellipse
    * arbitrary vector path SDF (RFC-R-003)
    * text SDF (future)
* No additional render targets
* Zero Gaussian blur textures
* Shadows obey:

    * local clip regions
    * rounded masks
    * opacity
    * pixel-grid constraints (RFC-R-010)

### **Secondary**

* Support for multiple shadows per node
* GPU-side analytical soft mask
* Compatible with blend modes (RFC-R-011)

---

## **3. Architecture Overview**

The pipeline attaches **ShadowDescriptor** to render nodes:

```
struct ShadowDescriptor {
    offset: vec2<f32>,
    spread: f32,
    radius: f32,
    color: vec4<f32>,
}
```

During rendering of each shape path:

1. SDF for the shape is sampled
2. The shader computes distance to edge
3. Applies analytical softness via smoothstep
4. Shifts by `offset`
5. Applies opacity + color
6. Combines with base shape in one pass

No extra quads, no extra FBOs.

---

## **4. Shader Model**

WGSL pseudocode:

```
let dist = sampleSdf(local_pos);
let d = dist - spread;

let alpha = smoothstep(radius, 0.0, d);

let shadow = color * alpha;

outColor = blend(shadow, base_color);
```

This yields:

* crisp inner edges
* smooth Gaussian-like falloff
* DPI-consistent softness

---

## **5. Integration with Clip Stack**

Shadows obey:

* rect clips
* rounded clips
* nested clips
* mask textures (future RFC-R-015+)

Clip-stack shader applies both:

```
if (!inside_clip(local_pos)) discard;
```

Then shadow formula runs.

Because shadows are analytical, clipped shadows are free.

No extra path, no cropping textures.

---

## **6. Multi-Shadow Support**

Nodes may declare:

```
Vec<ShadowDescriptor>
```

Shader loops over them (max 4 recommended to avoid cost).

Rendered in order:

* background shadows
* inner shadows
* glow-like shadows

---

## **7. Performance Characteristics**

### **Advantages**

* Zero offscreen render targets
* No Gaussian convolution
* Super cheap on GPU
* Resolution-independent
* Works with fractional pixel grids
* Handles animating offsets/radius easily

### **GPU Cost**

Cost = number_of_fragments × shadows_per_node × one SDF eval
Halcyon SDF evals are cheap (RFC-R-003).

---

## **8. Testing Matrix**

* Rect shadows
* Rounded-rect shadows
* Arbitrary vector path shadows
* Multiple shadows
* Shadows with clip regions
* DPI scaling correctness
* Pixel-grid alignment checks
* Performance on:

    * macOS Metal
    * Windows D3D12
    * Linux Vulkan

---

## **9. Implementation Plan**

### **Phase 1 — SDF Integration**

* Ensure all shapes expose `.sdf(local_pos)`
* Integrate with clip stack

### **Phase 2 — Shadow Shader**

* Add WGSL shadow block to geometry fragment shader
* Implement spread/radius compositing
* Add color + opacity blending

### **Phase 3 — Runtime Binding**

* Extend `Paint` or `NodeMaterial` with `Vec<ShadowDescriptor>`
* WGPU bind group writing
* Per-draw shadow list binding

### **Phase 4 — Testing**

* Visual tests
* Compare with Figma/Sketch shadow edges
* Snap-to-grid tests

### **Phase 5 — Optimization**

* Inline SDF
* Precompute path-local transforms
* SIMD expansions on CPU-side for path SDF

---

## **10. Future Work (v2)**

* True **inner shadows** via inverted SDF
* Colored-ambient shadows
* Chromatic aberration glow
* Text SDF shadow pipeline
* Mask-blurred shadows (requires RFC-R-015+ FBO compositor)
