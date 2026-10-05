# **SPEC-HAL-024 — Coordinate Model (Authoritative)**

> **Paired amendment status — Proposed (2026-10-05):** The scoped
> SPEC-HAL-363/364 text in this document is part of the proposed paired adoption
> package, not an independent adoption or implementation claim. It becomes
> effective only with joint adoption of
> [SPEC-HAL-363](SPEC-HAL-363-Transient-Presentation-Coordination-and-Lifetime.md)
> and [SPEC-HAL-364](SPEC-HAL-364-Presentation-Occurrences-Coverage-and-Execution-Admission.md)
> and their required scoped amendments. The existing declared status and
> implementation evidence apply to the pre-existing contract. All unlisted
> clauses and ordinary-owner boundaries remain unchanged.

**Status:** Stable
**Implementation:** Complete
**Supersedes:** All coordinate-related content in SPEC-HAL-001…011
**Enforced by:** Claude Code, Halcyon Core
**Scope:** Layout → Paint → Scene → Renderer → Events → Hit-Test

This SPEC defines the **only allowed coordinate model** for Halcyon.
It overrides and replaces all older definitions.

## Implementation Status

| Stage | Description | Status |
|-------|-------------|--------|
| Stage 2 | `absolute_xy` layout plumbing | Complete |
| Stage 3 | `absolute_paint_rect` stored per node | Complete |
| Stage 3B | Scroll-aware `absolute_paint_rect` for hit-testing | Complete |
| Stage 4 | Hit-test uses `absolute_paint_rect` | Complete |
| Stage 5 | Platform boundary normalizes pointer coords | Complete |
| Stage 6 | Event router uses `absolute_paint_rect` | Complete |
| Stage 7 | Renderer uses `absolute_paint_rect` as canonical geometry | Complete |

---

# ============================================================

# **LAYER A — THE HAMMER (NON-NEGOTIABLE LAWS)**

# ============================================================

These laws override *all* other documentation.
Claude Code must treat them as **absolute truth**.

Short. Brutal. Final.

---

## **1. Only three coordinate spaces exist. No others.**

1. **Relative Logical Space**
   Output of layout. Rect.x/y are **relative to parent**.

2. **Absolute Logical Space**
   Computed **only during traversal** (paint + hit-test).
   `abs = parent_abs + rect`.

3. **Physical Space**
   Exists **only inside the renderer**.
   Used for scissor rects, glyph rasterization, GPU operations.

Nothing else is allowed.
No “root UI”, no “window space”, no “widget local”, no hybrids.

---

## **2. Layout produces ONLY relative logical rects**

Widgets MUST store:

* `rect.x` and `rect.y` relative to parent
* `rect.width` and `rect.height` in logical units

Widgets must NOT store nor compute:

* absolute coordinates
* physical coordinates
* DPI-scaled values
* global positions

---

## **3. Absolute logical coordinates are computed ONLY by traversal**

Only two functions are allowed to compute absolute coordinates:

1. **paint_node()**
2. **hit_test_node()**

Both MUST compute:

```
abs_x = parent_abs_x + rect.x
abs_y = parent_abs_y + rect.y
```

Widgets must NEVER do this.
SceneNodes must NEVER do this.
Renderer must NEVER do this.

Traversal owns absolute space.

**363/364 scoped amendment:** Traversal remains sole producer of canonical absolute logical
coordinates, authoritative clip/scroll scope and hit-test geometry. The engine
may additionally publish a SPEC-HAL-364-certified presentation occurrence with
an explicit source-to-host mapping. The renderer MAY execute that already-resolved
mapping only under its admitted profile; it SHALL NOT infer parent geometry,
recompute layout or choose a logical transform.

---

## **4. Widgets NEVER:**

* compute absolute coordinates
* compute physical coordinates
* apply scroll offsets
* apply clip rects
* paint children
* produce scissor rects
* use scale_factor
* read window size directly
* read DPI or physical resolution
* do “+ padding” in global/screen space
* apply transformations

Widgets operate ONLY in relative logical coordinates.

---

## **5. Clipping is applied ONLY by traversal**

* Widgets must NOT clip.
* ScrollArea must NOT call begin_clip / end_clip.
* No widget may generate its own ClipNode.
* Only traversal may push ClipNodes.

Clips are axis-aligned rectangles in **absolute logical** space.

**363/364 scoped amendment:** Canonical clips retain their owner-generated geometry and ordering.
SPEC-HAL-364 presentation masks and certified transported historical internal
coverage are distinct engine-authored paint data, not widget-generated canonical
ClipNodes. No widget gains child-paint, absolute-coordinate, scroll or clipping
authority. Ordinary axis-aligned/scissor behavior is unchanged; affine or
soft-mask execution needs an explicit pipeline profile.

---

## **6. Scroll offsets are applied ONLY by traversal**

ScrollArea stores:

* `scroll_x`, `scroll_y`
* `viewport_size`
* `content_size`

Traversal applies:

```
content_abs_x = parent_abs_x + rect.x - scroll_x
content_abs_y = parent_abs_y + rect.y - scroll_y
```

Widgets do NOT offset their children.
Widgets do NOT compute clipped child rects.

**363/364 scoped amendment:** An occurrence records actual pre/applied-scroll provenance and
applies each owner mapping once. It cannot change the scroll owner's state or
invent a second scroll transform.

---

## **7. Logical → Physical conversion happens ONLY inside renderer**

Allowed conversion operations:

* logical → physical scissor
* logical → physical text bounds
* logical → physical glyph positions
* logical → NDC (width/height)

Widgets NEVER touch physical space.

**363/364 scoped amendment:** SPEC-HAL-364 source/host mappings remain logical presentation
values. Exactly-once DPR conversion still belongs to the existing renderer
owner; a profile must preserve each pipeline's admitted conversion path.

---

## **8. Clip bounds propagate to BOTH rects and text**

* Traversal creates ClipNodes with absolute logical bounds
* Renderer converts those bounds to physical
* Rects MUST respect scissor
* Text MUST respect TextBounds derived from clip

If rect clips but text doesn’t → it violates this SPEC.

---

## **9. Event coordinates transform in exactly this order**

1. **Physical (raw winit)**
2. **Logical**
   (`/ scale_factor`)
3. **Absolute logical**
4. **Local logical = absolute − widget_abs**

Widgets receive ONLY local logical coordinates.

---

## **10. Hit-testing must mirror paint traversal EXACTLY**

Absolute logical computation MUST be identical to paint.

Clip boundaries MUST be respected.

Scroll offsets MUST be respected.

Same formula, same ordering, same rules.

**363/364 scoped amendment:** Paint and hit testing SHALL share canonical traversal geometry,
authoritative clips and scroll computation. Additional admitted presentation
mapping affects paint only and SHALL NOT be inverted into input geometry.
“Exactly” in this section refers to canonical traversal, not projected pixels.

---

## **11. No ad-hoc math anywhere**

Forbidden:

* rect.x + some_global_offset
* mixing logical & physical
* mixing relative & absolute
* doing layout using physical
* computing clip rects in widgets
* pushing ClipNodes from widgets
* widget-specific coordinate hacks

---

## **12. Renderer cannot infer logical coordinates**

Renderer receives:

* absolute logical positions from scene graph
* logical clip rects
* conversion rules
* scale_factor

Renderer must not:

* recompute layout
* interpret child-parent relationships
* reorder clips
* invent logical → logical transforms; only upstream-certified SPEC-HAL-364 mapping execution is permitted within the paired scope
* compute absolute logical

Renderer = pure translation layer.

**363/364 scoped amendment:** Renderer-invented logical transforms are forbidden. Mechanical
execution of an upstream-certified SPEC-HAL-364 transform is permitted only
under its admitted profile; coordinate bases, clip classes, mapping order and
exactly-once DPR conversion SHALL be explicit. This is no canonical coordinate
system or permission to infer absolute positions.

---

# ============================================================

# **LAYER B — FORMAL STRUCTURED SPEC (PROFESSIONAL, COMPLETE)**

# ============================================================

This section expands Layer A into a full professional specification.
Layer A always overrides ambiguities.

---

# **1. Coordinate Spaces**

## **1.1 Relative Logical Space (layout space)**

* Origin: top-left of widget’s parent
* Units: logical pixels
* Output of `layout()`
* Stored in widget tree (`rect.x`, `rect.y`, `rect.w`, `rect.h`)

## **1.2 Absolute Logical Space**

* Origin: root widget’s top-left
* Units: logical pixels
* Computed during traversal (paint + hit-test)
* Defines the scene graph nodes fed to renderer

## **1.3 Physical Space (GPU space)**

* Units: physical pixels
* Only renderer uses it
* Renderer receives logical values and converts them using `scale_factor`

---

# **2. Transform Graph**

Allowed conversions:

```
physical → logical (platform layer only)
logical → physical (renderer only)
relative logical → absolute logical (paint + hit-test only)
absolute logical → local logical (event routing only)
```

All other conversions forbidden.

**363/364 scoped amendment:** The Layer A §12 exception is mechanical execution of a resolved
presentation mapping, not an additional canonical conversion or inferred layout.
“All other conversions” does not prohibit that expressly admitted execution.

---

# **3. Layout Model**

### **3.1 Layout produces relative logical rects**

Layout must:

* not compute absolute
* not apply DPI
* not apply scroll
* not apply clip
* not read physical sizes
* not access scale_factor

### **3.2 Constraints**

Constraints are always logical.

### **3.3 ScrollArea layout**

ScrollArea:

* determines viewport_size
* lays out content with width constrained to viewport width
* content_size stored
* no clip applied
* no scroll applied
* no child offset applied

---

# **4. Paint Traversal**

Traversal is the **canonical owner** of:

* absolute logical coords
* scroll offsets
* clip propagation
* z-order
* scene graph construction

### **4.1 Absolute coordinate computation**

```
abs_x = parent_abs_x + rect.x
abs_y = parent_abs_y + rect.y
```

Scroll offset applied when descending into content.

### **4.2 Clip propagation**

Traversal creates:

```
SceneNode::Clip { rect: abs_clip_rect, children: [...] }
```

**363/364 scoped amendment:** Layer A §§5/12 and SPEC-HAL-364 C1–C10 distinguish current
authoritative clips, certified historical InternalCoverage, live barriers and
additional presentation masks. Their scope, geometry and coverage multiplicity
cannot be collapsed into one root crop.

### **4.3 Scroll propagation**

When entering content node of ScrollArea:

```
content_abs_x -= scroll_x
content_abs_y -= scroll_y
```

### **4.4 Scene Graph**

Traversal builds a scene of:

* Rects
* Text
* Clips
* Layers

All in **absolute logical** coordinates.

---

# **5. Renderer Model**

Renderer receives a scene graph of **absolute logical** nodes.

### **5.1 Logical → Physical Conversion**

Renderer converts:

* scissor rects
* text bounds
* glyph positions
* NDC coordinates

Only renderer may use scale_factor.

### **5.2 Clip → Scissor**

`SceneNode::Clip` → push scissor rectangle

### **5.3 Text Bounds**

Every text node must receive **clip bounds** propagated from traversal.

Renderer resolves:

```
TextBounds {
  left   = logical_left * scale_factor
  top    = logical_top * scale_factor
  right  = logical_right * scale_factor
  bottom = logical_bottom * scale_factor
}
```

If this does not match clip, violation.

**363/364 scoped amendment:** The Layer A §12 exception permits only mechanical execution of
upstream-certified presentation values. It transfers no logical-geometry,
clip-policy, layout, timing or source-admission authority to the renderer.

---

# **6. Hit-Testing Model**

Must mirror paint traversal exactly:

* same absolute computation
* same scroll offset logic
* clip boundaries enforced
* depth-first recursion
* returns deepest hit

Conversions:

```
physical → logical (platform)
logical → absolute (unchanged)
local = absolute − widget_abs
```

**363/364 scoped amendment:** The canonical traversal equivalence in Layer A §10 remains;
presentation projection never changes these hit-test conversions or regions.

---

# **7. Event Routing Model**

### **7.1 Physical → Logical**

Platform converts:

```
logical = physical / scale_factor
```

### **7.2 Logical → Local**

Routers subtract widget absolute coordinates computed from hit-testing.

### **7.3 Widgets receive only local logical**

Widgets must never see absolute or physical coordinates.

---

# **8. DPI Model**

### **8.1 Core NEVER sees DPI**

Core is purely logical.

### **8.2 Renderer ONLY uses scale_factor**

Renderer converts logical → physical.

---

# **9. Clip & Scroll Invariants**

1. Clip applies to rects **and** text
2. Clip propagated as absolute logical
3. Scroll offset applied only once in traversal
4. Nested ScrollAreas allowed
5. Widgets never manipulate scroll of parent

**363/364 scoped amendment:** For occurrences, the Layer A §§5–7/12 scoped distinction applies.
Canonical clips and scroll mappings remain owner-generated; transported
historical coverage and presentation masks require SPEC-HAL-364 certification.

---

# **10. Forbidden Operations (Formal)**

Widgets may NOT:

* compute absolute coords
* compute physical coords
* compute clip rects
* offset children manually
* clip manually
* do any geometry in physical space
* use DPI or scale_factor
* read window size
* paint children
* apply transformations
* generate ClipNodes

Renderer may NOT:

* compute absolute logical
* interpret widget structure
* reorder Clips
* generate logical coords

LayoutContext may NOT:

* access renderer
* use scale_factor

**363/364 scoped amendment:** The logical-transform prohibition excludes only mechanical
execution expressly admitted by Layer A §12. All widget-specific coordinate,
layout, clip, scroll and DPR prohibitions remain.

---

# **11. Invariants**

The following MUST hold at all times:

1. All widget rects in tree = relative logical
2. Scene graph = absolute logical
3. GPU scissor = physical
4. TextBounds = physical from logical clip
5. Paint traversal = only producer of absolute & clip
6. Event routing uses the same absolute model as paint
7. No coordinate math exists outside these rules

**363/364 scoped amendment:** Canonical absolute positions remain traversal-produced.
The separate immutable presentation mapping described in Layer A §12 may be
executed downstream; it is not another source of canonical coordinates.

---

# ============================================================

# **LAYER C — COORDINATE SPACES (CANONICAL)**

# ============================================================

This section defines the canonical coordinate space names used throughout
the codebase and documentation. All code and comments must use these names.

---

## **Canonical Coordinate Spaces**

### **1. Local**

Widget-local coordinates; origin at the widget's own top-left.
Used inside widgets during layout and painting.

- Origin: top-left of the widget itself
- Units: logical pixels
- Usage: internal widget calculations, event handlers receiving local positions

### **2. Layout Logical**

Coordinates in logical units, relative to the parent widget, with DPI stripped out.
This is what the layout engine works in.

- Origin: top-left of parent widget
- Units: logical pixels
- Usage: layout output (`rect.x`, `rect.y` stored in widget tree)
- Equivalent to "Relative Logical Space" in Layer A/B

### **3. Absolute Logical**

Coordinates in logical units, relative to the root window.
This is what hit testing and scene graph use as the "global" space.

- Origin: top-left of root widget / window content area
- Units: logical pixels
- Usage: scene graph nodes, hit-testing, paint traversal output
- Computed only during traversal: `abs = parent_abs + rect`

### **4. Physical**

Pixel / device units, after applying DPI scale.
This is what the OS / windowing system and GPU surfaces operate in.

- Origin: top-left of window surface
- Units: physical pixels (device pixels)
- Usage: scissor rects, glyph rasterization, GPU operations, winit events
- Conversion: `physical = logical * scale_factor`

### **5. NDC (Normalized Device Coordinates)**

Normalized device coordinates in clip space ([-1, 1]²).
GPU-only, produced just before the vertex shader writes positions.

- Origin: center of viewport
- Range: x ∈ [-1, 1], y ∈ [-1, 1]
- Usage: vertex shader output, GPU clip space
- Conversion: done in vertex shader from physical coordinates

---

## **Current Code Terms → Canonical Names**

| Current Code Location / Term | Canonical Name |
|------------------------------|----------------|
| Widget rects in `widget_tree` (`rect.x`, `rect.y`) | **Layout Logical** |
| Window/event positions from winit | **Physical** |
| `RectF` used by renderer batching | **Absolute Logical** (target model) |
| Scene graph node positions | **Absolute Logical** |
| Hit-test input coordinates (after `/scale_factor`) | **Absolute Logical** |
| Event coordinates delivered to widget handlers | **Local** |
| GPU scissor rect values | **Physical** |
| Vertex shader position output | **NDC** |

---

## **Conversion Rules**

**Rule:** All layout and widget logic work in **Logical** space (Local, Layout Logical, or Absolute Logical depending on context).

**Rule:** All platform/window/event APIs talk **Physical**.

**Rule:** Conversion between Logical and Physical goes through a **single helper module** (`utils::coords`), not hand-rolled `* scale` math.

**Rule:** Only traversal (paint/hit-test) may convert Layout Logical → Absolute Logical.

**Rule:** Only the renderer may convert Absolute Logical → Physical → NDC.

---

## **Stage 5: Platform Boundary Normalization**

All inbound pointer positions from winit (`CursorMoved`, `MouseInput`, `MouseWheel`, `Touch`)
are in **Physical** coordinates.

**Conversion requirement:** These must be converted to **Absolute Logical** using
`utils::coords::physical_xy_to_logical_point()` **once** at the platform boundary
(in `platform/window.rs`), before being passed to any core systems.

**Consumers:** `WidgetTree::hit_test(x, y)` and widget pointer handlers must assume
all incoming coordinates are **Absolute Logical**. No ad-hoc `/scale_factor` math
is allowed outside of `utils::coords`.

---

# ============================================================

# **LAYER D — SCROLL GEOMETRY INVARIANTS**

# ============================================================

**Added**: 2025-12-23 (virtualization black gap fix)

This section formalizes geometry invariants for ScrollArea content coverage.

---

## **ScrollArea Content Coverage**

**INV-COORD-SCROLL-1 — Content Rect Coverage**

ScrollArea MUST assign its content child a rect height >= viewport_height.

```
child_rect_height = max(content_layout_result.size.height, viewport_height)
child_rect_width  = max(content_layout_result.size.width, viewport_width)
```

**Rationale:**
In virtualized mode, the realized content height may be smaller than the
viewport (e.g., only 25 items realized when viewport shows 30). The child
rect MUST still cover the viewport to prevent black gaps.

**Clarification:**
- This is **visual coverage**, not scroll extent
- `content_size` still represents full logical content (e.g., 100k items)
- `child_rect` is allowed to be larger than realized content

**INV-COORD-SCROLL-2 — Scroll Transform Application**

Scroll transform (`scene.begin_scroll(offset)`) is applied by traversal
AFTER layout completes. The transform subtracts scroll offset from
rendered positions:

```
rendered_y = layout_y - scroll_offset_y
```

Child widgets MUST be laid out at their **logical positions** (not scrolled).
Scroll transform is applied during paint traversal.

**INV-COORD-SCROLL-3 — Layout-Paint Ordering**

For virtualized content:
1. Pre-layout sync updates visible_range from current scroll_y
2. Layout positions children at logical positions
3. Paint applies scroll transform

Reordering is forbidden. See SPEC-HAL-131A Section L.4.

---

See: SPEC-HAL-131A Section L.3 (INV-SA-GEOM-1)

---

# **END OF SPEC-HAL-024**
