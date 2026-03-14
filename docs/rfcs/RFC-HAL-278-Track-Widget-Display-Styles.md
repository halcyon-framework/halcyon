# RFC-HAL-278: **Track Widget Display Styles**

### *Unified Visual Mode System for Track-Based Widgets*

**Author:** Daedalus
**Status:** Draft (Binding upon adoption)
**Depends on:**

* RFC-HAL-002 (Constitution & Architectural Invariants)
* RFC-HAL-210 (Slider Control and Value Exposure Invariants)
* RFC-HAL-211 (ProgressBar and BusyIndicator)
* RFC-HAL-275 (RangeSlider)

---

# 1. Purpose

Define a unified display style system for all track-based widgets. Currently these widgets render as thin tracks with circle thumbs. This RFC adds a second visual mode — **bar style** — where the widget renders as a filled rectangle with edge handles.

The value model, domain semantics, interaction invariants, and accessibility contracts are UNCHANGED. Only the rendering and hit-testing paths differ.

---

# 2. Affected Widgets

| Widget | Current Style | Bar Style |
|--------|--------------|-----------|
| **Slider** | Thin track + circle thumb | Filled bar, single vertical edge handle |
| **RangeSlider** | Thin track + two circle thumbs | Filled bar spanning low→high, left/right edge handles, center-drag to slide range |
| **ProgressBar** | Thin track + fill from left | Filled bar with progress fill, thicker visual presence |
| **BusyIndicator** | Thin track + sliding segment | Filled bar with sliding segment |

---

# 3. Style Enum

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrackDisplayStyle {
    /// Thin track line with circle thumb(s). Classic slider look.
    /// Default for form controls, settings panels, property editors.
    #[default]
    Track,
    /// Filled rectangle with edge handles. Dense data UI look.
    /// Default for chart viewport selectors, timeline scrubbers, dense dashboards.
    Bar,
}
```

This enum lives in a shared location (e.g., `src/core/paint.rs` or a new `src/core/track_style.rs`) so all track widgets can import it.

---

# 4. Per-Widget Application

### INV-278-A1: Style Is Construction-Time

Display style is set at construction or via builder. It does NOT change at runtime. Switching style requires rebuilding the widget.

### INV-278-A2: Same Value Semantics

Both styles produce identical `value`, `RangeValue`, or progress fraction. The consumer sees no difference in data. Callbacks fire the same way.

### INV-278-A3: Same Domain

`SliderDomain` (min, max, step) is identical for both styles. Anchor snap points work identically.

---

# 5. Bar Style Geometry

New theme geometry for bar-style rendering:

```rust
pub struct TrackBarGeometry {
    /// Height of the bar (vertical extent). Thicker than track style.
    pub bar_height: f32,
    /// Width of the edge handle hit zone (logical pixels).
    pub handle_hit_width: f32,
    /// Visual handle indicator width (the visible grab line).
    pub handle_visual_width: f32,
    /// Corner radius for the bar.
    pub radius: f32,
}
```

Added to `GeometrySpec` alongside existing `SliderGeometry`.

**Compact:**
```
bar_height: 16.0, handle_hit_width: 8.0, handle_visual_width: 3.0, radius: 2.0
```

**Regular:**
```
bar_height: 20.0, handle_hit_width: 10.0, handle_visual_width: 3.0, radius: 2.0
```

**Comfortable:**
```
bar_height: 24.0, handle_hit_width: 12.0, handle_visual_width: 4.0, radius: 3.0
```

---

# 6. Bar Style Rendering Rules

### 6.1 Slider (Bar)

- **Track**: full-width bar at `bar_height`, filled with `surfaces.content`, bordered with `borders.default`.
- **Fill**: from left edge to handle position, filled with `accents.primary`.
- **Handle**: vertical line at value position, `handle_visual_width` wide, full bar height. Color: `borders.strong` (or `accents.hover` on drag).
- **No circle thumb.** The handle is a vertical line/bar.

### 6.2 RangeSlider (Bar)

- **Track background**: full-width bar, `surfaces.content`.
- **Range fill**: filled rectangle from low to high, `accents.primary`.
- **Left handle**: vertical line at low position (left edge of fill).
- **Right handle**: vertical line at high position (right edge of fill).
- **Center drag**: clicking inside the fill (not on an edge handle) and dragging slides the ENTIRE range without changing the width. Both low and high move together. This is the key differentiator from Track style.
- **Edge resize**: clicking on a handle edge resizes the range (moves only that handle).

### 6.3 ProgressBar (Bar)

- **Track**: full-width bar at `bar_height`.
- **Fill**: from left to progress fraction, `accents.primary`.
- No handles (not interactive).

### 6.4 BusyIndicator (Bar)

- **Track**: full-width bar at `bar_height`.
- **Sliding segment**: animated rectangle within the bar.

---

# 7. Hit-Testing (Bar Style)

### INV-278-H1: Edge Handle Zone

For Slider and RangeSlider bar style, the handle hit zone extends `handle_hit_width / 2` on each side of the handle's visual position. This is wider than the visual indicator for easier grabbing.

### INV-278-H2: Center Drag Zone (RangeSlider Only)

The area between the two edge handles (inside the fill) is the center-drag zone. Pointer-down in this zone initiates a range-slide (both handles move, gap preserved).

### INV-278-H3: Handle Priority

If the center-drag zone overlaps with an edge handle zone (narrow range), the edge handle takes priority. The user can always resize.

### INV-278-H4: Outside Range Click

Clicking outside the range fill (in the unfilled track area) moves the nearest handle to the click position — same as Track style.

---

# 8. Center-Drag Semantics (RangeSlider Bar Only)

### INV-278-CD1: Gap Preservation

During center-drag, `high - low` remains constant. Both values shift by the same delta.

### INV-278-CD2: Edge Clamping

If the range hits the domain min or max during center-drag, both handles stop. The range does not compress.

### INV-278-CD3: No Snap During Center-Drag

Anchor snap does NOT apply during center-drag (the range slides freely). Snap only applies when resizing individual handles.

---

# 9. Builder API

All affected widgets gain:

```rust
pub fn with_display_style(mut self, style: TrackDisplayStyle) -> Self {
    self.display_style = style;
    self
}
```

Default: `TrackDisplayStyle::Track` (preserves existing behavior).

---

# 10. Implementation Approach

Each widget's `paint()` method branches on `self.display_style`:

```rust
fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
    match self.display_style {
        TrackDisplayStyle::Track => self.paint_track_style(cx, rect),
        TrackDisplayStyle::Bar => self.paint_bar_style(cx, rect),
    }
}
```

Similarly, `handle_event` branches for hit-testing:

```rust
// In handle_event, pointer Down:
let hit = match self.display_style {
    TrackDisplayStyle::Track => self.hit_test_track(local_x, local_y),
    TrackDisplayStyle::Bar => self.hit_test_bar(local_x, local_y),
};
```

This avoids code duplication — common value logic stays shared, only rendering and hit-testing diverge.

---

# 11. Acceptance Criteria

- `TrackDisplayStyle::Track` produces identical output to current widgets (no regression).
- `TrackDisplayStyle::Bar` renders as filled rectangle with edge handles.
- RangeSlider bar style supports center-drag (slide entire range).
- Center-drag preserves gap, clamps at domain edges.
- Anchor snap works on edge-resize, not center-drag.
- ProgressBar and BusyIndicator bar style renders with thicker visual presence.
- Theme geometry provides density-aware bar dimensions.

---

# 12. Non-Goals

- Vertical orientation (horizontal only at this RFC level).
- Custom handle rendering (e.g., arrows, custom shapes).
- Animated style transitions (style is construction-time only).
- Combined Track+Bar hybrid rendering.
