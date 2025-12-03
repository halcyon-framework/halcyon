# **RFC-E-003 — Chart & Graph Component Family (E-Series)**

**Author:** Halcyon Architect
**Date:** 2025-11-30
**Status:** Draft
**Scope:** Components, Rendering, High-Frequency Visuals
**Depends On:**

* RFC-E-001 Extended UI Primitives & Components Model
* RFC-HAL-024 Unified Coordinate Model
* RFC-HAL-027 SceneGraph Batching
* RFC-HAL-085 Shader Suite v1
* RFC-HAL-066 Unified Glyph Raster Pipeline
* RFC-HAL-041 Unified Timing & Animation Clock

---

# **1. Purpose**

Define a unified family of **Component** types for high-performance charting and visual data displays inside Halcyon:

* real-time charts
* sparkline/oscilloscope visualizers
* candle clusters
* histograms
* bar charts
* volume profiles
* heatmaps
* area/line charts
* radial / angular charts
* distribution meters
* dashboard KPIs

These are not widgets. They are **Components** (RFC-E-001) that:

* live inside any widget’s box
* render via GPU primitives
* may animate at high frequency
* may use offscreen surfaces
* do not participate in layout
* have data-driven state only

This RFC defines **interfaces, structures, and expected behavior** for all Halcyon chart components.

---

# **2. Component Categories**

Charts fall into four categories:

1. **Discrete Data Charts (Segmented)**

    * CandleChapterComponent
    * HistogramComponent
    * BarSeriesComponent
    * VolumeProfileComponent
    * HeatmapComponent

2. **Continuous Data Charts (Line/Area)**

    * LineSeriesComponent
    * AreaSeriesComponent
    * SparklineComponent
    * OscilloscopeComponent
    * SpectrumBarsComponent

3. **Radial / Angular Charts**

    * RadialLineComponent
    * RadialAreaComponent
    * SweepGaugeComponent
    * ArcDistributionComponent

4. **Dashboard KPIs**

    * KPIMeterComponent
    * BigNumberComponent
    * DeltaIndicatorComponent
    * TrendArrowComponent

All components follow a consistent design.

---

# **3. Shared Component Interface**

Every chart component must conform to:

```
trait ChartComponent {
    fn update_data(&mut self, data: &ChartDataSlice);
    fn tick(&mut self, dt: f32);
    fn render(&self, cx: &mut RenderContext);
}
```

Optionally:

```
fn configure(&mut self, params: ChartParams);
fn measure(&self) -> Size;             // rare, mostly uses widget bounds
fn requires_offscreen(&self) -> bool;  // heatmaps, blur, glow, etc.
```

---

# **4. Data Model**

## **4.1 ChartDataSlice**

The fundamental data source for all charts:

```
struct ChartDataSlice<'a> {
    timestamps: &'a [i64],   // optional
    values: &'a [f32],       // required for continuous charts
    opens: Option<&'a [f32]>,
    highs: Option<&'a [f32]>,
    lows:  Option<&'a [f32]>,
    closes: Option<&'a [f32]>,
    volumes: Option<&'a [f32]>,
}
```

Components pick fields relevant to them.

## **4.2 ChartParams**

Universal configuration:

```
struct ChartParams {
    color_main: Color,
    color_secondary: Color,
    line_width: f32,
    smoothing: f32,
    opacity: f32,
    animate: bool,
    interpolate_mode: InterpolateMode,
}
```

Interpolation modes:

```
enum InterpolateMode {
    None,
    Linear,
    Cubic,
    Step,
}
```

---

# **5. Rendering Model**

All chart components use:

* **component-local logical coordinates**
* **RenderContext primitives** (arcs, lines, quads, SDF shapes)
* **SceneGraph batching**
* **optional offscreen rendering** for effects like:

    * blur
    * glow
    * highlight rings
    * grid shadows
    * heatmaps (compute shaders in future RFCs)

## **5.1 Primitive Types**

Charts rely heavily on:

* LineStrip
* Polyline
* QuadBatch (bars/histograms)
* Arc/Wedge (radials)
* SDF shapes (rounded bars, needles, volume lamps)
* ShaderSurface (heatmaps, blurred regions)

---

# **6. Component Families**

## **6.1 CandleClusterComponent**

Purpose: draw candle bars at high frequency with:

* O/H/L/C
* wick lines
* body fill
* optional volume overlay
* optional gradient volume bar

Behavior:

* batch quads for candle bodies
* batch vertical lines for wicks
* color by up/down
* animate only if enabled

## **6.2 HistogramComponent**

Purpose: fixed-width bars across data.

* Quads for bars
* Optional SDF for rounded caps
* Optional per-bar color function

## **6.3 BarSeriesComponent**

Purpose: vertical or horizontal bar groups.

* multiple groups per x
* stacked bars
* gradient fills

## **6.4 VolumeProfileComponent**

Purpose: horizontal bars showing volume distribution.

* left/right bars
* density shading
* optional overlay

## **6.5 HeatmapComponent**

Purpose: 2D grid with color mapping.

* requires offscreen surface
* draws to texture
* uses shader for coloring

---

## **6.6 LineSeriesComponent**

Purpose: continuous line data.

* Polyline batching
* smoothing (optional)
* fill underlay (AreaSeries)
* gradient line possible
* animate new samples

## **6.7 AreaSeriesComponent**

Purpose: area under line.

* Line + filled polygon
* transparency rules
* gradient fill

## **6.8 SparklineComponent**

Purpose: minimal line charts for KPIs.

* single line
* no axes
* optional small markers
* extremely cheap rendering

## **6.9 OscilloscopeComponent**

Purpose: real-time time-domain waveform display.

* circular buffer of f32
* polyline updated per frame
* optional glow or blur using offscreen pass

## **6.10 SpectrumBarsComponent**

Purpose: frequency-domain visualization.

* bars scaled to magnitude
* color functions
* optional smoothing

---

## **6.11 RadialLineComponent**

Purpose: line charts in circular domain.

* polar transformation
* arc-based polyline

## **6.12 RadialAreaComponent**

Purpose: radial distribution charts.

* filled wedges
* SDF rings

## **6.13 SweepGaugeComponent**

Purpose: gauge with needle sweep.

* arc track
* needle (line or SDF triangle)
* gradient fill
* animated movement

## **6.14 ArcDistributionComponent**

Purpose: radial heatmap-like distribution.

* wedge segments
* opacity/gradient per segment

---

## **6.15 KPIMeterComponent**

Purpose: small data indicator.

* value text (component + text primitive)
* trend arrow (component)
* sparkline (embedded)
* combined composition

## **6.16 BigNumberComponent**

Purpose: large numerical KPI.

* numeric glyphs
* optional glow or blur
* optional delta indicator

## **6.17 DeltaIndicatorComponent**

* green/red arrow
* baseline direction
* optional animation

## **6.18 TrendArrowComponent**

* composite wedge + line
* angle rotation
* optional pulse animation

---

# **7. Animation Model**

Charts may use:

* timeline-based `tick(dt)` updates
* easing curves (linear, cubic, smoothstep)
* sample interpolation
* skip-mode behavior for high-frequency data
* “elastic” transitions (for KPIs)
* needle inertia (for gauges)

All animations run in Component space.

---

# **8. Offscreen Requirements**

Some charts require offscreen:

* HeatmapComponent
* OscilloscopeComponent (optional blur)
* RadialAreaComponent (gradient rings)
* KPIMeterComponent (halo/glow)

Components declare:

```
fn requires_offscreen(&self) -> bool;
```

Allocator provides shared texture from pool.

---

# **9. Performance Constraints**

* Components may not reallocate buffers every frame.
* Polyline/quad buffers must be reused.
* SDF geometry must be cached.
* Data updates must be diff-applied, not full rebuilds.
* Offscreen passes must reuse textures.
* No CPU-heavy computations in `render()`.

Charts must sustain:

* 144–360 FPS
* large datasets
* real-time updates

---

# **10. Future Extensions (E-Series)**

* **E-004 Shader-Driven Components**
* **E-005 High-Density Heatmaps (Compute)**
* **E-006 Complex Dashboard Components**
* **E-007 Real-Time Trading Visualizations**
* **E-008 Large-Scale Virtualized Chart Panels**
* **E-009 Interactive Chart Overlays**

---

# **11. Summary**

RFC-E-003 establishes a unified family of **GPU-accelerated chart/graph components** that:

* sit inside widgets
* render with high performance
* use primitives and optional offscreen passes
* support animation and real-time updates
* follow a consistent interface
* cover line, bar, candle, histogram, radial, and KPI charts

This RFC provides the baseline for scalable trading and dashboard visuals in Halcyon.
