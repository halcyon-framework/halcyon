# **SPEC-HAL-263 — Image Pipeline & Texture Resource Architecture**

**Date:** 2026-02-23
**Status:** Implemented
**Depends on:** SPEC-HAL-002, SPEC-HAL-027, SPEC-HAL-040, SPEC-HAL-045, SPEC-HAL-081A, SPEC-HAL-083, SPEC-HAL-084, SPEC-HAL-150, SPEC-HAL-158
**Replaces:** Inert image scaffolding in SceneGraph / Batcher / Shader layer
**Amended by:** SPEC-HAL-263A (Adopted / Binding; literal correction to §3.2, with §§4.2–4.3, 6.1, 7.1, 8, and 12 read subject to its Image alpha contract)
**Amended by:** SPEC-HAL-263B (Adopted / Binding; literal lifetime and revalidation correction to §§5.2, 7.1, 9.1, and 10)

---

# **1. Objective**

Introduce a fully wired Image pipeline that:

* Integrates with existing SceneGraph → Batcher → RenderGraph flow.
* Respects phase separation (Build → Compile → Execute).
* Respects deterministic batching rules.
* Preserves triple-buffer scene safety.
* Introduces no implicit behavior.

No UI semantics. No loading policy. No caching heuristics beyond explicit design.

---

# **2. Architectural Position**

Images are:

* Main-pass primitives (same pass tier as Rect and Text).
* Not overlay-only.
* Not prepass-only.
* Rendered within the existing main render pass pipeline group.

PipelineId remains:

```
PipelineId::Image = 4
```

No renumbering.

Render ordering (Main pass):

1. Rect batches
2. Image batches
3. Text batches
4. Path draws

Overlay pass follows identical relative ordering.

---

# **3. ImageNode Expansion**

## **3.1 Struct**

ImageNode is expanded to:

```rust
pub enum ImageTextureSource {
    Registered(u64),
    TargetBound(CustomRenderPresentationId),
}

pub struct ImageNode {
    pub rect: RectF,
    pub texture_source: ImageTextureSource,
    pub uv_rect: RectF,
    pub tint: Color,
    pub z_index: ZIndex,
    pub key: Option<SceneNodeKey>,
}
```

## **3.2 Rules**

> **Adopted amendment:** SPEC-HAL-263A supplies the binding Image alpha
> correction. SPEC-HAL-263 §§4.2–4.3, 6.1, 7.1, 8, and 12 are read subject to
> SPEC-HAL-263A. That amendment owns the distinction between the sole high-level
> straight-sRGB normalizing boundary and every low-level premultiplied-linear
> boundary, the Image shader equation, the fact that bind-group ownership does
> not change association, straight-linear vertex tint, and the binding Image
> alpha invariants.

> **Adopted extension:** SPEC-HAL-295A and SPEC-HAL-266A extend Image identity
> without changing the ordinary registered-image path. `Registered(texture_id)`
> is the exact legacy texture-ID form created by `SceneBuilder::push_image`; it
> retains the same registration, batching, shader, and composition behavior.
> `TargetBound(presentation_id)` is available only to an explicitly admitted
> per-target custom-render participant. The engine resolves that opaque identity
> for the current `SurfaceId` before ordinary Image batching, and omits the Image
> when no binding exists. Resolution performs no GPU or lifecycle mutation.

* `rect` is logical layout rectangle.
* `texture_source` is either the exact legacy registered texture identity or the
  admitted per-target extension defined above.
* `uv_rect` is normalized [0..1] UV domain.
* `tint` is a straight, linear RGBA multiplier; the Image shader applies tint
  alpha exactly once.
* No intrinsic size.
* No DPI field.
* No aspect logic.

Size is always externally defined.

---

# **4. Texture Model**

## **4.1 Allocation Strategy**

Images are per-texture GPU allocations.
No atlas.

Reasoning:

* Avoids cross-frame repack hazard.
* Avoids eviction complexity.
* Avoids DPI bucket coupling.
* Maintains 1:1 texture identity.

## **4.2 Format**

Default format:

```
Rgba8UnormSrgb
```

All color images are sRGB-correct.

## **4.3 Ownership Model**

Image textures are renderer-owned via `image_textures: HashMap<u64, ImageTextureEntry>`.

Each entry owns: `wgpu::Texture` + `wgpu::TextureView` + `wgpu::BindGroup`.

* Registered via `register_image_rgba8_srgb()` (high-level) or `register_image_texture()` (low-level).
* Unregistered via `unregister_image()` — immediate removal, no deferred GC.
* No external code stores GPU texture handles.

---

# **5. Texture Lifetime**

## **5.1 Rule**

Texture lifetime is explicit: alive from `register_image_*()` until `unregister_image()`.
No deferred GC. No arena-based epoch tracking for image textures.

## **5.2 Compile-Phase Handling (INV-IMG-005)**

After same-compile pipeline and bind-group revalidation, every executable Image
batch must reference a currently registered texture and bind group.

If Compile encounters an unregistered or never-registered `texture_id`:

* Debug build → panic with `INV-IMG-005` message.
* Release build → remove the batch from the executable per-surface batch list.

No placeholder rendering. Execute is not a fallback validation phase.

---

# **6. Clip Model**

Images use:

```
Scissor + Rounded Clip UBO
```

Same model as Rect.

## **6.1 Shader Contract**

Group layout:

* Group 0: Globals
* Group 1:
    * binding 0: `image_tex`
    * binding 1: `image_sampler`
    * binding 2: `rounded_clip_ubo`
    * Dynamic offset used per batch

Image shader implements identical rounded coverage logic as `rect.wgsl`.

No clip buffer usage.

---

# **7. Bind Group Model**

## **7.1 Ownership**

`ImageTextureEntry` owns or retains the registered texture view, its explicit
Linear/Nearest sampling policy, and the current derived bind group.

No separate bind-group cache map. `image_textures.len()` equals the number of
registered Image identities and bind groups.

Registration identity remains alive until explicit unregistration or actual
renderer/device destruction. Same-device pipeline revalidation preserves every
registration and atomically rebuilds its bind group against the current layout.

---

# **8. Vertex Generation**

`PrimitiveData::Image` emits:

* 4 vertices
* 6 indices

Vertex attributes:

```wgsl
position: vec2<f32>
uv: vec2<f32>
color: vec4<f32>
```

UV derived from `uv_rect`.
Color derived from `tint`.

---

# **9. RenderGraph Integration**

## **9.1 Compile Phase**

Responsibilities:

* Revalidate pipeline layouts and rebuild derived Image bind groups while
  preserving registered texture/view identity and sampling policy.
* Validate final executable texture existence (INV-IMG-005).
* Prepare rounded clip UBO entries for image batches using the same
  dynamic offset model as Rect pipeline.
* Upload image vertex/index data to GPU buffers.

## **9.2 Execute Phase**

Responsibilities:

* Set pipeline.
* Set scissor.
* Set bind group.
* Issue draw.

No GPU allocation.
No texture upload.

---

# **10. Device Loss and Pipeline Revalidation**

Actual device loss invalidates the complete renderer/device resource set;
recovery may require producer re-registration after renderer reconstruction.

Ordinary same-device pipeline revalidation, including glyph-atlas growth,
target scale-factor change, or surface-format pipeline replacement:

* preserves every registered Image texture/view identity;
* preserves each registration's Linear/Nearest sampling policy; and
* rebuilds every Image bind group against the replacement layout before
  marking the generation validated.

No caller re-registration is required for ordinary pipeline revalidation.

---

# **11. Deterministic Batching**

DrawBatchKey remains unchanged:

```
z_layer
clip_hash
pipeline
texture_id
shape_type_id
```

`texture_id` ensures:

* Same texture + same clip → batch merge.
* Different texture → batch split.
* No pipeline switch required between different textures.

---

# **12. Invariants**

**INV-IMG-001 — Execute-Phase Resource Guard**

No `create_buffer`, `create_texture`, `create_bind_group`, `write_buffer`, or `write_texture` calls may occur during Execute for the Image pipeline.
Execute may only: set pipeline, set bind group, set vertex/index buffer, set scissor, draw.

* **Enforcement point:** Execute (main pass + overlay pass)
* **Debug:** `debug_assert!` / `panic!` on missing entry or out-of-range indices
* **Release:** `continue` (skip batch silently)
* **Relationship to INV-IMG-005:** INV-IMG-005 is the primary compile-phase guard; INV-IMG-001 is the last-ditch execute-phase assertion that fires only if INV-IMG-005 was somehow bypassed.

**INV-IMG-002 — Identity by Handle**

SceneGraph stores only `u64` `texture_id`; never GPU references.

* **Enforcement point:** SceneGraph (structural — no GPU types in ImageNode)

**INV-IMG-003 — Explicit Lifetime**

Texture lifetime is explicit: `register_image_*()` → use → `unregister_image()`. No deferred GC; removal is immediate.

* **Enforcement point:** WgpuRenderer (register/unregister API)

**INV-IMG-004 — Deterministic Merge**

Two Image primitives merge iff their `DrawBatchKey` values are identical.

* **Enforcement point:** Batcher

**INV-IMG-005 — Compile-Phase Texture Validation**

If an Image batch references an unregistered or never-registered `texture_id`, the compile phase rejects it before any execute-phase work.

* **Enforcement point:** Compile
* **Debug:** `panic!` with diagnostic message
* **Release:** `tracing::warn!` + skip batch (no draw)

**INV-IMG-006 — No Implicit Scaling**

ImageNode never derives intrinsic size. No DPI scaling occurs in renderer.

* **Enforcement point:** SceneGraph / Renderer (structural — no size derivation code exists)

**INV-IMG-007 — No Atlas**

Image textures are not repacked or moved after creation. One texture = one GPU allocation.

* **Enforcement point:** WgpuRenderer (structural — no atlas code exists)

**INV-IMG-008 — Dedicated Geometry Streams**

Image primitives use a dedicated vertex/index buffer stream. Image batches never index into Rect geometry buffers. Per-pipeline vertex/index offsets are maintained independently.

* **Enforcement point:** Compile / Execute (separate `image_vertex_buffer` / `image_index_buffer`)

---

# **13. Files Impacted**

**Modified:**

* `scene/mod.rs`
* `batcher.rs`
* `wgpu_renderer.rs`
* `render_graph/passes/main_pass.rs`
* `gpu_arena.rs`
* `shaders/image.wgsl`

**Added:**

* None

**Removed:**

* Dead `clip.wgsl` if unused.

---

# **14. Non-Goals**

* Image loading API
* Async decode
* Texture streaming
* Mipmaps
* Compression
* Video
* Animated textures
* Image widget semantics

---

# **15. Result**

After full implementation of SPEC-HAL-263:

* ImageNode is fully wired.
* `PipelineId::Image` is live.
* Shaders execute.
* Deterministic batching preserved.
* Triple-buffer safety preserved.
* No atlas complexity introduced.
* No invariant violations introduced.

---

This is the final architectural position for images in Halcyon.
