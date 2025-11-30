# **RFC-HAL-085 — Halcyon Shader Suite v1**

**RFC-HAL-085**
**Halcyon Shader Suite v1**
**Author:** Halcyon Architect
**Status:** Partially Implemented
**Version:** 1.0

**Depends On:**

* RFC-HAL-004 WGPU/Winit Integration
* RFC-HAL-024 Unified Coordinate Model
* RFC-HAL-028 Renderer Architecture v1
* RFC-HAL-040 GPU Resource Lifetime & Pools
* RFC-HAL-041 Unified Timing & Animation Clock
* RFC-HAL-066 Unified Glyph Raster Pipeline
* RFC-HAL-067 Subpixel and SDF Text Rendering v2
* RFC-HAL-081 The Halcyon Compositor v1
* RFC-HAL-084 RenderGraph v2

---

## Implementation Status

**Partially Implemented**

Existing modules/files:
- `src/renderer/wgpu_renderer.rs` — Inline WGSL shaders for rect and text pipelines

Implemented shaders:
- Rect shader (basic solid fill)
- Text shader (grayscale alpha, gamma compensation)

Not yet implemented:
- Rounded-rect shader (SDF)
- Border & stroke shader
- Image shader
- Clip/Mask shader
- Debug overlay shader

---

**Implements:**
A **canonical shader suite** for Halcyon:

1. Rect/rounded-rect shader
2. Border & stroke shader
3. Image (bitmap) shader
4. Text shader (grayscale + SDF/subpixel hooks)
5. Clip/Mask shader
6. Debug overlay shader

Defines:

* WGSL entry points
* vertex formats
* uniform blocks
* blending mode contract
* color space & premultiplication rules

---

## **1. Motivation**

Right now:

* shaders exist as implicit implementations
* vertex formats differ between passes
* color space and premultiplication behavior not formalized
* no single “shader law” for Halcyon

To make the renderer and R-series stable, Halcyon needs a **Shader Suite RFC** that:

* locks WGSL entry points
* locks vertex layouts
* locks uniform buffer structures
* locks blending semantics

---

## **2. Goals**

### **2.1 Primary**

* One canonical set of shader modules
* Shared vertex format for basic primitives where possible
* Explicit premultiplied alpha contract
* Stable color space: linear vs sRGB decisions documented
* Extendable: text SDF, blur, etc. plug into the same conventions

### **2.2 Secondary**

* Easy hot-reload of shaders in dev builds
* Debug variant toggles (wireframe, overdraw, SDF visualizer)

---

## **3. Global Conventions**

### **3.1 Color Space**

* All **framebuffer operations** happen in **sRGB textures with GPU-side linearization** where appropriate.
* Internal math in shaders is **linear RGB**.

### **3.2 Premultiplied Alpha**

**All colors passed to shaders are premultiplied RGBA.**

* Vertex colors: premultiplied
* Text colors: premultiplied
* Images: stored in premultiplied format (or multiplied on upload)

Blend state defaults:

```text
src_color = src
dst_color = 1 - src.a
src_alpha = 1
dst_alpha = 1 - src.a
```

Standard premultiplied alpha blending.

---

## **4. Vertex Formats**

### **4.1 Basic Quad Vertex**

Used by rect, image, text:

```wgsl
struct VertexInput {
    @location(0) position : vec2<f32>,   // NDC or logical→NDC transformed in vertex shader
    @location(1) uv       : vec2<f32>,   // for images/text, unused for solid rects
    @location(2) color    : vec4<f32>,   // premultiplied RGBA
};
```

### **4.2 Instance Data**

```wgsl
struct InstanceInput {
    @location(3) rect      : vec4<f32>,  // x, y, w, h in logical or surface space
    @location(4) extra0    : vec4<f32>,  // shader-specific (radius, border width, etc.)
    @location(5) extra1    : vec4<f32>,  // shader-specific (SDF params, etc.)
};
```

CPU-side layout matches this per draw type.

---

## **5. Uniform Blocks**

### **5.1 Global Uniforms**

```wgsl
struct Globals {
    view_proj      : mat4x4<f32>, // logical→NDC
    surface_size   : vec2<f32>,   // in physical pixels
    time_seconds   : f32,         // from RFC-HAL-041
    pad0           : f32,
};
@group(0) @binding(0)
var<uniform> u_globals : Globals;
```

### **5.2 Material/Pass Uniforms**

Per-pass, optional:

```wgsl
struct MaterialParams {
    blur_radius   : f32,
    gamma         : f32,
    opacity       : f32,
    flags         : u32,
};
@group(0) @binding(1)
var<uniform> u_material : MaterialParams;
```

---

## **6. Rect & Rounded-Rect Shader**

### **6.1 Purpose**

Draw:

* solid rects
* rectangles with corner radius
* optional border

### **6.2 WGSL Entry Points**

```wgsl
@vertex
fn vs_rect(input: VertexInput, inst: InstanceInput) -> VSOut { ... }

@fragment
fn fs_rect(in: VSOut) -> @location(0) vec4<f32> { ... }
```

### **6.3 Behavior**

* Compute final position from `u_globals.view_proj` and `inst.rect`
* If rounded: use SDF-like distance inside FS for smooth edges
* Border: mix inner and border color using thickness from `extra0`

---

## **7. Image Shader**

### **7.1 Purpose**

Draw:

* UI images (icons, textures)
* 9-patch or sliced images (later)

### **7.2 Entry Points**

```wgsl
@vertex  fn vs_image(input: VertexInput, inst: InstanceInput) -> VSOut { ... }
@fragment fn fs_image(in: VSOut) -> @location(0) vec4<f32> { ... }
```

### **7.3 Behavior**

* Sample from `@group(1) @binding(0) texture_2d<f32>` + sampler
* Convert sRGB → linear, do math, convert back as needed
* Multiply by vertex color (premultiplied)
* Respect alpha in texture, assume premultiplied where possible

---

## **8. Text Shader**

### **8.1 Grayscale Path (066)**

Rasterization:

* grayscale R8 atlas
* coverage in `.r` channel

Shader behavior:

```wgsl
coverage = textureSample(u_glyph_atlas, u_sampler, in.uv).r;
output = in.color * coverage;
```

Assumes `in.color` is premultiplied.

### **8.2 SDF/Subpixel Extensions (067)**

**SDF mode**:

* `u_material.flags` toggles SDF logic
* SDF uses distance field gradient to reconstruct sharp edges
* Smooth outline and inner glow handled by extra parameters

**Subpixel mode**:

* Atlas is RGB (or RGBA)
* Shader reconstructs coverage per channel
* Output remains premultiplied

Entry points stay the same; behavior switches via flags and atlas format.

---

## **9. Clip / Mask Shader**

Used with R-series clip stack.

### **9.1 Mask Generation**

Compute:

* alpha mask texture for rounded clips or vector shapes

Pixel shader:

* output alpha mask only
* no color

### **9.2 Mask Application**

Clip-aware passes:

* sample mask texture
* multiply coverage by mask value

---

## **10. Debug Shader**

Simple solid-color overlay with:

* per-channel visualization (R, G, B, A)
* heat maps for overdraw or SDF distances

Helps debug RenderGraph and SDF behavior.

---

## **11. Testing Matrix**

**Rect Shader**

* solid rects at various scales
* rounded rects at various radii
* borders with different thickness

**Image Shader**

* sRGB correctness test
* transparency and alpha edges

**Text Shader**

* grayscale coverage correctness
* SDF quality across scales
* subpixel mode visual verification

**Clip Shader**

* mask edges at various scales
* nested clips

---

## **12. Implementation Plan**

### **Phase 1 — Consolidate Existing Shaders**

* Move ad-hoc WGSL into structured modules
* Align vertex formats and uniforms

### **Phase 2 — Rect & Image**

* Implement rect and image shaders with premultiplied contract

### **Phase 3 — Text Shader v1**

* Integrate with glyph atlas (066)
* Support grayscale path

### **Phase 4 — SDF/Subpixel Hooks**

* Integrate 067’s path into shader flags and atlas formats

### **Phase 5 — Clip & Debug**

* Mask generator + application
* debug visualization

---

## **13. Implementation Notes**

* Shader Suite v1 defines **all** baseline shaders used by Halcyon
* Future specialized shaders must follow these conventions
* No arbitrary vertex formats per-pass — only documented layouts
