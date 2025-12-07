# **RFC-HAL-096 — Color System & Semantic Palette**

**RFC-HAL-096**
**Color System & Semantic Palette**
**Author:** Halcyon Architect
**Status:** PROPOSED
**Version:** 1.0

**Depends On:**

* RFC-HAL-072 — Declarative Widget Style System
* RFC-HAL-074 — Style Runtime Engine
* RFC-HAL-090 — Logical Grid & Compact Layout Rules
* RFC-HAL-091 — Adaptive Density Modes
* RFC-HAL-093 — Visual Appearance & Radii System
* RFC-HAL-095 — Iconography Rules & Pixel Grid Alignment

---

## **Implementation Status**

*Not implemented.*

This RFC defines Halcyon’s **complete color model**:

* surface hierarchy
* semantic color roles
* contrast logic
* disabled-state rules
* accent mapping
* neutral tones
* elevation-aware shading
* theme inheritance

This RFC ensures Halcyon UI avoids modern color-system failures:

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

The root window/background.
Used in:

* main canvases
* scroll regions
* empty states

### **Surface-1 — Primary Panels**

Used for:

* inspectors
* input panels
* sidebars
* containers

Contrast relative to Surface-0:

```
Δ luminance = ±2–4%
```

### **Surface-2 — Elevated Surfaces**

Used for:

* popovers
* dropdown menus
* floating inspectors

Contrast:

```
Δ luminance = ±4–6%
```

### **Surface-3 — Modal Overlays**

Deeper contrast for emphasis.

```
Δ luminance = ±10–12%
```

No bright backgrounds, no color noise.

---

# **3. Semantic Color Tokens**

Halcyon adopts a **strict semantic color palette**.
Widgets and themes must use semantic roles, never raw RGB.

### **3.1 Typography**

* **Text-Primary**
* **Text-Secondary**
* **Text-Muted**
* **Text-Inverse**

Rules:

* Primary must exceed WCAG AA contrast (≥ 4.5:1) on its surface.
* Secondary = Primary × 0.75 luminance.
* Muted = Primary × 0.55 luminance.
* Inverse used only on accent colors.

---

### **3.2 Icons**

Icons bind to:

* Icon-Primary
* Icon-Secondary
* Icon-Muted
* Icon-Accent

Icon alignment and weight defined in RFC-HAL-095.

---

### **3.3 Accents**

Must be limited to **one primary accent hue** per theme.

Accent roles:

* **Accent-Primary**
* **Accent-Secondary** (slightly dimmer)
* **Accent-Highlight** (for selection, active states)
* **Accent-Background** (subtle tint surfaces)

Accent must be:

* high-contrast
* non-saturated enough for engineer UI
* readable on dark/light themes
* not neon or fluorescent

Avoid Material-style oversaturation.

---

### **3.4 Semantic States**

| Token       | Usage                        |
| ----------- | ---------------------------- |
| **Success** | confirmations, good signals  |
| **Warning** | thresholds, attention        |
| **Error**   | failed states, invalid input |
| **Info**    | neutral information          |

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
surface - 6–10%
text unchanged
border darkened
```

### **4.3 Focus**

```
border = Accent-Primary (B-2 thickness)
optional 1px inner glow @ 20% opacity
```

### **4.4 Disabled**

```
text = Text-Muted @ 40–50% opacity
icon = Icon-Muted @ 40% opacity
background = Surface-0/1 shifted +2%
border = no border
```

No blur.
No grayscale filter hacks.
Opacity is the canonical method.

---

# **5. Dividers & Lines**

Dividers follow exact geometry and color rules:

```
thickness = 1 logical px
luminance shift relative to panel = ±8%
```

Contrary to material/web styles:

* no heavy lines
* no bold borders
* no double borders
* no shadows

The divider exists only to guide the eye, not to decorate.

---

# **6. Shadows & Elevation Colors**

Shadows are defined in RFC-HAL-093.
Their color must be:

```
shadow_color = #000000 @ 10–25% opacity
```

For dark themes:

```
shadow_color = #000000 @ 30–40% opacity
inset_shadow_color = #FFFFFF @ 6–10%
```

No colored shadows allowed.

---

# **7. Theme Inheritance Model**

Every theme provides:

```
surface.0
surface.1
surface.2
surface.3

text.primary
text.secondary
text.muted
text.inverse

icon.primary
icon.secondary
icon.muted
icon.accent

accent.primary
accent.secondary
accent.highlight
accent.background

semantic.success
semantic.warning
semantic.error
semantic.info
```

Widgets **must not** reference raw colors.

---

# **8. Color Interpolation & Animation**

When colors animate:

* interpolation must be **gamma-corrected**
* linear blending allowed only in linear color space
* never animate hue directly
* opacity fades allowed

Animations must remain subtle (≤ 100–150ms).

---

# **9. Light & Dark Theme Parity**

Rules:

1. Typography contrast must always meet AA requirements.
2. Accent priority remains identical in visual hierarchy.
3. Surfaces invert ordering but preserve Δ relationships.
4. Shadows lighten in dark theme to maintain perceptibility.

Dark theme accent must not glow or visually “bleed”.

---

# **10. Rendering Constraints**

Color pipeline must:

* support linear blending
* output correctly in sRGB
* be consistent across Vulkan / DX12 / Metal / GL
* avoid color banding in low-contrast surfaces
* allow theme-driven LUT for future HDR work

---

# **11. Implementation Plan**

### **Phase 1 — Token Foundation**

Define all semantic tokens in theme engine.

### **Phase 2 — Widget Integration**

Refactor UI to use semantic tokens.

### **Phase 3 — Rendering**

Ensure linear blending in shader pipelines.

### **Phase 4 — Theme Pack**

Ship:

* Halcyon Light
* Halcyon Dark
* Halcyon Dim

### **Phase 5 — QA**

Check:

* readability
* cross-platform consistency
* AA compliance
* color stability during animations
