# **RFC-HAL-263 — Image Pipeline & Texture Resource Architecture**

**Date:** 2026-02-23
**Status:** Implemented
**Depends on:** RFC-HAL-002, RFC-HAL-027, RFC-HAL-040, RFC-HAL-045, RFC-HAL-081A, RFC-HAL-083, RFC-HAL-084, RFC-HAL-150, RFC-HAL-158
**Replaces:** Inert image scaffolding in SceneGraph / Batcher / Shader layer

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
pub struct ImageNode {
    pub rect: RectF,
    pub texture_id: u64,
    pub uv_rect: RectF,
    pub tint: Color,
    pub z_index: ZIndex,
    pub key: Option<SceneNodeKey>,
}
```

## **3.2 Rules**

* `rect` is logical layout rectangle.
* `uv_rect` is normalized [0..1] UV domain.
* `tint` is premultiplied RGBA multiplier.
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

If compile encounters an unregistered or never-registered `texture_id`:

* Debug build → panic with `INV-IMG-005` message.
* Release build → skip batch (no draw).

No placeholder rendering.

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

Bind groups are owned inside `ImageTextureEntry` (one per registered texture).

No separate bind group cache map. `image_textures.len()` == number of bind groups.

Created once at registration time. Not per-frame. Not per-surface.

On device loss: `image_textures.clear()`. Caller must re-register.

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

* Validate texture existence (INV-IMG-005).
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

# **10. Device Lost Policy**

On `SurfaceError::Lost` / pipeline revalidation:

* Surface BG invalidated (existing behavior).
* `image_textures.clear()` — all entries (Texture + View + BindGroup) dropped.
* Caller must re-register textures via `register_image_rgba8_srgb()`.

No partial preservation. No automatic recreation.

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

**INV-IMG-001 — Phase Separation**

Image textures are created and destroyed only during Compile phase.

No `create_buffer`, `create_texture`, `create_bind_group`,
`write_buffer`, or `write_texture` calls may occur
during Execute for the Image pipeline.

All GPU resource allocation and upload must occur in Compile phase.

**INV-IMG-002 — Identity by Handle**

SceneGraph stores only `u64` `texture_id`.
Never GPU references.

**INV-IMG-003 — Explicit Lifetime**

Texture lifetime is explicit: register → use → unregister.
No deferred GC. `unregister_image()` removes immediately.

**INV-IMG-004 — Deterministic Merge**

Two Image primitives merge iff DrawBatchKey identical.

**INV-IMG-005 — Compile-Phase Texture Validation**

If an Image batch references an unregistered or never-registered `texture_id`:
debug → panic, release → skip batch.
Enforced during compile phase before any execute-phase work.

**INV-IMG-006 — No Implicit Scaling**

ImageNode never derives intrinsic size.
No DPI scaling occurs in renderer.

**INV-IMG-007 — No Atlas**

Image textures are not repacked or moved after creation.

**INV-IMG-008 — Dedicated Geometry Streams**

Image primitives MUST use a dedicated vertex/index buffer stream.

Image batches MUST NOT index into Rect geometry buffers.

Per-pipeline vertex/index offsets are maintained independently for Rect and Image pipelines.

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

After full implementation of RFC-HAL-263:

* ImageNode is fully wired.
* `PipelineId::Image` is live.
* Shaders execute.
* Deterministic batching preserved.
* Triple-buffer safety preserved.
* No atlas complexity introduced.
* No invariant violations introduced.

---

This is the final architectural position for images in Halcyon.
