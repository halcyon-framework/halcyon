# **SPEC-HAL-093 — Visual Appearance & Radii System**

**SPEC-HAL-093**
**Visual Appearance & Radii System**
**Author:** Halcyon Architect
**Status:** PROPOSED
**Version:** 2.0

**Depends On:**

* SPEC-HAL-072 — Declarative Widget Style System
* SPEC-HAL-074 — Style Runtime Engine
* SPEC-HAL-078 — Layout Transitions v1
* SPEC-HAL-090 — Logical Grid & Compact Layout Rules
* SPEC-HAL-092 — Unified Typography Rules

---

## **Implementation Status**

*Not implemented.*

This SPEC defines Halcyon's **canonical visual language**:

* corner radii
* shadows
* border thickness
* elevations (z-depth hierarchy)
* surface layers
* geometry anti-aliasing rules
* visual density cohesion

The goal:
**clean, compact, engineer-grade UI with distinct yet subtle visual hierarchy**, avoiding both flat "material minimalism" and heavy skeuomorphism.

---

# **1. Motivation**

Modern UI trends either:

* overshoot with excessive shadows, radii, blur (Apple, Fluent),
* or undershoot, producing flat, bland, unreadable geometry (Material Lite, web frameworks).

Halcyon requires:

* compact geometry
* crisp radii
* mathematically predictable borders
* extremely subtle shadows (if any)
* strict layering rules
* compatibility with GPU pipelines (R-series SPECs)

Halcyon's look should resemble:

* clean professional IDEs
* data dashboards
* trading terminals
* engineering tools

—not websites, not mobile apps.

---

# **2. Corner Radius System**

Halcyon defines **5 radii tokens**, all derived from the 4-unit logical grid:

| Token    | Radius (logical px) | Usage                                      |
|----------|---------------------|--------------------------------------------|
| **R-0**  | 0                   | Pure rectangles: tables, trees, list rows  |
| **R-XS** | 2                   | Minimal rounding: inputs, toolbar buttons  |
| **R-S**  | 3                   | Primary controls: buttons, dropdowns, tags |
| **R-M**  | 4                   | Containers, cards, dialog bodies           |
| **R-L**  | 6                   | Maximum radius: popovers, floating panels  |

### Rules:

1. **Radius must never exceed 6 logical px.** Larger radii break compact visual language.
2. Radius must be **strictly tied** to density mode (see HAL-091).
3. Large radii (R-M, R-L) are **rare** — reserved for floating/overlay elements.
4. Nested elements use **equal or smaller** radii than their parent.

**R-0, R-XS, and R-S cover 90% of Halcyon.**

### Density Mode Scaling

| Mode        | R-XS | R-S | R-M | R-L |
|-------------|------|-----|-----|-----|
| Compact     | 2    | 2   | 3   | 4   |
| Balanced    | 2    | 3   | 4   | 6   |
| Comfortable | 2    | 4   | 5   | 6   |

Radii scale modestly; they never become "pill-shaped" or "bubbly."

---

# **3. Borders**

Halcyon uses **mathematically balanced border thicknesses**:

| Token   | Thickness    | Usage                                        |
|---------|--------------|----------------------------------------------|
| **B-0** | 0 px         | Borderless mode, separators via contrast     |
| **B-1** | 1 px logical | Primary border: inputs, buttons, panels      |
| **B-2** | 2 px logical | Focus states, active containers, emphasis    |

Borders scale with DPI:

```
physical_border_px = logical_border_px × dpi_scale
```

### Pixel Grid Snap Rule

Borders must snap to **physical pixel grid** — no fractional raster width.

```
if (physical_border_px < 1.0) → round up to 1 physical px
else → round to nearest integer
```

### Border Color Roles

Border colors are defined in SPEC-HAL-096:

* **Border-Subtle** — dividers, inactive separators
* **Border-Default** — inputs, buttons, containers
* **Border-Strong** — high-contrast, active containers
* **Border-Focus** — keyboard focus indicator

---

# **4. Shadow Model**

Halcyon avoids heavy shadows entirely.

### Core Principles:

1. Shadows must never dominate layout.
2. Shadows must be barely perceptible.
3. Zero blur on base-level elements.
4. No colored shadows.
5. Shadows exist only for **floating elements** (Z-Dropdown and above).

### Elevation Shadow Table

| Level         | Z-Index   | Offset (x,y) | Blur | Spread | Opacity (Dark) | Opacity (Light) |
|---------------|-----------|--------------|------|--------|----------------|-----------------|
| **Base**      | Z-Base    | —            | —    | —      | —              | —               |
| **Sticky**    | Z-Sticky  | (0, 1)       | 2    | 0      | 20%            | 8%              |
| **Dropdown**  | Z-Dropdown| (0, 2)       | 4    | 0      | 30%            | 12%             |
| **Overlay**   | Z-Overlay | (0, 2)       | 6    | 0      | 35%            | 15%             |
| **Popover**   | Z-Popover | (0, 3)       | 8    | 0      | 40%            | 18%             |
| **Modal**     | Z-Modal   | (0, 4)       | 12   | 0      | 45%            | 20%             |

All values in logical units. Shadow color = `#000000` at specified opacity.

### Shadow Rendering

Shadows must render through GPU pipelines (R-series), not CPU.
Gaussian blur kernel size derived from blur value.

---

# **5. Surfaces & Layering**

Halcyon uses **5 surface tones** (defined in SPEC-HAL-096):

| Surface        | Role                                    |
|----------------|-----------------------------------------|
| Surface-Chrome | Window frame, title bar, status bar     |
| Surface-0      | Main canvas, editor background          |
| Surface-1      | Panels, sidebars, inspectors            |
| Surface-2      | Hover states, selected rows             |
| Surface-3      | Floating: dropdowns, popovers, tooltips |

Contrast is minimal:
Δ ~ 2–6% luminance difference between adjacent levels.

This stabilizes compact UIs and avoids "visual noise."

---

# **6. Interaction States**

Interaction elements (inputs, buttons, toggles) use consistent state model:

### 6.1 Default

```
background = Surface-1 or transparent
border     = Border-Default (B-1)
text       = Text-Primary
```

### 6.2 Hover

```
background = Surface-2 (4–6% shift)
border     = Border-Default (6% brighter/darker)
text       = Text-Primary (unchanged)
```

No movement. No shadows added on hover.

### 6.3 Focus (Keyboard)

```
border     = Border-Focus (B-2 thickness)
background = unchanged
```

Focus is indicated by border only — no glows, no outlines offset from element.

### 6.4 Active (Pressed)

```
background = Surface-2 shifted −4%
border     = Border-Default (darkened)
```

Optional: 1px visual inset (optical, no layout shift).

### 6.5 Selected

```
background = Accent-Muted
border     = Border-Default or Accent-Primary
text       = Text-Primary
```

### 6.6 Disabled

```
background = Surface-1 (unchanged)
border     = Border-Subtle @ 50% opacity
text       = Text-Muted @ 50% opacity
icon       = Icon-Muted @ 45% opacity
```

Disabled elements remain in place; they do not visually "recede" via blur or grayscale.

---

# **7. Geometry Anti-Aliasing Rules**

To avoid artifacts on compact UI:

### 7.1 Rounded Corners

Radii must be:

* rasterized through shader-based AA
* blended within 1 logical pixel
* never use CPU-side masks or stencil hacks

### 7.2 Lines & Borders

Lines = always **1 logical px**, snapped to physical pixel center.

```
For 1px logical line at DPI scale 1.5:
  physical = 1.5px → round to 2px, centered on pixel grid
```

### 7.3 Curves

Curved geometry follows GPU path rendering (R-series).
Bezier curves use adaptive tessellation.

### 7.4 Subpixel Positioning

Geometry positions may be fractional in logical space.
Physical positions snap to pixel grid before rasterization.

---

# **8. Integration With Density Modes**

Visual tokens adapt according to SPEC-HAL-091:

| Mode        | Radii    | Border    | Shadow              |
|-------------|----------|-----------|---------------------|
| Compact     | Reduced  | B-1       | Minimal (−20% blur) |
| Balanced    | Standard | B-1       | Standard            |
| Comfortable | Standard | B-1 / B-2 | Standard            |

Core geometry relationships remain unchanged across modes.

---

# **9. Integration With Theme System**

Tokens become part of theme definition:

```
theme.radii.xs      // 2
theme.radii.s       // 3
theme.radii.m       // 4
theme.radii.l       // 6

theme.border.width_1  // 1 logical px
theme.border.width_2  // 2 logical px

theme.shadow.dropdown.offset
theme.shadow.dropdown.blur
theme.shadow.dropdown.opacity

theme.surface.chrome
theme.surface.0
theme.surface.1
theme.surface.2
theme.surface.3
```

Theme inheritance ensures:

* light/dark palettes remain consistent
* custom themes cannot break geometry
* density modes apply correct scaling

---

# **10. Inset & Groove Effects**

For toolbar dividers and panel separators that need subtle depth:

### Beveled Divider (Groove)

```
Line 1: 1px @ Border-Subtle (darker)
Line 2: 1px @ Surface-2 (lighter)
```

Total: 2px visual width, creates inset groove effect.
Use sparingly — only for toolbar separators and panel edges.

### Inset Button Effect (Pressed State)

```
Inner shadow: inset 0 1px 0 rgba(0,0,0,0.15)
```

Optional. Creates physical "pressed into surface" appearance.

---

# **11. Implementation Plan**

### Phase 1 — Token Definition

Define:

* radius tokens (R-0 through R-L)
* border tokens (B-0 through B-2)
* surface palette (Surface-Chrome through Surface-3)
* elevation shadow table

### Phase 2 — Engine Integration

Integrate tokens into:

* layout engine (for padding/clipping rules)
* style engine (HAL-074)
* GPU pipelines (for rounded rects, shadows)

### Phase 3 — Widgets

Update:

* button
* input
* dropdown
* tag
* popover
* modal
* tooltip
* toolbar
* panel

### Phase 4 — Visual QA

Validate:

* pixel snapping at 1.0×, 1.25×, 1.5×, 2.0×, 3.0× DPI
* AA edge quality
* blur vs DPI consistency
* multi-window rendering
* shadow opacity across themes
