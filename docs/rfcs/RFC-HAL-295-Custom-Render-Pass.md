# RFC-HAL-295: **Custom Render Pass Extension Point**

### *GPU-Native Widget Rendering Within the Halcyon Render Graph*

**Author:** Daedalus
**Status:** Draft
**Depends on:**

* RFC-HAL-002 (Constitution & Architectural Invariants)
* RFC-HAL-001 (Core Architecture)
* RFC-HAL-084 (RenderGraph v2 — GPU Pass Orchestration)

---

# 1. Purpose

This RFC defines the mechanism by which a widget can render content using
its own GPU pipelines (custom WGSL shaders, custom vertex formats, instanced
rendering) within Halcyon's render graph, composited correctly with the rest
of the UI.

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

The gap: Halcyon has no mechanism for a widget to inject custom GPU work
into the render graph.

---

# 3. Design Principles

**P1: Halcyon owns the frame.** Custom rendering runs WITHIN Halcyon's
render pass. The custom renderer does not create its own render pass,
does not acquire its own surface texture, does not submit its own command
buffers. Halcyon orchestrates everything.

**P2: Custom rendering is compositable.** Custom content is clipped to
the widget's layout rect (scissor). Z-ordering relative to other widgets
is handled by Halcyon's existing scene graph ordering. Custom content
renders at the widget's z-layer.

**P3: Custom renderers are long-lived.** Pipeline creation is expensive
(shader compilation, pipeline layout). Custom renderers are created once
(at widget initialization) and reused across frames. Per-frame work is
limited to geometry building and buffer uploads.

**P4: Phase separation is maintained.** Custom renderers follow the same
Build/Compile/Execute phase model as Halcyon's internal passes. No GPU
work happens during widget paint(). Paint only records intent.

**P5: No PaintSink contamination.** PaintSink remains the high-level UI
drawing API. Custom render passes are a separate extension point, not a
PaintSink method. Widgets choose one or the other (or both for different
regions of their rect).

---

# 4. Architecture

## 4.1 Lifecycle

```text
Widget::new()
    ↓
App registers widget → CustomRenderPass::init(device, queue, format)
    ↓                   (creates pipelines, bind group layouts,
    ↓                    persistent buffers)
    ↓
[per frame]
    ↓
Widget::paint()
    ↓
cx.submit_custom_render(id, payload)
    ↓                   (records CustomRenderNode in scene graph
    ↓                    with clip rect + z_index + opaque payload)
    ↓
Batcher::flatten_node()
    ↓
    ↓  → collects CustomRenderNode, stores in DrawPlan
    ↓
CustomRenderPass::prepare(device, queue, viewport, payload)
    ↓                   (builds geometry, uploads buffers,
    ↓                    updates uniforms — all GPU-side prep)
    ↓
[inside Halcyon's main render pass]
    ↓
CustomRenderPass::render(render_pass, viewport)
    ↓                   (sets pipeline, sets vertex/instance buffers,
    ↓                    sets scissor, draws)
    ↓
[Halcyon's main pass continues with remaining batches]
```

## 4.2 Custom Render Pass Trait

```rust
/// A custom GPU rendering pass owned by a widget.
///
/// Implementations create their own pipelines, shaders, and buffers.
/// Halcyon calls these methods at the correct phase boundaries.
///
/// # Lifecycle
///
/// 1. `init` — called once when the widget is mounted. Creates pipelines
///    and persistent GPU resources. Expensive, happens once.
///
/// 2. `prepare` — called each frame before the render pass begins.
///    Receives the widget's viewport rect and the opaque payload from
///    paint(). Builds geometry, uploads buffers, updates uniforms.
///    Has Device + Queue access for buffer writes.
///
/// 3. `render` — called inside Halcyon's main render pass.
///    Receives an active RenderPass with scissor already set to the
///    widget's rect. Sets its own pipeline and draws.
///
/// 4. `destroy` — called when the widget is unmounted. Drops GPU
///    resources. Optional (Drop handles most cases).
pub trait CustomRenderPass: Send + Sync {
    /// One-time initialization. Create pipelines, bind group layouts,
    /// and persistent buffers.
    ///
    /// # Arguments
    /// * `device` — wgpu Device for resource creation
    /// * `queue` — wgpu Queue (for initial buffer uploads if needed)
    /// * `format` — the surface texture format (needed for pipeline creation)
    fn init(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    );

    /// Per-frame preparation. Build geometry, upload buffers, update
    /// uniforms.
    ///
    /// Called BEFORE the render pass begins. This is the only place
    /// where Device/Queue are available for buffer writes.
    ///
    /// # Arguments
    /// * `device` — for buffer creation (capacity growth)
    /// * `queue` — for buffer uploads (write_buffer)
    /// * `viewport` — the widget's rect in physical pixels
    /// * `payload` — opaque data from the widget's paint() call
    fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        viewport: PhysicalRect,
        payload: &dyn std::any::Any,
    );

    /// Render into an active render pass.
    ///
    /// Scissor is already set to the widget's rect. The implementation
    /// sets its own pipeline, vertex buffers, and bind groups, then draws.
    ///
    /// # Arguments
    /// * `render_pass` — active wgpu RenderPass (shared with Halcyon's main pass)
    /// * `viewport` — the widget's rect in physical pixels (for uniform uploads)
    fn render<'a>(
        &'a self,
        render_pass: &mut wgpu::RenderPass<'a>,
        viewport: PhysicalRect,
    );
}
```

## 4.3 Scene Graph Integration

New scene node variant:

```rust
enum SceneNode {
    // ... existing variants ...

    /// Custom GPU rendering pass. The widget's own shaders and buffers.
    Custom(CustomRenderNode),
}

struct CustomRenderNode {
    /// Reference to the registered custom renderer.
    renderer_id: CustomRenderPassId,
    /// Widget's layout rect (logical pixels). Converted to physical
    /// for scissor and viewport uniform.
    rect: RectF,
    /// Z-index for ordering relative to other scene nodes.
    z_index: ZIndex,
    /// Opaque payload from widget's paint() — passed to prepare().
    /// Contains frame-specific data (candle instances, view state, etc.).
    payload: Box<dyn std::any::Any + Send + Sync>,
    /// Scene node key for identity tracking.
    key: Option<SceneNodeKey>,
}
```

## 4.4 Registration

Custom renderers are registered on the App or WgpuRenderer, not on the
widget. The widget receives a `CustomRenderPassId` during construction or
mount, and uses it in paint() to reference the renderer.

```rust
/// Opaque ID for a registered custom render pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CustomRenderPassId(u32);

impl WgpuRenderer {
    /// Register a custom render pass. Returns an ID for use in paint().
    ///
    /// Called during widget initialization (on_mount or Screen::build).
    /// The renderer is initialized immediately with Device/Queue.
    pub fn register_custom_render_pass(
        &mut self,
        renderer: Box<dyn CustomRenderPass>,
    ) -> CustomRenderPassId;

    /// Unregister a custom render pass.
    ///
    /// Called during widget teardown. GPU resources are dropped.
    pub fn unregister_custom_render_pass(
        &mut self,
        id: CustomRenderPassId,
    );
}
```

## 4.5 Widget Paint Integration

During paint(), the widget submits a custom render node:

```rust
impl Widget for CandlestickChart {
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Build the payload — frame-specific data for the chart renderer.
        // This is cheap: just references to pre-computed geometry.
        let payload = ChartFramePayload {
            candles: self.visible_candles.clone(),
            overlays: self.overlays.clone(),
            view_state: self.view_state.clone(),
            interaction: self.interaction_snapshot(),
        };

        // Submit custom render node to the scene graph.
        cx.scene.push_custom_render(
            self.render_pass_id,
            rect,
            LAYER_CONTENT,
            Box::new(payload),
            cx.scene_key,
        );

        // Regular PaintSink calls for UI chrome (axis labels, etc.)
        // can coexist with the custom render node.
        self.paint_axis_labels(cx, rect);
    }
}
```

## 4.6 Batcher Integration

The Batcher's `flatten_node` handles `SceneNode::Custom`:

```rust
SceneNode::Custom(custom_node) => {
    // Custom nodes are NOT flattened into batches.
    // They are collected separately and passed through the DrawPlan
    // to the render graph, which invokes them at the correct point
    // in the main render pass.
    self.custom_render_nodes.push(custom_node.clone());
}
```

The DrawPlan carries the collected custom render nodes. During execute,
after the main pass's background and rect batches, and before text,
the custom render passes are invoked in z-index order with scissor set.

## 4.7 Render Pass Sharing

Custom rendering happens INSIDE Halcyon's main render pass. The render
pass is NOT ended and restarted. The custom renderer receives a mutable
reference to the active `wgpu::RenderPass`:

```text
Main Render Pass:
  1. Clear (background prepass)
  2. Rect batches (z-sorted)
  3. Path batches (rounded rects, icons)
  4. ── Custom render passes inserted here (z-sorted) ──
  5. Text batches
  6. End render pass
```

The custom pass sets its own pipeline (replacing Halcyon's rect/path
pipeline temporarily), sets its own vertex/instance buffers, and draws.
After the custom pass returns, Halcyon's main pass executor restores its
own pipeline state and continues with the remaining batches.

**Alternative insertion point:** custom passes could be interleaved with
regular batches by z-index. This is more correct for z-ordering but more
complex. Start with the block insertion (step 4) and evolve to interleaved
if needed.

---

# 5. Physical Rect

```rust
/// Rectangle in physical pixels (post-scale-factor).
///
/// Used for scissor rects, viewport uniforms, and GPU coordinate mapping.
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

# 6. Data Flow for the Chart Use Case

```text
Trading Engine
    ↓ (Arc<Mutex<FrameSnapshot>> or channel)
Chart Widget (owns ViewState, InteractionState)
    ↓
Widget::paint() → ChartFramePayload { candles, view_state, interaction }
    ↓
SceneNode::Custom(payload)
    ↓
Batcher collects → DrawPlan carries custom nodes
    ↓
WgpuRenderer::compile_multi()
    ↓ calls ChartRenderPass::prepare(device, queue, viewport, payload)
    ↓         → GeometryBuilder builds CandleInstance[]
    ↓         → queue.write_buffer(instance_data)
    ↓         → queue.write_buffer(wick_vertices)
    ↓         → queue.write_buffer(uniforms)
    ↓
WgpuRenderer::render_multi()
    ↓ [inside main render pass]
    ↓ calls ChartRenderPass::render(render_pass, viewport)
    ↓         → render_pass.set_pipeline(candle_pipeline)
    ↓         → render_pass.set_vertex_buffer(0, instance_buffer)
    ↓         → render_pass.set_bind_group(0, uniform_bind_group)
    ↓         → render_pass.draw(0..6, 0..instance_count)
    ↓         → render_pass.set_pipeline(overlay_pipeline)
    ↓         → render_pass.set_vertex_buffer(0, wick_buffer)
    ↓         → render_pass.draw(0..wick_count, 0..1)
    ↓
[main pass continues with text batches]
```

---

# 7. Invariants

**INV-295-1: No Surface Acquisition**

Custom render passes MUST NOT acquire surface textures. Halcyon acquires
the surface and provides the render pass. Custom passes render INTO the
existing pass.

**INV-295-2: No Command Buffer Submission**

Custom render passes MUST NOT call `queue.submit()`. They encode into
Halcyon's command encoder. Halcyon submits.

**INV-295-3: Phase Separation**

`init` happens once during widget mount.
`prepare` happens during compile phase (Device/Queue available).
`render` happens during execute phase (RenderPass available).
No phase may perform work belonging to another phase.

**INV-295-4: Scissor Confinement**

Custom render output MUST be confined to the widget's layout rect.
Halcyon sets the scissor before calling `render()`. The custom renderer
MUST NOT change the scissor (it may set its own viewport uniform for
coordinate mapping, but the GPU scissor enforces visual clipping).

**INV-295-5: Pipeline State Restoration**

After a custom render pass returns from `render()`, Halcyon's main pass
executor MUST restore its own pipeline state before continuing with
subsequent batches. The custom pass is free to set any pipeline, bind
groups, or vertex buffers — Halcyon assumes all state is dirty after
the custom pass.

**INV-295-6: No Scene Graph Mutation**

Custom render passes MUST NOT mutate the scene graph, widget tree, or
application state. They are pure GPU command encoders.

**INV-295-7: Payload Ownership**

The payload (`Box<dyn Any>`) is created in paint() and consumed in
prepare(). The custom renderer may downcast it to its expected concrete
type. Type mismatch is a programming error (debug_assert).

**INV-295-8: Send + Sync**

`CustomRenderPass` is `Send + Sync` because prepare/render may be called
from a render thread. All contained GPU resources (`wgpu::Buffer`,
`wgpu::RenderPipeline`, etc.) are `Send + Sync` by default.

---

# 8. What the Chart Renderer Becomes

`babylon-renderer` currently owns its own window, surface, event loop,
and render passes. Under this RFC, it is decomposed into:

| Current (standalone) | Under Halcyon |
|---------------------|---------------|
| `App` struct (owns window, surface, device, queue) | Gone — Halcyon owns all of these |
| `render_frame()` (acquires surface, creates encoder, submits) | Split into `prepare()` + `render()` |
| Pipeline creation (in `resumed()`) | Moved to `CustomRenderPass::init()` |
| Buffer management (ensure_buffer_capacity) | Moved to `prepare()` |
| Geometry building (GeometryBuilder) | Stays — called in `prepare()` |
| Input handling (window_event) | Moves to Widget::handle_event() |
| ViewState / InteractionState | Owned by the chart Widget |
| candle_body.wgsl / overlay.wgsl | Unchanged — compiled in `init()` |
| glyphon text rendering | Replaced by Halcyon's text engine |
| `FrameSnapshot` / `RenderCandle` | Unchanged — data model stays |
| `Transform` | Unchanged — coordinate mapping stays |

The chart widget is a Halcyon `Widget` that implements `layout`, `paint`,
`handle_event`. It owns the data model (`FrameSnapshot`, `ViewState`,
`InteractionState`). During paint, it submits a `CustomRenderNode` with
a `ChartFramePayload`. The `ChartRenderPass` (implementing
`CustomRenderPass`) handles all GPU work.

---

# 9. Registration Mechanism (Widget → Renderer)

The widget needs `CustomRenderPassId` before its first paint. Two options:

**Option A: Screen-level registration.** The Screen's `build()` method
calls `cx.register_custom_render_pass(...)` and passes the ID to the
chart widget constructor.

**Option B: Widget on_mount.** The widget registers its custom renderer
in `on_mount()` via a new `MountContext` that provides renderer access.

Option A is simpler and doesn't require a new context type. The Screen
already has access to the renderer during build. Prefer Option A.

---

# 10. Future Extensions

- **Multiple custom passes per widget** — a chart with volume subplot
  might have two custom passes (price area + volume area), each with
  its own scissor rect.

- **Custom depth/stencil** — not needed for 2D charts. If 3D viewports
  are added, the custom render pass trait could accept depth attachment
  configuration.

- **Async pipeline compilation** — `device.create_render_pipeline_async()`
  for non-blocking shader compilation. The custom renderer could be in
  "loading" state until the pipeline is ready, rendering a placeholder
  via PaintSink in the meantime.

- **Shared resources** — multiple chart widgets could share the same
  pipeline (compiled once) with different instance data. The registration
  mechanism could support shared pipeline handles.

---

# 11. Consistency Matrix (RFC-HAL-002A Required)

| Pillar | Status |
|--------|--------|
| A — Retained-Mode Ownership | Preserved. Custom renderer registered on App, widget holds ID only. |
| B — Phase Separation | Preserved. init/prepare/render follow Build/Compile/Execute. |
| C — ID-based Identity | Preserved. CustomRenderPassId is an integer token. |
| D — Pure Data | Preserved. Payload is pure data, renderer is stateless between frames. |
| E — GPU-First | Strengthened. Widgets can now use full GPU capabilities. |
| F — Sovereignty | Preserved. Halcyon orchestrates all rendering. Custom passes are guests. |

**INV-RG-001 (orchestration only):** The render graph still does
orchestration only. Custom passes are invoked BY the graph, not outside it.

**INV-RG-002 (DrawPlan is sole input):** Custom render nodes are carried
in the DrawPlan alongside regular batches. The render graph sees them as
part of the plan.

**INV-RG-015 (constrained executor access):** Relaxed for custom passes
only. Custom renderers receive Device/Queue during `prepare()` because
they own their own buffers. The internal PassExecutor constraint remains
for Halcyon's own passes. This is a controlled, constitutional extension —
not a violation.

---

# 12. Non-Goals

- Exposing Halcyon's internal pipelines (rect, text, path) to custom passes
- Custom compute shaders (future RFC if needed)
- Multi-pass custom rendering (e.g., shadow map → main pass)
- Custom renderers for standard UI widgets (use PaintSink)
- Plugin/hot-reload system for custom shaders

---

# 13. Acceptance Criteria

1. A chart widget renders 1M candles at 120fps inside a Halcyon window
2. The chart is correctly clipped to its widget rect
3. Other widgets (buttons, labels, text fields) render correctly around
   the chart
4. The chart's candle_body.wgsl shader runs with instanced rendering
5. Crosshair, box selection, and overlays render via overlay.wgsl
6. Axis labels render via Halcyon's text engine (not glyphon)
7. Pan/zoom interaction works through Widget::handle_event
8. No performance regression for windows without custom render passes
