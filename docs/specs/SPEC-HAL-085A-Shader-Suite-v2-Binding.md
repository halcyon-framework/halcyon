## **SPEC-HAL-085A — Halcyon Shader Suite v2 (Binding)**

**Status:** Binding
**Amended:** 2026-09-21 — The current grayscale text resource group excludes unused background bindings; future LCD/subpixel work requires new authority.
**Supersedes:** SPEC-HAL-085 (Historical)
**Scope:** Renderer / Shader Interface Contracts
**Audience:** Renderer, GPU, Pipeline authors
**Non-goals:** Geometry semantics, clipping policy, widget behavior
**Amended by:** SPEC-HAL-263A (Adopted / Binding; Image-only input-association and modulation correction to §6.4; §7 remains unchanged)
**Extended by:** SPEC-HAL-355 (Adopted / Binding; separate admitted 3D shader pipeline under §10 without changing the renderer-owned 2D shader suite)
**Extended by:** SPEC-HAL-358 (Adopted / Binding; bounded luminous-contour
parameter use inside the existing Shape pipeline)

---

## 1. Purpose

This SPEC defines the **authoritative, binding shader contract** for Halcyon **as implemented**, not as aspirational design.

It replaces SPEC-HAL-085, which is now historical and non-enforcing.

The goal is to:

* Codify **existing, correct shader behavior**
* Remove false global invariants
* Make per-pipeline differences explicit
* Prevent future accidental breakage

No code changes are implied or required by this SPEC.

---

## 2. Authority Boundary

This SPEC governs **shader-level contracts only**:

* WGSL module set
* Entry points
* Bind group layouts
* Vertex formats
* Coordinate space expectations
* Alpha output rules

This SPEC explicitly does **not** govern:

* Geometry generation
* Clipping semantics
* Scene graph behavior
* Widget behavior
* Visual meaning of primitives

Those are defined elsewhere (e.g. SPEC-R-020, SPEC-R-021, layout SPECs).

---

## 2.1 Enforcement Scope

* SPEC-HAL-085A is the sole binding shader contract.
* Enforcement applies to shader modules/pipelines that are wired/compiled and used by the renderer.
* Pipelines not yet wired/compiled remain deferred and require their owning admission. Image is already governed by adopted SPEC-HAL-263A/263B and §6.4; the former Image deferral and INV-IMG-ALPHA-1 reference are obsolete.

---

## 3. Canonical Shader Modules

The following WGSL modules are canonical and mandatory:

| Module     | Path                                            |
| ---------- | ----------------------------------------------- |
| common     | `src/renderer/shaders/common.wgsl`              |
| rect       | `src/renderer/shaders/rect.wgsl`                |
| path       | `src/renderer/shaders/path.wgsl`                |
| text       | `src/renderer/shaders/text.wgsl`                |
| text_macos | `src/renderer/shaders/text_macos.wgsl`          |
| image      | `src/renderer/shaders/image.wgsl`               |
| clip       | `src/renderer/shaders/clip.wgsl`                |
| debug      | `src/renderer/shaders/debug.wgsl`               |
| shape      | `src/renderer/shaders/shape.wgsl` (placeholder) |

No module may be removed or repurposed without an SPEC amendment.

---

## 4. Entry Point Contract (Binding)

All shader modules MUST expose:

```
@vertex   fn vs_main(...)
@fragment fn fs_main(...) -> @location(0) vec4<f32>
```

Naming and return location are fixed.

---

## 5. Global Uniform Contract (Binding)

### 5.1 Bind Group 0

* `@group(0) @binding(0)` is reserved **exclusively** for `Globals`
* No other bindings are permitted in group(0)

### 5.2 Globals Layout

The `Globals` uniform buffer is **byte-exact** and fixed at **80 bytes**:

| Field        | Type        | Size         |
| ------------ | ----------- | ------------ |
| view_proj    | mat4x4<f32> | 64           |
| surface_size | vec2<f32>   | 8            |
| time_seconds | f32         | 4            |
| flags        | u32         | 4            |
| **Total**    |             | **80 bytes** |

This layout MUST match Rust exactly.

---

## 6. Pipeline-Specific Contracts (Binding)

There is **no global vertex format**.
Each pipeline defines its own authoritative interface.

### 6.1 Rect Pipeline (`rect.wgsl`)

**Vertex attributes**

* `@location(0)` position (logical, absolute)
* `@location(1)` color

**Coordinate transform**

* Shader converts Absolute Logical → NDC using `Globals.view_proj`

**Bind group 1**

* Optional material / rounded-clip UBO

**Alpha**

* Output MUST be premultiplied

---

### 6.2 Path Pipeline (`path.wgsl`)

**Vertex attributes**

* Custom path vertex + instance format
* Includes transform rows, clip id, stroke flags

This format is **authoritative** and intentionally not shared.

**Coordinate transform**

* Shader converts Absolute Logical → NDC using `Globals.view_proj`

**Bind group 1**

* Storage buffers for path data and clip data (pipeline-specific)

**Alpha**

* Output MUST be premultiplied

---

### 6.3 Text Pipelines (`text.wgsl`, `text_macos.wgsl`)

**Vertex attributes**

* Position
* UV
* Color
* Screen-space UV
* Downsample / coverage control

**Coordinate transform**

* **CPU provides NDC directly**
* Shader MUST NOT apply `view_proj` to position

This is intentional for pixel-stable text placement.

**Bind group 1**

* `@binding(0)` atlas texture
* `@binding(1)` atlas sampler
* `@binding(2)` text parameter UBO

This three-binding order is the current binding contract for both text shaders. Current rendering consumes grayscale atlas coverage and has no background-reconstruction input.

SPEC-HAL-064 and SPEC-HAL-067 remain future, not-implemented LCD/subpixel designs. A future RGB-coverage or background-reconstruction path is permitted only through new binding authority or an amendment under §10; this contract does not declare that work impossible.

**Alpha**

* Output MUST be premultiplied
* Coverage modulation is permitted

---

### 6.4 Image Pipeline (`image.wgsl`)

> **Adopted amendment:** SPEC-HAL-263A supplies the binding §6.4
> input-association and modulation correction while retaining
> premultiplied-linear sampled texture input and premultiplied fragment output.

**Vertex attributes**

* Position
* UV
* Color (straight linear tint)

**Coordinate transform**

* Shader converts Absolute Logical → NDC using `Globals.view_proj`

**Bind group 1**

* texture
* sampler

**Alpha**

* Output MUST be premultiplied

**Image Modulation Formula (Binding)**

Let `T` be the premultiplied-linear sampled texel, `C` the straight-linear tint,
and `K` the final coverage. The Image fragment source is:

```
source.rgb = T.rgb * C.rgb * C.a
source.a   = T.a   * C.a
output     = vec4(source.rgb, source.a) * K
```

Texture alpha contributes once because it is already present in `T.rgb` and is
used once in `source.a`. Tint alpha contributes once to source RGB and source
alpha. Coverage contributes once to all four output components. The result is
premultiplied linear RGBA.

---

### 6.5 Clip Pipeline (`clip.wgsl`)

**Vertex attributes**

* Position
* UV
* Color

**Coordinate transform**

* Shader converts Absolute Logical → NDC using `Globals.view_proj`

**Bind group 1**

* mask texture
* sampler

**Alpha**

* Output MUST be premultiplied

---

### 6.6 Debug Pipeline (`debug.wgsl`)

Used for visualization only.

Standard rect-style semantics apply.

---

### 6.7 Shape Pipeline (`shape.wgsl`)

Active analytic SDF module for the constrained SPEC-R-003 primitive set.

* Entry points: `vs_main`, `fs_main`
* Bind group 0: renderer `Globals` uniform at binding 0
* Coordinate transform: Absolute Logical -> NDC using `Globals.view_proj`
* Vertex locations:
  * `@location(0)` position: `vec2<f32>`
  * `@location(1)` local position: `vec2<f32>`
  * `@location(2)` color: `vec4<f32>`
  * `@location(3)` params0: `vec4<f32>`
  * `@location(4)` params1: `vec4<f32>`
  * `@location(5)` params2: `vec4<f32>`
  * `@location(6)` params3: `vec4<f32>`
  * `@location(7)` contour gains: `vec2<f32>`
  * `@location(8)` shape type: `u32`
* Shape IDs:
  * `0` circle
  * `1` ellipse
  * `2` line segment
  * `3` polyline segment
  * `4` luminous contour segment
* Line/polyline `params1` lanes:
  * `x`: core half-width in logical pixels
  * `y`: luminous halo radius beyond the core edge in logical pixels
  * `z`: luminous halo intensity
  * `w`: luminous halo falloff exponent
* Existing ordinary analytic shape data keeps the exact `params1` packing
  `[half_width, 0.0, 0.0, 0.0]`, with zero `params2`, `params3`, and contour
  gains. SPEC-HAL-358 defines the bounded ownership-plane, zoned-material, and
  front-gain meanings for shape ID `4`; it does not hide a flag in float bits,
  padding, or color.
* Output MUST be premultiplied alpha after SDF coverage modulation
* Renderer primitive-buffer generation and draw routing remain separate from this shader-binding contract

---


### 6.7.1 Scoped HAL-388 S1 Local Ambient Glow (Adopted / Binding 2026-11-13)

Add `ShapeType=5 LocalAmbientGlow` inside the existing `shape.wgsl` ShapePipeline; do not add another GPU pipeline. Its `ShapeVertex` ABI, 112-byte stride and nine attributes remain unchanged, as do current shader entry points and Globals. Type-5-only packing: `color`=lobe0 RGBA, `params0`=lobe0 center xy/radii xy, `params1`=lobe1 center xy/radii xy, `params2`=lobe1 RGBA, `params3`=cos0/sin0/cos1/sin1, `contour_gains`=intensity0/intensity1. Absent lobes have zero values; type 5 dispatch occurs before the existing ordinary SDF/zoned/HAL-358 branches, and performs exactly HAL-388 §7.4's bounded commutative two-lobe output. Other shapes keep byte-equivalent ABI/semantic lanes and shader behavior. Current target/clip/scissor, RGB linear premultiplication, Z and retained ownership remain unchanged. No texture, binding, shader stage, pipeline id, time-driven glow or global activation is admitted.

### 6.8 `gradient.wgsl`: rectangular Gradient profile

This scoped amendment defines the existing linear/radial rectangular Gradient
pipeline and its current clip projection. It does not adopt the remaining
Design-status SPEC-R-012 proposals or admit arbitrary materials or clip topology.

* Entry points: `vs_main`, `fs_main`.
* Vertex location 0: absolute logical position, `vec2<f32>`; transform through
  `Globals.view_proj`. Group 0 remains the unchanged canonical Globals ABI.
* Group 1 binding 0: dynamic `GradientParams` uniform. Its ordered fields are
  `rect_origin`, `rect_size`, `p0`, `p1` (four `vec2<f32>`), then
  `corner_radius: f32`, `kind: u32`, `stop_count: u32`, `clip_enabled: u32`,
  eight 32-byte GradientStop records, and one 80-byte RoundedClip record.
  The uniform is 384 bytes in the existing 512-byte aligned slot.
* A GradientStop is premultiplied linear `vec4<f32>`, offset `f32`, and three
  padding scalars. Input `Color` is already straight linear RGBA. CPU lowering
  MUST multiply RGB by alpha exactly once and MUST NOT decode it as sRGB again.
  Interpolation and fragment output remain premultiplied linear.
* RoundedClip uses the existing Rect/Image projection: rectangle and four
  radii (`vec4<f32>` each), inner and outer min/max (`vec2<f32>` each),
  logical AA radius and three padding scalars. Compile MUST derive it from the
  primitive's current effective clip and the existing renderer AA policy.
  The parameter key MUST include that clip dependency.
* CPU scissor remains active. With the existing rounded-clip execution flag
  enabled and `clip_enabled != 0`, the shader MUST apply the existing
  Rect/Image rounded coverage law, including asymmetric corners, to all four
  premultiplied channels. Own-radius coverage and parent coverage are independent.
  The existing diagnostic flag semantics are unchanged.
* This applies in each admitted render layer/target; it does not infer support
  for additional nested clip topology beyond the existing effective projection.
* Clip storage MUST remain within Gradient-owned parameter slots. Gradient use
  MUST NOT consume the bounded shared Rect/Image clip slots, add a GPU pass, or
  add allocation/resource preparation to Solid-only paths.

---

## 7. Premultiplied Alpha Rule (Binding)

All fragment shaders MUST output **premultiplied alpha**:

```
(r * a, g * a, b * a, a)
```

Pipeline-specific coverage modulation is allowed **only** if the final output remains premultiplied.

Any deviation MUST be explicitly documented in this SPEC.

---

## 8. Explicit Non-Invariants

The following are **explicitly not guaranteed**:

* Shared vertex formats across pipelines
* Uniform bind group(1) layouts
* Shader-side coordinate transforms for all pipelines
* Visual semantics of rounding, clipping, or AA
* Compatibility with historical SPEC-HAL-085 rules

---

## 9. Relationship to Other SPECs

* SPEC-HAL-085: Historical, non-binding
* SPEC-HAL-064 / SPEC-HAL-067: Future, not-implemented LCD/subpixel designs
* SPEC-R-020 / SPEC-R-021: Clipping & RoundedRect authority
* Layout / coordinate SPECs define **what data is fed**, not shader contracts

Shader behavior MUST respect those SPECs but is not defined by them.

**Proposed relationship to SPEC-HAL-363/364 (2026-10-05):** The paired
documents remain Proposed pending joint adoption. This annotation changes no
declared status, implemented scope or substantive law in this document.

SPEC-HAL-364 B-6.13 preserves §10's ABI gate: changing vertex format, bindings,
shader set/entry points or coordinate-transform expectations requires an exact
owning amendment and compatibility proof before profile execution admission.
The current text CPU-NDC and premultiplied-output rules remain unchanged.
A generic transform or mask descriptor grants no shader capability.

---

## 10. Amendment Rules

Any of the following require a new SPEC or amendment:

* Changing vertex formats
* Changing bind group layouts
* Changing coordinate transform expectations
* Introducing new shader pipelines

No silent drift is permitted.

---

## 11. Final Status

**SPEC-HAL-085A is the sole binding shader contract.**
SPEC-HAL-085 is frozen and historical.
