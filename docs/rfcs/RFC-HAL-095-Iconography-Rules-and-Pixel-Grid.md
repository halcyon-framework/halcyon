# **RFC-HAL-095 — Iconography Rules & Pixel Grid Alignment**

**RFC-HAL-095**
**Iconography Rules & Pixel Grid Alignment**
**Author:** Halcyon Architect
**Status:** PROPOSED
**Version:** 1.0

**Depends On:**

* RFC-HAL-072 — Declarative Widget Style System
* RFC-HAL-074 — Style Runtime Engine
* RFC-HAL-090 — Logical Grid & Compact Layout Rules
* RFC-HAL-091 — Adaptive Density Modes
* RFC-HAL-092 — Unified Typography Rules
* RFC-HAL-094 — Component Geometry Specification

---

## **Implementation Status**

*Not implemented.*

This RFC defines the **canonical icon system for Halcyon**, including:

* pixel grid
* icon sizes
* stroke weight
* DPI strategy
* alignment rules
* contextual icon geometry (in lists, buttons, inspectors, trees)
* color logic

This ensures that Halcyon avoids all common iconography failures:

* blurry icons
* misaligned baselines
* inconsistent weights
* fuzzy outlines at fractional DPI
* oversized or “floaty” icon placement
* platform inconsistencies

---

# **1. Motivation**

Professional UI uses icons as **functional glyphs**, not decorative artwork.

Halcyon must be:

* compact
* extremely crisp
* pixel-aligned
* DPI-correct
* visually balanced with typography
* consistent across controls and densities

Inconsistent iconography is one of the fastest ways to make an otherwise clean UI look amateurish.
This RFC defines the **mathematical and optical rules** for all icons.

---

# **2. Pixel Grid Alignment**

Halcyon icons follow a strict pixel grid:

```
1 logical px @ 96 DPI → becomes physical px via DPI scale  
All strokes must snap to physical-pixel centers
```

Rules:

1. **Odd-sized icons use centered strokes**
   (e.g., 13px icon → 1px stroke centered on pixel grid)

2. **Even-sized icons use boundary-aligned strokes**
   (14px icon → stroke sits exactly on pixel grid edges)

3. **No fractional stroke widths** allowed in physical pixels
   (prevents blur)

4. **SVG/icon source is normalized** before raster or SDF transform.

---

# **3. Icon Size Tokens**

Halcyon defines canonical icon sizes:

| Token    | Logical Size | Usage                                 |
| -------- | ------------ | ------------------------------------- |
| **I-XS** | 10 px        | ultra-compact UI, dense lists         |
| **I-S**  | 12 px        | tree icons, small buttons, checkmarks |
| **I-M**  | 14 px        | default UI icon size                  |
| **I-L**  | 16 px        | headings, inspector sections          |
| **I-XL** | 18–20 px     | large popovers, dashboards            |

**I-M (14px)** is the primary Halcyon size.

This makes Halcyon more compact than Material (24px) or Fluent (20px).

---

# **4. Stroke Weight**

Canonical stroke weights:

| Icon Size | Stroke  |
| --------- | ------- |
| 10px      | 1.0 px  |
| 12px      | 1.0 px  |
| 14px      | 1.25 px |
| 16px      | 1.25 px |
| 20px      | 1.5 px  |

Stroke weight must match:

* button border thickness
* input border thickness
* typography weights (T-M text looks correct next to 1.25px stroke)

---

# **5. DPI Behavior**

Icons scale via:

```
physical_px = logical_px * dpi_scale
stroke_width also scales
snap-to-pixel always applied
```

For SDF icons:

* glyphs generated at multiple scales
* chosen glyph is nearest to target DPI
* shader AA preserves crispness

For raster icons:

* variants required: 1x, 2x, 3x
* loader selects closest

Halcyon tolerates no fuzzy icons.

---

# **6. Icon Alignment Rules**

Icons visually align to:

1. **Typography baseline** (when inline with text)
2. **Optical vertical center** (when in buttons or standalone)
3. **Grid-based offsets** (for list/tree rows)

Baseline alignment example:

```
text baseline = 0
icon's optical center = baseline - (x_height / 2)
```

Halcyon uses optical center alignment, *not* bounding-box alignment.

---

# **7. Placement in Controls**

## **7.1 Buttons**

Rules:

* icon before text: gap = XS (4U)
* icon-only button: padding = S (6U), icon centered
* icon size = I-S or I-M depending on button size
* icon must not visually overpower text

Compact mode:

```
prefer I-S (12px)
```

Balanced & Comfortable:

```
I-M (14px) standard
```

---

## **7.2 Inputs**

Use only small icons (I-XS or I-S):

* clear button
* dropdown arrow
* search icon

Placed inside border:

* right padding = S
* baseline-aligned

---

## **7.3 Lists**

Row height = 18–22px → icon must be:

```
I-S (12px)
```

Gap:

```
icon → text = XS (4U)
```

Icons snap to row vertical center on baseline grid.

---

## **7.4 Tree Views**

Same as lists with additions:

* optional expand/collapse chevron
* chevron size = 10–12px
* align chevron to icon
* icon uses I-S (12px)

Indentation = 12U (from RFC-HAL-094).

---

## **7.5 Inspector Panels**

Section headers:

```
icon = I-M (14px)
gap = S (6U)
```

Property rows:

```
icon = I-XS or none
```

---

# **8. Color Model for Icons**

Icons must follow the theme’s semantic color tokens:

* Icon-Primary
* Icon-Secondary
* Icon-Muted
* Icon-Selected
* Icon-Error
* Icon-Warning
* Icon-Success

Opacity rules:

* secondary icons = 70–80% opacity
* disabled icons = 40–50%
* hovered icons = +5–8% luminance

No colored icons except semantic uses.

---

# **9. Interaction States**

* hover → slight contrast change (Δ~6%)
* active → ~10% darker base
* selected → theme-specific accent color
* disabled → lower opacity

Always avoid:

* large glows
* animated shifts
* blurred focus halos

Consistency is key.

---

# **10. Integration with Theme System**

Tokens accessible:

```
theme.icons.size_m
theme.icons.stroke_m
theme.icons.color_primary
theme.icons.color_muted
theme.icons.dpi_strategy
```

Widget geometry pulls these automatically; no widget may override them manually.

---

# **11. Implementation Plan**

### Phase 1 — Define Tokens

Add:

* size tokens
* stroke tokens
* alignment rules
* DPI strategy

### Phase 2 — Asset Pipeline

Implement:

* SDF generator
* multi-DPI raster loader
* optical centering metadata

### Phase 3 — Widget Integration

Refactor:

* button
* input
* list
* tree
* inspector
* toolbar
* ribbon

### Phase 4 — Pixel QA

Test:

* DPI 1.0, 1.25, 1.5, 2.0, 3.0
* zoom transitions
* baseline alignment
* stroke weight retention
