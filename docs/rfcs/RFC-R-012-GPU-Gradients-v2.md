# **RFC-R-012 — GPU Gradients v2: Multi-Stop, Gamma-Correct, High-DPI Linear & Radial**

**RFC-R-012**
**GPU Gradients v2**
**Author:** Halcyon Architect
**Status:** Design – Not Implemented
**Version:** 1.0

**Depends On:**

* RFC-R-001 Clip Stack Rework
* RFC-R-003 GPU Path Rendering Primer
* RFC-R-010 Texture Filters & Pixel Grid Control
* RFC-R-011 GPU Blend Modes & Composite Operators

---

## Implementation Status

**Not implemented**

GPU gradients v2 is not implemented.

---

**Implements:**
A robust GPU gradient system with:

* multi-stop gradients
* arbitrary stop offsets
* gamma-correct color interpolation
* linear & radial gradients
* elliptical gradients
* angle-based gradients
* high-DPI correctness
* per-node gradient parameters

This replaces the simplistic "two-color linear gradient" currently used.

---

## **1. Motivation**

Current gradients are:

* linear only
* 2-stop only
* sRGB interpolated incorrectly
* visually inconsistent at high DPI
* incompatible with clipped masks
* cannot match Figma/Sketch results

Halcyon must render **design-tool-grade** gradients.

---

## **2. Goals**

### **Primary**

* Multi-stop support (up to 16 for now)
* Proper gamma-correct interpolation
* Consistent appearance across DPI
* Flexible gradient transforms
* Linear, radial, elliptical, angular

### **Secondary**

* Ready for noise gradients (future R-016)
* Support gradient animations
* Blend with composite ops (R-011)

---

## **3. Gradient Types**

```
pub enum GradientKind {
    Linear,
    Radial,
    Elliptical,
    Angular,
}
```

### Stops:

```
struct ColorStop {
    offset: f32,        // [0..1]
    color: vec4<f32>,   // linear color-space
}
```

---

## **4. Gradient Parameterization**

```
struct GradientParams {
    kind: GradientKind,
    stops: [ColorStop; MAX_STOPS],
    stop_count: u32,

    start: vec2<f32>,
    end: vec2<f32>,
    radius: f32,            // radial
    axis_ratio: f32,        // elliptical
    angle: f32,             // angular (radians)
    transform: mat3x3<f32>, // local transform
}
```

All gradients operate in **local shape space**, aligned with SDF coordinate system (RFC-R-003).

---

## **5. WGSL Shader Model**

### **5.1 Linear Gradient**

```
let t = dot(pos - start, normalize(end - start)) / length(end - start);
```

### **5.2 Radial Gradient**

```
let t = length(pos - start) / radius;
```

### **5.3 Elliptical Gradient**

```
let local = (pos - start);
let t = length(vec2(local.x, local.y * axis_ratio)) / radius;
```

### **5.4 Angular Gradient**

```
let theta = atan2(pos.y - start.y, pos.x - start.x);
let t = (theta + PI) / (2.0 * PI);
```

### **5.5 Color Interpolation (Gamma-Correct)**

Colors stored in **linear space**, interpolated linearly, converted to sRGB in final shader step.

---

## **6. Gradient Stop Interpolation**

Stops sorted by `offset`.

Shader loop:

```
for each segment i → i+1:
    if t in segment:
        local_t = (t - stop[i].offset) / delta
        color = mix(stop[i], stop[i+1], local_t)
```

Efficient for ≤16 stops.

---

## **7. Clip & Composite Integration**

Gradients fully integrate with:

* clip stack
* blend modes
* shadows (RFC-R-013)
* path renderer

Everything is GPU-based, no lookup textures required (unless in future R-016).

---

## **8. Testing Matrix**

* 2–16 stop gradients
* Linear/radial/elliptical/angular
* Compare with Figma
* DPI scaling correctness
* Gradient inside complex clip shapes
* Fractional pixel offset correctness
* Color space correctness

---

## **9. Implementation Plan**

### **Phase 1 — CPU/Runtime**

* Add `GradientParams` and `ColorStop`
* Sorting & validation

### **Phase 2 — GPU Bindings**

* Add WGPU uniform buffer for gradient params
* Add push-constant for stop_count

### **Phase 3 — WGSL Shader**

* Implement all gradient kinds
* Implement gamma-correct interpolation

### **Phase 4 — Renderer Integration**

* Add gradient fill type to paint
* Update material pipeline

### **Phase 5 — Validation**

* Side-by-side with Figma/Sketch samples
* DPI tests

---

## **10. Future Work (v2)**

* Animated gradient stops
* Noise gradients
* Texture-based procedural gradients
* High-quality dithering for 8-bit outputs
