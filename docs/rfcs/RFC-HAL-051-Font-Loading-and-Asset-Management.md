# RFC-HAL-051: Font Loading, Runtime Font Injection & Font Asset Management

Custom Fonts, Hot-Swapping, Memory Ownership, Platform Registration

Status: Draft
Author: Daedalus
Depends on:

* **RFC-HAL-047** (Native Text Rendering Backends)
* **RFC-HAL-048** (Paragraph & Text Layout Engine)
* **RFC-HAL-049** (Font Collections & Fallback Rules)
* **RFC-HAL-050** (HarfBuzz Integration)

Planned follow-ups:

* RFC-HAL-052 (Interactive Text Editing Model: Cursor & Selection)
* RFC-HAL-053 (Typographic Hinting & Font Rendering Quality Controls)

---

## 1. Summary

This RFC defines Halcyon’s **complete font asset pipeline**, enabling:

* Loading custom fonts at runtime (TTF, OTF, TTC, WOFF2)
* Injecting font data directly into the engine without filesystem access
* Hot-swapping fonts during application lifetime
* Registering custom font families and styles into the unified FontResolver (RFC-049)
* Handling multi-face collections (TTC)
* Managing font memory ownership / reference counting
* Providing access to font tables for HarfBuzz and native rasterizers
* Guaranteeing deterministic `font_id` generation

This RFC closes the loop on the typography stack. After this, Halcyon’s text system becomes fully self-contained and production-grade.

---

## 2. Motivation

Halcyon must support:

* Custom UI fonts (Inter, SF Pro, JetBrains Mono, etc.)
* Game/UI embedding of bundled fonts
* Runtime debug font overrides
* Loading from bytes (embedded resources)
* Loading from disk (user selection)
* Loading from memory-mapped packages (future asset system)
* Consistent behavior across:

    * DirectWrite
    * CoreText
    * FreeType/HarfBuzz

Current state:

* Only glyphon/fontdb provides basic loading.
* No runtime injection pipeline.
* No proper cross-backend font table access.
* No deterministic ID system.

This RFC fixes this.

---

## 3. Requirements & Invariants

### 3.1 Functional requirements

* R1: Engine must load fonts from:

    * file path
    * memory bytes
    * asset buffers (shared)
* R2: Engine must register fonts as part of a **FontFamily** with weight/italic metadata.
* R3: Engine must expose font tables to HarfBuzz (RFC-050).
* R4: Engine must support hot-swapping:

    * adding new fonts
    * removing fonts
    * replacing family members

### 3.2 Structural invariants

* I1: FontResolver must maintain deterministic mapping:

  ```
  (family, weight, italic) → ResolvedFontFace
  ```
* I2: `font_id` must remain stable for lifetime of that font asset.
* I3: Removing a font invalidates its `font_id`; no reuse.
* I4: Backends must not store stale pointers; they must reference font through shared handles.

### 3.3 Backend invariants

* B1: DirectWriteBackend must create IDWriteFontFace from memory or file.
* B2: CoreTextBackend must create CTFontRef from memory or file.
* B3: FreeTypeBackend must load FT_Face from memory via FT_New_Memory_Face.

### 3.4 Memory ownership invariants

* M1: Font byte data must be kept alive for as long as needed by:

    * HarfBuzz face
    * FreeType face
    * DirectWrite in-memory loader
* M2: Fonts loaded from memory must be reference-counted.

---

## 4. Data Model

### 4.1 FontAsset

```
pub struct FontAsset {
    pub family_name: String,
    pub style_weight: FontWeight,
    pub style_italic: bool,
    pub data: Arc<Vec<u8>>,
}
```

### 4.2 FontCollection

A group of faces belonging to the same logical family:

```
pub struct FontCollection {
    pub family: FontFamily, // Named("Inter")
    pub faces: Vec<FontAsset>,
}
```

### 4.3 LoadedFontFace (Resolved Handle)

```
pub struct LoadedFontFace {
    pub font_id: u64,
    pub family_name: String,
    pub weight: FontWeight,
    pub italic: bool,

    pub hb_face: hb_face_t*,         // HarfBuzz face
    pub hb_font: hb_font_t*,         // HarfBuzz scaled font

    pub platform: PlatformFontHandle // DWrite/CoreText/FreeType
}
```

### 4.4 FontManager

Central runtime:

```
pub struct FontManager {
    // family → collection
    pub families: HashMap<String, FontCollection>,

    // font_id → LoadedFontFace
    pub loaded: HashMap<u64, LoadedFontFace>,
}
```

### 4.5 Integration points

* FontResolver queries FontManager.
* NativeFontBackend uses platform handle from LoadedFontFace.
* ParagraphEngine uses LoadedFontFace for shaping.

---

## 5. Font Loading API

### 5.1 Load from file path

```
fn load_font_file(path: &str) -> Result<FontAsset>;
```

Behavior:

* Reads bytes
* Extracts family + style metadata
* Returns FontAsset

### 5.2 Load from memory

```
fn load_font_memory(data: Arc<Vec<u8>>) -> Result<FontAsset>;
```

Same behavior, but from memory.

### 5.3 Add to FontManager

```
fn register_font_asset(&mut self, asset: FontAsset) -> u64; // returns font_id
```

This:

* Parses font tables
* Constructs:

    * hb_face
    * hb_font
    * platform handle
* Generates deterministic `font_id`
* Inserts into `loaded`

### 5.4 Registering multiple faces

```
fn register_family(&mut self, family_name: &str, assets: Vec<FontAsset>);
```

Populates FontCollection.

---

## 6. Platform Integration

### 6.1 DirectWrite

Use:

* `IDWriteFactory::CreateFontFace` for memory fonts
* `IDWriteFactory::CreateFontFaceReference` for Windows 10+

Mapping:

* Use custom loader (IDWriteFontFileLoader + IDWriteFontFileStream) for memory.

PlatformFontHandle:

```
PlatformFontHandle::DirectWrite(IDWriteFontFace)
```

### 6.2 CoreText

Use:

* `CTFontCreateWithGraphicsFont`
* `CGDataProviderCreateWithCFData`
* `CGFontCreateWithDataProvider`

PlatformFontHandle:

```
PlatformFontHandle::CoreText(CTFontRef)
```

### 6.3 FreeType

Use:

```
FT_New_Memory_Face(ft_library, data_ptr, data_len, index)
```

PlatformFontHandle:

```
PlatformFontHandle::FreeType(FT_Face)
```

---

## 7. Deterministic Font ID Generation

```
font_id = hash64(
    family_name,
    style_weight,
    style_italic,
    postscript_name,
    font_table_SHA256
)
```

Rules:

* Never reuse IDs.
* Collisions are impossible for practical purposes.
* Minimize dependencies on OS-provided names.

---

## 8. Hot-Swapping

### 8.1 Adding new fonts

* Register new family or add faces to existing family.
* Invalidate caches in:

    * FontResolver
    * ParagraphEngine shaping cache
    * NativeFontBackend run cache

### 8.2 Removing fonts

* Remove from FontManager.
* Deregister `font_id`.
* Any existing shaped paragraph must gracefully fallback.

### 8.3 Replacing fonts

* Remove old asset.
* Register new asset.
* Resolve new faces promptly.

---

## 9. Integration With ParagraphEngine & Backends

### 9.1 ParagraphEngine

For each span:

1. Resolve style → ResolvedFontFace
2. Obtain `hb_font` & `hb_face` from LoadedFontFace
3. Shape with HarfBuzz
4. Use native backend to rasterize glyphs

### 9.2 NativeFontBackends

Use only rasterization functions; shaping is uniform via HarfBuzz.

Backends must expose font metrics consistent with HarfBuzz’s units-per-em.

---

## 10. Migration Plan

### Phase 0 — Set up FontManager with stub logic

Empty families, stub assets.

### Phase 1 — Implement memory/file font loaders

Working input of custom fonts.

### Phase 2 — Implement LoadedFontFace creation

* Build hb_face
* Build hb_font
* Build platform handle

### Phase 3 — Connect FontManager to FontResolver (RFC-049)

* Resolver queries FontManager.
* Primary + fallback resolution based on registered families.

### Phase 4 — Modify ParagraphEngine to use FontManager for all runs

* Remove dependency on glyphon/fontdb.

### Phase 5 — Enable hot-swapping

* Allow unloading & replacing assets.
* Recompute caches when assets change.

---

## 11. Testing Strategy

* Identity tests for consistent `font_id`.
* Load + shape with custom font (Inter, JetBrains Mono).
* TTC multi-face selection.
* Mixed fallback behavior (Latin + Cyrillic + Emoji).
* FreeType, CoreText, DirectWrite parity tests.
* Load from memory + shaping correctness.
* Hot-swap correctness:

    * replace normal face → all paragraphs update correctly.

---

## 12. Performance Notes

* HarfBuzz is stateless; engines reuse hb_font per face.
* Loading many fonts upfront is cheap; shaping dominates cost.
* Memory fonts stored in Arc are extremely cheap to swap.
* Paragraph caching prevents re-shaping on every frame.

---

## 13. Security Considerations

* Custom fonts may contain malicious OpenType tables.
* Must validate offsets before passing bytes to HarfBuzz.
* FreeType must be configured with safe rendering options.
* Hot-swapping must avoid dangling pointers:

    * use reference-counted platform handles where possible.
