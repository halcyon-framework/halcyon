# RFC-HAL-296: **Plot — Coordinate-Authority Rendering System**

### *GPU-Native Data Visualization With Shared Axis Synchronization*

**Author:** Daedalus
**Status:** Draft
**Depends on:**

* RFC-HAL-002 (Constitution & Architectural Invariants)
* RFC-HAL-001 (Core Architecture)
* RFC-HAL-295 (Custom Render Pass Extension Point)

---

# 1. Purpose

This RFC defines the Plot system — Halcyon's first-class module for
rendering data in coordinate space. Plot is why Halcyon exists.

A Plot is a coordinate-authority rendering surface. It owns a 2D
coordinate system (X × Y), renders data series through its own GPU
pipeline via an offscreen texture, supports pan/zoom/interaction in
its coordinate space, and can share axes with other Plots for
synchronized views.

A candlestick chart is a Plot where X = time, Y = price, and the series
type is `CandleSeries`. An equity curve is a Plot where X = time,
Y = PnL, and the series type is `LineSeries`. A depth heatmap is a Plot
where X = time, Y = price, Z = liquidity mapped to color. An order book
is a Plot where X = quantity, Y = price, and the series type is
`DepthBarSeries`.

---

# 2. Module Location

```
halcyon/
  src/
    plot/                ← peer to core/, widgets/, renderer/
      mod.rs             ← Plot widget, module root
      axis.rs            ← Axis types and configuration
      axis_authority.rs  ← shared axis synchronization (any axis)
      probe.rs           ← shared coordinate cursor (cross-widget)
      view_state.rs      ← viewport state (coordinate ranges)
      transform.rs       ← world ↔ screen mapping
      render_pass.rs     ← CustomRenderPass impl (GPU pipeline owner)
      interaction.rs     ← pan, zoom, crosshair, selection
      hit_test.rs        ← coordinate-space object identity
      series/            ← pluggable data visualizations
        mod.rs
        candle.rs        ← CandleSeries (instanced OHLC rendering)
        line.rs          ← LineSeries (moving averages, indicators)
        bar.rs           ← BarSeries (volume, histograms)
        rect.rs          ← RectSeries (regions, zones, session backgrounds)
        heatmap.rs       ← HeatmapSeries (depth heatmap, liquidity)
        depth_bar.rs     ← DepthBarSeries (order book horizontal bars)
      geometry/          ← GPU vertex/instance builders
        mod.rs
        candle_geometry.rs
        line_geometry.rs
        bar_geometry.rs
        rect_geometry.rs
        heatmap_geometry.rs
        depth_bar_geometry.rs
      snapshot.rs         ← FrameSnapshot, RenderCandle
      annotation.rs       ← world-anchored interactive elements
      shaders/
        candle_body.wgsl
        overlay.wgsl
```

Plot is NOT inside `widgets/`. It is a domain module — a peer to `core`,
`renderer`, `widgets`. The `Plot` struct implements `Widget`, but the
module contains far more than a single widget.

---

# 3. Core Types

## 3.1 Axis

```rust
/// Axis type configuration. Determines coordinate interpretation,
/// formatting, and interaction behavior.
pub enum AxisKind {
    /// Continuous time axis. Values are i64 microseconds since UNIX epoch.
    /// Pan/zoom operates in time. Labels format as datetime.
    Time,

    /// Linear numeric axis. Values are f64.
    /// Pan/zoom operates linearly. Labels format as numbers.
    Linear,

    /// Logarithmic numeric axis. Values are f64 (stored linear,
    /// displayed logarithmic). Future extension.
    Log,
}

/// Axis configuration for one dimension of a Plot.
pub struct Axis {
    pub kind: AxisKind,
    /// Label formatting callback (value → display string).
    pub formatter: Option<Box<dyn Fn(f64) -> String>>,
    /// Whether axis labels are visible.
    pub show_labels: bool,
    /// Whether gridlines are drawn for this axis.
    pub show_grid: bool,
}
```

## 3.2 ViewState

Carried forward from babylon-renderer. Pure data — the "camera."

```rust
/// Viewport state in world-space coordinates.
/// The single source of truth for what the Plot displays.
pub struct ViewState {
    /// X-axis range (time_min/time_max for time axis, or arbitrary f64).
    pub x_min: f64,
    pub x_max: f64,

    /// Y-axis range (price, volume, indicator value, etc.).
    pub y_min: f64,
    pub y_max: f64,

    /// Auto-follow mode (scroll X to track latest data point).
    pub follow_latest: bool,
}
```

**INV-296-VS1:** ViewState uses f64 for ALL coordinate values. No f32
until after Transform. This preserves precision for molecular-scale
prices (PEPE at 0.00000001) and massive prices (BTC at 100,000).

**INV-296-VS2:** Interaction modifies ViewState only. Transform is
derived from ViewState each frame. Interaction never mutates Transform.

## 3.3 Transform

Bidirectional mapping between world and screen coordinates.

```rust
/// Ephemeral transform computed from ViewState + viewport pixel size.
/// Created fresh each frame. Never mutated directly.
pub struct Transform {
    pub x_min: f64,
    pub x_max: f64,
    pub y_min: f64,
    pub y_max: f64,
    pub width_px: f32,
    pub height_px: f32,
}

impl Transform {
    pub fn from_view_state(vs: &ViewState, w: f32, h: f32) -> Self;

    /// World X → screen pixel. f64 math until final f32 cast.
    pub fn x_to_px(&self, x: f64) -> f32;

    /// World Y → screen pixel. Inverted (Y=0 at top). f64 until f32.
    pub fn y_to_px(&self, y: f64) -> f32;

    /// Screen pixel → world X. Returns f64.
    pub fn px_to_x(&self, px: f32) -> f64;

    /// Screen pixel → world Y. Returns f64.
    pub fn px_to_y(&self, py: f32) -> f64;
}
```

**INV-296-TR1:** Transform normalizes relative distances, not absolute
values. `y_to_px` computes `(y - y_min) / (y_max - y_min)` in f64,
then multiplies by height_px, then casts to f32. This prevents collapse
on molecular-scale prices.

**INV-296-TR2:** Transform is ephemeral. Created from ViewState each
frame. Never stored across frames. Never mutated.

## 3.4 AxisAuthority

The axis synchronization primitive. Pure data, shared via Arc. Either
axis (X or Y) can be shared independently. A candlestick chart and an
order book share their Y-axis (price). Multiple charts share their
X-axis (time).

```rust
/// Shared axis state. Multiple Plots reading the same AxisAuthority
/// stay synchronized on that axis — pan one, all pan. Zoom one, all zoom.
///
/// Not limited to time or X. A chart and an order book can share a
/// Y-axis AxisAuthority (price), while each has independent X axes.
pub struct AxisAuthority {
    /// Current axis range.
    min: f64,
    max: f64,

    /// Generation counter. Incremented on every mutation.
    /// Plots compare against their cached generation to detect changes.
    generation: u64,
}

impl AxisAuthority {
    pub fn new(min: f64, max: f64) -> Self;
    pub fn range(&self) -> (f64, f64);
    pub fn generation(&self) -> u64;
    pub fn set_range(&mut self, min: f64, max: f64);
    pub fn pan(&mut self, delta: f64);
    pub fn zoom(&mut self, factor: f64, center: f64);
}
```

Shared via `Arc<Mutex<AxisAuthority>>` (or lock-free if contention
becomes an issue). Plots can live in different containers, different
panels, different tabs, different windows. They synchronize through
the shared authority, not through widget relationships.

**INV-296-AA1:** AxisAuthority is pure data. No widget references.
No callbacks. No event subscriptions. Plots poll the generation counter.

**INV-296-AA2:** A Plot with a shared X-axis AxisAuthority reads
x_min/x_max from the authority. Pan/zoom on the X axis goes through
the authority. The Y axis is either local or shared via a separate
AxisAuthority.

**INV-296-AA3:** A Plot with a shared Y-axis AxisAuthority reads
y_min/y_max from the authority. Pan/zoom on the Y axis goes through
the authority. The X axis is either local or shared via a separate
AxisAuthority.

**INV-296-AA4:** A Plot without any shared AxisAuthority owns its
ViewState entirely — both axes are local.

**INV-296-AA5:** X and Y axis authorities are independent. A Plot
can share X only, Y only, both, or neither.

## 3.5 Probe

The cross-widget coordinate cursor. When a user hovers over one Plot
(or any widget that writes to a Probe), all other Plots and widgets
reading the same Probe can react — rendering highlights, crosshair
projections, or visual feedback at the probed coordinate.

```rust
/// Shared coordinate probe. Any widget can write to it (on hover).
/// Any widget can read it and render accordingly.
///
/// Examples:
/// - Hover order book at price 105.2 → chart shows horizontal line at 105.2
/// - Hover chart at (time T, price P) → order book highlights level nearest P
/// - Position manager highlights an open order → chart shows marker at that price
pub struct Probe {
    /// World X coordinate of the probe. None = no X probe active.
    pub x: Option<f64>,

    /// World Y coordinate of the probe. None = no Y probe active.
    pub y: Option<f64>,

    /// Which widget wrote the probe (so it can skip rendering its own
    /// feedback — the chart already has its own crosshair, it doesn't
    /// need to also render the probe it just wrote).
    pub source: Option<WidgetInternalId>,

    /// Generation counter for change detection.
    pub generation: u64,
}

impl Probe {
    pub fn new() -> Self;
    pub fn set(&mut self, x: Option<f64>, y: Option<f64>, source: WidgetInternalId);
    pub fn clear(&mut self);
    pub fn generation(&self) -> u64;
}
```

Shared via `Arc<Mutex<Probe>>`. Same constitutional pattern as
AxisAuthority — pure data, no widget references, no callbacks.

**INV-296-PB1:** Probe is pure data. No widget references beyond the
source ID (which is used only for self-suppression, not for lookup or
communication).

**INV-296-PB2:** The source widget skips rendering probe feedback for
itself. A chart that wrote the probe at price P already renders its own
crosshair at P — it does not also render the probe highlight.

**INV-296-PB3:** Probe consumers render feedback appropriate to their
domain. A chart renders a horizontal/vertical line. An order book
highlights the nearest price level. A position widget highlights
matching orders. Each consumer decides how to visualize the probe.

**INV-296-PB4:** Probe coordinates are in shared world space. If a
chart and order book share a Y-axis AxisAuthority, the Probe's Y value
is in that shared coordinate space — both interpret it identically.

---

# 4. Series Trait

A Series is a pluggable data visualization within a Plot. It knows
how to render its data type in the coordinate space the Plot provides.

```rust
/// A data visualization within a Plot.
///
/// Implementations produce GPU geometry from their data model,
/// using the Plot's Transform for coordinate mapping.
pub trait Series: Send + Sync {
    /// Prepare GPU resources for this frame.
    ///
    /// Called during the compile phase with Device/Queue access.
    /// Build geometry, upload buffers, update uniforms.
    fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        transform: &Transform,
        viewport: PhysicalRect,
    );

    /// Render into the offscreen texture.
    ///
    /// Called inside the Plot's render pass. Set pipeline, draw.
    fn render<'a>(
        &'a self,
        render_pass: &mut wgpu::RenderPass<'a>,
        viewport: PhysicalRect,
    );

    /// Initialize GPU pipelines and persistent resources.
    ///
    /// Called once when the series is added to a Plot.
    fn init(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    );

    /// Z-order within the Plot's render pass.
    /// Lower values render first (behind higher values).
    fn z_order(&self) -> u32;

    /// Hit-test a screen-space point against this series' data.
    /// Returns an opaque hit result for the series to interpret.
    fn hit_test(
        &self,
        x: f32,
        y: f32,
        transform: &Transform,
    ) -> Option<Box<dyn std::any::Any>>;
}
```

**INV-296-S1:** Series are rendered in z_order within a single render
pass. Wicks (z=0) → bodies (z=1) → overlays (z=2) → crosshair (z=10).
A CandleSeries might internally use multiple z-orders for wicks vs bodies.

**INV-296-S2:** Series own their GPU pipelines and buffers. The Plot
does not know about candle instances, wick vertices, or indicator lines.
It calls `prepare()` then `render()`.

## 4.1 Built-In Series

```rust
/// OHLC candlestick rendering. Instanced draw with in-shader borders.
/// Uses candle_body.wgsl + overlay.wgsl from babylon-renderer.
pub struct CandleSeries { ... }

/// Line series (moving averages, indicators, equity curves).
/// GPU line strip rendering.
pub struct LineSeries { ... }

/// Bar series (volume, histograms).
/// Vertical bars anchored to X axis.
pub struct BarSeries { ... }

/// Rectangle series (regions, zones, session backgrounds, supply/demand).
/// Filled or outlined rectangles in world coordinates.
pub struct RectSeries { ... }

/// Heatmap series (depth heatmap, liquidity visualization).
/// X = time, Y = price, Z = intensity mapped to color gradient.
/// Renders as colored rectangles beneath candles (low z-order).
pub struct HeatmapSeries { ... }

/// Depth bar series (order book visualization).
/// Horizontal bars representing bid/ask quantity at each price level.
/// Used in order book Plots where X = quantity, Y = price.
pub struct DepthBarSeries { ... }
```

`CandleSeries` carries forward the entire babylon-renderer GPU pipeline:
`CandleInstance` struct, `GeometryBuilder`, viewport culling, instanced
draw (6 vertices × N instances), `candle_body.wgsl` for in-shader
borders/selection/hover, `overlay.wgsl` for wicks/crosshair/box selection.

`HeatmapSeries` renders as a grid of colored rectangles. Each cell
represents a (time_bucket, price_level) with an intensity value mapped
through a `ColorGradient` (cold → hot). Rendered at low z-order so
candles paint over. Data source: historical order book snapshots bucketed
by time.

`DepthBarSeries` renders horizontal bars for order book visualization.
Bids extend left from a center line, asks extend right (or vice versa).
Color-coded by side. Each bar represents one price level's quantity.
Data source: live order book depth.

---

# 5. Offscreen Texture Rendering

Each Plot renders its series to an **offscreen wgpu texture**, not into
Halcyon's main render pass. Halcyon displays the texture as an image quad.

```
Plot::prepare()
    ↓ for each series: series.prepare(device, queue, transform, viewport)
    ↓
Plot creates own CommandEncoder
    ↓
Plot::render()
    ↓ begin_render_pass (on offscreen texture)
    ↓ for each series (z-sorted): series.render(&mut render_pass, viewport)
    ↓ end_render_pass
    ↓
queue.submit(encoder.finish())
    ↓
Halcyon's frame
    ↓ Plot::paint() calls cx.scene.push_image(texture_id, rect)
    ↓ Halcyon renders it as a regular image quad
```

**INV-296-OFF1:** The Plot's GPU work is independent of Halcyon's frame
loop. The Plot can render at 120fps while the UI idles. Halcyon displays
the latest texture.

**INV-296-OFF2:** The Plot creates its own `CommandEncoder` and submits
its own command buffer via the shared `Arc<Queue>`. No interference with
Halcyon's rendering.

**INV-296-OFF3:** Double buffering. Two offscreen textures. Plot writes
to back, Halcyon reads from front. Swap on completion. No synchronization
stalls.

**INV-296-OFF4:** The offscreen texture is registered via
`WgpuRenderer::register_image_texture()` (already exists). The widget
paints it via `PaintSink::push_image()` (already exists on
SceneBuilder). No new rendering infrastructure in Halcyon.

---

# 6. Plot Widget

Plot implements `Widget`. It participates in layout, paint, and event
routing like any other widget.

```rust
pub struct Plot {
    id: WidgetInternalId,

    // Coordinate system
    x_axis: Axis,
    y_axis: Axis,
    view_state: ViewState,

    // Shared axis authorities (either, both, or neither)
    shared_x: Option<Arc<Mutex<AxisAuthority>>>,
    shared_y: Option<Arc<Mutex<AxisAuthority>>>,
    cached_x_generation: u64,
    cached_y_generation: u64,

    // Cross-widget coordinate probe
    probe: Option<Arc<Mutex<Probe>>>,
    cached_probe_generation: u64,

    // Data visualization
    series: Vec<Box<dyn Series>>,

    // GPU resources
    render_pass_id: Option<CustomRenderPassId>,
    offscreen_texture_id: Option<u64>,
    offscreen_front: Option<wgpu::Texture>,
    offscreen_back: Option<wgpu::Texture>,

    // Interaction
    interaction: PlotInteraction,

    // Layout cache
    last_rect: RectF,
    last_physical_rect: PhysicalRect,

    // Widget state
    focused: bool,
    in_capture: bool,
}
```

### layout

Reports desired size. Accepts whatever constraints the parent gives.

### paint

```rust
fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
    // 1. Push the offscreen texture as an image quad
    if let Some(tex_id) = self.offscreen_texture_id {
        cx.scene.push_image(rect, tex_id, /* uv_rect */ ..., LAYER_CONTENT);
    }

    // 2. Paint probe feedback (if probe active and source is not self)
    self.paint_probe_feedback(cx, rect);

    // 3. Paint axis labels, gridlines via regular PaintSink
    self.paint_axes(cx, rect);

    // 4. Paint crosshair labels via PaintSink (screen-anchored)
    self.paint_crosshair_labels(cx, rect);
}
```

Halcyon composites the image quad with the axis labels, probe feedback,
and any child widgets (annotations, legends) that sit above.

### handle_event

```rust
fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
    // Transform pointer events from local coords to world coords
    // Dispatch to PlotInteraction for pan/zoom/crosshair/selection
    // PlotInteraction mutates ViewState (and AxisAuthority if shared)
    // Write to Probe on hover (world coords + self.id as source)
    // Series handle hit-testing for hover/selection
}
```

### Animation / Continuous Rendering

```rust
fn needs_animation(&self) -> bool {
    // True when:
    // - Live data feed active (chart updates continuously)
    // - Pan/zoom inertia animation in progress
    // - Crosshair visible (continuous tracking)
    // - Probe active from external source (need to render feedback)
    self.interaction.needs_continuous_frames()
        || self.has_live_data_source()
        || self.has_active_external_probe()
}
```

For truly independent frame rates, the Plot can spawn its own render
thread that loops at 120fps, writes to the back texture, and swaps.
The Halcyon widget just displays whatever texture is current.

---

# 7. PlotInteraction

Interaction state and handlers, carried forward from babylon-renderer's
`InteractionState`, adapted to `Widget::handle_event`.

```rust
pub struct PlotInteraction {
    /// Current mouse position in local widget coords.
    mouse_pos: Option<(f32, f32)>,

    /// Crosshair world coordinates (computed from mouse_pos + Transform).
    crosshair_world: Option<(f64, f64)>,

    /// Active interaction mode.
    mode: InteractionMode,

    /// Pan state.
    drag_anchor: Option<(f32, f32)>,
    drag_view_anchor: Option<(f64, f64, f64, f64)>,

    /// Box selection state.
    selection_session: Option<SelectionSession>,

    /// Selected objects.
    selection: Vec<HitObject>,
}

pub enum InteractionMode {
    Navigate,      // pan/zoom/crosshair (default)
    SelectSingle,  // click to toggle individual objects
    SelectBox,     // drag to define a selection region
    Annotate,      // ML tagging, drawing, labeling
}
```

**INV-296-IA1:** Interaction modifies ViewState (and AxisAuthority if
shared). Never modifies Transform directly. Transform is derived.

**INV-296-IA2:** Box selection uses a session model (preview → commit).
Mouse release does NOT commit. Enter commits, Escape cancels. Prevents
accidental selection loss.

**INV-296-IA3:** Interaction modes are explicit (UI button or hotkey).
No modifier-key modes. Accidental modifier release cannot destroy
selection.

**INV-296-IA4:** On pointer move, the Plot writes to its shared Probe
(if one is configured) with the current world coordinates and its own
WidgetInternalId as source. On pointer leave, the Plot clears the Probe.

---

# 8. World-Anchored Annotations

Annotations are interactive elements positioned in world coordinates.
The Plot converts world coords to screen coords each frame using the
current Transform, then positions the annotation widget accordingly.

```rust
pub struct WorldAnchor {
    pub x: f64,    // world X (time or other)
    pub y: f64,    // world Y (price or other)
}

impl Plot {
    /// Add a world-anchored child widget.
    /// The Plot positions it at the screen location corresponding
    /// to the anchor's world coordinates each frame.
    pub fn add_annotation(
        &mut self,
        widget: Box<dyn Widget>,
        anchor: WorldAnchor,
    );
}
```

Annotations are regular Halcyon widgets — they can have tooltips, handle
clicks, contain buttons. The Plot just positions them. They render above
the offscreen texture (higher z-layer).

Examples: order markers at (time, price), Fibonacci level handles,
horizontal price alerts with cancel buttons, trade entry/exit markers.

**INV-296-AN1:** Annotations that scroll out of the viewport are hidden
(not painted, not hit-testable). The Plot manages visibility based on
the current Transform.

**INV-296-AN2:** Annotations are screen-anchored after Transform. They
do not participate in the offscreen texture rendering. They are regular
widgets in Halcyon's scene graph.

---

# 9. Stacked Projections

A common layout: price chart on top, volume below, RSI below that.
All sharing the same X axis.

```rust
/// A vertical stack of Plots sharing an AxisAuthority on X.
/// Manages subplot sizing, shared crosshair, and unified time axis.
pub struct PlotStack {
    plots: Vec<Plot>,
    x_authority: Arc<Mutex<AxisAuthority>>,
    /// Shared probe across all plots in the stack.
    probe: Arc<Mutex<Probe>>,
    /// Height ratios (e.g. [0.6, 0.25, 0.15] for price/volume/RSI).
    ratios: Vec<f32>,
    /// Resize handles between plots.
    dividers: Vec<f32>,
}
```

`PlotStack` is a convenience container. It's NOT required. You can
achieve the same result with a Flex column of individual Plots sharing
an AxisAuthority and Probe. PlotStack just handles the divider resize
handles and unified crosshair.

**INV-296-PS1:** Crosshair vertical line is shared across all plots in
a stack (same X position, via shared Probe). Horizontal line is per-plot
(each has its own Y axis).

**INV-296-PS2:** PlotStack is a Widget. It owns its child Plots.
It implements layout by distributing vertical space according to ratios.

---

# 10. Cross-Widget Coordinate Probing

The Probe enables interaction feedback across any widgets that share
world-coordinate space — not just Plots. Any widget that can interpret
world coordinates can read a Probe and render feedback.

## 10.1 Probe Flow

```
User hovers Order Book at price level 105.2
    ↓
OrderBook Plot writes Probe { x: None, y: Some(105.2), source: ob.id }
    ↓
Chart Plot reads Probe on next frame
    ↓ source != self.id → render horizontal highlight line at y=105.2
    ↓ (chart already renders its own crosshair separately)
    ↓
Volume Plot reads Probe on next frame
    ↓ y is not meaningful for volume → ignores y
    ↓ x is None → no vertical highlight
    ↓
Position Widget reads Probe
    ↓ highlights open orders near price 105.2
```

```
User hovers Chart at (time T, price P)
    ↓
Chart Plot writes Probe { x: Some(T), y: Some(P), source: chart.id }
    ↓
OrderBook Plot reads Probe
    ↓ source != self.id → highlights nearest level to P
    ↓
Indicator Panel reads Probe
    ↓ highlights indicator value at time T
    ↓
Alert Widget reads Probe
    ↓ shows proximity to nearest alert at price P
```

## 10.2 Non-Plot Consumers

The Probe is not limited to Plot widgets. Any Halcyon widget can read
a shared Probe and react:

- **Position manager widget** — highlights rows matching the probed price
- **Alert list widget** — highlights alerts near the probed price
- **Trade entry form** — pre-fills price from the probed value
- **Indicator panel** — shows value at the probed time
- **Order ticket** — snaps to the probed price level

These are regular widgets that hold `Arc<Mutex<Probe>>` and read it
during paint. No special infrastructure. No event subscriptions. Just
polling pure data.

## 10.3 Multiple Probes

Different probe instances can exist for different purposes:

- A **primary probe** shared across the main chart and order book
  (hover-driven, cleared on pointer leave)
- A **selection probe** written by a selection tool (persists until
  explicitly cleared)
- A **data probe** written by an external signal (e.g., "latest trade
  at this price")

Each is an independent `Arc<Mutex<Probe>>`. Widgets choose which probes
to read by construction.

---

# 11. Shared Primitives Summary

Three shared primitives, all the same constitutional pattern:

| Primitive | What it synchronizes | Example |
|-----------|---------------------|---------|
| `AxisAuthority` | Coordinate ranges (pan/zoom) | Chart + order book share Y (price); chart + volume share X (time) |
| `Probe` | Cursor position across widgets | Hover chart → order book highlights level; hover order book → chart shows line |
| `Arc<Vec<T>>` | External data (positions, alerts, orders) | Position manager publishes open orders → chart renders markers |

All same shape: `Arc<Mutex<T>>` where T is pure data. Any widget reads.
Any widget writes. No cross-widget references. No callbacks. No event
subscriptions. Constitutional (Pillar C: ID-based identity, Pillar D:
pure data in, explicit actions out).

---

# 12. Data Flow

```
Trading Engine (Babylon)
    ↓ produces Candle objects (mutable, engine-side)
    ↓
SnapshotBuilder (engine-side, dedicated thread)
    ↓ converts Candle → RenderCandle (f64 prices, i64 μs timestamps)
    ↓ packages into immutable FrameSnapshot
    ↓ publishes via Arc/ArcSwap (zero-lock reads)
    ↓
Plot Widget (Halcyon-side)
    ↓ reads latest FrameSnapshot (pull model, never blocks)
    ↓ CandleSeries receives FrameSnapshot
    ↓ GeometryBuilder builds CandleInstance[] with viewport culling
    ↓ Transform maps f64 world coords → f32 screen pixels
    ↓ GPU: instanced draw to offscreen texture
    ↓
Halcyon Frame
    ↓ Plot::paint() → push_image(offscreen_texture)
    ↓ Composited with axis labels, probe feedback, annotations, other widgets
    ↓
Screen
```

**INV-296-DF1:** SnapshotBuilder lives engine-side. Renderer never calls
engine. Renderer reads snapshots atomically.

**INV-296-DF2:** FrameSnapshot.candles MUST be sorted by ascending X
(t_open for time axis). This is a strict invariant. Selection by index
depends on stable ordering.

**INV-296-DF3:** f64 prices until after Transform. No f32 downcast
before normalization. This prevents collapse on PEPE (0.00000001) and
jitter on BTC (100,000).

---

# 13. Precision Guarantees

These rules are carried forward from babylon-renderer's design. They are
non-negotiable.

**INV-296-PR1:** All price/value coordinates are f64 in ViewState,
Transform, RenderCandle, and FrameSnapshot. f32 only in GPU vertex data
(after Transform).

**INV-296-PR2:** Transform normalizes relative distances:
`(value - min) / (max - min)`. Never draws absolute values.
PEPE at 0.00000002 with min=0.00000001 normalizes to 0.5 — middle of
screen. No collapse.

**INV-296-PR3:** Viewport padding is proportional to span:
`min -= span * 0.05; max += span * 0.05`. Never fixed-value padding.

**INV-296-PR4:** Candles carry raw prices, never rounded. Rounding
destroys molecular-scale assets.

**INV-296-PR5:** Clipping occurs after Transform, in screen space.
Never clip in world space (kills tiny prices).

**INV-296-PR6:** Screen space (f32 pixels) is fine after normalization.
GPU receives f32 — correct for all assets because coordinates are
already normalized.

---

# 14. GPU Pipeline (CandleSeries Specifics)

CandleSeries uses the proven babylon-renderer pipeline:

**candle_body.wgsl** — instanced rendering with in-shader borders.

- Vertex shader: generates quad from `CandleInstance` data (body_rect).
  Converts screen pixels to NDC via viewport uniform.
- Fragment shader: renders body color, static border, hover border,
  selection outline — all computed from UV distance to edges.
  No CPU geometry needed for borders.

**overlay.wgsl** — non-instanced rendering for wicks, crosshair,
box selection, overlay lines.

- Simple passthrough: pixel coords → NDC, vertex color → output.

**CandleInstance** (112 bytes, bytemuck::Pod):
```rust
pub struct CandleInstance {
    pub body_rect: [f32; 4],        // x1, y1, x2, y2 screen pixels
    pub wick_data: [f32; 3],        // wick_x, wick_top, wick_bottom
    pub body_color: [f32; 4],       // RGBA
    pub is_selected: u32,
    pub is_hovered: u32,
    pub border_color: [f32; 4],
    pub border_px: f32,
    pub selection_color: [f32; 4],
    pub selection_px: f32,
    pub _padding: [f32; 3],
}
```

**Draw order within the render pass:**

1. Heatmap cells (heatmap pipeline, colored rects — lowest z)
2. Wicks (overlay pipeline, thin rects)
3. Candle bodies (candle pipeline, instanced)
4. Volume bars (overlay pipeline)
5. Horizontal levels (overlay pipeline)
6. Indicator lines (overlay pipeline)
7. Selection highlight (overlay pipeline)
8. Box selection rectangle (overlay pipeline)
9. Crosshair (overlay pipeline, always on top)

**INV-296-GPU1:** Viewport culling on CPU before GPU upload. Only
candles within the viewport's X range are sent to the GPU.

**INV-296-GPU2:** Buffer growth uses 1.5× factor to minimize
reallocations. Persistent buffers reused across frames.

**INV-296-GPU3:** MAX_VISIBLE_CANDLES = 2,000,000. Beyond this,
downsample by step.

---

# 15. Chart Synchronization and OrderBook Integration

## 15.1 Shared Time Axis (Multiple Charts)

Multiple Plots sharing an X-axis `AxisAuthority`:

```rust
let time_axis = Arc::new(Mutex::new(AxisAuthority::new(t_min, t_max)));

// Price chart (main panel)
let price_plot = Plot::new()
    .x_axis(Axis::time())
    .y_axis(Axis::linear())
    .with_shared_x(time_axis.clone())
    .add_series(CandleSeries::new(btc_snapshot))
    .add_series(LineSeries::new("SMA 20", sma_data));

// Volume chart (below price, same panel)
let volume_plot = Plot::new()
    .x_axis(Axis::time())
    .y_axis(Axis::linear())
    .with_shared_x(time_axis.clone())
    .add_series(BarSeries::new(volume_data));

// ETH chart (completely different panel/tab/window)
let eth_plot = Plot::new()
    .x_axis(Axis::time())
    .y_axis(Axis::linear())
    .with_shared_x(time_axis.clone())  // same authority!
    .add_series(CandleSeries::new(eth_snapshot));
```

Pan on BTC → `AxisAuthority::pan()` → all three plots pick up the new
X range → all re-render. Price axes are independent. Only time is linked.

## 15.2 Shared Price Axis (Chart + OrderBook)

An order book is a Plot where X = quantity, Y = price. It shares a
Y-axis AxisAuthority with the candlestick chart so price levels align
pixel-perfectly:

```rust
let price_axis = Arc::new(Mutex::new(AxisAuthority::new(p_min, p_max)));
let probe = Arc::new(Mutex::new(Probe::new()));

// Candlestick chart: X = time, Y = price (shared)
let chart = Plot::new()
    .x_axis(Axis::time())
    .y_axis(Axis::linear())
    .with_shared_x(time_axis.clone())
    .with_shared_y(price_axis.clone())
    .with_probe(probe.clone())
    .add_series(CandleSeries::new(candle_source))
    .add_series(HeatmapSeries::new(depth_history_source));

// Order book: X = quantity (local), Y = price (shared with chart)
let orderbook = Plot::new()
    .x_axis(Axis::linear())           // quantity — local, not shared
    .y_axis(Axis::linear())
    .with_shared_y(price_axis.clone()) // same price authority!
    .with_probe(probe.clone())         // same probe!
    .add_series(DepthBarSeries::new(orderbook_source));
```

Pan price on the chart (vertical pan) → `price_axis` authority updates →
order book picks up the new Y range → both scroll together. The chart's
X axis (time) and the order book's X axis (quantity) are completely
independent.

Hover the order book at price 105.2 → Probe writes `y: Some(105.2)` →
chart renders a horizontal highlight at 105.2. Hover the chart at
(time T, price P) → Probe writes `x: Some(T), y: Some(P)` → order book
highlights the level nearest to P.

## 15.3 Full Trading Layout Example

```rust
let time_axis = Arc::new(Mutex::new(AxisAuthority::new(t_min, t_max)));
let price_axis = Arc::new(Mutex::new(AxisAuthority::new(p_min, p_max)));
let probe = Arc::new(Mutex::new(Probe::new()));

// Main chart (SplitPane left, top)
let chart = Plot::new()
    .with_shared_x(time_axis.clone())
    .with_shared_y(price_axis.clone())
    .with_probe(probe.clone())
    .add_series(CandleSeries::new(candle_source))
    .add_series(HeatmapSeries::new(heatmap_source))
    .add_series(LineSeries::new("SMA 20", sma_source))
    .add_series(RectSeries::new(session_backgrounds));

// Volume panel (SplitPane left, bottom — PlotStack with chart)
let volume = Plot::new()
    .with_shared_x(time_axis.clone())
    .with_probe(probe.clone())
    .add_series(BarSeries::new(volume_source));

// Order book (SplitPane right)
let orderbook = Plot::new()
    .with_shared_y(price_axis.clone())
    .with_probe(probe.clone())
    .add_series(DepthBarSeries::new(depth_source));

// All three: chart + volume share time. Chart + orderbook share price.
// All three share probe. Pan anywhere, everything stays synchronized.
// Hover anywhere, everything shows feedback.
```

Plots in different containers (SplitPane, TabBar, separate windows)
synchronize purely through the shared Arc data. No widget relationships.
No cross-widget references. Constitutional.

---

# 16. Builder API

```rust
Plot::new()
    .x_axis(Axis::time())
    .y_axis(Axis::linear().with_formatter(price_format))
    .with_shared_x(time_authority.clone())
    .with_shared_y(price_authority.clone())
    .with_probe(probe.clone())
    .with_view_state(ViewState::new(t_min, t_max, p_min, p_max))
    .add_series(CandleSeries::new(snapshot_source))
    .add_series(LineSeries::new("SMA 20", sma_source))
    .add_series(HeatmapSeries::new(heatmap_source))
    .add_annotation(OrderMarker::new(order), WorldAnchor { x: t, y: price })
    .with_crosshair(true)
    .with_grid(true)
    .on_selection(|objects| { ... })
```

---

# 17. What Halcyon Needs From RFC-HAL-295

Plot uses RFC-HAL-295's `CustomRenderPass` for GPU pipeline ownership.
Specifically, the offscreen texture variant:

- Plot registers its offscreen texture via `register_image_texture()`
- Plot creates its own `CommandEncoder`, runs its series' render passes
  on the offscreen texture, submits via `Arc<Queue>`
- Plot's Widget::paint() calls `push_image(texture_id, rect)`
- Halcyon composites the image quad with the rest of the UI

This means RFC-HAL-295 needs the offscreen texture model, NOT the
shared-render-pass model. The RFC should be revised accordingly before
implementation.

---

# 18. Invariants

**INV-296-1:** Plot is a Widget. It participates in layout, paint, and
event routing through standard Widget lifecycle.

**INV-296-2:** Plot renders to an offscreen texture. Halcyon's main
render pass never sees candle pipelines, instance buffers, or custom
shaders. It sees an image quad.

**INV-296-3:** Series are pluggable via trait. Adding a new visualization
type does not modify Plot, Transform, ViewState, or interaction.

**INV-296-4:** AxisAuthority is pure data shared via Arc. No widget
references. No callbacks. Constitutional (Pillar C, Pillar D).

**INV-296-5:** f64 precision until after Transform. No f32 for world
coordinates. Non-negotiable.

**INV-296-6:** Interaction modifies ViewState. Transform is derived.
Never mutate Transform directly.

**INV-296-7:** Annotations are standard Halcyon widgets positioned by
the Plot's coordinate system. They render above the offscreen texture,
not inside it.

**INV-296-8:** Plot can render at an independent frame rate from
Halcyon's UI. The offscreen texture model decouples the two.

**INV-296-9:** Probe is pure data shared via Arc. No widget references
beyond source ID for self-suppression. No callbacks. Constitutional.

**INV-296-10:** AxisAuthority supports sharing on either axis
independently. X and Y authorities are separate instances. A Plot can
share X only, Y only, both, or neither.

---

# 19. Acceptance Criteria

1. A CandleSeries renders 1M candles at 120fps in the offscreen texture
2. Plot is correctly clipped to its layout rect
3. Other widgets (buttons, labels) render correctly around the Plot
4. candle_body.wgsl runs with instanced rendering (in-shader borders)
5. Wicks, crosshair, overlays render via overlay.wgsl
6. Axis labels render via Halcyon's text engine (PaintSink)
7. Pan/zoom works through Widget::handle_event → ViewState mutation
8. Two Plots sharing X-axis AxisAuthority synchronize pan/zoom
9. Chart + OrderBook sharing Y-axis AxisAuthority synchronize price
10. Hover chart → OrderBook highlights level via shared Probe
11. Hover OrderBook → chart shows horizontal line via shared Probe
12. World-anchored annotations move with pan/zoom
13. Annotations outside viewport are hidden
14. PlotStack distributes vertical space and shares crosshair
15. HeatmapSeries renders colored cells under candles
16. DepthBarSeries renders horizontal bid/ask bars
17. PEPE (0.00000001) renders correctly — no collapse, no jitter
18. BTC (100,000) renders correctly — no precision loss
19. No performance regression for windows without Plots
20. Non-Plot widgets can read Probe and render feedback

---

# 20. Non-Goals (Future Work)

- 3D visualization (depth heatmap as Z → color is in-scope; true 3D is not)
- Compute shaders for data processing
- WebGL/WebGPU target (desktop-first; possible later)
- Built-in technical analysis calculations (engine provides data)
- Drag-to-reorder series within a Plot
- Real-time ticker/streaming text overlay (use annotation widgets)
- Log scale (deferred — linear first, per babylon-renderer's precision rules)

---

# 21. Consistency Matrix (RFC-HAL-002A Required)

| Pillar | Status |
|--------|--------|
| A — Retained-Mode Ownership | Preserved. Plot is a Widget. Series owned by Plot. |
| B — Phase Separation | Preserved. prepare/render follow compile/execute phases. |
| C — ID-based Identity | Preserved. AxisAuthority and Probe are pure data via Arc, no widget refs. |
| D — Pure Data | Preserved. ViewState, Transform, FrameSnapshot, Probe are pure data. |
| E — GPU-First | Strengthened. Instanced GPU rendering for domain data. |
| F — Sovereignty | Preserved. Plot renders to its own texture. Halcyon orchestrates display. |

No permanent invariants weakened.
