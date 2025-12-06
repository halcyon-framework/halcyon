# **RFC-HAL-088 — Unified Viewport, Overflow, and Scroll Boundary Model**

**Status:** Draft
**Depends on:**

* RFC-HAL-008 (Layout Engine)
* RFC-HAL-024 (Coordinate Model)
* RFC-HAL-009 (Event Routing / Hit-Testing)
* RFC-HAL-086 (Scroll Container & Visual Interpolation)

**Purpose:**
Halcyon currently has *correct* local behaviors in isolation:

* Layout computes logical rects
* Coordinate model produces absolute paint rects
* ScrollContainer manages offsets, physics, and overscroll interpolation
* Event routing maps pointer positions into widget-local coordinates
* Widgets paint using absolute rects

What we *do not yet have* is:

1. A **unified definition of “viewport”** across layout, event routing, and painting.
2. A consistent model for **overflow**, **clip boundaries**, and **scrollable regions**.
3. A deterministic way to decide:

    * what is visible
    * what receives pointer events
    * what defines the local coordinate origin inside scrolled content
    * how nested scrollables interact
4. A clear contract for **layout → scene → event mapping**, so no subsystem drifts.

RFC-088 seals this gap.

---

# **1. Canonical Definitions**

### **1.1 Widget Rects**

Halcyon maintains three distinct rects:

1. **layout_rect** — Output of layout: `(x, y, w, h)` in parent-local space.
2. **absolute_rect** — Positioned in global logical coordinates.
3. **absolute_paint_rect** — After scroll offsets applied; used for painting.

RFC-088 formalizes their relationships.

---

# **2. Viewport**

For any widget **W**, define:

```
viewport(W) = intersection_of_all_ancestor_clip_rects(W)
```

Including:

* Clip from any scroll container
* Clip from panels with overflow hidden
* Clip from root window bounds

**Viewport determines:**

* Visible region of W
* Valid pointer hit-test region
* Region in which W paints

If a widget paints outside its viewport → clipped.

---

# **3. Overflow Model**

Every widget declares:

```
overflow: Visible | Clip
```

Defaults:

* Row, Column, Flex → Visible
* ScrollArea → Clip
* Panel/Container → Clip
* Root → Clip to window

Rules:

* `Visible` means children may paint outside layout_rect.
* `Clip` means children are clipped to layout_rect (after scroll offset).

---

# **4. Scroll Containers**

Scroll containers are the first widgets that introduce **coordinate transform** beyond simple translation:

```
child_absolute_paint_rect = parent_absolute_paint_rect + (child_layout_offset - scroll_offset)
```

RFC-086 handles dynamics; RFC-088 defines boundaries.

### **4.1 Scroll Boundary = scrollport**

For a scroll container SC:

```
scrollport(SC) = SC.absolute_rect
```

**Children cannot paint outside `scrollport(SC)`** regardless of overflow rules downstream.

### **4.2 Nested Scroll**

Nested scroll containers create nested scrollports.

Event routing must detect when pointer motion delta should:

* go to inner scroll area
* bubble to outer scroll area
  (based on boundary tests and overscroll conditions)

RFC-088 defines the geometry; 086 defines dynamics.

---

# **5. Unified Event Coordinate Mapping**

Pointer events must map through all transforms:

1. Parent absolute rect
2. Child offset
3. Scroll offset
4. Clipping boundaries

Define:

```
local_pos(W) = global_pointer - absolute_paint_origin(W)
```

**absolute_paint_origin(W)** = origin of W after all scroll offsets.

---

# **6. Hit-Testing Rules**

Hit-testing uses:

1. **viewport(W)**
2. **absolute_paint_rect(W)**

A widget is hittable when:

```
pointer ∈ viewport(W)
AND
pointer ∈ absolute_paint_rect(W)
```

The **viewport** test ensures clipping correctness.
The **paint rect** ensures layout correctness.

---

# **7. SceneGraph & Clip Nodes**

Scene builder will emit:

* **PushClip(viewport)** at entry of clipped subtree
* **PopClip** at exit

Sequence must follow DFS of widget tree.

Scroll containers always emit a clip node.

Panels / Containers with overflow=Clip also emit a clip node.

---

# **8. Layout → Paint Pipeline Integration**

Add stage:

```
compute_viewports(widget_tree, root)
```

Outputs:

* viewport_rect(W) for every widget
* stored in node metadata for

    * hit-testing
    * scene builder
    * scroll physics boundaries

---

# **9. API Additions**

### **9.1 Widget Metadata**

Add to `WidgetNode`:

```
overflow: OverflowMode,
viewport: RectF,        // computed after scroll + clip stacking
```

### **9.2 Scroll Container**

Expose helper:

```
fn scrollport(&self) -> RectF
```

Used by event routing & scrolling physics.

---

# **10. Implementation Stages**

### **Stage 1 — Overflow & viewport fields**

* Add overflow enum to widget metadata.
* Add viewport to node metadata.

### **Stage 2 — Compute viewports**

Algorithm:

```
fn compute_viewports(node, inherited_viewport):
    my_viewport = intersection(inherited_viewport, node.absolute_rect)
    if node.begin_scrollport: 
        my_viewport = intersection(my_viewport, node.scrollport)
    store my_viewport
    for each child:
        compute_viewports(child, my_viewport)
```

### **Stage 3 — Hit-testing (rect-based; scroll-aware)**

Replace raw absolute_rect checking with scroll-aware containment.

### **Stage 4 — Scroll-aware viewport model (renumbered from Stage 5)**

Use scrollports + viewport to determine:

* pointer wheel routing
* drag boundaries
* overscroll interop

### **Stage 5 — SceneGraph clip nodes (renumbered from Stage 4)**

Insert PushClip/PopClip around:

* scroll containers
* overflow=Clip widgets

---

# **11. Why This RFC Matters**

It prevents:

* scroll bleed
* invisible widget hit-testing
* caret painting outside visible region
* inconsistent scroll-to-focus
* broken nested scroll
* inconsistent popups

This RFC ties layout, scroll, paint, and events into one geometric model.

---

# **12. Non-Goals**

* No text editing
* No caret movement
* No animations
* No focus changes
* No styling/theme concerns

Pure structural geometry.

---

# **13. Result**

After RFC-088 implementation:

* Scroll containers behave 100% correctly.
* Nested scrollers interact deterministically.
* Widgets cannot "escape" clip boundaries.
* Hit-testing becomes robust.
* Scene graph becomes predictable.
* Any future TextField or caret logic becomes *much* easier.

---

# **14. Implementation Status**

| Stage | Description | Status |
|-------|-------------|--------|
| Stage 1 | OverflowMode enum + viewport storage on WidgetNode | ✅ IMPLEMENTED |
| Stage 2 | Viewport propagation & ancestor clipping | ✅ IMPLEMENTED |
| Stage 3 | Hit-testing (rect-based; scroll-aware) | ✅ IMPLEMENTED |
| Stage 4 | Scroll-aware viewport model (formerly Stage 5) | ✅ IMPLEMENTED |
| Stage 5 | SceneGraph clip nodes (formerly Stage 4) | ✅ IMPLEMENTED |

**Stage Renumbering Rationale:**
During implementation of Stage 3 it became clear that scroll-aware viewport correction must precede GPU clip-node
integration. SceneGraph clipping depends on accurate scroll-adjusted viewports; therefore the original Stage 5 has been
promoted to Stage 4, and the original Stage 4 is now Stage 5. No functional changes; the ordering is corrected to match
architectural dependencies.

## Stage 1 Implementation Details

**Files Modified:**
- `src/core/widget_tree.rs`: Added `OverflowMode` enum, `overflow` and `viewport` fields to `WidgetNode`
- `src/core/app.rs`: Updated `compute_absolute_paint_rects()` to set `viewport = absolute_rect`

**Invariants Established:**
- `OverflowMode` always initialized to `Visible` (default for all widgets in Stage 1)
- `viewport` always equals `absolute_rect` after layout (Stage 2 will compute intersections)
- No behavior changes: hit-testing, painting, and scroll logic remain identical

## Stage 2 Implementation Details

**Files Modified:**
- `src/core/widget_tree.rs`: Added `compute_viewports()` and `compute_viewports_dfs()` methods
- `src/core/app.rs`: Removed viewport from `compute_absolute_paint_rects()`, added call to `compute_viewports()` in `layout_tree()`

**Algorithm:**
- Viewport = ancestor-clip region computed via top-down DFS
- Root always clips to its own `absolute_paint_rect`
- `OverflowMode::Clip` nodes intersect incoming clip with their rect (introduces new clip boundary)
- `OverflowMode::Visible` nodes pass incoming clip unchanged (children see only ancestor clips)

**Invariants Established:**
- All nodes with `OverflowMode::Visible` (current default) have viewport = root's rect
- viewport is computed but NOT used for hit-testing or painting yet
- No behavior changes: hit-testing, painting, and scroll logic remain identical

## Stage 3 Implementation Details

**Files Modified:**
- `src/core/widget_tree.rs`: Updated `hit_test_node_with_path()`, `hit_test_node()`, and `collect_hit_test_nodes_recursive_static()` to use viewport for containment tests
- Added `set_overflow()` method for setting node overflow mode
- Added 3 tests: `test_rfc088_clip_parent_blocks_child_hit`, `test_rfc088_nested_clip_scopes`, `test_rfc088_visible_parent_preserves_old_behavior`

**Behavior Changes:**
- Hit-testing now uses `node.viewport` instead of `node.absolute_paint_rect` for containment checks
- Nodes outside their clipped visible region (viewport) are no longer hittable
- Overlay hit regions (scrollbars) remain unchanged - they use their own explicit geometry

**Preserved Semantics:**
- Traversal order and z-order logic unchanged
- local_pos and absolute_bounds in HitTestResult still use absolute_paint_rect
- Non-clipping (Visible) parents behave exactly as before

**Frame Ordering Fix:**
- `src/core/app.rs`: Reordered frame loop to update scroll animations and recompute positions BEFORE event routing
- Previous order: event routing → scroll update → layout
- Fixed order: scroll update → recompute positions → event routing
- Examples also updated with same frame ordering

**Viewport-Based Clipping Limitation (Discovered):**
- Viewport-based hit-testing doesn't work correctly for scrollable containers
- Problem: viewport = intersection(absolute_paint_rect, window_clip)
- Content at layout y=1200 in a 600px window has empty viewport
- But this content IS visible when scrolled into view
- The scroll_offset transformation maps screen coords to content coords correctly
- But viewport clipping rejects content outside window bounds in layout space
- **Current workaround**: Hit-testing uses `absolute_paint_rect` instead of `viewport` for containment
- Scroll_offset transformation handles the screen-to-content coordinate mapping
- Future work: Properly integrate viewport clipping with scroll containers (Stage 4)

## Stage 4 Implementation Details

**Files Modified:**
- `src/core/widget_tree.rs`: Modified `compute_viewports_dfs()` to detect scroll containers via `layout_scroll_offset.is_some()`

**Geometry Change:**
- Scroll container detected → use `scrollport` (its `absolute_paint_rect`) as clip boundary
- Children inside scrollport inherit scrollport clip; do NOT intersect with own `absolute_paint_rect`
- `inside_scrollport` flag tracks traversal state to skip rect intersection for descendants

**Tests Added:**
- `test_rfc088_scrollport_basic`: Button at y=1200 inside 600px scrollport gets viewport height=600
- `test_rfc088_scrollport_nested`: Nested scroll containers create nested scrollports
- `test_rfc088_scrollport_nonscroll_unchanged`: Non-scroll containers behave as Stage 2

## Stage 5 Implementation Details

**Files Modified:**
- `src/core/app.rs`: Modified `paint_node()` to emit `begin_clip(viewport)` for nodes with `overflow == Clip` or `layout_scroll_offset.is_some()`

**SceneGraph Integration:**
- Clip nodes emitted via existing `SceneBuilder::begin_clip(viewport, None)` / `end_clip()` API
- Clip rect = `node.viewport` (computed in Stage 4)
- WGPU renderer already handles `ClipNode` with scissor conversion via `clip_rect_to_scissor()`

**Tests Added:**
- `test_rfc088_clip_node_for_scroll_container`: Scroll container emits ClipNode with viewport
- `test_rfc088_clip_node_for_overflow_clip`: Overflow=Clip emits ClipNode with viewport
- `test_rfc088_clip_node_nesting`: Nested scroll containers create nested ClipNodes
- `test_rfc088_clip_node_no_duplicate_push`: Single clip per widget (OR condition, not AND)
