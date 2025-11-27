# RFC-HAL-050: HarfBuzz Integration & Complex Shaping

Bidirectional Text, Ligatures, Clusters, Scripts, Emoji, OpenType Features

Status: Draft
Author: Daedalus
Depends on:

* **RFC-HAL-047** (Native Text Rendering Backends)
* **RFC-HAL-048** (Paragraph & Text Layout Engine)
* **RFC-HAL-049** (Font Collections & Fallback Rules)
* **RFC-HAL-006** (Text & Font System)

Planned follow-ups:

* RFC-HAL-051 (Font Loading & Runtime Font Injection)
* RFC-HAL-052 (Interactive Text Editing Model: Cursor, Selection, Graphemes)

---

## 1. Summary

This RFC introduces **HarfBuzz** as Halcyon’s authoritative shaping engine for all complex-script and OpenType-dependent text.

DirectWrite and CoreText provide shaping for Latin texts, but:

* They cannot produce identical results across platforms.
* They do not expose enough control for:

    * grapheme clusters
    * bidi resolution
    * ligature handling
    * variation selectors
    * advanced OpenType features (liga, calt, kern, rlig, etc.)
    * emoji composition (ZWJ sequences)

This RFC defines:

* A unified **HarfBuzz-based shaping path** for all backends
* Backend-specific glyph rasterization only
* A platform-agnostic cluster/glyph pipeline
* Bidirectional analysis (Unicode TR #9 compliant)
* A final shaping contract for ParagraphEngine

HarfBuzz becomes the **single source of truth** for shaping, even if the rasterizer is DirectWrite/CoreText/FreeType.

---

## 2. Motivation

Native APIs differ in too many ways:

* DirectWrite: good Latin support, limited OT feature control.
* CoreText: inconsistent ligature behavior across macOS versions.
* FreeType: requires HarfBuzz for shaping already.
* Emoji composition rules vary by OS version.

Without a unifying shaping engine:

* Multi-platform consistency is impossible.
* ParagraphEngine cannot reason about clusters.
* Fallback fonts intermixed with primary fonts produce unpredictable glyph mapping.
* Cursor navigation (RFC-052) becomes unimplementable.

HarfBuzz solves all of this.

---

## 3. Requirements & Invariants

### 3.1 Functional requirements

* R1: All text shaping must go through HarfBuzz regardless of platform.
* R2: Native backends are only responsible for:

    * providing font metrics
    * providing glyph rasterization
    * exposing native font tables (CMAP / GSUB / GPOS / NAME) to HarfBuzz
* R3: Shaping must support:

    * Unicode bidi rules
    * combining marks
    * ligatures
    * contextual alternates
    * kerning
    * ZWJ sequences
    * emoji composition
* R4: Shaping must produce:

    * glyph clusters
    * logical advances
    * physical advances
    * glyph IDs consistent with rasterizer backend

### 3.2 Cluster invariants

* I1: A cluster is the minimal indivisible unit for:

    * line breaking
    * cursor movement
    * selection expansion
* I2: HarfBuzz cluster boundaries are authoritative.
* I3: No backend may split or alter clusters.

### 3.3 Backend invariants

* B1: Glyph indices produced by HarfBuzz must correspond to glyph indices expected by backend rasterizer.
* B2: Font fallback must occur before shaping (RFC-049).
* B3: Metrics must be consistently translated from backend units → logical→physical.

---

## 4. HarfBuzz Integration Model

All platforms will use:

```
Paragraph → Runs → HB_Buffer → HB_Shape → HB_GlyphPositions → ShapedGlyphs
```

### 4.1 HarfBuzz setup per font

Each resolved font face (from RFC-049) provides:

* Native font tables:

    * `hb_face_t*` constructed from:

        * DirectWrite: via IDWriteFontFace::TryGetFontTable
        * CoreText: via CTFontCopyTable
        * FreeType: via FT_Face directly
* `hb_font_t*` constructed with:

    * Scale = `font_size * scale`
    * Units-per-EM from native metrics
    * Custom callback for glyph metrics:

        * Advance width
        * Vertical metrics (ignored for now)
        * Kerning

### 4.2 Per-run workflow

Given (span_text, ResolvedFontFace):

1. Create HarfBuzz buffer:

   ```
   hb_buffer_create()
   hb_buffer_add_utf8(text)
   ```

2. Set segmentation properties:

    * script
    * language
    * direction (after bidi resolution)

3. Apply features:

    * default features: `liga, clig, calt, kern`
    * user features (future RFC)

4. Shape:

   ```
   hb_shape(hb_font, hb_buffer, features)
   ```

5. Extract:

    * glyph indices
    * cluster boundaries
    * x_advance / x_offset
    * logical cluster-length

6. Convert HarfBuzz glyphs → Halcyon `ShapedGlyph`

---

## 5. Bidi Algorithm (Unicode TR #9)

### 5.1 Paragraph-level bidi resolve

Each paragraph must run bidi resolve on raw text:

```
embedding_levels = resolve_bidi_levels(text)
runs = produce_bidi_runs(text, levels)
```

### 5.2 Reordering runs

Runs are fed to HarfBuzz with:

* direction = LTR or RTL depending on run
* visual-order output is provided directly by HarfBuzz

ParagraphEngine then:

* stores each bidi-run output in visual order
* line breaking uses visual clusters

### 5.3 Mixed-script cases

Common examples:

* Latin + Hebrew
* Arabic + numbers
* CJK + emojis

HarfBuzz handles all shaping; ParagraphEngine handles:

* run grouping
* logical → visual mapping
* line breaking on visual glyph sequence

---

## 6. Interaction With Native Backends

Native backends provide:

### 6.1 Glyph rasterization

Rasterization is still platform-specific:

* Windows: DirectWrite GlyphRunAnalysis
* macOS: CoreGraphics
* Linux: FreeType

### 6.2 Font metrics

Native backends expose:

* ascent
* descent
* line gap
* units-per-em
* glyph metrics (advance, bearings)

### 6.3 Glyph index consistency

Critical requirement:

* HarfBuzz glyph indices = indices given to rasterizer.
* For DirectWrite:

    * IDWriteFontFace and HarfBuzz must share the same font table data.
* For CoreText:

    * CTFontRef → copy font tables → HarfBuzz
* For FreeType:

    * HarfBuzz uses FT_Face directly (most native)

---

## 7. Shaping Output → Halcyon Data Types

For each glyph:

```
hb_glyph_info_t   → cluster info
hb_glyph_position → x_advance, x_offset
```

We compute:

```
x_phys = x_offset * scale
y_phys = 0 for horizontal text
advance_phys = x_advance * scale
```

Then produce:

```
ShapedGlyph {
    key: GlyphKey { font_id, glyph_id, font_size_scaled, dpi_scaled },
    x_phys,
    y_phys,
    advance_phys
}
```

Line breaking uses:

* glyph order (visual)
* cluster boundaries from HarfBuzz
* logical advances = advance_phys / scale

---

## 8. Advanced OpenType Features

HarfBuzz allows enabling/disabling features per run.

Defaults ON:

* liga
* clig
* calt
* kern
* mark / mkmk (combining marks)
* rlig

Defaults OFF:

* stylistic sets (ss01–ss20)
* character variants (cv01–cv99)
* contextual swashes
* historical forms

Future RFC will allow:

```
TextStyle { features: Vec<OpenTypeFeature> }
```

---

## 9. Fallback Interaction

Font fallback (RFC-049) occurs *before shaping*.

But fallback glyphs may require:

* new HarfBuzz buffers
* new runs created mid-line

ParagraphEngine must split runs per fallback event.

Shaping pipeline:

```
for span in spans:
    resolved_face = resolver.resolve(span.style)
    hb_shape(run)
    if missing_glyphs:
        fallback_face = resolver.fallback(codepoint)
        split run and re-shape fallback part
```

---

## 10. Migration Plan

### Phase 0 — Introduce HarfBuzz bindings

Add:

* `hb_face_t`
* `hb_font_t`
* `hb_buffer_t`
* safe Rust wrappers

### Phase 1 — Hook HarfBuzz to Native Backends

Backends must expose:

* `get_font_table(tag)` → byte slice
* units-per-em
* glyph advance metrics
* face bounding boxes

### Phase 2 — Replace backend shaping with HarfBuzz shaping

* DirectWriteBackend: stop using DWrite shaping
* CoreTextBackend: stop using CTLine shaping
* FreeTypeBackend: no change (already relies on HarfBuzz)

### Phase 3 — Enable cluster boundaries + bidi

* Integrate Unicode bidi (tiny library or custom implementation)
* Pass direction into HarfBuzz shaping
* Reorder glyphs

### Phase 4 — Integrate into ParagraphEngine (RFC-048)

* ParagraphEngine uses HarfBuzz for all runs
* Line breaking occurs on HarfBuzz clusters

### Phase 5 — Remove glyphon shaping path entirely

GlyphonBackend remains for compatibility but uses HarfBuzz internally.

---

## 11. Testing Strategy

* Bidi samples for Arabic/Hebrew.
* Emoji composition sequences (ZWJ).
* Indic scripts (Devanagari basic smoke tests).
* CJK shaping sanity checks.
* OT feature tests (liga, kern).
* Mixed-style clusters.
* Line breaking across ligatures.
* Cross-platform diff tests for same paragraph.

---

## 12. Performance Notes

* HarfBuzz shaping is extremely fast; cache per (face, text, size).
* Bidi resolution is linear.
* Rasterization remains the bottleneck (unchanged).
* Reusing HB_Font per resolved face minimizes overhead.

---

## 13. Security Considerations

* Font tables may contain malformed data; HarfBuzz defends but we must validate sizes.
* Avoid exponential fallback loops: max fallback depth=3.
* Reject invalid UTF sequences before shaping.
