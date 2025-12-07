# **RFC-HAL-090 — Halcyon Logical Grid System & Compact Layout Rules**

**RFC-HAL-090**
**Halcyon Logical Grid System & Compact Layout Rules**
**Author:** Halcyon Architect
**Status:** PROPOSED
**Version:** 1.0

**Depends On:**

* RFC-HAL-008 Layout Engine
* RFC-HAL-012 Theming
* RFC-HAL-024 Coordinate Model
* RFC-HAL-072 Declarative Widget Style System
* RFC-HAL-073 Composition & Nesting Model
* RFC-HAL-078 Layout Transitions v1

---

## **Implementation Status**

**Not implemented.**
This RFC defines the **canonical spacing, sizing and density system for Halcyon**, and introduces:

* Logical grid units (U4 system)
* DPI scaling rules
* Compact UI spacing tokens
* Baseline typography rules
* Hierarchical padding rules
* Window → Panel → Widget spacing pipeline

---

# **1. Motivation**

Halcyon targets **dense, professional desktop interfaces**, radically different from:

* touch-first mobile UI
* Material/Figma oversized spacing
* web frameworks with 8–12 px minimums

Halcyon’s design priorities:

1. **Compactness** — minimal empty space, efficient information density
2. **Precision** — consistent spacing, pixel-aligned geometry
3. **Scalability** — predictable behavior on HiDPI/4K/5K displays
4. **Hierarchy** — clear grouping through structured spacing
5. **Performance** — spacing must integrate cleanly with the layout engine

A unified spacing model is required so:

* widgets do not “drift” visually across platforms
* DPI scaling behaves consistently
* window layouts remain readable yet compact
* spacing decisions become automatic

---

# **2. Logical Grid System (U4)**

Halcyon does **not** use raw pixels for layout.
Instead, it uses **logical units** where:

```
1U = 1 px @ 96 DPI
```

Scaling is applied through RFC-HAL-024 (Coordinate Model):

```
physical_px = logical_px * scale_factor
```

### **Base cell: 4U (U4 Grid)**

All spacing values are multiples of **4 logical units**.

Reasons:

* ideal for compact UI
* multiples divide cleanly
* easy DPI scaling
* works with typographic baselines
* avoids bloated Material grid systems

---

# **3. Spacing Tokens**

Compact UI requires **non-linear spacing steps**.
Tokens approximate a golden-ratio progression while remaining practical.

### **Token Table**

| Token  | Value (in logical px) | Purpose                                |
| ------ | --------------------- | -------------------------------------- |
| **XS** | 4U  (≈4 px @ 96 DPI)  | minimal gaps, between simple items     |
| **S**  | 6U  (≈6 px)           | inner padding, label→input separation  |
| **M**  | 10U (≈10 px)          | window padding, block-to-block spacing |
| **L**  | 16U (≈16 px)          | major section separation               |
| **XL** | 24U (≈24 px)          | largest safe compact spacing, headings |

Tokens are used everywhere in layout and theming layers.

---

# **4. DPI Scaling Rules**

Spacing tokens are in **logical units**, not physical pixels.

Conversion:

```
physical_px = logical_px * dpi_scale
```

Where `dpi_scale` = monitor_dpi / 96.

Examples:

* 27" 4K (~163 DPI): scale ≈ 1.70
  XS=4 → 6.8 physical px
* Retina (~220 DPI): scale ≈ 2.29
  XS=4 → 9.1 physical px

Regardless of monitor, **visual proportions remain identical**.

---

# **5. Hierarchical Spacing Rules**

This is the core of the RFC:
**“What depends on what?”**
**Where do we measure spacing from?”**

Halcyon uses **closest-parent separation**, not window-root spacing.

## **5.1 Window-Level**

```
Window padding = M (10U)
```

Prevents UI from hitting the outer frame.

## **5.2 Section-Level**

Sections are major UI blocks:

* Panels
* GroupBoxes
* Card-like blocks
* Editor panes

```
Section gap = L (16U)
Section padding = S (6U)
```

## **5.3 Widget-Level**

Between widgets inside a section:

```
Widget gap = XS (4U)
Label → Input = S (6U)
Heading → Content = M (10U)
```

## **5.4 Panel Nesting Rules**

```
Parent Panel padding = S (6U)
Nested Panel separation = M (10U)
```

---

# **6. Typography Rules**

## **6.1 Baseline Grid**

All text aligns to a **4U baseline**.

For default UI font (13 px logical):

```
line-height = 16U
```

This maintains crisp vertical rhythm.

## **6.2 Text → Border Padding**

Input fields, buttons, tags:

* Horizontal: S (6U)
* Vertical: XS (4U)

---

# **7. Control Size Rules**

Compact UI means compact controls.

## **7.1 Buttons**

```
height = 22–26 logical px
horizontal padding = S (6U)
gap between buttons = XS (4U)
```

## **7.2 Inputs**

```
height = similar to buttons
inner padding = S horizontal, XS vertical
```

## **7.3 Tree Rows**

```
row-height = 18–22 logical px
indent per level = 12U
icon → text = XS (4U)
```

---

# **8. DPI & Scaling Behavior**

When UI_SCALE changes:

* layout recalculates
* typography recomputes
* glyph atlas updates
* spacing tokens remain the same in logical space
* visual proportions remain stable

No full-screen postprocess scaling is ever used.

---

# **9. Integration With Layout Engine**

Layout engine receives spacing tokens as constants:

```
spacing.xs
spacing.s
spacing.m
spacing.l
spacing.xl
```

Widgets do not hardcode numbers.

The theme system (RFC-HAL-072, HAL-074) supplies spacing tokens to:

* panels
* text fields
* buttons
* tree views
* list items
* inspectors

---

# **10. Examples (verbal mockup)**

```
[Window]
  padding: M

  [Panel]
    padding: S
    Label
    gap XS
    Input
    gap S
    Label
    gap XS
    Input

  gap L

  [Panel]
    padding: S
    [TreeView]
       row height 20U
       indent 12U
```

This yields a **compact, clean, engineer-friendly UI**.

---

# **11. Future Extensions**

* RFC-HAL-091 — Adaptive Spacing Modes (Compact / Balanced / Comfortable)
* RFC-HAL-092 — Typography Scale Harmonization
* RFC-HAL-093 — Auto Layout Margins Based on Contextual Density
