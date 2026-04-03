# RFC-HAL-307: **Gauge Widget**

### *Radial Arc Meter with Zones, Needle, and Value Display*

**Author:** JC
**Status:** Draft
**Depends on:** RFC-HAL-002 (Constitution)

---

# 1. Purpose

A radial arc meter displaying a single value within a range.
Configurable colored zones. Animated needle or fill arc.
Numeric value display.

The existing `push_radial_gauge` scene primitive (RFC-HAL-278)
renders a single-value arc with one track color and one fill
color. The Gauge widget extends this with: zone coloring,
configurable arc sweep, needle mode, tick marks, and value
easing.

---

# 2. Data Model

```rust
pub struct GaugeConfig {
    /// Minimum value. Default: 0.0.
    pub min: f64,
    /// Maximum value. Default: 100.0.
    pub max: f64,
    /// Arc sweep in degrees. 180 = semicircle, 270 = three-quarter.
    /// Default: 270.
    pub arc_degrees: f32,
    /// Colored zones on the arc track.
    pub zones: Vec<GaugeZone>,
    /// Display mode.
    pub mode: GaugeMode,
    /// Show numeric value text. Default: true.
    pub show_value: bool,
    /// Value formatter. Default: "{:.0}".
    pub formatter: Option<Arc<dyn Fn(f64) -> String + Send + Sync>>,
    /// Label below the value text.
    pub label: Option<String>,
    /// Track thickness as fraction of radius. Default: 0.15.
    pub thickness: f32,
    /// Track background color (behind zones). Default: theme border subtle.
    pub track_color: Option<Color>,
}

pub struct GaugeZone {
    /// Value where zone begins.
    pub start: f64,
    /// Value where zone ends.
    pub end: f64,
    /// Zone color.
    pub color: Color,
}

pub enum GaugeMode {
    /// Filled arc from min to current value.
    Fill,
    /// Thin needle line pointing at current value.
    Needle,
}
```

---

# 3. Consumer API

```rust
let gauge = Gauge::new()
    .with_config(GaugeConfig {
        min: 0.0,
        max: 100.0,
        arc_degrees: 270.0,
        zones: vec![
            GaugeZone { start: 0.0, end: 60.0, color: Color::from_hex(0x2ECC71) },
            GaugeZone { start: 60.0, end: 85.0, color: Color::from_hex(0xF39C12) },
            GaugeZone { start: 85.0, end: 100.0, color: Color::from_hex(0xE74C3C) },
        ],
        mode: GaugeMode::Needle,
        ..Default::default()
    })
    .with_value(42.0);

// Update:
gauge.set_value(73.0); // eases toward target
```

---

# 4. Rendering

## 4.1 Arc Geometry

The gauge arc spans `arc_degrees` centered at the bottom.
For 270°: the gap is 90° at the bottom (135° to 225° missing).
The arc runs from `start_angle = 135°` to `end_angle = 405°`
(clockwise from 12 o'clock).

Value maps linearly to angle:

```
angle = start_angle + (value - min) / (max - min) * arc_degrees
```

## 4.2 Zone Rendering

Each zone is a partial arc rendered as a filled Path (arc
sector between inner and outer radius). Zones tile the track
without overlap.

Cannot use `push_radial_gauge` directly — that primitive
only supports one fill color and always starts from the top.
Zones need arbitrary start/end angles. Path-based arc segments
(same technique as Pie RFC-306) are the correct approach.

## 4.3 Needle Mode

A thin isoceles triangle from near the center to the outer
radius, rotated to the current value's angle. Rendered as a
3-vertex filled Path.

## 4.4 Fill Mode

An arc from `start_angle` to the current value's angle,
overlaid on top of the zone track. Color: the zone color at
the current value position.

## 4.5 Value Easing

`display_value: f64` eases toward `target_value: f64` via
exponential decay in `update()`:

```rust
let alpha = 1.0 - (-8.0 * dt).exp();
self.display_value += (self.target_value - self.display_value) * alpha;
```

Single value, low update rate — easing is appropriate.

## 4.6 Value Text

Formatted value centered below the arc. Uses `formatter` or
default `"{:.0}"`. Label text below the value in smaller font.

---

# 5. Policy

```rust
pub enum GaugePolicy {
    /// Display only. Consumer sets value programmatically.
    Display,
    /// Interactive: user can drag the needle to set value.
    /// Emits GaugeEvent::ValueChanged.
    Input,
}
```

Default: `Display`.

---

# 6. Interaction

In `Input` policy mode:
- Pointer down on the arc → capture → drag rotates the needle.
- Emits `GaugeEvent::ValueChanged { value: f64 }`.
- Value clamped to `[min, max]`.

In `Display` mode: no interaction. Hover shows tooltip with
exact value.

```rust
pub enum GaugeEvent {
    ValueChanged { value: f64 },
}
```

---

# 7. Invariants

**INV-307-0:** Projection-only in Display mode. Consumer sets value.
**INV-307-1:** Value clamped to `[min, max]` at render time.
**INV-307-2:** Display value eases toward target (not instant snap).
**INV-307-3:** Zones tile the arc without overlap or gap.
**INV-307-4:** Widget layout is square (width = height).

---

# 8. Forbidden Behaviors

**FORBID-307-0:** Gauge must NOT create offscreen textures or
GPU pipelines. Renders via Path into the scene graph.
**FORBID-307-1:** Gauge must NOT modify consumer data. Value is
set externally, display easing is internal.
**FORBID-307-2:** In Display mode, gauge must NOT accept input
or emit events (except tooltip hover).

---

# 9. Acceptance Criteria

1. Renders arc track with colored zones
2. Needle mode: thin triangle at value angle
3. Fill mode: filled arc from min to value
4. Value eases smoothly toward target
5. Formatted value text centered below arc
6. Label text below value
7. 180° and 270° arc sweeps render correctly
8. Input mode: drag needle emits ValueChanged
9. Display mode: no input accepted
10. Zones tile correctly with no gaps/overlap

---

# 10. Implementation Phases

**Phase 1:** Display mode, fill arc, single zone (no per-zone
coloring). Gauge struct, Widget trait, Path-based arc. Demo.

**Phase 2:** Multi-zone coloring. Path-based zone arcs.

**Phase 3:** Needle mode. Triangle Path at value angle.
Value easing.

**Phase 4:** Input mode. Drag interaction, GaugePolicy,
GaugeEvent.

---

# 11. Consistency Matrix (RFC-HAL-002A)

| Pillar | Status |
|--------|--------|
| A — Retained-Mode Ownership | Preserved. Widget in tree. |
| B — Phase Separation | Preserved. Paint is pure. Easing in update(). |
| C — ID-based Identity | Preserved. WidgetId. |
| D — Pure Data | Preserved. Config + value are pure data. |
| E — GPU-First | N/A — scene graph path rendering. |
| F — Sovereignty | Preserved. No OS interaction. |
