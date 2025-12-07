# **RFC-HAL-094 — Component Geometry & Layout Rules (Unified Edition)**

**RFC-HAL-094**
**Component Geometry & Layout Rules (Unified Edition)**
**Author:** Halcyon Architect
**Status:** PROPOSED
**Version:** 2.0 (Supersedes all previous versions)

**Depends On:**

* RFC-HAL-008 — Layout Engine
* RFC-HAL-024 — Coordinate Model
* RFC-HAL-072 — Declarative Widget Style System
* RFC-HAL-090 — Logical Grid & Compact Layout Rules
* RFC-HAL-091 — Adaptive Density Modes
* RFC-HAL-092 — Unified Typography Rules
* RFC-HAL-093 — Visual Appearance & Radii System
* RFC-HAL-095 — Iconography & Pixel Grid Alignment
* RFC-HAL-096 — Color System & Semantic Palette
* RFC-HAL-097 — Motion & Micro-Animation Rules
* RFC-HAL-099 — Input Precision & Interaction Model
* RFC-HAL-100 — Widget Interaction State Machine

---

# **Implementation Status**

*Not implemented.*

This unified RFC defines the **canonical geometry system** for Halcyon’s interactive components.
It specifies:

* minimum component sizes
* padding & spacing tokens
* icon–text alignment rules
* vertical rhythm & baseline alignment
* component-specific geometry (buttons, inputs, lists, trees)
* DPI behavior & pixel grid constraints
* consistency rules across density modes
* integration with typography, iconography, motion, and the interaction model

This RFC is the **single source of truth** for all geometry-related decisions.

---

# **1. Geometry Philosophy**

Halcyon follows three principles:

### **1. Compactness**

Controls must occupy minimal space while preserving legibility and precision.

### **2. Precision**

All geometry must align to the logical grid and pixel grid after scaling.

### **3. Predictability**

All components must feel visually “related” by sharing:

* a consistent baseline
* consistent padding
* consistent border thickness
* consistent internal spacing
* consistent icon sizing
* consistent radii

UI should look engineered, not ornamental.

---

# **2. Layout Tokens**

Defined in RFC-HAL-090.

### **Padding Tokens**

```
P-XS = 4U
P-S  = 6U
P-M  = 8U
P-L  = 10U
```

### **Spacing Tokens**

```
S-XS = 4U
S-S  = 6U
S-M  = 8U
```

### **Corner Radii**

(From RFC-HAL-093)

```
R-S = 2 px
R-M = 3 px
R-L = 4 px
```

Default for controls: **R-M**.

---

# **3. Baseline & Typography Alignment**

From RFC-HAL-092:

* All text aligns to the universal baseline grid.
* First line in multiline fields aligns to the same baseline.
* Icons align using **optical centering relative to the text baseline**, not bounding-box centering.

This ensures geometric silence across controls.

---

# **4. Buttons**

### **4.1 Minimum Heights**

```
compact: 24 px
standard: 28 px
```

### **4.2 Padding**

```
horizontal = P-S
vertical = derived from min-height and baseline alignment
```

### **4.3 Icon + Text**

```
icon_size = I-S or I-M
icon_to_text_spacing = S-XS
```

### **4.4 Icon-only Buttons**

```
width = height
icon centered
no internal text padding
```

### **4.5 Visual Rules**

* border = 1 px
* radius = R-M
* pressed offset = 1–2 px (optical only)
* hover/press/active states follow 097 + 100

---

# **5. Input Fields**

### **5.1 Minimum Heights**

```
compact: 22–24 px
standard: 26–28 px
```

### **5.2 Padding**

```
left  = P-S
right = P-S
vertical = P-XS
```

### **5.3 Icons (clear, dropdown arrow)**

```
icon_size = I-XS or I-S
icon aligned to baseline
right padding increased accordingly
```

### **5.4 Border & Radius**

```
border = 1 px
radius = R-M
```

Disabled state reduces opacity (per 096 + 100).

---

# **6. Checkbox, Radio, Switch Geometry**

### **Checkbox**

```
box_size: 14 px
stroke: 1.25 px
radius: R-S
checkmark_icon: 10 px
```

### **Radio**

```
outer_diameter: 14 px
inner_dot: 6 px
stroke: 1 px
```

### **Switch**

```
track: 28 × 14 px
thumb: 12 px circle
padding: 1 px
```

Motion = opacity/position only (097). No scale.

---

# **7. List Rows**

### **7.1 Row Height**

```
compact: 18–20 px
standard: 22–24 px
```

### **7.2 Padding**

```
horizontal = P-S
vertical   = P-XS
```

### **7.3 Icons**

```
size = I-S
icon_to_text_spacing = S-XS
```

### **7.4 Selection Geometry**

* selection background color (96)
* optional 1 px accent outline

---

# **8. Tree Rows**

Extends list geometry.

### **8.1 Indentation**

From RFC-HAL-094 original:

```
indent_per_level = 12U
```

### **8.2 Expand/Collapse Icon**

```
size = 10–12 px
alignment = vertical optical center
```

---

# **9. Toolbars & Heading Bars**

### **9.1 Height**

```
compact: 24 px
standard: 28 px
```

### **9.2 Padding**

```
horizontal = P-S
```

### **9.3 Toolbar Buttons**

```
icon_size = I-S
icon_spacing = S-XS
```

### **9.4 Dividers**

```
thickness = 1 px
luminance_shift = ±8%
```

---

# **10. Multiline Components**

### **Text Areas**

* first line aligns to baseline
* padding:

```
horizontal = P-S
vertical = P-S
```

### **Multiline List Items**

* typography follows 092
* secondary lines use `Text-Secondary` or `Text-Muted` from 096

---

# **11. DPI & Pixel Grid Rules**

All component geometry must resolve cleanly after DPI scaling.

### **11.1 Pixel Snap**

```
physical_px = round(logical_px * dpi_scale)
```

### **11.2 Borders**

Always integer physical pixels.

### **11.3 Icons**

Must use the DPI variant selected by the iconography system (095).

### **11.4 Text**

Baseline alignment must remain stable under all DPI scales.

---

# **12. Declarative Tokens (Style System Integration)**

Examples:

```
component.button.height = 28px
component.button.padding_h = P-S
component.button.radius = R-M

component.input.icon_size = I-S
component.input.padding_h = P-S

component.list.row_height = 20px
component.list.icon_size = I-S
```

Widgets **must not** introduce ad-hoc geometry out of spec.

---

# **13. Implementation Plan**

### **Phase 1 — Merge Token Definitions**

Unify the geometry and spacing definitions across the layout engine.

### **Phase 2 — Widget Integration**

Refactor all:

* buttons
* inputs
* lists
* trees
* toolbars
* checkboxes
* radios
* switches

To use the canonical geometry tokens.

### **Phase 3 — DPI QA**

Test:

* fractional DPI (125%, 150%, 175%)
* 2×, 3× scaling
* multi-monitor differences

### **Phase 4 — Visual QA**

Confirm:

* crisp borders
* correct baseline alignment
* stable hover/press offsets
* proper icon alignment
