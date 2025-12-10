# **RFC-HAL-092 — Unified Typography Rules for Halcyon UI**

**RFC-HAL-092**
**Unified Typography Rules for Halcyon UI**
**Author:** Halcyon Architect
**Status:** PROPOSED
**Version:** 1.0

**Depends On:**

* RFC-HAL-006 — Text & Font System
* RFC-HAL-024 — Coordinate Model
* RFC-HAL-048 — Text Layout Engine
* RFC-HAL-066 — Unified Glyph Raster Pipeline
* RFC-HAL-067 — Subpixel & SDF Text Rendering v2
* RFC-HAL-072 — Declarative Widget Style System
* RFC-HAL-090 — Logical Grid & Compact Layout Rules

**Implemented By:**

* RFC-HAL-104 — Pixel-Stable Text Metrics (physical realization of this grid)

---

## **Implementation Status**

*Not implemented.*

This RFC defines the **typographic foundation of Halcyon**, covering:

* unified baseline rhythm
* line-height rules
* font size tokens
* DPI scaling
* optical alignment
* control text placement
* cross-platform rendering consistency

Typography becomes a **first-class layout primitive**, not an afterthought.

---

# **1. Motivation**

Halcyon is an engineer-class UI system.
Typography must support:

* high-density dashboards
* tree-heavy inspectors
* data tables
* editors and terminals
* multi-window professional apps

Modern UI frameworks often fail because:

* line-height is inconsistent
* baseline grid is absent
* DPI scaling breaks geometry
* fonts jitter on animation
* text alignment is “eyeballed”

Halcyon must provide a **precise, deterministic, compact typographic model** tied directly to the Logical Grid (RFC-HAL-090).

---

# **2. Baseline Grid**

Halcyon typography aligns to a **4-unit logical baseline grid**:

```
1 unit = 1 px @ 96 DPI
Baseline step = 4 units
```

### 2.1 Requirements

1. **Every line-height MUST be a multiple of 4 logical units.**
2. **Every glyph baseline MUST align to this grid in logical space.**
3. **No fractional vertical placement in logical space.**

### 2.2 Example Mappings

```
13px font → 16px line-height (4×4)
14px font → 20px line-height (5×4)
16px font → 24px line-height (6×4)
```

### 2.3 Grid Benefits

This ensures:

* stable scrolling
* no "dancing text"
* predictable layout
* excellent readability in dense UI

### 2.4 Logical-Space Only Rule

Typography tokens (T-XS, T-S, T-M, etc.) operate purely in logical coordinates. They MUST NOT depend on physical pixel values, DPI scale, or device characteristics. Physical snapping is exclusively the domain of RFC-HAL-104.

### 2.5 Physical Realization (RFC-HAL-104)

Physical font metrics MUST be normalized via RFC-HAL-104 so that the actual physical ascent/descent/line-gap result in a `line_height_logical` that satisfies this grid constraint. If the font's raw metrics do not align exactly, RFC-HAL-104 defines how to snap them to the nearest acceptable value.

See RFC-HAL-104 Section 4, Rule 2 for the complete normalization algorithm.

---

# **3. Typography Tokens**

Halcyon defines canonical typographic roles:

| Token    | Logical Size | Line Height | Typical Use             |
| -------- | ------------ | ----------- | ----------------------- |
| **T-XS** | 11 px        | 12 px       | dense UIs, labels       |
| **T-S**  | 12 px        | 16 px       | inputs, sidebars, trees |
| **T-M**  | 13 px        | 16 px       | primary UI text         |
| **T-L**  | 14 px        | 20 px       | headers, inspectors     |
| **T-XL** | 16 px        | 24 px       | section titles          |

### 3.1 Token Requirements

Each token (`T-XS`, `T-S`, `T-M`, etc.) defines:

* `font_size_logical` — the font size in logical px
* `line_height_logical` — which MUST be a multiple of 4 logical px

### 3.2 Principles

* All line-heights MUST snap to 4-unit grid
* All sizes expressed in **logical px**
* Always DPI-adjusted via Coordinate Model (RFC-HAL-024)

### 3.3 Mixed Font Handling

When fallback fonts (emoji, symbols, alternate scripts) are used within a typography token context, the `line_height_logical` MUST NOT change. Fallback glyphs adjust their internal positioning within the established line box but do not alter the grid.

### 3.4 Ephemeral Layout Rule

Typography tokens MUST NOT store shaped runs, paragraph layouts, or cached line metrics across frames. All shaped/layout data is ephemeral per RFC-HAL-002.

---

# **4. DPI Behavior**

Typography is not raster-scaled by Halcyon.
Fonts follow:

```
physical_font_px = logical_font_px * dpi_scale
physical_line_height = logical_line_height * dpi_scale
```

Where:

```
dpi_scale = monitor_dpi / 96
```

This guarantees:

* no blurry glyphs
* no off-grid placement
* consistent rhythm across high-density displays
* identical proportions across systems

---

# **5. Cross-Platform Rendering Rules**

Halcyon UI must produce **identical geometry** on:

* DirectWrite (Windows)
* CoreText (macOS)
* FreeType (Linux/BSD)

### Requirements:

1. **Glyph metrics are normalized.**
   Differences in ascent/descent are unified in logical space.

2. **Baseline offset is platform-independent.**
   CoreText’s optical baseline and DirectWrite’s mathematical baseline converge.

3. **Subpixel and grayscale rasterization adhere to a unified contrast profile.**

4. **Text shaping uses the same HarfBuzz path across all platforms.**

5. Layout engine consumes **logical metrics only**, ignoring platform-specific physical ones.

This eliminates the cross-platform jitter common in Qt, GTK, and WPF.

---

# **6. Optical Margin & Alignment Rules**

Typography must visually align with UI geometry, not just mathematically.

### 6.1 Label Alignment

```
Label baseline aligns to input text baseline + optical offset
```

Ensures:

* label isn’t optically “low”
* classic desktop alignment (like Win32 inspectors)

### 6.2 Icons

Icons must:

```
align to text optical center
```

—not the pixel center.

### 6.3 Paragraphs

* leading-trim applied automatically
* no accidental extra top whitespace
* consistent bottom-trim for multi-line blocks

### 6.4 Headings

* above spacing: M token
* below spacing: S token

This creates natural vertical rhythm.

---

# **7. Control Text Placement**

Buttons, inputs, dropdowns, tags — all use consistent padding rules:

```
vertical padding = XS  (4U)
horizontal padding = S (6U)
```

Optical vertical centering:

```
text baseline is placed at (control_height - line_height) / 2 + baseline_correction
```

This prevents:

* upward text drift
* uneven perceived padding
* jitter during animated resizing

This is one of the core foundations for **pixel-perfect compact UI**.

---

# **8. Interaction With Layout System**

Typography interacts with:

**Layout Engine (HAL-008)**

* every text node provides: ascent, descent, baseline, line-height

**Spacing Tokens (HAL-090)**

* tokens use the same logical grid as typography

**Density Modes (HAL-091)**

* font sizes scale via mode multipliers
* line-height remains locked to baseline grid

**Widget System (HAL-010)**

* every widget consumes type tokens indirectly via the theme
* spacing + typography is unified in one geometry model

---

# **9. Rendering Pipeline Integration**

Typography requires:

### 9.1 Snap-to-Pixel Grid

When DPI scale is fractional (e.g. 1.25):

```
logical coords remain fractional
physical coords snap to appropriate pixel grid
```

Ensures minimal blur.

### 9.2 Baseline Grid & Physical Pixel Alignment

The baseline grid is defined in logical coordinates. When mapped to physical pixels:

1. **Block origins** are snapped to the nearest physical pixel positions as per RFC-HAL-104 Stage F.
2. **Baselines within blocks** are computed from normalized metrics and then snapped per RFC-HAL-104 Rule 5.

This snapping is **global**: it applies to all text blocks in the system, not only specific widgets.

The snapping does not violate the logical baseline grid — it aligns the grid to the actual framebuffer pixel grid for crisp rendering.

### 9.2.1 Phase Separation Rule

Baseline grid snapping is applied during Phase 4 (Layout). It MUST NOT alter widget identity resolution (Phase 3) or cause any state mutation.

### 9.3 Glyph Atlas Behavior

* Atlas always stores glyphs in physical pixels
* Changes to DPI or UI scale regenerate relevant glyphs
* Subpixel bins (RFC-HAL-066) ensure stable atlas reuse across frames
* SDF and MSDF render modes use fixed bin=Zero (RFC-HAL-067)

### 9.4 Subpixel AA Compatibility

Halcyon must support:

* grayscale AA
* LCD AA (with per-bin rasterization per RFC-HAL-067)
* SDF AA

All MUST obey baseline constraints defined in this RFC and pixel-stability rules defined in RFC-HAL-104.

---

# **10. Future Extensions**

* variable font optical sizing
* dynamic font-weight mapping
* typographic themes
* responsive typography for multi-window apps
* advanced paragraph shaping with ligature policies

---

# **Implementation Plan**

### **Phase 1 — Core Metrics**

* unify logical ascent/descent
* create typography token table
* enforce 4-unit grid in text layout

### **Phase 2 — Rendering**

* normalize baseline placement
* integrate DirectWrite/CoreText metrics
* update glyph atlas scaling

### **Phase 3 — Widget System**

* update all controls to use typography tokens
* normalize padding and label alignment

### **Phase 4 — DPI Integration**

* hook typography into HAL-024 scaling pipeline
* test 1.0×, 1.25×, 1.5×, 2×, 3× DPI

### **Phase 5 — Visual Audit**

* ensure no jitter in animated resizing
* ensure tree rows and controls align visually
