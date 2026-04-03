# RFC-HAL-308: **Sparkline Widget**

### *Miniature Inline Chart — No Axes, No Interaction*

**Author:** JC
**Status:** Draft
**Depends on:** RFC-HAL-002

---

# 1. Purpose

A tiny line or area chart that fits inside a table cell, card,
or inline with other widgets. Fixed-size, no axes, no labels,
no interaction. Consumer provides `Vec<f64>`, widget auto-scales
Y to fit.

Plot is the wrong tool for this — it carries GpuResources,
PlotRenderPool, offscreen texture allocation for what is a
50×16px visual indicator. A Sparkline pushes a polyline Path
into the parent's scene graph. One draw call, no separate
render target.

# 2. Data Model

```rust
pub struct SparklineConfig {
    /// Widget width in logical pixels.
    pub width: f32,
    /// Widget height in logical pixels.
    pub height: f32,
    /// Line/fill color.
    pub color: Color,
    /// True = filled area below line, false = line only.
    pub fill: bool,
    /// Line width in pixels. Default: 1.0.
    pub line_width: f32,
}
```

# 3. Consumer API

```rust
let sparkline = Sparkline::new()
    .with_config(SparklineConfig { width: 60.0, height: 16.0, ..Default::default() })
    .with_data(vec![1.0, 3.0, 2.0, 5.0, 4.0, 6.0]);

// Update:
sparkline.set_data(new_values);
```

# 4. Rendering

Auto-scale Y to `[min, max]` of provided values. Map each value
to a pixel Y within the widget height. Build a Path via
`line_to` for each point. If `fill`, close the path to the
bottom edge and push as filled. Otherwise push as stroked line.

Uses `push_path` on the scene — no offscreen texture, no GPU
pipeline, no render pool. Renders into the parent's scene graph
like any other widget primitive.

# 5. Invariants

**INV-308-0:** No interaction. Display only.
**INV-308-1:** Auto-scales Y to [min, max] of provided values.
**INV-308-2:** Fixed pixel size, not coordinate-space.
**INV-308-3:** No GPU pipeline overhead. Scene-graph path only.
