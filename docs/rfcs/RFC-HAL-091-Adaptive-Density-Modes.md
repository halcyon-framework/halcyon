# **RFC-HAL-091 — Adaptive Density Modes**

**RFC-HAL-091**
**Adaptive Density Modes**
**Author:** Halcyon Architect
**Status:** PROPOSED
**Version:** 1.0

**Depends On:**

* RFC-HAL-008 Layout Engine
* RFC-HAL-012 Theming System
* RFC-HAL-072 Declarative Widget Style System
* RFC-HAL-090 Logical Grid & Compact Layout Rules

---

## **Implementation Status**

Not implemented.

Defines UI density modes:

* **Compact**
* **Balanced**
* **Comfortable**

Based on token scaling, typography multipliers, and control geometry presets.

---

# **1. Motivation**

Users work on different:

* monitor sizes
* DPI densities
* physical distances from screen
* professional tasks

Trading terminals require *dense* layouts.
Touch-oriented settings require *comfort*.

A single global UI scale is insufficient.
We need **density-aware design tokens** that reshape spacing, typography, and control sizes proportionally.

---

# **2. Density Modes Overview**

### **Modes**

1. **Compact** — maximum information density
2. **Balanced** — default Halcyon mode
3. **Comfortable** — relaxed spacing, larger tap areas

### **Token Scaling**

Each mode defines multipliers over Logical Grid tokens:

| Mode            | XS  | S   | M   | L   | XL  |
| --------------- | --- | --- | --- | --- | --- |
| **Compact**     | 1.0 | 1.0 | 0.9 | 0.9 | 0.9 |
| **Balanced**    | 1.0 | 1.0 | 1.0 | 1.0 | 1.0 |
| **Comfortable** | 1.2 | 1.3 | 1.3 | 1.4 | 1.5 |

Spacing smoothly adapts without redesigning the UI.

---

# **3. Typography Scaling**

Typography uses adaptive multipliers:

| Mode            | Font Size | Line Height |
| --------------- | --------- | ----------- |
| **Compact**     | ×0.95     | ×0.95       |
| **Balanced**    | ×1.00     | ×1.00       |
| **Comfortable** | ×1.10     | ×1.10       |

Line height always remains tied to the 4U baseline.

---

# **4. Control Geometry**

### **Compact**

* Button height: 22–24px
* Input height: 22–24px
* Tree row: 18–20px

### **Balanced**

* Buttons: 24–28px
* Inputs: 24–28px
* Tree row: 20–22px

### **Comfortable**

* Buttons: 28–32px
* Inputs: 28–32px
* Tree row: 24–28px

---

# **5. API & Theme Integration**

```
app.set_density_mode(DensityMode::Compact);
theme.current().spacing.m; // gives adapted M value
theme.current().controls.button_height;
theme.current().text.font_size;
```

Density mode dynamically switches token sets.

---

# **6. Layout Engine Interaction**

Layout computes using **logical units**, density mode scales before final layout pass.

No widget code changes.

---

# **7. Future Extensions**

* Per-screen density mode
* Dynamic density based on window size
* Adaptive density based on DPI

---

---

# **RFC-HAL-092 — Unified Typography Rules for Halcyon UI**

**RFC-HAL-092**
**Unified Typography Rules for Halcyon UI**
**Author:** Halcyon Architect
**Status:** PROPOSED
**Version:** 1.0

**Depends On:**

* RFC-HAL-006 Text & Font System
* RFC-HAL-024 Coordinate Model
* RFC-HAL-048 Text Layout Engine
* RFC-HAL-090 Logical Grid System

---

## **Implementation Status**

Not implemented.

Defines consistent typography behavior across all of Halcyon:

* baseline grid
* font metrics normalization
* line-height rules
* scaling under DPI
* harmony with spacing tokens

---

# **1. Motivation**

Halcyon targets complex:

* trading dashboards
* editors
* inspectors
* tree-heavy UIs
* data-dense controls

Typography must be:

* tightly aligned
* pixel-perfect
* predictable on all DPI levels
* consistent across platforms
* compact but readable

---

# **2. Baseline Grid: 4U (4 logical px)**

Every font in Halcyon snaps to a **4U baseline**.

### Rules:

1. **Line height must be a multiple of 4U**
2. **Baseline offset is normalized**
3. **Descender zone always aligns to the grid**

Typical:

```
FontSize 13px → LineHeight 16px
FontSize 14px → LineHeight 20px
FontSize 12px mono → LineHeight 16px
```

This ensures perfect vertical rhythm.

---

# **3. Typography Tokens**

Halcyon defines type tokens similar to spacing tokens:

| Token | Size | LineHeight |
| ----- | ---- | ---------- |
| T-XS  | 11px | 14px       |
| T-S   | 12px | 16px       |
| T-M   | 13px | 16px       |
| T-L   | 14px | 20px       |
| T-XL  | 16px | 24px       |

(Values expressed in **logical px**.)

---

# **4. DPI Behavior**

Typography scaling is isolated:

```
physical_font_size = logical_font_size * dpi_scale
```

Line-height scaling is derived from logical space.

No blur, no pixel rounding artifacts, no sub-pixel jitter.

---

# **5. Optical Margin Rules**

Key typographic refinements:

1. Labels align optically with controls
2. Paragraphs use a consistent leading trim
3. Icons align to text baselines
4. Text in buttons / tags uses corrected vertical centering

---

# **6. Interaction With Layout Tokens**

Examples:

* Label → Input spacing = **S** = 6U
* Heading → Paragraph = **M** = 10U
* Multi-line paragraph → Block = **L** = 16U

Typography integrates directly with spacing hierarchy.

---

# **7. Control Text Placement**

For inputs, dropdowns, buttons:

```
Vertical padding = XS (4U)
Horizontal padding = S (6U)
Text baseline must center optically within control geometry
```

Typography and spacing never conflict.

---

# **8. Font Rendering Consistency**

Unified rules for:

* Subpixel rasterization
* LCD-AA vs grayscale
* SDF fusion (future)
* macOS CoreText vs Windows DirectWrite parity
* glyph metrics rounding to avoid jitter

---

# **9. Future Extensions**

* Typography themes
* Variable font support
* Optical sizing rules for large typographic scales
