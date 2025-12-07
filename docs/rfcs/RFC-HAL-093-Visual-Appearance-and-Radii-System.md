# **RFC-HAL-093 — Visual Appearance & Radii System**

**RFC-HHAL-093**
**Visual Appearance & Radii System**
**Author:** Halcyon Architect
**Status:** PROPOSED
**Version:** 1.0

**Depends On:**

* RFC-HAL-072 — Declarative Widget Style System
* RFC-HAL-074 — Style Runtime Engine
* RFC-HAL-078 — Layout Transitions v1
* RFC-HAL-090 — Logical Grid & Compact Layout Rules
* RFC-HAL-092 — Unified Typography Rules

---

## **Implementation Status**

*Not implemented.*

This RFC defines Halcyon’s **canonical visual language**:

* corner radii
* shadows
* border thickness
* elevations (z-depth hierarchy)
* surface layers
* geometry anti-aliasing rules
* visual density cohesion

The goal:
**clean, compact, engineer-grade UI with distinct yet subtle visual hierarchy**, avoiding both flat “material minimalism” and heavy skeuomorphism.

---

# **1. Motivation**

Modern UI trends either:

* overshoot with excessive shadows, radii, blur (Apple, Fluent),
* or undershoot, producing flat, bland, unreadable geometry (Material Lite, Tailwind UI).

Halcyon requires:

* compact geometry
* crisp radii
* mathematically predictable borders
* extremely subtle shadows (if any)
* strict layering rules
* compatibility with GPU pipelines (R-series RFCs)

Halcyon’s look should resemble:

* clean professional IDEs
* data dashboards
* trading terminals
* engineering tools

—not websites.

---

# **2. Corner Radius System**

Halcyon defines **5 radii tokens**, all derived from the 4-unit logical grid:

| Token    | Radius (logical px) | Usage                                   |
| -------- | ------------------- | --------------------------------------- |
| **R-0**  | 0                   | pure rectangles, trees, lists, tables   |
| **R-XS** | 2                   | minimal rounding (inputs, toolbars)     |
| **R-S**  | 4                   | primary UI controls: buttons, dropdowns |
| **R-M**  | 6                   | dialog containers, highlights           |
| **R-L**  | 8                   | large panels, overlays, popovers        |

### Rules:

1. Radius must **never** break the spacing grid.
2. Radius must be **strictly tied** to density mode (see HAL-091).
3. Large radii are **rare**, to maintain compact visual language.

R-0 and R-XS cover 80% of Halcyon.

---

# **3. Borders**

Halcyon uses **mathematically balanced border thicknesses**:

| Token   | Thickness    | Usage                                        |
| ------- | ------------ | -------------------------------------------- |
| **B-0** | 0 px         | minimal mode, separators handled by contrast |
| **B-1** | 1 px logical | primary border for inputs/buttons            |
| **B-2** | 2 px logical | focus states, strong containers              |

Borders scale with DPI:

```
physical_border_px = logical_border_px * dpi_scale
```

But must snap to **physical pixel grid**—no fractional raster width.

---

# **4. Shadow Model**

Halcyon avoids heavy shadows entirely.

### Core Principles:

1. Shadows must never dominate layout.
2. Shadows must be barely perceptible.
3. Zero blur unless required for hierarchy.
4. No colored shadows.

### Standard Elevation Levels:

| Level   | Offset | Blur | Opacity | Usage                            |
| ------- | ------ | ---- | ------- | -------------------------------- |
| **Z-0** | 0      | 0    | 0       | base layer (panels, backgrounds) |
| **Z-1** | (0,1)  | 3    | 10–15%  | popover, dropdown                |
| **Z-2** | (0,2)  | 6    | 15–20%  | modal shadows                    |
| **Z-3** | (0,4)  | 12   | 20–25%  | rarely used                      |

All shadows expressed in logical units.

Shadows must render through GPU pipelines (R-series), not CPU.

---

# **5. Surfaces & Layering**

Halcyon uses **3 surface tones**:

1. **Surface-0** — base window background
2. **Surface-1** — panels, inspectors
3. **Surface-2** — overlays, popups

Contrast is minimal:
Δ ~ 2–6% luminance difference.

This stabilizes compact UIs and avoids “visual noise”.

---

# **6. Interaction States**

Interaction elements (inputs, buttons, toggles) use consistent state model:

### Focus

* border B-2
* optional inner glow 1px at 20% opacity
* no shift in layout

### Hover

* 4–8% surface brighten/darken
* no movement
* no heavy shadows

### Pressed

* surface shift −4%
* optional inset highlight

This produces crisp, stable geometry without over-animation.

---

# **7. Geometry Anti-Aliasing Rules**

To avoid artifacts on compact UI:

### 7.1 Radii

Radii must be:

* rasterized through shader AA
* blended within 1 logical pixel
* never use CPU-side masks

### 7.2 Lines

Lines = always **1 logical px**, snapped to physical pixel.

### 7.3 Curves

Curved geometry follows GPU path rendering (R-series).

---

# **8. Integration With Density Modes**

Visual tokens adapt according to RFC-HAL-091:

| Mode            | Radius           | Border          | Shadow                    |
| --------------- | ---------------- | --------------- | ------------------------- |
| **Compact**     | slightly reduced | same thickness  | minimal shadows           |
| **Balanced**    | standard         | standard        | standard                  |
| **Comfortable** | increased radii  | thicker borders | slightly stronger shadows |

But core geometry relationships must remain unchanged.

---

# **9. Integration With Theme System**

Tokens become part of theme definition:

```
theme.radii.s
theme.borders.primary
theme.shadows.dropdown
theme.surface.level_1
```

Theme inheritance ensures:

* light/dark palettes remain consistent
* custom themes cannot break geometry

---

# **10. Implementation Plan**

### Phase 1 — Token Definition

Define:

* radius tokens
* border tokens
* surface palette
* elevation levels

### Phase 2 — Engine Integration

Integrate tokens into:

* layout engine (for padding clipping rules)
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

### Phase 4 — Visual QA

Validate:

* pixel snapping
* AA edges
* blur vs DPI consistency
* multi-window rendering
