# RFC-HAL-307: **Gauge Widget**

### *Radial Arc Meter with Zones, Needle, and Value Display*

**Author:** JC
**Status:** Draft
**Depends on:** RFC-HAL-002

---

# 1. Purpose

A semicircular or full-arc meter displaying a single value
within a range. Configurable zones (green/yellow/red). Animated
needle or fill arc. Center value display.

Used for: CPU/memory utilization, margin usage, risk level,
fill ratio, strategy confidence score, connection latency.

# 2. Data Model

```rust
pub struct GaugeConfig {
    pub min: f64,
    pub max: f64,
    /// Arc sweep in degrees. 180 = semicircle, 270 = three-quarter.
    pub arc_degrees: f32,
    /// Colored zones on the arc.
    pub zones: Vec<GaugeZone>,
    /// Display mode: Needle (thin line) or Fill (colored arc up to value).
    pub mode: GaugeMode,
    /// Show numeric value below/inside the gauge.
    pub show_value: bool,
    /// Value formatter.
    pub formatter: Option<Arc<dyn Fn(f64) -> String + Send + Sync>>,
    /// Label below the value.
    pub label: Option<String>,
}

pub struct GaugeZone {
    pub start: f64,  // value where zone begins
    pub end: f64,    // value where zone ends
    pub color: Color,
}

pub enum GaugeMode {
    Needle,
    Fill,
}
```

# 3. Rendering

Arc track (background) + colored zone arcs + needle or fill arc.
All GPU-tessellated arcs (same technique as PieChart segments).
Needle is a thin triangle rotated to the current value angle.

Value eases toward target with exponential decay (same pattern
as PriceLevel display_y). Single value, low update rate — easing
is appropriate here unlike the order book.

# 4. Interaction

- Hover → show tooltip with exact value.
- Optional: drag needle to set value (for input gauges).

# 5. Invariants

**INV-307-0:** Projection-only (display mode). Consumer sets value.
**INV-307-1:** Value clamped to [min, max] at render time.
**INV-307-2:** Needle/fill eases toward target (not instant snap).
