# **SPEC-R-019 — Nine-Patch & Border-Image Rendering (UI Skinning v1)**

**SPEC-R-019**
**Nine-Patch & Border-Image Rendering (UI Skinning v1)**
**Author:** Halcyon Architect
**Status:** Deferred — After theming system
**Version:** 1.0

**Depends On:**

* SPEC-R-001 Clip Stack Rework
* SPEC-R-002 GPU Clip Shaders & Rounded Masks
* SPEC-R-003 GPU Path Rendering Primer
* SPEC-R-010 Texture Filters & Pixel Grid Control
* SPEC-R-011 Blend Modes & Composite Operators
* SPEC-R-014 Layer Ordering v1
* SPEC-R-018 Pattern & Gradient Fill Engine v1

---

## Implementation Status

**Not implemented**

Nine-patch and border-image rendering are not implemented.

---

**Implements:**
A unified nine-patch and border-image rendering subsystem for scalable UI skinning:

* Android-style **9-slice** scaling
* CSS-style **border-image** with repeat/stretch modes
* Retina-sharp rendering via pixel-grid rules
* Optional corner-radius clipping
* Integration with backgrounds, buttons, panels, scrollbars, etc.

This SPEC provides the GPU-level model and layout semantics.

---

# **1. Motivation**

For real UI work, you need:

* scalable windows
* buttons with visual skins
* panels with decorated edges
* scrollbars with textured tracks
* bubble-like widgets with corner decorations

Vector-only paths cannot express all real UI skins.
Raster-only textures cannot scale cleanly.

**Nine-patch solves this** by slicing one texture into scalable + fixed regions.

Halcyon requires:

* 9-slice scaling
* border-image for arbitrary areas
* device-pixel-correct sampling
* transformable and animatable themes

---

# **2. Concepts**

## **2.1 Nine-Patch (9-Slice)**

Texture image divided into:

```
+-----+---------+-----+
| TL  |   T     | TR  |
+-----+---------+-----+
| L   | CENTER  | R   |
+-----+---------+-----+
| BL  |   B     | BR  |
+-----+---------+-----+
```

* corners remain unscaled
* edges stretch or repeat horizontally/vertically
* center stretches or tiles

## **2.2 Border-Image**

More general form:

```
border_image: url(...);
border_slice: 12 18 12 18;
border_repeat: stretch | repeat | round;
```

—

# **3. Types**

```
pub enum NinePatchRepeat {
    Stretch,
    Repeat,
    Round,
}

pub struct NinePatch {
    pub texture_id: TextureId,
    pub slice: Insets,          // pixel slice in SOURCE texture
    pub width: Insets,          // border widths in DESTINATION logical units
    pub repeat: NinePatchRepeat,
    pub opacity: f32,
    pub transform: Mat3x2,      // UV transform for advanced skins
}
```

`Insets = { top, right, bottom, left }`

This maps 1:1 to Android / CSS semantics.

---

# **4. Rendering Model**

## **4.1 Vertex Layout**

For each of the nine regions, generate a quad with:

```
position: vec2<f32>
uv: vec2<f32>
opacity: f32
```

Total: **9 quads** per nine-patch element.

## **4.2 Placement**

Destination rect: `RectF { x, y, w, h }`

Left border width = `width.left`
Right border width = `width.right`
Top border height = `width.top`
Bottom border height = `width.bottom`

Regions:

* corner TL: `(x, y)` → `(x + Lw, y + Th)`
* edge T: `(x + Lw, y)` → `(x + w - Rw, y + Th)`
* center: `(x + Lw, y + Th)` → `(x + w - Rw, y + h - Bh)`
* etc.

## **4.3 UV Calculation**

Source slice → 3×3 UV grid.

Rules:

* corners use exact UV
* edges either stretch or repeat
* center follows repeat/stretch mode

---

# **5. Repeat Modes**

## **5.1 Stretch**

Scale UV along axis.

## **5.2 Repeat**

Tile pattern:

```
uv_mod = frac(uv * repeat_count)
```

* stable under fractional scaling
* pixel-grid rules from SPEC-R-010 apply

## **5.3 Round**

Used by CSS:
The edge is divided into an integer number of tiles.

Algorithm:

1. ideal_tile = desired_length / tile_native
2. n = round(ideal_tile)
3. tile_size = desired_length / n
4. UV scale computed accordingly

---

# **6. Integration With Halcyon Layers**

Nine-patch is treated as a **background layer**.

Order relative to other layers:

1. Fill (solid/gradient/pattern)
2. Nine-patch / border-image
3. Clips
4. Path strokes
5. Text
6. Overlay layers

Matches SPEC-R-014 Layer Ordering.

---

# **7. Interaction With Rounded Clips**

Corners are clipped unless `transform` intentionally overrides.

GPU clip mask applies either:

* rounded rect (fast)
* arbitrary path clip (fallback)

Nine-patch quads remain rectangular; clipped visually.

---

# **8. Animation & Themeability**

Supported via HAL-074/076/077/078:

* opacity animation
* border-width animation
* UV transform animation
* theme switching (e.g., dark/light)
* interactive state highlighting

Halcyon style system can bind NinePatch as a style entry.

---

# **9. Testing Matrix**

### Layout Tests:

* all border widths = 0
* asymmetric widths
* extremely thick borders
* very small element rects

### Rendering Tests:

* stretch edges
* repeat edges
* round edges
* tiny scaling at 1×–3× DPR
* animated transforms

### Clip Tests:

* nine-patch inside rounded clip
* nested nine-patches
* nine-patch with path-based clips

### Theme Tests:

* dynamic texture swap
* UV transform animation
* opacity transitions

---

# **10. Implementation Plan**

## **Phase 1 — Core Types**

* Introduce NinePatch
* Introduce repeat modes

## **Phase 2 — Quad Generator**

* Local UV slicing
* Nine destination quads
* stretch/repeat/round logic

## **Phase 3 — GPU Render Pass**

* binds textures
* draws 9 quads via instancing
* integrates with layer ordering

## **Phase 4 — Style Integration**

* style cascade properties
* dynamic changes via StyleCache v2

## **Phase 5 — Optimization**

* texture atlas integration (future)
* batching for many nine-patch widgets
* corner rounding reuse

---

# **11. Future Extensions**

* SVG border-image support
* multi-layer skins per element
* dual-texture borders (inner/outer)
* dynamic borders for animated panels
* mipmapped nine-patch atlases
* multi-resolution packs for DPI buckets
