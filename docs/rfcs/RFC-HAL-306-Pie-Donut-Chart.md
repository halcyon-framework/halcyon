# RFC-HAL-306: **Pie / Donut Chart Widget**

### *Radial Segment Chart with Labels and Optional Center Value*

**Author:** JC
**Status:** Draft
**Depends on:** RFC-HAL-002

---

# 1. Purpose

Standalone radial chart widget. Not a Plot series (Plot is
Cartesian). Renders arc segments proportional to values.
Optional donut hole with center label (e.g., total value).

Used for: portfolio allocation, order type distribution,
money flow breakdown, market share.

# 2. Data Model

```rust
pub struct PieSlice {
    pub value: f64,
    pub label: String,
    pub color: Color,
}

pub struct PieChartConfig {
    /// Inner radius as fraction of outer. 0.0 = full pie, 0.6 = donut.
    pub inner_radius_fraction: f32,
    /// Optional center label (shown inside donut hole).
    pub center_label: Option<String>,
    /// Optional center value (large text inside hole).
    pub center_value: Option<String>,
    /// Whether to show percentage labels on/near segments.
    pub show_labels: bool,
    /// Minimum segment angle in degrees (below this, merge into "Other").
    pub min_segment_degrees: f32,
    /// Start angle in degrees (0 = top, clockwise).
    pub start_angle: f32,
}
```

# 3. Rendering

Arc segments via GPU triangulation (fan from center) or
pre-tessellated quads. Each segment is a filled arc with
optional 1px gap between segments.

Labels: outside the chart with leader lines, or on the
segments directly if space permits. Consumer controls via
config.

# 4. Interaction

- Hover a segment → highlight (lighten), show tooltip with
  value + percentage.
- Click a segment → emit `PieChartEvent::SliceClicked { index }`.
- Optional animation: segments grow from center on first render.

# 5. Invariants

**INV-306-0:** Projection-only. Consumer provides slices.
**INV-306-1:** Segments sum to 100% visually regardless of value magnitudes.
**INV-306-2:** Zero-value slices are not rendered.
