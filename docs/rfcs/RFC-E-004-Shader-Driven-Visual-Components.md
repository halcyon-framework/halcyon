# **RFC-E-004 — Shader-Driven Visual Components (Procedural & GPU Effects)**

**Author:** Halcyon Architect
**Date:** 2025-11-30
**Status:** Draft
**Scope:** Components, Rendering, Effects, WGSL Integration
**Depends On:**

* RFC-E-001 Extended UI Primitives & Component Model
* RFC-HAL-085 Shader Suite v1
* RFC-HAL-027 SceneGraph Batching
* RFC-HAL-024 Unified Coordinate Model
* RFC-HAL-041 Unified Timing & Animation Clock
* RFC-HAL-066 Unified Glyph Raster Pipeline (optional)

---

# **1. Purpose**

Define a standardized system for Halcyon **shader-driven Components** capable of:

* procedural backgrounds
* animated gradients
* glow/ring effects
* noise fields
* particle-like visuals
* radial sweeps
* masked surfaces
* blur/fog/light cones
* SDF-based shapes
* heatfield overlays
* CPU→GPU parameter binding
* time-based effects

These sit inside widgets (RFC-E-001) and render via Halcyon’s GPU pipeline.

Widgets remain simple.
Components own the shader logic.

---

# **2. Component Definition**

A shader-driven Component is defined by:

```
struct ShaderComponent {
    id: ComponentId,
    bounds: RectF,
    shader: ShaderSpec,
    params: ShaderParams,
    state: ShaderLocalState,
}
```

It uses a single WGSL fragment + optional vertex shader:

```
vs: Option<WgslModule>,
fs: WgslModule,
```

If `vs` is None, the default rect vertex shader is used.

---

# **3. ShaderSpec**

Defines how the shader is compiled and bound.

```
struct ShaderSpec {
    vs: Option<&'static str>,
    fs: &'static str,
    bind_layout: ShaderBindLayout,
    pipelines: ShaderPipelines,     // rect, quad, poly, custom
    override_blending: Option<BlendMode>,
}
```

### **3.1 ShaderBindLayout**

Lists dynamic inputs:

```
struct ShaderBindLayout {
    uniforms: Vec<UniformDesc>,
    textures: Vec<TextureDesc>,
}
```

Examples:

* time uniform
* color ramp
* noise texture
* mask texture
* radial gradient config
* percent/fraction values

### **3.2 ShaderPipelines**

Determines which pipeline type is used:

* RectPipeline
* PolyPipeline
* CustomPipeline (dedicated WGSL)

---

# **4. ShaderParams**

Runtime values passed each frame:

```
struct ShaderParams {
    time: f32,
    colors: Vec<Color>,
    floats: Vec<f32>,
    vec2s: Vec<Vec2>,
    vec4s: Vec<Vec4>,
}
```

Populated each `render()` tick.

No allocations allowed during frame.

---

# **5. State Management**

Components may maintain internal state:

```
struct ShaderLocalState {
    phase: f32,             // e.g. oscillation
    velocity: Vec2,         // e.g. drift
    seed: u32,              // procedural start
    flags: u32,             // custom mode bits
}
```

`tick(dt)` updates state deterministically.

---

# **6. Rendering Flow**

1. Widget calls `component.render(&mut ctx)`
2. Component determines rect bounds
3. Component binds shader pipelines
4. Component sets uniform buffers and textures
5. Component emits a **ShaderSurface primitive**:

```
Primitive::ShaderSurface {
    rect,
    shader_id,
    params,
}
```

6. Batcher organizes by shader_id
7. Renderer executes dedicated pipeline for this shader group

---

# **7. Offscreen & Multipass**

Some shader components require offscreen:

* blur
* glow
* multi-layer radial effects
* noise with feedback
* particle persistence
* smoothed SDF
* soft mask passes

Declare via:

```
fn requires_offscreen(&self) -> bool;
fn passes(&self) -> Vec<Subpass>;   // optional
```

Subpass structure:

```
enum Subpass {
    Blur{ radius: f32 },
    Mask{ shape: MaskShape },
    Composite{ mode: BlendMode },
}
```

Offscreen resources come from the renderer’s pool (RFC-HAL-085).

---

# **8. Shader Types (Standard Library)**

Halcyon includes several standard shader types.

## **8.1 Gradient Shaders**

* LinearGradient
* RadialGradient
* AngularGradient
* MultiStopRamp

Params:

* direction
* stops
* weights
* alpha

Use cases: headers, accent regions, selection backgrounds.

---

## **8.2 Noise Shaders**

* PerlinNoise
* SimplexNoise
* CellularNoise
* FBMNoise (multi-octave)

Params:

* scale
* speed
* contrast
* seed

Use cases: animated backgrounds, subtle texture.

---

## **8.3 Glow & Halo Shaders**

* GlowRing
* HaloPulse
* SoftGlowArea
* SweepGlow

Params:

* radius
* intensity
* color
* falloff
* time

Use cases: KPI meters, selection, alerts.

---

## **8.4 Mask & SDF Shaders**

* RoundedRectMask
* CircleMask
* RingMask
* ArcMask
* CustomSDF

Params:

* radii
* angles
* thickness
* smoothing

Use cases: fancy clipping, custom shapes.

---

## **8.5 Procedural Geometry Shaders**

* PolarWave
* StripePattern
* HeatField
* Ripple
* SweepArc
* MotionGrid

Params:

* frequency
* amplitude
* direction
* speed
* offset

---

## **8.6 Particle-Like Shaders (Pseudo-Particles)**

Not real particle systems — but shader-level fake particles:

* DotField
* StarField
* MotionParticles
* SparkTrail

Params:

* count
* seed
* speed
* blur

Use cases: dashboards, loading states.

---

# **9. Animation Model**

Time-based animation is standard:

```
params.time = global_time;
self.state.phase += dt * frequency;
self.state.velocity += external_forces * dt;
```

Easing functions may be applied to floats/vecs:

* smoothstep
* quintic
* elastic
* overshoot
* wave (sin/cos)

---

# **10. Constraints**

* WGSL must be static strings (embedded or file-based).
* Components must not compile shaders per frame.
* Uniform buffers must reuse memory.
* Offscreen passes must not create textures dynamically.
* Shader-driven components must not trigger layout changes.

ShaderComponents must render within **1 draw call** whenever possible.

---

# **11. Integration with Other E-Series**

Shader-driven components combine with:

* E-003 Chart Components (glow, heatmaps, blur)
* E-002 ViewContainers (animated surfaces)
* E-001 Core Components (gauges, radials, KPIs)

Charts can use ShaderComponents to draw overlays:

* glow underlines
* blur background
* highlight masks
* radial sweeps
* animated selection

ViewContainers can attach shader-driven transitions:

* fade
* blur
* masked slide
* ripple
* radial wipe

---

# **12. Example Implementations**

## **12.1 GlowRingComponent**

```
fs = `
    @fragment
    fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
        let d = distance(uv, vec2(0.5, 0.5));
        let glow = smoothstep(1.0, 0.9, d);
        return vec4(color.rgb * glow, glow);
    }
`
```

Used as:

* KPI halo
* selection ring
* gauge glow

## **12.2 NoiseBackgroundComponent**

Procedural animated noise for backgrounds.

## **12.3 HeatFieldOverlayComponent**

Used in charts:

* heatmaps
* depth gradients
* volume density

---

# **13. Summary**

RFC-E-004 defines the architecture for **ShaderComponents**:

* shader-driven GPU visuals inside widgets
* runtime params and state
* optional offscreen or multipass
* unified interface
* standard WGSL library
* high performance
* designed for charts, gauges, dashboards, and transitions

This bridges Halcyon from static UI to “GPU-native UI”.
