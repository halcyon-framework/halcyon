# **RFC-HAL-263 — Image Pipeline & Texture Resource Architecture**

**Date:** 2026-02-23
**Status:** Draft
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

## **4.3 Lifetime Tier**

Image textures are classified as:

```
RFC-HAL-040 Tier 1
```

Definition:

* Renderer-owned.
* Tracked in GpuResourceArena.
* Destroyed via `schedule_destroy()` only.
* Never dropped directly via RAII without arena tracking.

---

# **5. Texture Lifetime Guarantee**

## **5.1 Rule**

A texture remains alive for:

```
≥ 2 frames after last epoch_used
```

Because SceneSwapchain max age = 2.

## **5.2 Mechanism**

`schedule_destroy()` safe_epoch becomes:

```rust
meta.epoch_last_used.next().next()
```

Destruction window extended to cover swapchain horizon.

## **5.3 Compile-Phase Handling**

If compile encounters missing `texture_id`:

* Debug build → panic.
* Release build → skip primitive.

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

## 6.2 Transitional Implementation State

Current implementation uses scissor-only clipping.

Rounded Clip UBO integration remains required
for RFC-HAL-263 to be considered fully implemented.

The architectural requirement remains:
Scissor + Rounded Clip UBO.

---

# **7. Bind Group Model**

## **7.1 Caching Strategy**

Bind groups are cached:

```
Per texture_id
```

Stored in a renderer-level HashMap:

```rust
HashMap<u64, BindGroup>
```

Recreated only when:

* Texture is created.
* Device lost event occurs.

Not per-frame.
Not per-surface.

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

* Resolve `texture_id` → `TextureView`.
* Create bind group if absent.
* Register resource usage in arena.
* Validate texture existence.
* Bind rounded clip UBO for image batches using the same
  dynamic offset model as Rect pipeline.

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

On `SurfaceError::Lost`:

* Surface BG invalidated (existing behavior).
* Image bind group cache cleared.
* Image textures preserved (wgpu device still valid).

No full renderer reset.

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

**INV-IMG-003 — Lifetime Safety**

Texture destruction epoch exceeds swapchain horizon.

**INV-IMG-004 — Deterministic Merge**

Two Image primitives merge iff DrawBatchKey identical.

**INV-IMG-005 — No Implicit Scaling**

ImageNode never derives intrinsic size.
No DPI scaling occurs in renderer.

**INV-IMG-006 — No Atlas**

Image textures are not repacked or moved after creation.

**INV-IMG-007 — Dedicated Geometry Streams**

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
