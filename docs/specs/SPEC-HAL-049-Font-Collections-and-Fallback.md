# SPEC-HAL-049: Font Collections, Fallback Rules & Font Resolution

Status: Implemented

Scoped addition (JC, delegated Daedalus A1 acceptance, 2026-10-10): HAL-048's
dated UI typography contract adds an immutable FontManager face-catalog view for
the existing resolver/adapters, with exact backing and actual metadata, no native
handles or mutable manager. Requested and actual style remain separate; existing
registered-face matching and truthful closest-weight fallback apply. No synthetic
weight or new per-codepoint fallback is admitted. This addition is pending source
proof and independent review, without changing the document-wide status.
Author: Daedalus

Depends on:

* **SPEC-HAL-006** (Text & Font System)
* **SPEC-HAL-047** (Native Text Rendering Backends)
* **SPEC-HAL-048** (Paragraph & Text Layout Engine)
* **SPEC-HAL-051** (Font Loading, Runtime Injection & Asset Management)
* **SPEC-HAL-065** (TextShaper / rustybuzz)

---

## 1. Summary

This SPEC defines the **authoritative mechanism** for resolving fonts in Halcyon:

* From **logical family names** to **concrete LoadedFontFace objects**
* Across **custom fonts** and **embedded fonts**
* With **deterministic fallback rules**
* With **no dependence on platform-native fallback**
* Ensuring **the same font bytes** are used by both:
  * rustybuzz (shaping via TextShaper)
  * NativeFontBackend (rasterization)

FontManager (SPEC-051) is the **single source of truth for all fonts**.

---

## 2. Motivation

The FontManager model guarantees:

1. **Deterministic font choice** across all platforms
2. **100% consistent shaping + rasterization** using the same bytes
3. **Stable font_id** computed from font data hash
4. **Predictable fallback** independent of OS
5. **Works everywhere:** Windows, macOS, Linux, WASM

Font selection flows through:

```
FontManager → FontResolver → ParagraphLayoutEngine → TextShaper → NativeFontBackend
```

No platform-native fallback is allowed.

---

## 3. Requirements & Invariants

### 3.1 Functional Requirements

* R1: Resolve a `TextStyle` into one concrete LoadedFontFace
* R2: Support ordered fallback stacks (FontStack)
* R3: Support per-run missing-glyph fallback during shaping
* R4: Deterministic font_id from font data

### 3.2 Structural Invariants

* I1: FontResolver consults only FontManager, not OS APIs
* I2: Style-based fallback occurs before shaping
* I3: Missing-glyph fallback occurs during shaping (glyph_id == 0 detection)
* I4: Resolution does not depend on locale, OS language, or system preferences

### 3.3 Font Identity

* F1: Identical font assets → same font_id
* F2: Different assets → different font_id
* F3: font_id is computed via SHA-256 hash of font data

### 3.4 Coverage

LoadedFontFace provides:

```rust
fn supports(&self, codepoint: char) -> bool
```

CoverageMap provides:

```rust
fn covers(&self, ch: char) -> bool
```

Used for fallback font selection.

---

## 4. Data Model

### 4.1 FontFamily (Logical)

```rust
pub enum FontFamily {
    Named(String),   // "Inter", "Noto Sans"
    Serif,
    SansSerif,
    Monospace,
    SystemUI,
}
```

### 4.2 FontStack

```rust
pub struct FontStack(pub Vec<FontFamily>);
```

Ordered list of families for fallback resolution.

### 4.3 FontDescriptor

```rust
pub struct FontDescriptor {
    pub family: FontFamily,
    pub weight: FontWeight,
    pub italic: bool,
}
```

### 4.4 ResolvedFontFace

Lightweight wrapper returned by FontResolver:

```rust
pub struct ResolvedFontFace {
    pub font_id: u64,
    pub family_name: String,
    pub postscript_name: String,
    pub weight: FontWeight,
    pub italic: bool,
    pub coverage_map: CoverageMap,
}
```

**Note**: ResolvedFontFace does not carry platform handles. Use `FontManager::get_face(font_id)` to access the full LoadedFontFace.

### 4.5 LoadedFontFace (from SPEC-051)

```rust
pub struct LoadedFontFace {
    pub font_id: u64,
    pub data: Arc<Vec<u8>>,
    pub family_name: String,
    pub postscript_name: String,
    pub weight: FontWeight,
    pub italic: bool,
    pub units_per_em: u16,
    pub shaper: Arc<TextShaper>,
    pub platform_handle: PlatformFontHandle,
    pub coverage_map: CoverageMap,
}
```

### 4.6 CoverageMap

```rust
pub struct CoverageMap {
    supported: HashSet<char>,
    populated: bool,
}

impl CoverageMap {
    pub fn covers(&self, ch: char) -> bool;
    pub fn coverage_count(&self) -> usize;
    pub fn from_font_data(data: &[u8]) -> Self;
}
```

Built at font load time by sampling key Unicode ranges via `ttf_parser::Face::glyph_index()`.

---

## 5. Resolution Pipeline

Given a FontStack, weight, and italic:

### Stage 1: Primary Matching

For each family in stack order:

```rust
FontManager::find(family_name, weight, italic)
```

If found → return ResolvedFontFace.

### Stage 2: Generic Fallback

Try generic families in order:

```
SansSerif → SystemUI → Serif → Monospace
```

For each, search FontManager for faces matching the category via name heuristics.

### Stage 3: Last-Resort Fallback

Find any face in FontManager with:
* Best style match score (weight + italic proximity)
* Highest coverage count

### Stage 4: Missing-Glyph Fallback (During Shaping)

When shaping detects `glyph_id == 0`:

```rust
FontResolver::find_fallback_for_char(ch, weight, italic)
```

Searches all registered faces for one whose `coverage_map.covers(ch)` returns true. Run is split and re-shaped with fallback font.

---

## 6. Fallback Rules

### 6.1 Fallback Chain Order

1. Primary family (from stack)
2. Remaining families in stack
3. Generic families (SansSerif → SystemUI → Serif → Monospace)
4. Best-coverage face

### 6.2 Coverage Map Implementation

Coverage is built from font data by sampling Unicode ranges:

* Basic Latin (0x0020-0x007F)
* Latin Extended A/B
* Greek, Cyrillic
* Hebrew (0x0590-0x05FF)
* Arabic (0x0600-0x06FF, 0x08A0-0x08FF)
* Devanagari, Thai
* CJK (sample first 256 ideographs)
* Hiragana, Katakana
* Hangul (sample first 256)
* Emoji ranges

Uses `ttf_parser::Face::glyph_index()` for each sampled codepoint.

### 6.3 Generic Family Matching

FontResolver matches fonts to generic categories via name heuristics:

| Category | Name patterns |
|----------|--------------|
| SansSerif | "sans", "arial", "helvetica", "inter", "roboto", "noto sans" |
| Serif | "serif" (not "sans"), "times", "georgia", "palatino" |
| Monospace | "mono", "courier", "consolas", "menlo", "code" |
| SystemUI | "system", "segoe", "sf pro", "cantarell" |

### 6.4 Style Match Scoring

```rust
fn style_match_score(face, weight, italic) -> i32 {
    let mut score = 0;
    if face.italic == italic { score += 1000; }
    let weight_diff = abs(face.weight - weight);
    score += 900 - weight_diff;
    score += face.coverage_map.coverage_count() / 100;
    score
}
```

---

## 7. Integration with ParagraphLayoutEngine

ParagraphLayoutEngine provides two layout paths:

### Single-Font Path

```rust
ParagraphLayoutEngine::layout(
    paragraph: &Paragraph,
    shaper: &TextShaper,
    params: &LayoutParams,
) -> Vec<Line>
```

Uses provided shaper directly. No font resolution.

### Multi-Font Path (with Fallback)

```rust
ParagraphLayoutEngine::layout_with_fonts(
    paragraph: &Paragraph,
    font_manager: &FontManager,
    params: &LayoutParams,
) -> Vec<Line>
```

For each span:
1. Resolve font via `FontResolver::resolve()`
2. Get `LoadedFontFace` from FontManager
3. Shape via `loaded_face.shaper.shape_auto()`
4. Detect missing glyphs (glyph_id == 0)
5. Split run and re-shape with fallback font via `find_fallback_for_char()`

### Fallback Character Selection

When selecting a fallback font, `create_fallback_run()` finds the first non-whitespace, non-control character as the representative codepoint. This avoids incorrect fallback selection based on spaces or punctuation.

---

## 8. Integration with NativeFontBackend

Backends receive LoadedFontFace and must:

* Use `platform_handle` for rasterization
* Never attempt OS font lookup
* Never use DirectWrite/CoreText fallback lists

### Platform Handle Status

| Platform | Status |
|----------|--------|
| Windows (DirectWrite) | Fully implemented via dwrote |
| macOS (CoreText) | Returns `PlatformFontHandle::None` |
| Linux (FreeType) | Returns `PlatformFontHandle::None` |

---

## 9. TextEngine Integration

### FontManagerTextEngine

Primary TextEngine for UI thread:

* Uses embedded Inter font
* Computes font_id via same algorithm as FontManager
* Implements `TextEngine::shaper() -> Option<&TextShaper>`
* Does NOT hold FontManager reference (lightweight, Send-safe)

### BackendTextEngine

Wraps NativeFontBackend:

* Implements TextEngine trait
* Uses TextShaper for shaping
* Backend only used for rasterization

---

## 10. Deterministic Font ID

```rust
fn compute_font_id(
    family_name: &str,
    postscript_name: &str,
    weight: FontWeight,
    italic: bool,
    data: &[u8],
) -> u64 {
    let data_hash = SHA256(data);
    let mut hasher = DefaultHasher::new();
    family_name.hash(&mut hasher);
    postscript_name.hash(&mut hasher);
    weight.to_value().hash(&mut hasher);
    italic.hash(&mut hasher);
    data_hash.hash(&mut hasher);
    hasher.finish()
}
```

Cross-platform stable. Never reused.

---

## 11. WASM Considerations

No OS fonts available. FontManager loads fonts only from:

* Embedded assets
* Runtime injection

Fallback chain and resolution work identically to native.

---

## 12. Implementation Location

| Component | Location |
|-----------|----------|
| FontManager | `src/platform/font_manager.rs` |
| FontResolver | `src/platform/font_resolver.rs` |
| FontFamily, FontStack, FontDescriptor | `src/platform/font_manager.rs` |
| CoverageMap | `src/platform/font_manager.rs` |
| LoadedFontFace | `src/platform/font_manager.rs` |
| ResolvedFontFace | `src/platform/font_manager.rs` |
| PlatformFontHandle | `src/platform/font_manager.rs` |
| FontManagerTextEngine | `src/platform/font_manager_text_engine.rs` |
| BackendTextEngine | `src/platform/backend_text_engine.rs` |
| TextShaper | `src/core/text_shaper.rs` |
| ParagraphLayoutEngine | `src/core/paragraph.rs` |

---

## 13. Testing

* Deterministic font_id across calls
* Fallback for missing glyphs (glyph_id == 0)
* Generic family resolution via name heuristics
* Style match scoring (weight proximity)
* Coverage map correctness
* FontStack iteration order
* Font ID consistency between FontManager and FontManagerTextEngine

---

## 14. Known Limitations

1. **CoreText/FreeType platform handles**: Not yet implemented. Return `PlatformFontHandle::None`.

2. **Glyphon still present**: `text_engine_glyphon.rs` exists for potential WASM fallback but is not the primary path.

3. **No script-specific fallback**: Coverage-based only. No special handling for CJK → CJK fonts or Arabic → Naskh-style.

4. **Generic family matching is heuristic**: Based on font name substring matching, not font metadata.
