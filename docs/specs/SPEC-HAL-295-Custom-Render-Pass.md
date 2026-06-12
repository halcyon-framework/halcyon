# SPEC-HAL-295: **Custom Render Pass Extension Point**

### *Offscreen Texture Model for GPU-Native Widget Rendering*

**Author:** JC
**Status:** Draft
**Version:** 2 — revised from shared-render-pass to offscreen texture model
**Depends on:**

* SPEC-HAL-002 (Constitution & Architectural Invariants)
* SPEC-HAL-001 (Core Architecture)

---

# 1. Purpose

This SPEC defines the mechanism by which a widget can render content using
its own GPU pipelines (custom WGSL shaders, custom vertex formats, instanced
rendering), composited correctly with the rest of the UI.

The motivating use case is a candlestick chart that renders 1M+ candles via
instanced draw calls with custom fragment shaders for in-shader borders,
selection highlights, and hover effects. This cannot be expressed through
PaintSink (`push_rect`, `push_line`). The widget needs its own
`wgpu::RenderPipeline`, its own instance buffers, and its own shaders.

---

# 2. Problem

PaintSink provides high-level drawing primitives (rect, rounded_rect, text,
path, icon, gradient, shadow). These are sufficient for UI widgets.

A charting widget needs:

| Requirement | PaintSink | Custom Pipeline |
|-------------|-----------|-----------------|
| 1M candles at 120fps | ✗ (1M push_rect = 1M scene nodes) | ✓ (instanced draw, 1 call) |
| In-shader borders/selection | ✗ | ✓ (fragment shader) |
| f64 price → f32 screen transform | ✗ (PaintSink is f32 only) | ✓ (transform on CPU, f32 to GPU) |
| Custom vertex format (112 bytes/instance) | ✗ | ✓ (bytemuck::Pod) |
| Viewport culling before GPU upload | ✗ | ✓ (GeometryBuilder) |
| Multiple pipelines per widget (candle + overlay) | ✗ | ✓ |
| Independent frame rate (120fps chart, idle UI) | ✗ | ✓ (own encoder + submit) |

The gap: Halcyon has no mechanism for a widget to perform custom GPU
rendering and display the result.

---

# 3. Design Principles

**P1: Offscreen texture isolation.** Custom rendering happens on the
widget's own offscreen texture. The widget creates its own command encoder,
runs its own render passes, and submits independently via `Arc<Queue>`.
Halcyon's render graph, scene graph, batcher, and main render pass are
completely unaware of the custom GPU work. Halcyon sees an image quad.

**P2: Custom rendering is compositable.** The offscreen texture is
displayed as a standard `ImageNode` in Halcyon's scene graph, clipped
and z-ordered like any other image. Halcyon widgets (labels, buttons,
annotations) render above the image quad through normal scene graph
compositing.

**P3: Custom renderers are long-lived.** Pipeline creation is expensive
(shader compilation, pipeline layout). Pipelines and persistent GPU
buffers are created once at initialization and reused across frames.
Per-frame work is limited to geometry building and buffer uploads.

**P4: Independent frame rate.** The widget can render to its offscreen
texture at any rate — 120fps continuous even while the UI is idle.
Halcyon displays whatever texture is current. The two frame loops are
decoupled.

**P5: No PaintSink contamination.** PaintSink remains the high-level UI
drawing API. Custom rendering is a separate mechanism. Widgets use
PaintSink for UI chrome (axis labels, gridlines) and the offscreen
texture for domain content (candles, wicks, overlays).

**P6: No render graph changes.** Halcyon's render graph
(`RenderGraphBuilder`, `PassExecutor`, `DrawPlan`) is not modified.
No new `SceneNode` variants. No batcher changes. No INV-RG-015
relaxation. The custom widget's GPU work is external to the render graph.

---

# 4. Architecture

## 4.1 What Already Exists

Halcyon already has everything needed for the display side:

| Component | Status | Location |
|-----------|--------|----------|
| `device: Arc<wgpu::Device>` | Exists | `WgpuRenderer`, line 475 |
| `queue: Arc<wgpu::Queue>` | Exists | `WgpuRenderer`, line 476 |
| `surface_format: wgpu::TextureFormat` | Exists | `WgpuRenderer`, line 478 |
| `register_image_texture(id, texture)` | Exists | `WgpuRenderer`, line 3473 |
| `unregister_image(id)` | Exists | `WgpuRenderer`, line 3501 |
| `ImageNode` in scene graph | Exists | `SceneNode::Image`, scene/mod.rs:700 |
| `push_image()` on SceneBuilder | Exists | SceneBuilder, scene/mod.rs:1658 |
| Image pipeline (texture-sampled quads) | Exists | `WgpuRenderer::image_pipeline` |

What's **missing**:

| Component | Needed | Why |
|-----------|--------|-----|
| `device()` accessor on WgpuRenderer | Yes | Widget needs `Arc<Device>` for pipeline/buffer creation |
| `queue()` accessor on WgpuRenderer | Yes | Widget needs `Arc<Queue>` for buffer uploads + submit |
| `surface_format()` accessor on WgpuRenderer | Yes | Widget needs format for pipeline creation |
| `push_image()` on PaintSink trait | Yes | Widget paints through PaintSink, not SceneBuilder directly |
| `register_image_texture()` via widget context | Yes | Widget needs to register textures during init/mount |

## 4.2 Lifecycle

```text
Widget construction (Screen::build or on_mount)
    ↓
Widget receives Arc<Device>, Arc<Queue>, TextureFormat
    ↓ (via GpuContext — see §4.3)
    ↓
Widget creates:
    ↓ - Custom render pipelines (candle_body.wgsl, overlay.wgsl)
    ↓ - Bind group layouts
    ↓ - Persistent GPU buffers (instance, vertex, uniform)
    ↓ - Two offscreen textures (front + back, double-buffered)
    ↓
Widget registers front texture via register_image_texture(id, texture)
    ↓
[per frame — widget's own timing, independent of Halcyon]
    ↓
Widget::prepare()
    ↓ GeometryBuilder builds CandleInstance[]
    ↓ queue.write_buffer(instance_data)
    ↓ queue.write_buffer(wick_vertices)
    ↓ queue.write_buffer(uniforms)
    ↓
Widget creates own CommandEncoder
    ↓ begin_render_pass (on back offscreen texture)
    ↓ set_pipeline(candle_pipeline)
    ↓ draw(0..6, 0..instance_count)
    ↓ set_pipeline(overlay_pipeline)
    ↓ draw(0..wick_count, 0..1)
    ↓ end_render_pass
    ↓
queue.submit(encoder.finish())
    ↓
Swap front/back textures
    ↓ Re-register front texture if swapped
    ↓
[Halcyon's frame — independent timing]
    ↓
Widget::paint()
    ↓ cx.scene.push_image(rect, texture_id, uv_rect, tint, z_index, key)
    ↓ cx.scene.push_text_with_backgrounds(...)  // axis labels
    ↓
Halcyon composites image quad with other widgets normally
```

## 4.3 GPU Resource Access

Widgets need GPU resources to create pipelines and buffers. A new
accessor type provides these:

```rust
/// GPU resource handles for widgets that perform custom rendering.
///
/// Obtained during widget initialization. Contains Arc-cloned handles
/// to the shared Device and Queue, plus the surface format.
///
/// This is NOT a context type — it's a plain data struct that the
/// widget stores and uses throughout its lifetime.
pub struct GpuResources {
    pub device: Arc<wgpu::Device>,
    pub queue: Arc<wgpu::Queue>,
    pub format: wgpu::TextureFormat,
}
```

WgpuRenderer exposes these via new accessors:

```rust
impl WgpuRenderer {
    /// Get a clone of the shared Device handle.
    pub fn device(&self) -> Arc<wgpu::Device> {
        self.device.clone()
    }

    /// Get a clone of the shared Queue handle.
    pub fn queue(&self) -> Arc<wgpu::Queue> {
        self.queue.clone()
    }

    /// Get the surface texture format.
    pub fn surface_format(&self) -> wgpu::TextureFormat {
        self.surface_format
    }

    /// Convenience: get all GPU resources needed for custom rendering.
    pub fn gpu_resources(&self) -> GpuResources {
        GpuResources {
            device: self.device.clone(),
            queue: self.queue.clone(),
            format: self.surface_format,
        }
    }
}
```

**INV-295-RES1:** `GpuResources` contains only Arc-cloned handles.
Multiple widgets can hold their own `GpuResources` simultaneously.
No exclusive access, no borrowing conflicts.

## 4.4 Offscreen Texture Creation

The widget creates its own offscreen textures with both
`RENDER_ATTACHMENT` (so the widget can render to it) and
`TEXTURE_BINDING` (so Halcyon can sample from it):

```rust
fn create_offscreen_texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Plot Offscreen Texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
             | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}
```

**INV-295-TEX1:** Offscreen textures use the same format as Halcyon's
surface (`surface_format`). This ensures the image pipeline can sample
them without format conversion.

**INV-295-TEX2:** Offscreen textures include both `RENDER_ATTACHMENT`
and `TEXTURE_BINDING` usage flags. The widget renders TO them; Halcyon
samples FROM them.

## 4.5 Double Buffering

Two textures: front (Halcyon reads) and back (widget writes). On frame
completion, swap and re-register:

```rust
// After widget finishes rendering to back texture:
std::mem::swap(&mut self.front_texture, &mut self.back_texture);
// Re-register the new front texture with Halcyon
renderer.register_image_texture(self.texture_id, self.front_texture);
```

**INV-295-DB1:** Halcyon always samples from the front texture. The
widget always renders to the back texture. Swap is atomic (pointer
swap, no GPU sync needed — the submit() for the back texture has
already been called before the swap).

## 4.6 PaintSink Extension

`push_image` must be added to the `PaintSink` trait so widgets can
display offscreen textures through the standard painting API:

```rust
// Addition to PaintSink trait:
fn push_image(
    &mut self,
    rect: RectF,
    texture_id: u64,
    uv_rect: RectF,
    tint: Color,
    z_index: ZIndex,
    key: Option<SceneNodeKey>,
);
```

The `impl PaintSink for SceneBuilder` implementation forwards to the
existing `SceneBuilder::push_image()` method (line 1658).

## 4.7 Widget Paint

The widget's paint method is simple — push an image quad:

```rust
fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
    // 1. Display the offscreen texture as an image quad
    cx.scene.push_image(
        rect,
        self.texture_id,
        RectF::new(0.0, 0.0, 1.0, 1.0),  // full UV
        Color::from_linear(1.0, 1.0, 1.0, 1.0),  // no tint
        LAYER_CONTENT,
        self.scene_key(),
    );

    // 2. Paint UI chrome via regular PaintSink (axis labels, etc.)
    self.paint_axes(cx, rect);
    self.paint_crosshair_labels(cx, rect);
}
```

## 4.8 Texture Resize

When the widget's layout rect changes, the offscreen textures must be
recreated at the new size:

```rust
fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, ...) -> LayoutResult {
    let size = constraints.max; // or computed size
    let physical_w = (size.width * cx.scale_factor()) as u32;
    let physical_h = (size.height * cx.scale_factor()) as u32;

    if physical_w != self.texture_width || physical_h != self.texture_height {
        // Recreate offscreen textures at new size
        self.front_texture = create_offscreen_texture(&self.gpu.device, physical_w, physical_h, self.gpu.format);
        self.back_texture = create_offscreen_texture(&self.gpu.device, physical_w, physical_h, self.gpu.format);
        self.texture_width = physical_w;
        self.texture_height = physical_h;
        // Re-register front texture
        // (via deferred action or direct renderer access)
    }

    LayoutResult::fit(size)
}
```

**INV-295-RSZ1:** Texture resize happens during layout, not during
paint or rendering. The new textures are immediately usable by the
next render frame.

---

# 5. Physical Rect

```rust
/// Rectangle in physical pixels (post-scale-factor).
///
/// Used for viewport uniforms, GPU coordinate mapping,
/// and offscreen texture sizing.
/// Distinct from RectF (logical pixels) to prevent unit confusion.
#[derive(Debug, Clone, Copy)]
pub struct PhysicalRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}
```

---

# 6. Data Flow

```text
Trading Engine
    ↓ (Arc/ArcSwap<FrameSnapshot>)
Widget (owns render-local cache and GpuResources)
    ↓
Widget::prepare()  [widget's render timing]
    ↓ GeometryBuilder builds CandleInstance[]
    ↓ queue.write_buffer(instance_data)
    ↓ queue.write_buffer(wick_vertices)
    ↓ queue.write_buffer(uniforms)
    ↓
Widget creates own CommandEncoder
    ↓ begin_render_pass (on back offscreen texture)
    ↓ render candle pipeline (instanced)
    ↓ render overlay pipeline (wicks, crosshair)
    ↓ end_render_pass
    ↓
queue.submit(encoder.finish())
    ↓ swap front/back textures
    ↓
Halcyon Frame  [Halcyon's timing]
    ↓ Widget::paint() → push_image(texture_id, rect)
    ↓ Normal scene graph compositing
    ↓ Halcyon's render graph processes ImageNode
    ↓ Image pipeline samples from front texture
    ↓
Screen
```

---

# 7. Invariants

**INV-295-1: Offscreen Isolation**

Custom rendering happens on the widget's own offscreen texture. The
widget's GPU work (command encoder, render passes, pipelines) is
completely external to Halcyon's render graph. Halcyon's main render
pass never sees custom pipelines, instance buffers, or shaders. It
sees an `ImageNode` — a textured quad.

**INV-295-2: Independent Submission**

The widget creates its own `CommandEncoder` and submits its own command
buffer via `Arc<Queue>`. wgpu handles multi-submit safely — Device and
Queue are `Send + Sync`, and `queue.submit()` is thread-safe.

**INV-295-3: Phase Separation**

Pipeline and buffer creation happen during widget initialization (mount).
Geometry building and buffer uploads happen in the widget's prepare phase.
Offscreen rendering happens via the widget's own command encoder.
`paint()` only pushes an image quad — no GPU work in paint.

**INV-295-4: No Render Graph Changes**

Halcyon's render graph (`RenderGraphBuilder`, `PassExecutor`, `DrawPlan`,
`Batcher`) is not modified. No new `SceneNode` variants. No batcher
integration for custom nodes. No INV-RG-015 relaxation. The widget's
GPU work is invisible to the render graph.

**INV-295-5: No Scene Graph Mutation**

The widget's custom rendering does not mutate the scene graph, widget
tree, or application state. Paint pushes an image quad. That's it.

**INV-295-6: Texture Ownership**

The widget owns its offscreen textures. It creates them, renders to them,
and drops them. Halcyon holds a registered reference (`ImageTextureEntry`)
for sampling. When the widget is destroyed, it unregisters the texture.

**INV-295-6A: No Semantic State Ownership**

Custom render widgets may own GPU resources, offscreen textures, pipelines,
buffers, and rebuildable render caches. They MUST NOT become the authority
for application/domain data. If view or interaction state must be serialized,
shared, inspected externally, or coordinated with other widgets, that state
belongs to the application/session authority and is supplied to the custom
render widget as input.

**INV-295-7: Send + Sync**

`GpuResources` is `Send + Sync` because `Arc<Device>` and `Arc<Queue>`
are `Send + Sync`. The widget can perform GPU work on any thread.

---

# 8. What the Chart Renderer Becomes

`babylon-renderer` currently owns its own window, surface, event loop,
and render passes. Under this SPEC, it is decomposed into:

| Current (standalone) | Under Halcyon |
|---------------------|---------------|
| `App` struct (owns window, surface, device, queue) | Gone — widget holds `GpuResources` (Arc clones from Halcyon) |
| `render_frame()` (acquires surface, creates encoder, submits) | Split: geometry in `prepare()`, render to offscreen texture, submit via `Arc<Queue>` |
| Pipeline creation (in `resumed()`) | Moved to widget init (receives `GpuResources`) |
| Buffer management (ensure_buffer_capacity) | Stays — in widget's prepare phase |
| Geometry building (GeometryBuilder) | Stays — called in prepare |
| Input handling (window_event) | Moves to widget event handling that emits application/session intents |
| ViewState / InteractionState | External if semantic; widget may keep only transient render-local mechanics |
| candle_body.wgsl / overlay.wgsl | Unchanged — compiled at widget init |
| glyphon text rendering | Replaced by Halcyon's text engine (PaintSink) |
| `FrameSnapshot` / `RenderCandle` | Unchanged — data model stays |
| `Transform` | Unchanged — coordinate mapping stays |

---

# 9. What Halcyon Needs (Implementation Checklist)

Small, safe additions to Halcyon's existing codebase:

1. **`WgpuRenderer::device()`** — returns `Arc<wgpu::Device>`.
   One-line accessor.

2. **`WgpuRenderer::queue()`** — returns `Arc<wgpu::Queue>`.
   One-line accessor.

3. **`WgpuRenderer::surface_format()`** — returns `wgpu::TextureFormat`.
   One-line accessor.

4. **`WgpuRenderer::gpu_resources()`** — convenience, returns
   `GpuResources` struct. Three-line method.

5. **`push_image()` on PaintSink trait** — new trait method. Forwards
   to `SceneBuilder::push_image()` which already exists (line 1658).
   Same pattern as every other PaintSink method.

6. **`GpuResources` struct** — pure data, three fields, derives Clone.

No render graph changes. No scene graph changes. No batcher changes.
No new SceneNode variants. No PassExecutor modifications.

---

# 10. Future Extensions

- **Render thread** — the widget can spawn a dedicated thread that
  loops at 120fps, builds geometry, renders to the back texture, swaps,
  and re-registers. The Halcyon UI thread just displays whatever front
  texture is current. This is possible because `Arc<Device>` and
  `Arc<Queue>` are thread-safe.

- **Shared pipelines** — multiple chart widgets could share compiled
  pipelines (same shaders) with different instance data. Pipeline
  handles are just `Arc<RenderPipeline>`.

- **Async pipeline compilation** — `device.create_render_pipeline_async()`
  for non-blocking shader compilation. The widget renders a placeholder
  via PaintSink until the pipeline is ready.

- **Compute shaders** — if a widget needs GPU compute (e.g., indicator
  calculation on GPU), the same `GpuResources` pattern works. Create
  compute pipeline, dispatch, read back results. All external to
  Halcyon's render graph.

---

# 11. Consistency Matrix (SPEC-HAL-002A Required)

| Pillar | Status |
|--------|--------|
| A — Retained-Mode Ownership | Preserved. Widget owns textures, pipelines, buffers, and render-local cache. Application/session owns semantic data. Halcyon owns widget lifecycle. |
| B — Phase Separation | Preserved. Widget's GPU work is external to Halcyon's phases. Paint only pushes an image quad. |
| C — ID-based Identity | Preserved. Texture referenced by u64 ID. No cross-widget references. |
| D — Pure Data | Preserved. GpuResources is pure data (Arc handles). |
| E — GPU-First | Strengthened. Widgets can use full GPU capabilities via offscreen textures. |
| F — Sovereignty | Preserved. Halcyon controls display. Widget controls its own rendering. Clean boundary. |

**INV-RG-001 (orchestration only):** Unchanged. The render graph still
does orchestration only. The widget's GPU work is external.

**INV-RG-002 (DrawPlan is sole input):** Unchanged. The DrawPlan
contains an `ImageNode` for the offscreen texture, same as any other
image.

**INV-RG-015 (constrained executor access):** Unchanged. No relaxation
needed. The widget has its own `Arc<Device>` and `Arc<Queue>` — it does
not receive them through `PassContext` or any render graph mechanism.

---

# 12. Non-Goals

- Modifying Halcyon's render graph, batcher, or scene graph
- Adding new SceneNode variants for custom rendering
- Exposing Halcyon's internal pipelines (rect, text, path) to widgets
- Plugin/hot-reload system for custom shaders
- Custom renderers for standard UI widgets (use PaintSink)
- Shared render pass (widget rendering inside Halcyon's main pass)

---

# 13. Acceptance Criteria

1. `WgpuRenderer` exposes `device()`, `queue()`, `surface_format()` accessors
2. `PaintSink` trait has `push_image()` method
3. A widget can create offscreen textures with RENDER_ATTACHMENT + TEXTURE_BINDING
4. A widget can create its own render pipelines from custom WGSL shaders
5. A widget can render to its offscreen texture via its own CommandEncoder
6. A widget can submit GPU work via `Arc<Queue>` independently of Halcyon's frame
7. The offscreen texture displays correctly as an image quad in the widget's rect
8. Other widgets (buttons, labels, text fields) render correctly around the image quad
9. Axis labels rendered via PaintSink composite above the image quad
10. No performance regression for windows without offscreen-rendering widgets
11. Texture resize on layout change works without artifacts
