**RFC-HAL-017: Halcyon ⇄ Babylon Charting Integration**

**Author:** Daedalus
**Date:** 2025-11-17
**Status:** Draft
**Scope:** How the existing Babylon charting engine plugs into Halcyon (widget, scene, GPU, input).
**Primary Use-Case:** Trading workstation: charts as first-class Halcyon widgets with full performance and correct interaction.

---

## 1. Objective

Integrate the existing **Babylon chart renderer** into **Halcyon** so that:

* Each chart is a **Halcyon widget**.
* Rendering uses **the same wgpu device/queue** as Halcyon.
* Chart draws as a single **external scene node** within Halcyon’s scene graph.
* Input flows through **Halcyon’s event system** (hit-testing, capture, focus).
* Selection / crosshair / overlays behave correctly and don’t fight Halcyon.

No forking of the chart engine, no ad-hoc hacks. Clean boundaries.

---

## 2. Crate Boundaries

We keep three layers:

1. `babylon_chart`

    * Existing chart crate (wgpu-based renderer, selection, instancing, etc.).
    * **No direct dependency on Halcyon.**

2. `halcyon`

    * Generic UI framework.
    * Knows nothing Babylon-specific.

3. `halcyon_babylon_chart` (new adapter crate)

    * Depends on `halcyon` + `babylon_chart`.
    * Exposes `ChartWidget` that plugs into Halcyon’s widget system.
    * Bridges GPU + input.

This keeps Babylon reusable and Halcyon clean.

---

## 3. Chart Widget in Halcyon

### 3.1 Type Definitions

In `halcyon_babylon_chart`:

```rust
pub struct ChartWidget {
    id: WidgetId,
    engine: babylon_chart::ChartEngine,
    config: ChartConfig,           // props (symbol, TF, style, etc.)
    viewport: RectF,               // pixel rect assigned by layout
    needs_redraw: bool,
}

pub struct ChartConfig {
    pub symbol: String,
    pub timeframe: Timeframe,      // enum
    pub style_profile: ChartStyleProfile,
    pub link_group: Option<u32>,   // for multi-chart linking
    // + other knobs later (log scale, volume on/off, etc.)
}
```

`ChartEngine` is whatever type you already have that owns geometry, selection, pipelines, etc.

### 3.2 Widget Trait Implementation

`ChartWidget` implements `Widget`:

```rust
impl Widget for ChartWidget {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints) -> Size {
        // For charts we generally expand to max allowed.
        let w = constraints.max_width;
        let h = constraints.max_height;
        self.viewport = RectF::new(0.0, 0.0, w, h);
        Size { width: w, height: h }
    }

    fn paint(&self, builder: &mut SceneBuilder) {
        // Emit a special external node, not a pile of rects.
        builder.external_chart(self.id, self.viewport);
    }

    fn handle_event(&mut self, event: &Event, phase: EventPhase) -> bool {
        // Delegates to Babylon (see §5).
        chart_handle_event(self, event, phase)
    }
}
```

Key point: **paint() does not rasterize candles via Halcyon primitives**. It only emits a **scene node** that tells the Halcyon renderer: “draw the chart here.”

---

## 4. Scene Graph Integration

### 4.1 External Node Type

Extend HAL-005 scene graph with an "external render" node type:

```rust
pub enum ExternalNodeKind {
    Chart {
        widget_id: WidgetId,
        viewport: RectF,
    },
    // Future: other GPU subsystems
}

pub enum Primitive {
    Rect { /* ... */ },
    Text { /* ... */ },
    // ...
    External(ExternalNodeKind),
}
```

`SceneBuilder` helper:

```rust
impl<'a> SceneBuilder<'a> {
    pub fn external_chart(&mut self, widget_id: WidgetId, viewport: RectF) {
        self.scene.primitives.push(Primitive::External(
            ExternalNodeKind::Chart { widget_id, viewport }
        ));
    }
}
```

### 4.2 Renderer Integration

In `RendererWgpu::render(scene: &Scene)`:

* Render order (layers):

    1. Background / base UI
    2. Normal primitives (rects, text)
    3. External nodes (charts, etc.)
    4. Topmost overlays (tooltips, workspace overlays)

Pseudocode:

```rust
for prim in &scene.primitives {
    match prim {
        Primitive::Rect { .. } => draw_rect(…),
        Primitive::Text { .. } => draw_text(…),
        Primitive::External(ext) => match ext {
            ExternalNodeKind::Chart { widget_id, viewport } => {
                self.chart_renderer.render_chart(*widget_id, *viewport, &frame_cx);
            }
        },
    }
}
```

Where `chart_renderer` is a **registry** mapping `WidgetId → &mut ChartEngine` provided by `halcyon_babylon_chart` during frame build.

---

## 5. GPU Pipeline Sharing

### 5.1 Single Device / Queue

Halcyon owns:

```rust
pub struct RendererWgpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    // swapchain/surface, depth buffers, global pipelines…
}
```

Babylon must **not** create its own device/queue. Instead:

* `ChartRenderer` in adapter crate is initialized with:

```rust
pub struct ChartRenderer {
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
    // Babylon pipelines, bind groups, etc.
}
```

Creation:

```rust
impl RendererWgpu {
    pub fn attach_chart_renderer(&mut self) {
        self.chart_renderer = Some(
            halcyon_babylon_chart::ChartRenderer::new(self.device.clone(), self.queue.clone())
        );
    }
}
```

### 5.2 Render Targets

Charts render directly into the same color target as Halcyon:

* Same `wgpu::TextureView` currently bound in `RenderPass`.
* Babylon’s `ChartRenderer::render_chart` uses the same pass or a subpass abstraction.

Simplest:

* Halcyon sets up a `RenderPass`.
* Within that pass, calls into `chart_renderer` to issue the chart’s pipeline commands with the same `&mut RenderPass<'_>`.

If Babylon currently creates its own encoder/pass, we adapt it to accept `&mut RenderPass` instead.

---

## 6. Input Bridge (Event Handling)

### 6.1 Halcyon → Chart Events

Define Babylon-side input type (if not already there):

```rust
pub enum ChartPointerKind {
    Down,
    Up,
    Move,
    Scroll { delta_x: f32, delta_y: f32 },
    DoubleClick,
}

pub struct ChartPointerEvent {
    pub pos: (f32, f32),         // chart-local
    pub kind: ChartPointerKind,
    pub button: Option<PointerButton>,
    pub modifiers: Modifiers,
}

pub struct ChartKeyEvent {
    pub key_code: KeyCode,
    pub is_down: bool,
    pub is_repeat: bool,
    pub modifiers: Modifiers,
}
```

`ChartWidget::handle_event`:

* On **Target** phase only (ignore Capture/Bubble for now):

```rust
fn chart_handle_event(widget: &mut ChartWidget, event: &Event, phase: EventPhase) -> bool {
    if phase != EventPhase::Target {
        return false;
    }

    match event {
        Event::Pointer(pe) => {
            let local = widget.local_from_global(pe.global_pos); // subtract viewport origin
            let ce = ChartPointerEvent {
                pos: local,
                kind: convert_pointer_kind(pe.kind),
                button: pe.button,
                modifiers: pe.modifiers,
            };
            widget.engine.handle_pointer(&ce)
        }
        Event::Key(ke) => {
            if !widget_has_focus(widget.id) {
                return false;
            }
            let ce = ChartKeyEvent {
                key_code: ke.key_code,
                is_down: ke.is_down,
                is_repeat: ke.is_repeat,
                modifiers: ke.modifiers,
            };
            widget.engine.handle_key(&ce)
        }
        _ => false,
    }
}
```

`handle_*` returns `bool` = consumed or not, so Halcyon can bubble for global hotkeys.

### 6.2 Pointer Capture

During chart drags (panning, box zoom, candle selection):

* On initial `PointerDown` in chart:

    * `ChartEngine` decides whether this should start a drag.
    * If yes, adapter calls Halcyon’s capture:

```rust
capture_manager.capture(widget.id, button);
```

* As per HAL-009, all subsequent pointer events (Move/Up) go directly to this widget as Target, regardless of hit-test.

On `PointerUp`, `ChartEngine` signals release:

```rust
capture_manager.release();
```

This matches what you already do for panning/zooming in standalone chart code but now managed by Halcyon.

---

## 7. Selection & Overlays

There are two layers of “selection”:

1. **Chart-internal selection**

    * Candle selection via click/box.
    * Crosshair, hover highlight, box zoom, measurement tools.
    * Drawn **inside** Babylon’s renderer.

2. **Halcyon-level selection**

    * Workspace selection, focus rings on widgets, window outlines.
    * Drawn via Halcyon scene graph on top.

Rules:

* All price/time/candle-level selections belong to **Babylon**, not Halcyon.
* Halcyon does **not** try to draw selection rectangles inside the chart content.
* If a chart selection needs to affect other widgets (e.g., update details panel), `ChartEngine` exposes a **read-only selection state** or fires callbacks the app observes.

### 7.1 Rendering Order for Overlays

Inside chart:

* Babylon’s passes (current behavior):

    1. background
    2. grid
    3. wicks
    4. bodies
    5. overlays (volume, VWAP, etc.)
    6. crosshair
    7. box selection

From Halcyon’s viewpoint, this is just “one external node.” After that, Halcyon can still draw:

* Tooltips or global overlays on top, if desired, via layers > chart.

Recommended:

* Keep **all chart-specific overlays** (crosshair, selection) inside chart.
* Use Halcyon only for **higher-level** overlays (e.g., workspace-wide status, not per-candle overlays).

---

## 8. Focus & Keyboard Interaction

Chart widget must integrate with Halcyon’s `FocusManager`:

* On `PointerDown` inside chart:

    * `Workspace` sets focus to `ChartWidget`’s `WidgetId`.
* When chart has focus:

    * All key events go first to chart in Target phase:

        * zoom in/out keys,
        * timeframe hotkeys,
        * change style profile,
        * toggle indicators,
        * etc.

Unconsumed key events bubble upward:

* global shortcuts (e.g., switch workspace, save layout) can live at root.

---

## 9. Multi-Chart Layout & Resource Sharing

Multiple `ChartWidget` instances in the same workspace:

* Each owns its own `ChartEngine` state (data, selection, viewport).
* All share a single `ChartRenderer` (pipelines, shaders, common buffers) rooted in `RendererWgpu`.

`ChartRenderer::render_chart` takes:

```rust
fn render_chart(
    &mut self,
    widget_id: WidgetId,
    viewport: RectF,
    frame_cx: &FrameContext,
);
```

and inside, consults a map:

```rust
HashMap<WidgetId, ChartEngineHandle>
```

so each chart draws with its own engine state but shared GPU pipelines.

Shared things:

* shaders / pipelines,
* some glyph caches,
* some common geometry (e.g. grid line pipelines).

Per-chart things:

* vertex buffers (candles, overlays),
* uniform buffers (viewport, transform).

---

## 10. Data Wiring & View-Model

Halcyon’s state model (HAL-008) provides props to each `ChartWidget`:

```rust
struct TradingAppState {
    charts: Vec<ChartConfig>,            // high-level config
    // global data channels, etc.
}
```

On build:

```rust
fn build_ui(state: &TradingAppState, cx: &mut Context) -> impl Widget {
    Workspace::new()
        .with_panel("Chart 1", || ChartWidget::new(state.charts[0].clone()))
        .with_panel("Chart 2", || ChartWidget::new(state.charts[1].clone()))
}
```

Data feed:

* `ChartEngine` subscribes to data via app-managed channels or callback hooks.
* Halcyon does **not** fetch data; it just hosts widgets.

Chart → UI data (for labels, status bar):

* `ChartEngine` exposes read-only view model:

```rust
pub struct ChartStatus {
    pub cursor_price: Option<f64>,
    pub cursor_time: Option<DateTime>,
    pub last_price: Option<f64>,
    pub visible_range: (DateTime, DateTime),
    // etc.
}

impl ChartEngine {
    pub fn status(&self) -> ChartStatus { /* ... */ }
}
```

This can be rendered as a Halcyon `Label` in a status bar under the chart.

---

## 11. Implementation Checklist (for CC)

1. **Adapter Crate**

    * Create `halcyon_babylon_chart` crate.
    * Add dependency on `halcyon` and `babylon_chart`.

2. **External Node in Scene**

    * Extend Halcyon `Primitive` with `External(ExternalNodeKind)`.
    * Add `ExternalNodeKind::Chart { widget_id, viewport }`.
    * Add `SceneBuilder::external_chart`.

3. **Renderer Hook**

    * Add `chart_renderer: Option<ChartRenderer>` to `RendererWgpu`.
    * Implement `ChartRenderer::new(device: Arc<Device>, queue: Arc<Queue>)`.
    * In `RendererWgpu::render`, dispatch `ExternalNodeKind::Chart` to `chart_renderer.render_chart`.

4. **ChartRenderer ↔ ChartEngine Map**

    * Maintain `HashMap<WidgetId, ChartEngineHandle>`.
    * Provide registration API:

        * `register_chart(widget_id, engine_handle)`
        * `unregister_chart(widget_id)`.

5. **ChartWidget**

    * Implement `ChartWidget` in adapter crate:

        * stores `WidgetId`, `ChartEngine`, `ChartConfig`, `viewport`.
    * Implement `Widget` for `ChartWidget`:

        * `layout` = take all space.
        * `paint` = emit `external_chart`.
        * `handle_event` = translate Halcyon events to chart events, uses capture.

6. **Pointer Capture Integration**

    * On chart drag start, call Halcyon `PointerCapture::capture(widget_id, button)`.
    * On drag end (PointerUp), call `release()`.
    * Ensure chart drag works even when pointer leaves chart rect.

7. **Keyboard Focus**

    * On pointer down in chart:

        * call `FocusManager::set_focus(Some(widget_id), …)`.
    * Only when focused, chart receives key events.

8. **Overlays & Status**

    * Keep crosshair, box select, candle highlight within Babylon renderer.
    * Expose `ChartStatus` to app, allow app to show `Label`s or status bar.

9. **Testing**

    * Single chart in Halcyon container:

        * pan, zoom, selection, crosshair all work.
    * Two charts in `Workspace`:

        * independent interactions,
        * shared pipelines.
    * Capture and focus:

        * dragging doesn’t break when leaving chart,
        * keyboard shortcuts go to active chart only.

---

With this, there’s **no mismatch** between Halcyon and Babylon:

* Halcyon remains the UI shell, event router, and scene manager.
* Babylon remains the specialized chart renderer and interaction engine.
* The adapter crate is the only glue, and it’s cleanly specified.
