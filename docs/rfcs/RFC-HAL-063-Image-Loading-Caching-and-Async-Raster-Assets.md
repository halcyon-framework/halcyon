# RFC-HAL-064: Image Loading, Caching & Async Raster Assets

Inline Images, Block Images, Async Decode, GPU Upload Pipeline, Texture Batching

Status: Draft
Author: Daedalus
Depends on:

* **RFC-HAL-062** (Inline Widgets / Inline Elements)
* **RFC-HAL-063** (Block-Level Document Model)
* **RFC-HAL-050** (HarfBuzz Shaping / Glyph Pipeline)
* Halcyon Renderer & Glyph Atlas infrastructure
* Forthcoming: unified texture allocator (Atlas v2)

Planned follow-ups:

* RFC-HAL-065 (Interactive Embedded Widgets API)
* RFC-HAL-066 (Full HTML/Markdown Import/Export w/ images & blocks)
* RFC-HAL-067 (Document Selection Extensions)

---

## 1. Summary

This RFC defines Halcyon’s **complete image pipeline**:

* Inline images inside text runs (RFC-062)
* Block-level images (separate image blocks)
* Async image decode (PNG/JPEG/WebP/AVIF)
* Unified image cache (CPU cache + GPU texture)
* Reference-counted handles for inline widgets & blocks
* Texture batching inside renderer
* Automatic scaling for DPI changes
* Support for both small inline icons and large block images
* Graceful fallback when images aren’t loaded yet
* Undo/Redo compatibility (image references preserved)

This is the foundation to handle all image-based UI content in Halcyon documents and RichTextFields.

---

## 2. Motivation

Rich editing and document engines need:

* Inline emojis/images/thumbnails
* Block images (like Notion, Google Docs)
* Decoding buffers off the main thread
* Automatic caching to avoid repeated network/file loads
* Stable texture handles
* Efficient GPU uploads
* Late-arriving images (async) without layout collapse

Halcyon needs a unified, robust system rather than ad-hoc image usage.

---

## 3. Requirements & Invariants

### 3.1 Functional requirements

* R1: Load images from:

    * files
    * memory buffers
    * network (user-provided loader)
* R2: Async decode (no blocking UI thread).
* R3: CPU cache + GPU texture cache.
* R4: ImageHandle is stable, reference-counted.
* R5: Inline images define own metrics (RFC-062).
* R6: Block images scale to block width or intrinsic size.
* R7: Fallback placeholder while loading.
* R8: DPI scaling supported.
* R9: Undo/Redo stores references safely.

### 3.2 Invariants

* I1: Decoding never touches UI thread.
* I2: Image cache evicts LRU CPU buffers but keeps GPU textures referenced in layout.
* I3: GPU texture is immutable after initial upload (no partial updates).
* I4: Layout engine receives size (width/height) before GPU load.
* I5: Inline elements treat images as fixed metrics; no variable glyph-like shaping.

---

## 4. Core Data Structures

### 4.1 ImageHandle

Stable reference:

```
pub struct ImageHandle {
    id: ImageId,
}
```

Internally reference-counted by the ImageCache.

### 4.2 ImageCache

```
struct ImageCache {
    cpu_cache: HashMap<ImageId, DecodedImage>,
    gpu_cache: HashMap<ImageId, GpuImage>,
    pending: HashMap<ImageId, PendingJob>,
}
```

Roles:

* Receives load requests
* Starts async decode
* Stores CPU decoded buffer
* Uploads to GPU when needed
* Drops CPU buffer when GPU texture is live (optional)

### 4.3 DecodedImage

Raw decoded image:

```
struct DecodedImage {
    width: u32,
    height: u32,
    pixels: Vec<u8>, // RGBA8
}
```

### 4.4 GpuImage

GPU-side texture + metadata:

```
struct GpuImage {
    texture_id: TextureId,
    width: u32,
    height: u32,
    scale: f32, // device pixel ratio
}
```

---

## 5. Loading Pipeline

### 5.1 Request stage

Any part of the UI requests:

```
let handle = image_loader.load("file.png");
```

ImageLoader returns an `ImageHandle` immediately; no blocking.

### 5.2 Async decoding

Separate thread/task:

* Loads input: file or memory
* Detects format (PNG/JPEG/WebP/AVIF)
* Decodes to RGBA
* Stores DecodedImage into cpu_cache
* Signals UI thread: “image_available(id)”

### 5.3 Layout phase

ParagraphEngine or DocumentRenderer:

* Queries ImageCache for dimensions of handle:

    * If loaded → use real size
    * If not loaded → use placeholder size

This ensures stable layout even before GPU upload.

### 5.4 GPU upload stage

When renderer requests GPU texture:

* If not in gpu_cache:

    * Upload DecodedImage
    * Create GpuImage
    * Optionally remove CPU buffer
* Return texture handle

---

## 6. Inline Images (RFC-062 Integration)

Inline images behave like inline widgets:

### 6.1 Inline metrics

InlineImage defines:

```
InlineMetrics {
    advance = width
    ascent = height - baseline_offset
    descent = baseline_offset
}
```

Baseline offset configurable.

### 6.2 Placeholder before load

Before decode completes:

* Use placeholder advance (16px or user-specified)
* Replace with actual metrics once loaded
* Invalidate layout and repaint

### 6.3 Interaction

Inline images are non-interactive by default but can be configured as clickable inline widgets.

---

## 7. Block Images

Block image block:

```
BlockKind::Image {
    handle: ImageHandle,
    caption: Option<RichTextModel>,
    alignment: ImageAlignment,
    size_mode: ImageSizeMode,
}
```

### 7.1 Layout

BlockRenderer computes:

* image width based on size mode
* image height preserving aspect ratio
* renders image centered / left / right
* draws caption as RichTextModel below

### 7.2 Size modes

```
enum ImageSizeMode {
    Intrinsic,         // image's natural size
    FitToWidth,        // match block width
    Custom(f32, f32),  // explicit width/height
}
```

### 7.3 Placeholder

Before decode:

* Render grey block of placeholder size
* Re-layout when loaded

---

## 8. Texture Batching & Rendering

Renderer batching rules:

* All images rendered after glyph pass
* GpuImage textures grouped by texture_id
* Batching retained per frame

Pipeline:

1. Draw text glyphs
2. For each image quad:

    * Bind associated texture
    * Draw quad with textured triangle strip

Images and text share vertex buffers but use different texture bindings.

---

## 9. DPI Scaling

On DPI change:

* GPU textures do not need to be re-uploaded (raster remains same)
* Inline metrics scale by device pixel ratio
* Block images scaled at render time
* Option: allow high-DPI reloading if user requests “Retina images only”

---

## 10. Undo/Redo Behavior

Undo/Redo stores:

* ImageHandle ids
* Not raw images
* Metadata for block images (size/alignment)

This ensures:

* No duplicate heavy image memory stored
* Undo does not re-trigger decodes

---

## 11. Clipboard Interaction

### 11.1 Inline images

Preserved only in Halcyon JSON.
HTML might embed Base64 data URLs.
RTF and MD ignore and drop images.

### 11.2 Block images

Clipboard JSON includes:

* block kind
* handle id
* caption spans
* resize attributes

HTML export generates `<img src="data:...">` if allowed.

---

## 12. File & Network Loading

Halcyon does not dictate source; apps provide loaders:

```
trait ImageSource {
    fn load_bytes(&self, uri: &str) -> Future<Bytes>;
}
```

ImageLoader delegates decode to:

* libpng / tiny-skia / stb_image / image-rs / mozjpeg / libwebp / AVIF decoder
* chosen at compile-time or via feature flags

---

## 13. Memory Model

### 13.1 CPU cache

LRU strategy:

* drop least recently used decoded buffers
* retain GPU textures if used in layout

### 13.2 GPU cache

Textures freed when:

* No references in document
* Not used for N consecutive frames
* App requests memory cutback

---

## 14. Errors & Fallbacks

If decode fails:

* Replace image with error placeholder
* Retain aspect ratio guessed from header if available
* Do not crash renderer

---

## 15. Migration Plan

### Phase 0

ImageHandle + basic ImageCache scaffolding.

### Phase 1

Async decode pipeline.

### Phase 2

GPU upload + renderer integration.

### Phase 3

InlineImage integration with RFC-062.

### Phase 4

Block image block type (RFC-063 extension).

### Phase 5

Clipboard serialization/deserialization for images.

### Phase 6

Expose API in RichTextField & DocumentEngine.

---

## 16. Testing Strategy

* Load PNG, JPEG, WebP, AVIF
* Inline images in text runs
* Block images resized across DPIs
* Async load ordering correctness
* Undo/Redo with image references
* Copy/paste Halcyon JSON with images
* HTML import/export with data URIs
* Placeholder after failed decode
* Large images memory pressure tests
* Texture eviction and reuse
