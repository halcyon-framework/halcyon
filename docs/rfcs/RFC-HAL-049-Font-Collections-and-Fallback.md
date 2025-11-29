# **RFC-HAL-049: Font Collections, Fallback Rules & Font Resolution**

**Unified FontManager-Based Model**

**Status:** Implemented
**Author:** Daedalus
**Depends on:**

* **RFC-HAL-006** (Text & Font System)
* **RFC-HAL-047** (Native Text Rendering Backends)
* **RFC-HAL-048** (Paragraph & Text Layout Engine)
* **RFC-HAL-051** (Font Loading, Runtime Injection & Asset Management)
* **RFC-HAL-065** (HarfBuzz Complex Text Shaping)

**Planned follow-ups:**

* RFC-HAL-050 (done: HarfBuzz integration is rustybuzz)
* RFC-HAL-060 (RichText, inline spans)

---

# **1. Summary**

This RFC defines the **authoritative mechanism** for resolving fonts inside Halcyon:

* From **logical family names** to **specific LoadedFontFace objects**
* Across **custom fonts** and **OS-provided fonts**
* With **deterministic fallback rules**
* With **no dependence on platform-native fallback**
* Ensuring **the same font bytes** are used by both:

    * rustybuzz (shaping)
    * NativeFontBackend (rasterization)

This RFC replaces the older “OS-driven font fallback” model.
FontManager (RFC-051) is now the **single source of truth for all fonts**, including:

* Installed system fonts (imported at startup)
* Fonts added at runtime
* Fonts loaded from memory or disk
* Fonts participating in fallback

---

# **2. Motivation**

Old model (Glyphon/fontdb, OS fallback) caused:

* Inconsistent font choice across platforms
* Different glyph IDs between shaping and rasterization
* Inability to load custom fonts deterministically
* WASM incompatibility
* Broken shaping (as you just saw)

New model must guarantee:

1. **Deterministic font choice** across all platforms
2. **100% consistent shaping + rasterization** using the same bytes
3. **Stable `font_id`** rules
4. **Predictable fallback**, independent of OS
5. **Works everywhere:** Windows, macOS, Linux, WASM

All font selection now flows through:

**FontManager → FontResolver → ParagraphEngine → rustybuzz → NativeFontBackend**

No platform-native fallback is allowed.

---

# **3. Requirements & Invariants**

## **3.1 Functional requirements**

* R1: Resolve a `TextStyle` into one concrete LoadedFontFace.
* R2: Support ordered fallback stacks.
* R3: Support fallback per HarfBuzz-run when glyph missing.
* R4: Deterministic `font_id`.
* R5: Pure resolution logic — no randomization, no OS inconsistency.

## **3.2 Structural invariants**

* I1: FontResolver must consult only **FontManager**, not OS APIs.
* I2: Fallback must occur **before shaping** except missing-glyph fallback.
* I3: Missing-glyph fallback must choose a face covering the codepoint.
* I4: Resolution must not depend on locale, OS language, system font preferences.

## **3.3 Font identity**

* F1: Identical font assets → same `font_id`.
* F2: Different assets → always different `font_id`.
* F3: Removing a font invalidates its ID (never reused).

## **3.4 Coverage invariants**

Each LoadedFontFace must expose:

```
fn covers(&self, codepoint: char) -> bool
```

Used for fallback selection.

---

# **4. Data Model**

## **4.1 FontFamily (logical)**

```
pub enum FontFamily {
    Named(String),   // "Inter"
    Serif,
    SansSerif,
    Monospace,
    SystemUI,
}
```

## **4.2 FontStack**

```
pub struct FontStack(pub Vec<FontFamily>);
```

Present in TextStyle.

## **4.3 Style descriptor**

```
pub struct FontDescriptor {
    pub family: FontFamily,
    pub weight: FontWeight,
    pub italic: bool,
}
```

## **4.4 ResolvedFontFace → LoadedFontFace**

ResolvedFontFace is just:

```
pub struct ResolvedFontFace {
    pub font_id: u64,
    pub platform: PlatformFontHandle, // from 051
    pub family_name: String,
    pub postscript_name: String,
    pub weight: FontWeight,
    pub italic: bool,
    pub coverage_map: CoverageMap,
}
```

Key rule:

**ResolvedFontFace is always derived from a LoadedFontFace.**

## **4.5 LoadedFontFace (from 051)**

```
pub struct LoadedFontFace {
    pub font_id: u64,
    pub data: Arc<Vec<u8>>,
    pub family_name: String,
    pub weight: FontWeight,
    pub italic: bool,
    pub postscript_name: String,

    pub platform_handle: PlatformFontHandle,
    pub hb_face: rustybuzz::Face,
    pub units_per_em: u16,
    pub coverage_map: CoverageMap,
}
```

---

# **5. Resolution Pipeline**

Given a TextStyle:

```
families = style.families (FontStack)
weight   = style.weight
italic   = style.italic
```

Resolution is:

### **Stage 1 — Primary matching within FontManager**

For each family in stack:

```
LoadedFontFace where (family_name, weight, italic) matches
```

If found → return it.

### **Stage 2 — Generic fallback families**

Default ordered fallback:

```
SansSerif → SystemUI → Serif → Monospace
```

Search FontManager for matching faces.

If found → return it.

### **Stage 3 — Last-resort fallback (full coverage search)**

Find any face in FontManager that:

* Matches weight/italic loosely
* Has highest coverage coverage_map score
* Prefer SansSerif → SystemUI → default

### **Stage 4 — Missing-glyph fallback during shaping**

While shaping a run:

If glyph missing for codepoint cp:

```
fallback_face = FontManager.find_face_covering(cp)
split run and shape rest with fallback_face
```

Rules:

* Fallback-only for clusters, not individual glyphs.
* Fallback chain must avoid loops.

---

# **6. Fallback Rules**

## **6.1 Fallback chain order**

1. Primary family
2. Next families in stack
3. Generic families
4. Best-coverage face

## **6.2 CoverageMap**

Each font face precomputes:

```
bool covers(codepoint)
```

Possible implementations:

* bitset of Unicode blocks
* sparse hashset
* rustybuzz coverage API
* coverage bits from OS font APIs (optional)

## **6.3 Unicode-script fallback**

Ensure script-appropriate fallback:

* Latin → SansSerif / SystemUI
* CJK → CJK faces
* Arabic → Naskh-style or closest
* Hebrew → Hebrew-compatible faces
* Emoji → color emoji font if present

This is based on coverage maps, not OS preferences.

---

# **7. Integration with ParagraphEngine**

ParagraphEngine must:

1. Resolve style → LoadedFontFace
2. Build initial runs
3. Shape run using face.hb_face
4. If glyph missing → fallback run
5. Rasterize using face.platform_handle

This ensures shaping and rasterization use the same bytes.

No backend-level fallback allowed.

---

# **8. Integration with NativeFontBackend**

Backends receive a LoadedFontFace and must:

* Use `platform_handle` for rasterization
* Ignore OS fallback
* Never attempt a font search
* Never load fonts by name
* Never use DirectWrite/CoreText fallback lists

DirectWrite must rasterize a font loaded from memory via:

```
CreateFontFaceReference / CreateFontFileReference
```

CoreText must rasterize via CTFont created from data.

FreeType must create FT_Face from memory.

---

# **9. WASM Considerations**

No OS fonts are available.

FontManager must load fonts only from:

* embedded assets
* runtime injection

Fallback chain and resolution work the same as native.

---

# **10. Deterministic Font ID**

```
font_id = hash64(
    family_name,
    postscript_name,
    weight,
    italic,
    SHA256(font_bytes)
)
```

Never reused.

Cross-platform stable.

---

# **11. Migration Plan**

### Phase 1 — Remove OS fallback logic

Delete all DirectWrite/CoreText/FontConfig fallback pathways.

### Phase 2 — Connect FontResolver to FontManager

All faces must come from LoadedFontFace registry.

### Phase 3 — Implement coverage-based fallback

Use rustybuzz coverage for accuracy.

### Phase 4 — Update ParagraphEngine

Run splitting + shaping fallback behavior.

### Phase 5 — Delete Glyphon/fontdb font logic

Completely remove.

---

# **12. Testing**

* Deterministic selection across OSes
* Fallback for:

    * Latin → CJK → Emoji
    * Arabic → fallback Arabic
    * Hebrew
* Missing-glyph fallback splitting
* WASM + custom fonts
* Font hot-swap: paragraphs update
* Coverage correctness for edge codepoints

---

# **13. Implementation Notes**

Implemented in `src/platform/font_manager.rs` and `src/platform/font_resolver.rs`.

## **13.1 Structs Added**

* `FontFamily` - Logical family enum (Named, Serif, SansSerif, Monospace, SystemUI)
* `FontStack` - Ordered family stack for fallback resolution
* `FontDescriptor` - Style descriptor (family, weight, italic)
* `FontSource` - Source classification (System, Custom)
* `CoverageMap` - Unicode coverage tracking via HashSet<char>
* `FontCollection` - Logical grouping of faces under a family name
* `ResolvedFontFace` - Lightweight wrapper returned by FontResolver
* `FontResolver` - Pure resolution logic against FontManager registry

## **13.2 Font ID Computation**

Font IDs are computed via SHA-256 hash of:
1. `family_name`
2. `postscript_name`
3. `weight` (as u16 value)
4. `italic` (bool)
5. SHA-256 digest of full font data bytes

Combined using `std::collections::hash_map::DefaultHasher` for final u64 ID.

## **13.3 Coverage Map Implementation**

Coverage is built at font load time by sampling key Unicode ranges:
* Basic Latin (0x0020-0x007F)
* Latin Extended A/B
* Greek, Cyrillic
* Hebrew (0x0590-0x05FF)
* Arabic (0x0600-0x06FF, 0x08A0-0x08FF)
* Devanagari, Thai
* CJK (sample first 256 ideographs)
* Hiragana, Katakana
* Hangul (sample first 256)
* General Punctuation, Currency, Arrows
* Emoji ranges (Emoticons, Misc Symbols)

Uses `ttf_parser::Face::glyph_index()` for each codepoint.

## **13.4 Resolution Pipeline**

FontResolver implements 4-stage resolution:
1. Primary matching: iterate stack families, find matching LoadedFontFace
2. Generic fallback: SansSerif → SystemUI → Serif → Monospace
3. Best coverage: any face with highest style match score
4. Missing-glyph fallback: `find_fallback_for_char()` searches coverage maps

## **13.5 Completed Integration**

All remaining work has been completed:

* ✓ FontResolver wired into ParagraphEngine via `layout_with_fonts()`
* ✓ Missing glyph fallback implemented via `shape_with_fallback()`
* ✓ Glyphon/fontdb dependencies removed (WASM-only fallback remains)
* ✓ FontManagerTextEngine replaces GlyphonTextEngine for native platforms
* ✓ Send-safe TextEngine implementation using embedded fonts and TextShaper

## **13.6 Font ID Consistency (RFC-049/051 Critical Fix)**

The font_id computation is now unified across all components:

* `FontManagerTextEngine::compute_font_id_for_inter()` uses the same SHA-256 based
  algorithm as `FontManager::compute_font_id()`
* `WgpuRenderer` uses `FontManagerTextEngine::compute_font_id_for_inter()` instead
  of its own simplified hash
* Both UI thread (shaping) and platform thread (rasterization) now use identical font_ids
* Test `test_font_id_consistency_with_font_manager` verifies this invariant

## **13.7 Fallback Improvement**

The `create_fallback_run()` function now scans for the first non-whitespace,
non-control character when selecting a fallback font. This avoids incorrect
fallback selection based on spaces or punctuation which are script-neutral.
