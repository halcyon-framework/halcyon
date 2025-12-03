# **RFC-HAL-066 — Unified Glyph Raster Pipeline (CPU Raster → GPU Atlas → Text Quads)**

**RFC-HAL-066**
**Unified Glyph Raster Pipeline**
**Author:** Halcyon Architect
**Status:** Implemented
**Version:** 1.1
**Depends On:**

* RFC-HAL-047 Native Text Backends
* RFC-HAL-048 Text Layout Engine
* RFC-HAL-049 Font Resolution
* RFC-HAL-050 HarfBuzz Complex Shaping
* RFC-HAL-051 Font Loading / Hot-Swap
* RFC-HAL-065 Shaping Implementation

**Implements:**
A single, unified, cross-platform glyph pipeline:

1. CPU rasterizers (DirectWrite / CoreText / FreeType)
2. Halcyon GlyphBitmap (normalized bitmap format)
3. GPU glyph atlas (multi-channel R8 or RGBA8)
4. Text vertex layout (runs → quads → instances)
5. Text fragment shader (grayscale now, RGB AA later with 064)

This is the final piece before the renderer-level RFCs (028/034/040/045).

---

## Implementation Status

**Implemented**

Existing modules/files:
- `src/renderer/glyph_atlas.rs` — GlyphAtlas, GlyphKey, AtlasEntry, SkylinePacker (R8 format)
- `src/renderer/wgpu_renderer.rs` — Text vertex building, quad generation, atlas bind groups
- `src/core/glyph_quad.rs` — GlyphToQuadParams, build_quad_from_glyph
- `src/platform/native_font_backend_directwrite.rs` — DirectWrite rasterizer (Windows)
- `src/platform/native_font_backend_coretext.rs` — CoreText rasterizer (macOS)
- `src/platform/native_font_backend_freetype.rs` — FreeType rasterizer (Linux)

---

## **1. Motivation**

Now that:

* shaping works (RFC-065)
* font resolution works (RFC-049)
* font loading works (RFC-051)
* native backends are present (RFC-047)

…Halcyon needs the **unified glyph raster → atlas → quad** pipeline.

Today the renderer still uses:

* Glyphon’s R8 atlas
* Glyphon’s grayscale shader
* No subpixel renderer
* No FreeType/CText/DWrite unification
* No run-to-quad pipeline
* No atlas eviction/packing control

066 replaces that entire legacy structure.

---

## **2. Goals**

### **2.1 Primary**

* One Halcyon glyph pipeline for all OSes
* Deterministic CPU raster output
* Unified `GlyphBitmap` struct
* Unified GPU glyph atlas
* Run → positioned quad → instance generation
* Full support for:

    * LTR/RTL
    * Complex scripts
    * Ligatures
    * Combining marks
    * Arbitrary scale & DPR

### **2.2 Secondary**

* Basic grayscale rendering as foundation
* Subpixel RGB path deferred to RFC-064
* Support for variable pixel densities
* Deterministic atlas packing
* Stable atlas keys (`font_id`, glyph_index, px_size)

---

## **3. Architecture Overview**

```
         HarfBuzz (shaping)
                 ↓
   ShapedRun { glyph_id, x, y, advance }
                 ↓
     NativeRasterizer (per platform)
                 ↓
         GlyphBitmap { w, h, bearing_x, bearing_y, data[] }
                 ↓
        GlyphAtlas.pack() → atlas_id, uv rect
                 ↓
  Renderer builds quads for every shaped glyph
                 ↓
       Text Shader (grayscale or RGB)
                 ↓
                    Frame
```

---

## **4. CPU Rasterizers (Unified Interface)**

### **4.1 Trait**

```
pub trait NativeGlyphRasterizer {
    fn rasterize_glyph(
        &self,
        face: &ResolvedFontFace,
        glyph_id: u32,
        px_size: f32,
        dpr: f32,
    ) -> Option<GlyphBitmap>;
}
```

### **4.2 Raster Output Standard**

All rasterizers output **the same normalized structure**:

```
pub struct GlyphBitmap {
    pub width: u32,
    pub height: u32,
    pub bearing_x: f32,
    pub bearing_y: f32,
    pub advance_x: f32,
    pub data: Vec<u8>,        // R8 grayscale or RGB channels
    pub format: GlyphFormat,  // Grayscale | SubpixelRGB
}
```

### **4.3 Backends**

* Windows → DirectWrite
* macOS → CoreText
* Linux → FreeType

All produce identical `GlyphBitmap`.

---

## **5. GPU Glyph Atlas (Unified GPU Layer)**

### **5.1 Atlas Format**

Two modes:

```
R8Unorm        // grayscale
RGBA8Unorm     // subpixel RGB (RFC-064)
```

### **5.2 Subpixel Bitmap Semantics**

`GlyphBitmap::SubpixelRgb` does **not** represent a complete visual glyph.
It represents LCD coverage only.
Final appearance depends on sampling the background color and running the platform compositing equations.

Atlas stores coverage; renderer must composite using:

* background color via sampling
* linear-light math
* per-channel coverage

This prevents developers from assuming SubpixelRgb is a normal texture.

### **5.3 Atlas Key**

```
(font_id, glyph_id, px_size, format)
```

### **5.4 Structure**

```
pub struct GlyphAtlas {
    texture: wgpu::Texture,
    allocator: ShelfPacker,
    entries: HashMap<AtlasKey, AtlasEntry>,
}
```

### **5.5 Insertion Algorithm**

1. Check if atlas contains key
2. If not → allocate shelf region
3. Upload bitmap to correct channel format
4. Store `uv_min`, `uv_max`, `advance`, bearings

### **5.6 Eviction (Future RFC)**

066 requires no eviction.
Atlas grows until full.

---

## **6. Run → Quad Layout**

### **6.1 Input**

`Vec<ShapedCluster>` from RFC-065.

### **6.2 Output**

List of **positioned glyph quads**.

```
struct GlyphQuad {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub uv_min: [f32; 2],
    pub uv_max: [f32; 2],
    pub color: [f32; 4],
}
```

### **6.3 Rules**

* x/y apply shaped cluster offsets
* bearing + atlas rect drive quad origin
* advance accumulates x
* Hebrew/Arabic reverse direction already handled by shaping
* Final positions are always in **absolute logical space** (per RFC-024)

---

## **7. Renderer Integration**

### **7.1 Vertex Format**

```
position: vec2<f32>
uv: vec2<f32>
color: vec4<f32>
```

### **7.2 Instances**

Renderer uses **instanced drawing**:

* one quad per glyph
* per-glyph instance buffer
* static quad vertex buffer (two triangles)

### **7.3 Fragment Shader (Grayscale Path)**

```
coverage = textureSample(atlas, uv).r;
out = fg_color * coverage;
```

### **7.4 Subpixel Path**

Deferred to RFC-064 (RGB channels).

---

## **8. Integration With HarfBuzz (RFC-065)**

066 consumes clusters exactly as 065 provides them:

* cluster order
* advances
* x/y offsets
* glyph IDs
* run direction
* run boundaries

066 does **no shaping of its own**.

---

## **9. Migration & Removal of Legacy Code**

### **Remove Entirely:**

* glyphon::FontSystem
* glyphon::Cache
* Glyphon atlas
* Glyphon shaping paths
* Glyphon text shaders
* Glyphon quad builder

### **Replace With:**

* Halcyon NativeGlyphRasterizer (platform dependent)
* Halcyon GlyphAtlas
* Halcyon run-to-quad path
* Halcyon text shader

---

## **10. Testing Matrix**

**CPU Raster Tests:**

* Latin, Cyrillic, Arabic, Hebrew, Devanagari
* All platforms produce identical bitmap boundaries
* Bearing correctness
* Advance correctness

**Atlas Tests:**

* Packing correctness
* Reuse correctness
* Multi-size correctness

**Rendering Tests:**

* Crisp grayscale AA
* No vertical drift
* No horizontal drift
* No position jitter at fractional Y

---

## **11. Implementation Plan**

### **Phase 1 — CPU Raster Unification**

* Implement `NativeGlyphRasterizer` for:

    * DirectWrite
    * CoreText
    * FreeType

### **Phase 2 — GlyphBitmap Implementation**

* Normalize outputs
* Ensure identical metrics layout
* Encode grayscale and future RGB

### **Phase 3 — GPU Atlas**

* Create texture
* Implement shelf packer
* Implement upload path
* Implement lookup path

### **Phase 4 — Run → Quad Builder**

* Transform clusters to quads
* Implement advance accumulation
* Respect bearings and offsets

### **Phase 5 — Renderer Integration**

* Add text pass to wgpu renderer
* Add instancing
* Add grayscale shader
* Hook into scene graph

### **Phase 6 — Removal of Glyphon**

* Delete glyphon references
* Delete old shaders
* Delete old atlas
* Ensure FontResolver + Shaper are used globally

---

## **12. Implementation Notes**

### **12.1 Completed (v1.1)**

#### Core Types Added

* `GlyphFormat` enum in `src/platform/native_font_backend.rs`
  - `Grayscale` (R8) — current default
  - `SubpixelRgb` — reserved for RFC-064

* `GlyphBitmap` extended with `format: GlyphFormat` field

* `GlyphKey` extended with `format: GlyphFormat` field
  - `GlyphKey::new()` defaults to Grayscale
  - `GlyphKey::with_format()` for explicit format

#### Run→Quad Builder

* New module: `src/core/glyph_quad.rs`
  - `GlyphQuad` struct per RFC-066 spec
  - `RunToQuadParams` for builder configuration
  - `build_quad_from_cluster()` core builder function
  - `run_advance_phys()` / `run_advance_logical()` helpers

#### Backend Updates

All native backends now set `format: GlyphFormat::Grayscale`:
* DirectWrite (`native_font_backend_directwrite.rs`)
* CoreText (`native_font_backend_coretext.rs`)
* FreeType (`native_font_backend_freetype.rs`)
* Glyphon (`native_font_backend_glyphon.rs`)

#### Renderer Pipeline

The existing text pipeline in `wgpu_renderer.rs` already implements:
* R8 glyph atlas with `SkylinePacker`
* Text shader with gamma-corrected coverage
* Glyph → quad building via `collect_text_quads()`

### **12.2 Future Work (RFC-064)**

* Subpixel RGB rendering path
* macOS linear-light blending
* RGBA8 atlas texture support
* Platform-specific subpixel rasterizers
