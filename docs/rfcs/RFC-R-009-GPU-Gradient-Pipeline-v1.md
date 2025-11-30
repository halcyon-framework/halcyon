# **RFC-R-009 — GPU Gradient Pipeline v1 (Linear, Radial, Conical, Repeated)**

**Author:** Halcyon Architect
**Status:** Design – Not Implemented
**Version:** 1.0

**Depends On:**

* RFC-R-001 Clip Stack Rework
* RFC-R-002 GPU Clip Shaders & Rounded Masks
* RFC-R-003 GPU Path Rendering Primer
* RFC-R-004 GPU Path Renderer (MSAA Vector Pipeline v1)
* RFC-R-005 GPU Distance Field Renderer (SDF Pipeline v2)
* RFC-R-006 GPU Vector Stroke Engine
* RFC-R-007 GPU Blend Engine v1
* RFC-R-008 GPU Composition Graph v1
* RFC-HAL-024 Unified Coordinate Model

---

## Implementation Status

**Not implemented**

GPU gradient pipeline is not implemented.

---

**Implements:**
A unified gradient rendering pipeline capable of drawing **linear, radial, conical, sweep, and repeated gradients** inside arbitrary vector shapes using MSAA coverage.

This RFC makes gradients first-class citizens of the renderer.
Existing Halcyon gradients rely on CPU-side color stops baked into quads; this is insufficient for paths, strokes, or large areas.

R-009 introduces **GPU procedural gradient evaluation** with full MSAA coverage integration.

---

## **1. Motivation**

Without GPU gradient rendering, Halcyon cannot:

* fill vector shapes with gradients
* animate gradients cheaply
* support SVG-grade visuals
* support UI components with complex skins
* provide blur + gradient combinations correctly

CPU-baked gradients do not scale, do not integrate with MSAA, and cause banding.

R-009 solves this by:

* pushing gradient evaluation into fragment shaders
* allowing infinite resolution
* removing CPU bake
* supporting dynamic color stop animations

---

## **2. Goals**

### **2.1 Primary Goals**

* GPU procedural gradient evaluation

* Unlimited resolution (float math only)

* Support for 5 gradient types:

    * Linear
    * Radial
    * Conical
    * Sweep
    * Repeated/Tiled

* Precise color interpolation (linear-light)

* Full integration with MSAA path fills

* Integrates with Clip Stack (R-001)

### **2.2 Secondary Goals**

* Color stop animation support
* Gradient uniforms reused across fused passes
* Consistent coordinate behavior per RFC-HAL-024

### **2.3 Non-Goals**

* GPU gradient meshes (future RFC)
* Texture-based ramp maps (future RFC)
* Per-stop gamma controls

---

## **3. Gradient Types**

### **3.1 Linear**

```
color = mix_at(t)
t = dot((frag - start), direction) / length(direction)^2
```

### **3.2 Radial**

```
t = distance(frag, center) / radius
```

### **3.3 Conical / Angular**

```
t = atan2(frag.y - center.y, frag.x - center.x) / (2π)
```

### **3.4 Sweep**

Like conical but normalized angle range and optional “hard stops”.

### **3.5 Repeated**

```
t = fract(t)
```

---

## **4. GPU Pipeline Architecture**

### **4.1 New Render Pipeline**

```
GradientFillPipeline {
    vs: PathFillVS
    fs: GradientFS
    blend: R-007 blend modes
    msaa: 4x
}
```

### **4.2 Fragment Shader Responsibilities**

1. Load gradient parameters from uniform buffer
2. Compute distance coverage from MSAA (via path fill pipeline)
3. Evaluate `t` for the gradient type
4. Sample stop ramp (`mix(color_i, color_{i+1}, k)`)
5. Apply blend mode (R-007)
6. Apply clip mask (R-001)

### **4.3 Color Stop Representation**

Stops encoded as tightly packed:

```
struct Stop {
    position: f32,
    color: vec4<f32>,
}
```

Max 16 stops per gradient (configurable; rarely exceeded in UI).

---

## **5. Integration with Composition Graph (R-008)**

Each gradient fill becomes a **PassKind::GradientFill** node.

Dependencies:

* Must run after PathFill coverage generation
* Must use same MSAA target
* Compatible with subpass fusion if:

    * same clip texture
    * same blend mode
    * same path fill target

Graph example:

```
ClipMask
PathFill
GradientFill (fused)
Text
Blend
```

Gradients can be fused with path fills **only** if the shader supports dual modes; R-009 initially defines **non-fused** gradient passes, with fusion planned in R-011.

---

## **6. Coordinate Model**

Gradients can be defined in:

* **Local widget space**
* **Parent space**
* **Scene space**

All transformed via the Unified Coordinate Model (RFC-HAL-024).

This allows:

* gradient rotation
* gradient scaling
* scroll-independent behavior
* consistent snapping behavior

---

## **7. Precision & Color Quality**

Gradients are evaluated in **linear-light floating-point**:

* internal color math uses `vec4<f32>`
* final output gamma-corrected
* prevents banding or stop artifacts

Stops are pre-converted to linear space.

---

## **8. Caching and Performance**

### **8.1 Uniform Buffers**

All gradient data lives in compact uniform buffers.
Updated only when:

* widget updates
* style changes
* animation ticks

### **8.2 Pass Fusion**

Gradients can be fused with other passes if:

* identical clip
* identical target
* identical MSAA
* GPU pipeline binding is identical

Fused passes avoid render target transitions.

### **8.3 Render Cost**

A gradient pass costs ≈ a path fill pass.
Most cost is MSAA coverage.

---

## **9. Testing Matrix**

### **9.1 Visual Tests**

* linear, radial, conical
* repeated patterns
* 16-stop gradients
* gradients + rounded clips
* gradients inside text masks
* gradients in large fullscreen paths

### **9.2 Stress Tests**

* 100+ animated gradients
* animating stop positions
* switching gradient types per-frame
* multiple isolates

### **9.3 Precision Tests**

* banding check
* gamma correctness
* high DPI scaling
* fractional pixel gradient transforms

---

## **10. Implementation Plan**

### **Phase 1 — Core Structures**

* Gradient struct
* Stop array
* GPU uniform layout

### **Phase 2 — Shader**

* Implement LinearFS
* Extend to RadialFS
* Extend to Conical/Sweep
* Add Repeated mode

### **Phase 3 — Renderer Integration**

* Add PassKind::GradientFill
* Hook into CompositionGraph node creation
* Add raster→gradient pass coupling
* Add MSAA resolve for gradient targets

### **Phase 4 — Migration**

* Update style layer (RFC-074) to support gradients
* Migrate existing widgets
* Kill CPU-side quad baked gradients

### **Phase 5 — Validation**

* A/B compare with CPU gradients
* Precision sweep tests
* Test on macOS/Windows/Linux
* Turn on by default

---

## **11. Notes**

* This is the first major GPU upgrade enabling true Skia/Flutter-class visuals.
* R-010 or R-011 will likely define gradient fusion and multi-stop interpolation improvements.
* Gradient meshes and vector tiling remain future work.
