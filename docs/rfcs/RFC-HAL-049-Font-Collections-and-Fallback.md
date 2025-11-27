# RFC-HAL-049: Font Collections, Fallback Rules & Font Resolution

(Platform-Native + Custom Fonts + Multi-Family Stacks)

Status: Draft
Author: Daedalus
Depends on:

* **RFC-HAL-006** (Text & Font System)
* **RFC-HAL-047** (Native Text Rendering Backends)
* **RFC-HAL-048** (Paragraph & Text Layout Engine)

Planned follow-ups:

* RFC-HAL-050 (HarfBuzz Integration / Complex-Shaping)
* RFC-HAL-051 (Font Loading & Hot-Swapping)

---

## 1. Summary

This RFC defines Halcyon’s **authoritative font resolution model**, which includes:

* Font Families (logical)
* Platform font matching
* Fallback stacks
* Font collections
* Font identity rules
* Mapping style → actual font face
* Interaction with NativeFontBackend

Today Halcyon treats fonts as an opaque “font_id” controlled by Glyphon.
This RFC formalizes a cross-platform mechanism so the engine resolves fonts consistently and yields deterministic `font_id` values that all native backends can rely on.

This is a prerequisite for:

* consistent shaping across platforms
* proper multi-font paragraphs
* proper fallback for CJK / Emoji / symbols
* robust custom font loading (RFC-HAL-051)
* HarfBuzz complex-shaping (RFC-HAL-050)

---

## 2. Motivation

Today:

* Widgets specify font family names as strings.
* Glyphon/fontdb picks a font, not always consistent across OSes.
* Fallback rules differ drastically across platforms.
* Native backends require precise font face selection.

We need a deterministic, declarative system:

```
PreferredFontFamily → ResolvedFontFace → backend-specific font handle
```

This RFC introduces:

* **FontFamily** (logical)
* **FontStack** (ordered fallback resolution)
* **FontDescriptor** (family + style)
* **ResolvedFontFace** (actual font id + backend face)
* **PlatformFontDatabase** (OS font catalog)
* **FontResolver** (central deterministic resolution engine)

---

## 3. Requirements & Invariants

### 3.1 Functional requirements

* R1: Resolve a given `TextStyle` into a concrete font face.
* R2: Support ordered fallback:

  ```
  ["Inter", "Segoe UI", "Sans-Serif", "System UI"]
  ```
* R3: Support fallback for missing glyphs inside a run.
* R4: Font identity must be stable across frames and backend calls.
* R5: Weight/italic/style matching must follow platform-native conventions.
* R6: Font mapping must be deterministic regardless of OS locale.

### 3.2 Platform requirements

* P1: Windows → DirectWrite font enumeration.
* P2: macOS → CoreText CTFontDescriptor matching.
* P3: Linux → FontConfig + FreeType/HarfBuzz matching.
* P4: Custom fonts must be loadable through Halcyon API (RFC-051).

### 3.3 Invariants

* I1: Two identical faces must always map to the same 64-bit `font_id`.
* I2: `font_id` must never collide across different loaded fonts.
* I3: Fallback fonts are resolved once per paragraph or run, not per glyph.
* I4: Font resolution must be pure (no randomization / no time-based behavior).
* I5: No backend should implement font fallback; fallback is done *before* shaping.

---

## 4. Data Model

### 4.1 FontFamily (logical)

```
pub enum FontFamily {
    Named(String),       // "Inter"
    Serif,
    SansSerif,
    Monospace,
    SystemUI,
}
```

### 4.2 FontStack

```
pub struct FontStack(pub Vec<FontFamily>);
```

`FontStack` is part of `TextStyle`:

```
pub struct TextStyle {
    pub families: FontStack,
    pub weight: FontWeight,
    pub italic: bool,
    pub font_size: f32,
    pub color: Color,
}
```

### 4.3 FontDescriptor

Logical style:

```
pub struct FontDescriptor {
    pub family: FontFamily,
    pub weight: FontWeight,
    pub italic: bool,
}
```

### 4.4 ResolvedFontFace

Concrete resolved face:

```
pub struct ResolvedFontFace {
    pub font_id: u64,
    pub family_name: String,
    pub postscript_name: String,
    pub weight: FontWeight,
    pub italic: bool,

    // backend-specific handles (opaque to the rest of the engine)
    pub platform_data: PlatformFontHandle,
}
```

`PlatformFontHandle` is a variant enum:

```
pub enum PlatformFontHandle {
    DirectWrite(IDWriteFontFace),
    CoreText(CTFontRef),
    FreeType(FT_Face),
}
```

### 4.5 FontDatabase

Abstract OS-level catalog:

```
pub trait PlatformFontDatabase {
    fn query(&self, descriptor: &FontDescriptor) -> Option<ResolvedFontFace>;
    fn fallback(&self, missing_codepoint: char, base: &FontDescriptor)
        -> Option<ResolvedFontFace>;
}
```

---

## 5. Font Resolution Pipeline

Given a `TextStyle`, resolution happens in stages:

---

### Stage 1 — Primary family lookup

Scan `families` in order:

```
for family in style.families:
    if database.query(FontDescriptor {family, style.weight, style.italic}) succeeds:
        return face
```

If no primary family matches:

→ go to Stage 2.

---

### Stage 2 — Generic fallback families

If primary failed:

Attempt generic families in preset order:

```
SansSerif → SystemUI → Serif → Monospace
```

---

### Stage 3 — Platform fallback matching

If still not found:

Platform font fallback rules:

* Windows → DirectWrite system fallback
* macOS → CoreText fallback chain
* Linux → FontConfig fallback list

Resolved face is returned.

---

### Stage 4 — Missing-glyph fallback (per run)

When shaping, if backend reports “missing glyph”:

* Ask database for fallback face for that codepoint.
* Create a **new run** starting from that cluster using fallback face.
* Continue shaping.

This allows mixed-script paragraphs:

* CJK
* Cyrillic
* Emoji
* Symbol fonts

---

## 6. Font Identity Rules

### 6.1 Font ID generation

`font_id` = 64-bit deterministic hash of:

* PostScript name
* Full family name
* Weight
* Italic
* File path or platform identifier

Hash must be consistent across sessions.

### 6.2 Stability

* Two faces with identical PostScript name and style must map to the same `font_id`.
* Different files with same name but different data must not collide (include file hash).

### 6.3 Caching

FontResolver maintains:

```
HashMap<FontDescriptor, ResolvedFontFace>
HashMap<(font_id, codepoint), fallback_face>
```

---

## 7. Integration With NativeFontBackend

Each backend expects:

```
shape_text(text, size, scale)
```

But it requires the actual resolved font face.
So ParagraphEngine must:

1. Resolve runs into **(ResolvedFontFace + span text)**.
2. Pass the proper face to backend-specific shaping.

Backends receive:

```
ResolvedFontFace.platform_data
```

and use it to construct:

* IDWriteTextLayout
* CTFont
* FreeType Face + HarfBuzz buffer

---

## 8. Linux & FreeType Considerations

Linux cannot rely on OS to perform fallback:

* Must use FontConfig to locate faces.
* HarfBuzz takes care of glyph availability per codepoint.
* Fallback logic must be implemented in Halcyon’s FontResolver using:

    * `FcFontSort`
    * `FcFontMatch`
    * glyph coverage tests.

This RFC mandates that all fallback logic lives in FontResolver, not in backend.

---

## 9. Migration Plan

### Phase 0 — Introduce types (FontFamily, FontStack, FontDescriptor)

No behavior change.

### Phase 1 — Implement PlatformFontDatabase

* Windows: DirectWrite enumeration
* macOS: CoreText font descriptors
* Linux: FontConfig + FreeType queries

### Phase 2 — Implement FontResolver

* Primary matching
* Generic fallback
* Platform fallback

### Phase 3 — Integrate with ParagraphEngine (RFC-048)

* Paragraph creation now produces initial spans → runs via resolved faces.

### Phase 4 — Integrate missing-glyph fallback

* Run-splitting logic on shaping failure.

### Phase 5 — Remove legacy Glyphon fontdb use

* GlyphonBackend still implemented but font resolution no longer relies on fontdb.

---

## 10. Testing Strategy

* Family fallback tests:

    * Inter → Segoe UI → SystemUI
* Weight/italic matching:

    * Bold, Medium, Light
* Missing-glyph fallback:

    * Latin + CJK + Emoji mixed
* Line break tests with mixed font sizes
* Deterministic hash tests for `font_id`
* Cross-platform consistency snapshots

---

## 11. Performance Notes

* Font resolving per run is cheap; resolved faces cached.
* Missing-glyph fallback is amortized; HarfBuzz cluster-level detection is efficient.
* ParagraphEngine layouts amortizable per text mutation.
* Fallback databases built once per startup.

---

## 12. Security Considerations

* Loading arbitrary fonts requires validation (RFC-051).
* Avoid trusting font metadata without verifying consistency.
* Prevent runaway fallback loops (max depth = 4).
