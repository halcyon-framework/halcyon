# **RFC-HAL-103: Native OS Font Adoption & SystemUI Font Model**

Cross-Platform Default Font Resolution, Fallback Rules, and Engine-Level Integration

**Status:** Design
**Author:** Daedalus

**Depends on:**

* RFC-HAL-006 — Text & Font System
* RFC-HAL-048 — Paragraph & Text Layout Engine
* RFC-HAL-049 — Font Collections & Fallback Rules
* RFC-HAL-050 — Unified Text Shaping Architecture
* RFC-HAL-090–099 — Typography, Density, Theme Unification

**Planned follow-ups:**

* RFC-HAL-104 — Dynamic Font Loading & Hot-Swap
* RFC-HAL-105 — Font Metrics Normalization Layer (cross-backend)
* RFC-HAL-106 — SystemUI Font Overrides per Theme Variant

---

## **0. Purpose**

Halcyon currently defaults to a manually-bundled test font (“Inter”).
This creates several issues:

* Rendering artifacts tied to **Inter’s rasterization & metrics** (the “bending”, drifting, baseline quirks).
* No consistency with OS UI text.
* No alignment with platform accessibility settings.
* Hard-coded fallback chains instead of platform-provided ones.

This RFC defines a **unified SystemUI font model** that:

* Selects a **native default font family** per OS (macOS, Windows, Linux).
* Integrates with the existing font collection and shaping engine.
* Exposes a stable API for widgets to request `"system-ui"` font without embedding any font files.
* Makes the default text rendering match the host OS.

---

## **1. Role & Non-Goals**

### **1.1 Role**

This RFC establishes:

* Canonical **SystemUI font families** per OS.
* How Halcyon resolves `FontFamily::SystemUI`.
* How font loading pipelines choose platform fonts.
* Baseline metrics harmonization (ascent/descent/line gap).
* Integration with shaping (RFC-050), fallback (RFC-049), and paragraph engine (RFC-048).
* The “cascade list” for foreign scripts or missing glyphs.

### **1.2 Non-Goals**

This RFC does **not** define:

* Font fallback per script — RFC-049 already does that.
* Runtime theme font overrides — RFC-HAL-106.
* Dynamic font loading from user paths — RFC-HAL-104.
* Typography tuning (tracking/kerning adjustments) — RFC-HAL-105.

---

## **2. Data Model Additions**

### **2.1 New Variant in `FontFamily`**

Extend `FontFamily`:

```rust
pub enum FontFamily {
    Named(String),

    /// Platform-native text font. Always resolves to the OS UI font.
    SystemUI,
}
```

### **2.2 Font Resolution Result**

Unified structure returned by backend selectors:

```rust
pub struct ResolvedFont {
    pub family_name: String,     // actual OS font
    pub path: PathBuf,           // platform-provided or resolved file path
    pub index: u32,              // TTC index if applicable
}
```

---

## **3. Platform Rules for SystemUI Resolution**

### **3.1 macOS**

Primary:

* `.SFNS-Regular` (San Francisco UI Serifless)
  or via CoreText: `"SF Pro Text"` / `"SF Pro Display"` depending on weight/size.

Halcyon must always choose **SF Pro Text** for UI, unless a typography rule overrides.

Resolution path:

1. CoreText → `CTFontCreateUIFontForLanguage(kCTFontUIFontSystem, ...)`
2. Query resulting descriptor for family + file path.
3. Load via existing FreeType/DirectWrite abstraction.

### **3.2 Windows**

Primary:

* `"Segoe UI Variable"` (Windows 11+)
  Fallback:
* `"Segoe UI"` (Windows 8–10)

Resolution:

1. Ask DirectWrite for the family `"Segoe UI Variable"`.
2. If unavailable, fallback to `"Segoe UI"`.
3. Use DWrite’s file loader to obtain font file path + index.

### **3.3 Linux (Generic)**

Preferred:

1. `"Inter"` **only if installed system-wide** (not bundled).
2. `"Ubuntu"` or `"Cantarell"` depending on distro.
3. Final fallback: `"DejaVu Sans"`.

Resolution process:

* Query Fontconfig for `"system-ui"` alias → typically returns Cantarell or Inter.
* If missing, run fallback cascade above.

### **3.4 Global Fallback Chain**

For missing glyphs (RFC-049):

1. SystemUI primary
2. Noto Sans (per script)
3. Last resort: Noto Symbols / Emoji

---

## **4. Integration with Halcyon Font Engine**

### **4.1 Paragraph & Shaping Engine**

Wherever a `TextStyle` resolves a font:

```rust
if style.font_family == FontFamily::SystemUI {
    backend.resolve_system_ui(style)
}
```

Return `ResolvedFont` containing:

* Actual path to .ttf/.otf/.ttc
* Correct index
* The platform’s correct typographic metrics (not recomputed manually)

### **4.2 Font Metrics Normalization**

Because SystemUI fonts have platform-specific metrics, Halcyon must normalize:

* Ascent
* Descent
* Line gap
* Units-per-em
* Baseline offset

This avoids the inconsistent baseline behaviors seen with Inter.

Normalization rules will be defined fully in RFC-HAL-105.

For now:

* Use backend-provided metrics **as authoritative**.
* Do not replace them with Inter-derived or pre-baked values.

---

## **5. Theme & Typography Integration**

Every `TextStyle` using `"Default"` `"Body"` `"Label"` or unspecified family must **implicitly** map to `FontFamily::SystemUI`.

### Example:

```rust
TextStyle {
    size: 14.0,
    family: FontFamily::SystemUI,
    weight: FontWeight::Regular,
    ..
}
```

Widgets should rarely specify Named fonts directly.

Typography defaults defined in theme:

```rust
pub struct Typography {
    pub body: TextStyle,
    pub caption: TextStyle,
    pub title: TextStyle,
    pub code: TextStyle,   // may use a monospaced system font (Menlo, Consolas, etc.)
}
```

`body` MUST use `SystemUI`.

`code` uses platform monospaced fonts:

* macOS → Menlo
* Windows → Consolas
* Linux → JetBrains Mono or DejaVu Mono (Fontconfig-driven)

---

## **6. API Surface Changes**

### **6.1 Public API**

New helper:

```rust
pub fn system_ui_font() -> FontFamily {
    FontFamily::SystemUI
}
```

In theme builders:

```rust
Theme::builder()
    .typography(|t| {
        t.body.font_family = FontFamily::SystemUI;
        t
    })
```

### **6.2 `FontManager` Additions**

* cache: `Option<ResolvedFont>` for SystemUI
* lazy-load on first request
* hot-reload allowed in future RFC

---

## **7. Renderer & Atlas Implications**

SystemUI fonts may use:

* Variable fonts (Windows)
* TTC collections (macOS)
* Multiple scripts across fallback families

The atlas must:

* Support multiple OS-provided font files.
* Gracefully update glyph pages when fallback families load.
* Recompute kerning + shaping per new font asset.

No renderer changes except correct path + index ingestion.

---

## **8. Constraints & Edge Cases**

1. **No bundled Inter fallback** unless missing system fonts.

2. **SystemUI must always be present**; if resolution fails, fallback to `"DejaVu Sans"`.

3. Weight mapping:

    * Regular → platform “Regular/Text”
    * Medium/Bold → platform equivalents
    * Variable fonts: use named instances (`wght=400`)

4. Metrics differences **must not be overridden manually**.

5. Linux variability is expected — Fontconfig solves it.

---

## **9. Implementation Plan (Stages for Claude)**

### **Stage 1 — Add FontFamily::SystemUI + stub resolution**

* Add enum variant.
* Modify style resolution so SystemUI passes through the backend.
* Unit test: verifying `FontFamily::SystemUI` is routed properly.

### **Stage 2 — Backend resolution: macOS, Windows, Linux**

* macOS → CoreText system UI font descriptor.
* Windows → DirectWrite lookup `"Segoe UI Variable"` → fallback to `"Segoe UI"`.
* Linux → Fontconfig `"system-ui"` alias → fallback chain.

Return clean `ResolvedFont`.

### **Stage 3 — Hook SystemUI into Theme / Typography defaults**

* Replace Inter with SystemUI as default in the global theme.
* Ensure all widgets using default styles inherit SystemUI automatically.
* Code style uses SystemUI monospace complements.

### **Stage 4 — Replace engine-level “default font path”**

* Remove any hardcoded Inter references.
* All default paths must now resolve through SystemUI.
* Update tests expecting `Inter` metrics to reflect SystemUI metrics.

### **Stage 5 — Ensure ParagraphEngine handles SystemUI metrics**

* Confirm ascent/descent/line gap passed directly from backend.
* Run glyph-quad debug examples to verify consistent baselines.
* Ensure shaping behaves identically across OSes.

### **Stage 6 — Fallback integration**

* Ensure RFC-049 fallback rules activate automatically when SystemUI lacks glyphs.
* Validate emoji + CJK scripts load fallback families.

### **Stage 7 — Clean integration & robust error handling**

* Error if absolutely no font can be resolved.
* Provide diagnostic messages.
* Ensure atlas rebuilds correctly after SystemUI is loaded.
