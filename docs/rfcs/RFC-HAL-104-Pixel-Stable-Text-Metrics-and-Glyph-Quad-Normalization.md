# **RFC-HAL-104: Pixel-Stable Text Metrics & Glyph Quad Normalization**

**Status:** Draft
**Author:** Daedalus
**Depends on:**

* RFC-HAL-006 — Text & Font System
* RFC-HAL-024 — Coordinate Model
* RFC-HAL-025 — Multi-line Text Layout
* RFC-HAL-029 — Glyph Atlas Cache
* RFC-HAL-048 — Text Layout Engine
* RFC-HAL-050 — HarfBuzz Shaping Integration
* RFC-HAL-051 — Font Loading & Asset Management
* RFC-HAL-066 — Unified Glyph Raster Pipeline
* RFC-HAL-067 — Subpixel & SDF Text Rendering v2
* RFC-HAL-092 — Unified Typography Rules

---

# 1. **Problem Statement**

The current text pipeline produces visible **weight wobble**, **periodic drift**, **baseline instability**, and **glyph shimmering** during layout or scrolling.

Observed issues:

1. Vertical drift across lines due to unrounded ascents/descents.
2. Inconsistent baseline per glyph because raw shaping metrics flow directly into quad placement.
3. Horizontal drift every few characters due to unconstrained fractional X accumulation.
4. Glyph quads straddling pixel boundaries, causing inconsistent sampling.
5. Rasterized bitmap offsets mismatching quad offsets, creating subpixel tension.
6. No deterministic rule for snapping glyphs to a stable pixel grid.

All of these combine into intermittent “thick → thin → thick” oscillation you see in sequences like:

```
=====!=====
```

And they appear on **both macOS and Windows**, so this is not backend-specific.

---

# 2. **Goal**

Define a pixel-stable, deterministic text metric and quad placement model that:

* Eliminates drift in long lines.
* Locks baselines to integer-aligned values.
* Produces visually identical text regardless of content distribution.
* Keeps full shaping capability (ligatures, GPOS, clusters).
* Does not degrade features defined in 048/050/066/067.
* Applies at **layout time**, not at render time.

The system becomes **predictable**, **repeatable**, and **GPU-stable**.

---

# 3. **Design Overview**

The solution introduces four layered rules:

---

## **Rule 1 — Rounded Font Metrics (Load-Time Normalization)**

When a font instance is created:

* Ascent
* Descent
* Line gap
* Pixel-scale equivalents

are all passed through the Coordinate Model and normalized to **pixel-aligned values**:

```
rounded_ascent  = round(ascent * px_scale)
rounded_descent = round(descent * px_scale)
rounded_gap     = round(line_gap * px_scale)
```

These become canonical metrics for **all future layout**.

This stabilizes the vertical baseline globally.

---

## **Rule 2 — Physical Pixel Accumulation (X-axis Layout)**

The layout engine (048) must accumulate horizontal advances in **physical pixel space**, not logical space.

Procedure:

1. Convert advances to pixel units `advance_px = advance * scale_factor`.
2. `cursor_x_px += advance_px`.
3. Store `cursor_x_px` for quad generation.

The fractional part is not discarded yet — this happens at Rule 4.

This removes floating-point conversion drift between logical/physical domains.

---

## **Rule 3 — Raster-Time Offset Baking (Atlas Consistency)**

The rasterizer (066/067) must bake the following into the atlas metadata:

* bitmap origin
* baseline offset
* bearing offsets
* integer-aligned bounding boxes

The atlas then returns a **stable, pre-aligned** (offset, size).

Quad builders must stop computing bearings independently.

This locks raster origin and placement origin to one authority.

---

## **Rule 4 — Quad Snapping (Final Placement Normalization)**

Before emitting vertices:

1. Compute the “ideal” quad corner from shaped metrics + baked atlas offset.
2. Snap quad position to pixel boundaries:

```
quad.x = round(quad.x)
quad.y = round(quad.y)
```

3. Width and height remain untouched (bitmap size).

This ensures no glyph is ever placed straddling two pixels.

This is the core rule that fully removes the “every 5 glyphs wobble” effect.

---

# 4. **Pipeline Integration**

The normalized model modifies pipeline stages:

---

## **Stage A — Font Load (006/051 Integration)**

Compute normalized metrics once per font+size+scale factor.

Store in `NormalizedFontMetrics`.

---

## **Stage B — Shaping Output Adjustment (050 Integration)**

Shaping still produces:

* advance
* bearing
* cluster positions

but all vertical components are **reanchored** to normalized metrics:

```
glyph.y = rounded_ascent - bearing_y
```

No per-glyph float ascent allowed.

---

## **Stage C — Multi-line Layout (025/048 Integration)**

All line heights become:

```
line_height = rounded_ascent - rounded_descent + rounded_gap
```

Zero drift between lines.

---

## **Stage D — Atlas Lookup (029/066/067 Integration)**

Return stable baked offset to quad generator:

```
atlas_offset = baked_offset_px
atlas_size   = baked_bitmap_size_px
```

No independent bearing math.

---

## **Stage E — Quad Generation (TextEngine + Batcher)**

Construct quads:

```
x = glyph_x_px + atlas_offset.x
y = baseline_px - atlas_offset.y
```

Then snap:

```
x = round(x)
y = round(y)
```

Emit final quad.

---

# 5. **Guarantees**

The new model guarantees:

* All baselines are identical for a given font size.
* No drift when reshaping the same text block repeatedly.
* No cumulative X error in long lines.
* No Y wobble across glyphs.
* No variation in perceived stroke weight as cursor crosses fractional positions.
* Raster + layout alignment always match.

---

# 6. **Non-Goals**

* Does **not** remove ligatures.
* Does **not** remove GPOS kerning.
* Does **not** introduce fallback simplifications.
* Does **not** degrade HAL-067 SDF pipeline.
* Does **not** alter paragraph line breaking rules.

---

# 7. **Implementation Stages**

### **Stage 1 — Normalized Metrics**

Add normalized font metrics struct and scale logic.

### **Stage 2 — Replace Raw Bearings**

Make quad builder rely on atlas baked offsets.

### **Stage 3 — Pixel-Space Cursor**

Switch layout X accumulation to pixel units.

### **Stage 4 — Pixel Snapping**

Introduce round() snapping in glyph quad builder.

### **Stage 5 — Vertical Line Height Normalization**

Use normalized metrics in line layout.

### **Stage 6 — Integration Into 092 Typography Rules**

Extend Unified Typography Rules to define Halcyon’s pixel-aligned model.

---

# 8. **Expected Results**

* Text becomes completely stable.
* Repeated glyphs produce identical visual weights.
* No wobble or jitter during scrolling.
* Baseline unified across all fonts.
* Glyph rasterization and placement finally match.
