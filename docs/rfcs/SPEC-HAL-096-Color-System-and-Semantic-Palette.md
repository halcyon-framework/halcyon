# **SPEC-HAL-096 — Color System & Semantic Palette**

**SPEC-HAL-096**
**Color System & Semantic Palette**
**Author:** Halcyon Architect
**Status:** PROPOSED
**Version:** 2.0

**Depends On:**

* SPEC-HAL-072 — Declarative Widget Style System
* SPEC-HAL-074 — Style Runtime Engine
* SPEC-HAL-090 — Logical Grid & Compact Layout Rules
* SPEC-HAL-091 — Adaptive Density Modes
* SPEC-HAL-093 — Visual Appearance & Radii System
* SPEC-HAL-095 — Iconography Rules & Pixel Grid Alignment

---

## **Implementation Status**

*Not implemented.*

This SPEC defines Halcyon's **complete color model**:

* surface hierarchy
* semantic color roles
* contrast logic
* disabled-state rules
* accent mapping
* neutral tones
* elevation-aware shading
* theme inheritance
* **reference palette values**
* **z-index layering scale**
* **scrollbar theming**
* **border semantic colors**

This SPEC ensures Halcyon UI avoids modern color-system failures:

* low-contrast typography
* unreadable muted colors
* inconsistent accents
* broken light/dark themes
* uncontrolled saturation

Color in Halcyon is **functional, structured, and minimalistic**, matching its engineering character.

---

# **1. Motivation**

Color is not decoration — it is a **semantic tool**.

Halcyon targets:

* dashboards
* IDE-grade layouts
* inspectors
* trading terminals
* dense hierarchical UI
* complex dataflows

Therefore the color system must be:

* minimal
* contrast-stable
* mathematically predictable
* themeable
* expressive in states (hover, active, selected)
* safe for accessibility

Colors must never:

* distract,
* overpower geometry,
* reduce readability,
* break compact design language.

---

# **2. Surface Hierarchy**

Halcyon defines surfaces as **layers**, with minimal contrast between them.

### **Surface-0 — Base Background**

The root window/canvas background.
Used in:

* main content areas
* scroll regions
* empty states

### **Surface-1 — Primary Panels**

Used for:

* sidebars
* inspectors
* input panels
* docked tool windows

Contrast relative to Surface-0:

```
Δ luminance = ±2–4%
```

### **Surface-2 — Elevated Surfaces**

Used for:

* popovers
* dropdown menus
* floating tool windows
* context menus

Contrast:

```
Δ luminance = ±4–6%
```

### **Surface-3 — Modal Overlays**

Deeper contrast for emphasis.

```
Δ luminance = ±8–10%
```

### **Surface-Content — Input & Data Surfaces**

Used for:

* text fields
* text areas
* list rows (default state)
* table cells
* tree rows
* editable content regions

A softer "paper-white" tone that reduces eye strain for reading and editing surfaces.

Contrast relative to Surface-0:

```
Δ luminance = ±1–2% (subtle warmth)
```

### **Surface-Chrome — Window Frame**

Used for:

* title bar
* window border
* toolbar backgrounds
* status bar

Typically the darkest (dark theme) or lightest (light theme) surface.

No bright backgrounds, no color noise.

---

# **3. Semantic Color Tokens**

Halcyon adopts a **strict semantic color palette**.
Widgets and themes must use semantic roles, never raw RGB.

### **3.1 Typography**

| Token              | Role                              |
|--------------------|-----------------------------------|
| **Text-Primary**   | Body text, data, labels           |
| **Text-Secondary** | Hints, metadata, descriptions     |
| **Text-Muted**     | Disabled text, placeholders       |
| **Text-Inverse**   | Text on accent backgrounds        |

Rules:

* Primary must exceed WCAG AA contrast (≥ 4.5:1) on its surface.
* Secondary = Primary × 0.70–0.75 luminance.
* Muted = Primary × 0.45–0.55 luminance.
* Inverse used only on accent-colored backgrounds.

---

### **3.2 Icons**

Icons bind to:

| Token              | Role                              |
|--------------------|-----------------------------------|
| **Icon-Primary**   | Default icon color                |
| **Icon-Secondary** | De-emphasized icons               |
| **Icon-Muted**     | Disabled icons                    |
| **Icon-Accent**    | Active/selected state icons       |

Icon alignment and weight defined in SPEC-HAL-095.

---

### **3.3 Borders**

| Token              | Role                                        |
|--------------------|---------------------------------------------|
| **Border-Subtle**  | Panel dividers, inactive separators         |
| **Border-Default** | Input fields, buttons, containers           |
| **Border-Strong**  | High-contrast borders, active containers    |
| **Border-Focus**   | Keyboard focus indicator                    |

Border thickness defined in SPEC-HAL-093.

---

### **3.4 Accents**

Must be limited to **one primary accent hue** per theme.

Accent roles:

| Token                | Role                                   |
|----------------------|----------------------------------------|
| **Accent-Primary**   | Primary actions, active selections     |
| **Accent-Hover**     | Hover state on primary actions         |
| **Accent-Muted**     | Subtle selection backgrounds           |
| **Accent-Background**| Tinted surface for selected regions    |

Accent must be:

* high-contrast
* non-saturated enough for engineer UI
* readable on dark/light themes
* not neon or fluorescent

Avoid Material-style oversaturation.

---

### **3.5 Semantic States**

| Token       | Usage                        |
|-------------|------------------------------|
| **Success** | Confirmations, valid states  |
| **Warning** | Thresholds, caution          |
| **Error**   | Failed states, invalid input |
| **Info**    | Neutral information          |

State colors must:

1. Never overpower accent colors.
2. Stay strictly within balanced saturation.
3. Not be used for decoration.
4. Maintain 4.5:1 contrast where applicable.

---

# **4. Interaction Colors**

### **4.1 Hover**

```
surface ± 4–6% luminance
text unchanged
border brighter/darker by 6%
```

### **4.2 Active (Pressed)**

```
surface − 6–10%
text unchanged
border darkened
```

### **4.3 Focus**

```
border = Border-Focus (B-2 thickness from SPEC-HAL-093)
no blur, no glow
```

### **4.4 Selected**

```
background = Accent-Muted
text = Text-Primary (unchanged)
optional: left edge accent bar (2px)
```

### **4.5 Disabled**

```
text     = Text-Muted @ 50% opacity
icon     = Icon-Muted @ 45% opacity
surface  = Surface-1 (no change)
border   = Border-Subtle @ 50% opacity
```

No blur.
No grayscale filter hacks.
Opacity is the canonical method.

---

# **5. Dividers & Lines**

Dividers follow exact geometry and color rules:

```
thickness = 1 logical px
color     = Border-Subtle
```

Contrary to material/web styles:

* no heavy lines
* no bold borders
* no double borders
* no shadows on dividers

The divider exists only to guide the eye, not to decorate.

---

# **6. Shadows & Elevation Colors**

Shadows are defined in SPEC-HAL-093.
Their color must be:

### Dark Theme

```
shadow_color = #000000 @ 35–45% opacity
```

### Light Theme

```
shadow_color = #000000 @ 12–20% opacity
```

No colored shadows allowed.
No inner glows except on focus states.

---

# **7. Z-Index Layering Scale**

All elevated elements must use canonical z-index tokens.

| Token            | Value | Usage                              |
|------------------|-------|------------------------------------|
| **Z-Base**       | 0     | Normal content, panels             |
| **Z-Sticky**     | 100   | Sticky headers, frozen columns     |
| **Z-Dropdown**   | 200   | Dropdowns, select menus            |
| **Z-Overlay**    | 300   | Sidesheets, floating panels        |
| **Z-Popover**    | 400   | Tooltips, context menus            |
| **Z-Modal**      | 500   | Modal dialogs                      |
| **Z-Toast**      | 600   | Notifications, toasts              |
| **Z-Debug**      | 1000  | Debug overlays (dev only)          |

Rules:

1. Widgets must not hardcode z-index values.
2. Z-index is consumed from theme tokens.
3. Nested elevated elements inherit parent z-context.

---

# **8. Scrollbar Theming**

Scrollbars must be themed consistently with the surface hierarchy.

| Token                  | Role                          |
|------------------------|-------------------------------|
| **Scrollbar-Track**    | Scrollbar background          |
| **Scrollbar-Thumb**    | Draggable thumb               |
| **Scrollbar-Thumb-Hover** | Thumb on hover             |

### Geometry

```
width  = 10 logical px (vertical)
height = 10 logical px (horizontal)
thumb-radius = R-XS (2px)
```

### Behavior

* Thumb appears on scroll or hover (configurable)
* Track may be invisible until interaction
* No arrows (modern scrollbar style)

---

# **9. Reference Palette — Dark Theme (Halcyon Dark)**

Concrete values implementing the semantic tokens above.

### **9.1 Surfaces**

| Token            | Hex       | Description                    |
|------------------|-----------|--------------------------------|
| Surface-Chrome   | `#0D0E10` | Title bar, window frame        |
| Surface-0        | `#141618` | Main canvas background         |
| Surface-Content  | `#1A1C1E` | Text fields, lists, table cells|
| Surface-1        | `#1C1E22` | Sidebars, panels               |
| Surface-2        | `#24272C` | Hover states, selected rows    |
| Surface-3        | `#2C3038` | Dropdowns, popovers, tooltips  |

### **9.2 Borders**

| Token            | Hex       |
|------------------|-----------|
| Border-Subtle    | `#2A2D33` |
| Border-Default   | `#3A3F47` |
| Border-Strong    | `#4A5058` |
| Border-Focus     | `#5A9BF0` |

### **9.3 Typography**

| Token            | Hex       |
|------------------|-----------|
| Text-Primary     | `#E8EAED` |
| Text-Secondary   | `#9DA3AE` |
| Text-Muted       | `#5C6370` |
| Text-Inverse     | `#141618` |

### **9.4 Icons**

| Token            | Hex       |
|------------------|-----------|
| Icon-Primary     | `#E8EAED` |
| Icon-Secondary   | `#9DA3AE` |
| Icon-Muted       | `#5C6370` |
| Icon-Accent      | `#5A9BF0` |

### **9.5 Accents**

| Token            | Hex       |
|------------------|-----------|
| Accent-Primary   | `#4A90D9` |
| Accent-Hover     | `#5A9FE8` |
| Accent-Muted     | `#2D4A6B` |
| Accent-Background| `#1E2A3A` |

### **9.6 Semantic States**

| Token   | Hex       |
|---------|-----------|
| Success | `#5A9E6F` |
| Warning | `#C9A035` |
| Error   | `#D45A5A` |
| Info    | `#5A8EC9` |

### **9.7 Scrollbar**

| Token                  | Hex       |
|------------------------|-----------|
| Scrollbar-Track        | `#141618` |
| Scrollbar-Thumb        | `#3A3F47` |
| Scrollbar-Thumb-Hover  | `#4A5058` |

---

# **10. Reference Palette — Light Theme (Halcyon Light)**

### **10.1 Surfaces**

| Token            | Hex       | Description                    |
|------------------|-----------|--------------------------------|
| Surface-Chrome   | `#E8EAED` | Title bar, window frame        |
| Surface-0        | `#FFFFFF` | Main canvas background         |
| Surface-Content  | `#F5F6F7` | Text fields, lists, table cells|
| Surface-1        | `#F5F6F7` | Sidebars, panels               |
| Surface-2        | `#EBEDEF` | Hover states, selected rows    |
| Surface-3        | `#E0E2E5` | Dropdowns, popovers, tooltips  |

### **10.2 Borders**

| Token            | Hex       |
|------------------|-----------|
| Border-Subtle    | `#E0E2E5` |
| Border-Default   | `#C8CCD2` |
| Border-Strong    | `#A8AEB8` |
| Border-Focus     | `#4A90D9` |

### **10.3 Typography**

| Token            | Hex       |
|------------------|-----------|
| Text-Primary     | `#1C1E22` |
| Text-Secondary   | `#5C6370` |
| Text-Muted       | `#9DA3AE` |
| Text-Inverse     | `#FFFFFF` |

### **10.4 Icons**

| Token            | Hex       |
|------------------|-----------|
| Icon-Primary     | `#1C1E22` |
| Icon-Secondary   | `#5C6370` |
| Icon-Muted       | `#9DA3AE` |
| Icon-Accent      | `#4A90D9` |

### **10.5 Accents**

| Token            | Hex       |
|------------------|-----------|
| Accent-Primary   | `#3A7BC8` |
| Accent-Hover     | `#2A6AB8` |
| Accent-Muted     | `#D8E6F5` |
| Accent-Background| `#EBF2FA` |

### **10.6 Semantic States**

| Token   | Hex       |
|---------|-----------|
| Success | `#4A8E5F` |
| Warning | `#B89025` |
| Error   | `#C44A4A` |
| Info    | `#4A7EB9` |

### **10.7 Scrollbar**

| Token                  | Hex       |
|------------------------|-----------|
| Scrollbar-Track        | `#F5F6F7` |
| Scrollbar-Thumb        | `#C8CCD2` |
| Scrollbar-Thumb-Hover  | `#A8AEB8` |

---

# **11. Theme Inheritance Model**

Every theme must provide all tokens defined in Sections 9–10.

Widgets **must not** reference raw colors.

Theme structure:

```
theme.surface.chrome
theme.surface.0
theme.surface.1
theme.surface.2
theme.surface.3

theme.text.primary
theme.text.secondary
theme.text.muted
theme.text.inverse

theme.icon.primary
theme.icon.secondary
theme.icon.muted
theme.icon.accent

theme.border.subtle
theme.border.default
theme.border.strong
theme.border.focus

theme.accent.primary
theme.accent.hover
theme.accent.muted
theme.accent.background

theme.semantic.success
theme.semantic.warning
theme.semantic.error
theme.semantic.info

theme.scrollbar.track
theme.scrollbar.thumb
theme.scrollbar.thumb_hover

theme.z.base
theme.z.sticky
theme.z.dropdown
theme.z.overlay
theme.z.popover
theme.z.modal
theme.z.toast
```

---

# **12. Color Interpolation & Animation**

When colors animate:

* interpolation must be **gamma-corrected**
* linear blending allowed only in linear color space
* never animate hue directly
* opacity fades allowed

Animations must remain subtle (≤ 100–150ms).

---

# **13. Light & Dark Theme Parity**

Rules:

1. Typography contrast must always meet AA requirements.
2. Accent priority remains identical in visual hierarchy.
3. Surfaces invert ordering but preserve Δ relationships.
4. Shadows lighten in light theme, darken in dark theme.

Dark theme accent must not glow or visually "bleed".

---

# **14. Rendering Constraints**

Color pipeline must:

* support linear blending
* output correctly in sRGB
* be consistent across Vulkan / DX12 / Metal / GL
* avoid color banding in low-contrast surfaces
* allow theme-driven LUT for future HDR work

---

# **15. Implementation Plan**

### **Phase 1 — Token Foundation**

Define all semantic tokens in theme engine.

### **Phase 2 — Reference Palettes**

Implement Halcyon Dark and Halcyon Light as reference themes.

### **Phase 3 — Widget Integration**

Refactor UI to use semantic tokens exclusively.

### **Phase 4 — Z-Index Integration**

Ensure all elevated elements consume z-index tokens.

### **Phase 5 — Scrollbar Implementation**

Implement themed scrollbars across all scrollable containers.

### **Phase 6 — Rendering**

Ensure linear blending in shader pipelines.

### **Phase 7 — QA**

Check:

* readability
* cross-platform consistency
* AA compliance
* color stability during animations
* z-index stacking correctness
