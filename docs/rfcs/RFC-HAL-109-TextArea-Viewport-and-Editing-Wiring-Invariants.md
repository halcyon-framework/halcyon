# RFC-HAL-109: TextArea ↔ Editing Substrate & Viewport Wiring Invariants

**Status:** Design / Binding
**Scope:** TextArea widget only
**Layer:** Widget wiring (NOT substrate, NOT policy)
**Depends on:** RFC-HAL-052, RFC-HAL-107, RFC-HAL-108
**Constrains:** `src/widgets/text_area.rs`

---

## 1. Motivation

The editing substrate (RFC-HAL-052) and editor invariants (RFC-HAL-107) are **complete and correct**.

The current TextArea implementation is **functionally broken** due to missing and incorrect **wiring invariants**, including:

* uncontrolled vertical growth instead of clipping + scrolling
* caret and selection leaving the visible viewport
* blocked or misrouted keyboard navigation
* newline insertion failures despite substrate correctness

These failures are **not algorithmic**.
They are **ownership and wiring violations**.

This RFC exists to **lock down exactly how TextArea must connect**:

* editing substrate
* scrolling container
* geometry constraints
* layout cache
* rendering viewport

This RFC is **binding**.
Any TextArea behavior violating it is a bug.

---

## 2. Explicit Inheritance

TextArea **inherits all editor-level invariants** defined in:

* **RFC-HAL-107 (TextField ↔ Editing Substrate Wiring Invariants)**

Including but not limited to:

* cursor semantics
* selection semantics
* insertion / deletion invariants
* mouse hit-testing rules
* boundary authority
* deletion modifier semantics
* “Nothing Weird Happens” guarantees

RFC-HAL-109 **does not restate or redefine** those rules.

This RFC defines **only what is different for TextArea**.

---

## 3. Non-Goals

This RFC explicitly does **not**:

* redesign editor semantics
* modify substrate algorithms
* introduce new APIs
* define scrolling math
* define scrollbar rendering
* define text shaping or layout algorithms
* introduce policy (see RFC-HAL-108)

---

## 4. Terminology

* **Viewport**: the visible clipped region of the TextArea
* **Scroll Offset**: logical offset applied to layout output
* **Content Height**: total layout height of text content
* **Geometry Policy**: as defined in RFC-HAL-108
* **Substrate**: `src/core/editing.rs`

---

## 5. Absolute Wiring Invariants (Non-Negotiable)

1. **TextArea MUST NOT modify editor semantics**
2. **TextArea MUST NOT compute cursor or selection logic**
3. **TextArea MUST NOT reason about UTF-8**
4. **All edits and navigation MUST go through substrate APIs**
5. **Viewport, scrolling, and clipping MUST NOT affect document state**

Any violation = RFC breach.

---

## 6. Geometry & Growth Wiring Invariants

TextArea geometry is governed by **policy**, but enforced by **wiring**.

### 6.1 Height Behavior

1. TextArea MUST respect geometry policy bounds:

    * `initial_height`
    * `min_height`
    * `max_height`
2. TextArea MUST NOT grow beyond `max_height`
3. When content height exceeds allowed height:

    * growth stops
    * overflow is redirected to scrolling (if allowed)
4. TextArea MUST NOT auto-expand indefinitely

### 6.2 Forbidden Behavior

* TextArea MUST NOT resize itself based on content without policy permission
* TextArea MUST NOT bypass clipping by expanding layout tree
* Layout output MUST NOT escape the viewport

---

## 7. Viewport & Clipping Invariants

1. TextArea MUST clip all rendered content to its viewport
2. Text outside the viewport MUST NOT be visible
3. Caret and selection rendering MUST be clipped consistently with text
4. Clipping MUST NOT mutate:

    * cursor
    * selection
    * document text

If text is visible beyond the viewport, wiring is wrong.

---

## 8. Scrolling Wiring Invariants

### 8.1 Scroll Ownership

1. Scroll offset is owned by TextArea, not substrate
2. Substrate MUST remain scroll-agnostic
3. Scroll offset MUST be applied **after layout**, never before

### 8.2 Scroll Behavior

4. When content fits viewport:

    * scroll offset MUST be zero
5. When content exceeds viewport and scrolling is allowed:

    * scroll offset MAY change
6. When scrolling is disallowed:

    * overflow MUST be clipped, not scrolled

### 8.3 Forbidden

* Scrolling MUST NOT:

    * move cursor positions
    * alter selection
    * affect boundary computation
    * affect insertion or deletion semantics

---

## 9. Caret & Selection Visibility Invariants

1. Caret MUST be renderable whenever it exists
2. If caret moves outside viewport:

    * TextArea MUST adjust scroll offset to reveal it
3. Selection head MUST be renderable
4. Anchor MAY be outside viewport, but head MUST be visible
5. Visibility adjustment MUST NOT:

    * change cursor position
    * modify selection
    * mutate document

Failure to see caret or selection = wiring bug.

---

## 10. Keyboard Navigation Wiring

1. TextArea MUST forward all navigation keys to substrate:

    * arrows
    * Home / End
    * Ctrl/Opt + arrows
2. Modifier semantics MUST match RFC-HAL-107
3. TextArea MUST NOT block navigation due to:

    * scrolling
    * viewport clipping
    * focus handling
4. Vertical navigation MUST integrate with scrolling:

    * caret movement triggers scroll, not failure

If Ctrl/Opt + Arrow does nothing, wiring is broken.

---

## 11. Multi-Line Editing Invariants

1. TextArea MUST allow newline insertion:

    * at start of line
    * at end of line
    * on empty lines
2. Consecutive newlines MUST be allowed
3. Enter behavior MUST obey RFC-HAL-107 invariants
4. TextArea MUST NOT impose artificial newline limits

If substrate allows it and TextArea blocks it → bug.

---

## 12. Layout Cache Invalidation (TextArea-Specific)

Layout cache MUST be invalidated when **any** of the following change:

* document content
* cursor position
* selection head
* scroll offset
* viewport size

Stale layout with moving cursor = violation.

---

## 13. Rendering Order Invariants

1. Layout → scroll offset → clipping → rendering
2. Rendering MUST reflect document order
3. Scroll offset MUST NOT reorder content
4. Visual order MUST match byte order

If text appears reordered during scrolling, layout is wrong.

---

## 14. Explicitly Forbidden Operations

TextArea MUST NOT:

* resize itself outside geometry policy
* compute caret X/Y independently
* suppress substrate navigation
* invent scroll-based cursor movement
* silently clamp edits
* special-case newlines
* diverge from RFC-HAL-107 semantics

---

## 15. Compliance Checklist (Mechanical)

A TextArea implementation is RFC-HAL-109 compliant **iff**:

* RFC-HAL-107 invariants hold unchanged
* Geometry growth is policy-bound
* Overflow is clipped or scrolled, never grown
* Caret and selection remain visible
* Keyboard navigation works identically to TextField
* Substrate behavior is untouched

---

## 16. Enforcement

Any future TextArea change violating this RFC:

* MUST be rejected
* MUST be reverted
* MUST reference this RFC during review

---

### Final note (intentional, not decorative)

If TextArea "mostly works" but:

* text escapes viewport
* caret disappears
* Enter stops working
* Ctrl/Opt navigation breaks

then **TextArea is broken**, regardless of demo appearance.

This RFC exists to prevent exactly that.

---

## Stage B: Coordinate Space Consistency

### B.1 Stage Ownership

Stage B owns:

* Coordinate space definitions
* Transform equations between spaces
* Hit-test coordinate mapping
* Visual output coordinate mapping
* Clipping rect coordinate authority

Stage B does NOT own:

* Scrolling mechanics (ensure_caret_visible)
* Geometry growth policy
* Rendering order (Stage D)
* Pointer cursor UX
* Substrate logic

---

### B.2 Coordinate Space Definitions

Five coordinate spaces exist. Names are canonical.

**S_content** — Content coordinates

* Origin: top-left of laid-out text content
* Units: logical pixels
* Range: `(0, 0)` to `(content_width, content_height)`
* Owner: `TextLayoutCache` (lines, boundaries, glyphs)
* Invariant: Content coordinates are **scroll-agnostic**

**S_viewport** — Viewport coordinates

* Origin: top-left of visible text region (inside padding)
* Units: logical pixels
* Range: `(0, 0)` to `(viewport_width, viewport_height)`
* Owner: TextArea layout pass
* Invariant: Viewport size ≤ widget size minus padding

**S_layout** — Widget-local layout coordinates

* Origin: top-left of widget bounding box
* Units: logical pixels
* Range: `(0, 0)` to `(widget_width, widget_height)`
* Owner: TextArea layout pass
* Invariant: Layout coordinates are widget-relative, not scene-relative

**S_world** — Scene/window coordinates

* Origin: top-left of application window
* Units: logical pixels (scaled by DPI)
* Range: unbounded
* Owner: Renderer / scene graph
* Invariant: World = Layout + widget_rect.origin

**S_hit** — Hit-test input coordinates

* Origin: depends on event source
* For pointer events: S_world (then transformed to S_content)
* For caret placement: must map to S_content
* Owner: `handle_event`
* Invariant: Hit-test coordinates MUST be transformed to S_content before substrate calls

---

### B.3 Canonical Transforms

#### B.3.1 Vertical transforms (scrolling axis)

```
content_to_viewport_y(y_content) = y_content - scroll_y
viewport_to_content_y(y_viewport) = y_viewport + scroll_y
```

#### B.3.2 Horizontal transforms

TextArea currently does NOT support horizontal scrolling.

```
content_to_viewport_x(x_content) = x_content
viewport_to_content_x(x_viewport) = x_viewport
```

**INV-B.H1 — No horizontal scroll**

TextArea MUST NOT apply horizontal scroll offset.
If horizontal scrolling is added, this invariant must be revised.

#### B.3.3 Viewport to layout

```
layout_to_viewport(p_layout) = p_layout - (padding_left, padding_top)
viewport_to_layout(p_viewport) = p_viewport + (padding_left, padding_top)
```

#### B.3.4 Layout to world

```
layout_to_world(p_layout) = p_layout + widget_rect.origin
world_to_layout(p_world) = p_world - widget_rect.origin
```

---

### B.4 Transform Invariants

**INV-B.T1 — Transform composition is associative**

For any point P in S_content:
```
world(P) = widget_rect.origin + padding + (P.x, P.y - scroll_y)
```

**INV-B.T2 — Transforms are invertible**

Every transform has a well-defined inverse.
Round-trip through transforms MUST preserve coordinates (within floating-point epsilon).

**INV-B.T3 — Scroll offset is the ONLY dynamic transform**

All other transforms (padding, widget_rect) are fixed for a given frame.
Only `scroll_y` changes during interaction without triggering re-layout.

**INV-B.T4 — Transform application order**

Content → (apply scroll) → Viewport → (apply padding) → Layout → (apply widget_rect) → World

Reversing: World → Layout → Viewport → Content

---

### B.5 Hit-Test Mapping Invariants

**INV-B.HIT1 — Pointer events arrive in S_world**

Pointer events from the platform provide coordinates in S_world.

**INV-B.HIT2 — Hit-test requires S_content coordinates**

The substrate's `hit_test()` function operates in S_content.
Widget MUST transform pointer coordinates before calling substrate.

**INV-B.HIT3 — Hit-test transform equation**

```
content_x = world_x - widget_rect.x - padding_left
content_y = world_y - widget_rect.y - padding_top + scroll_y
```

**INV-B.HIT4 — Hit-test is valid even when clipped**

If pointer is within widget bounds but content is scrolled out of view,
hit-test MUST still map to valid S_content coordinates.
The substrate returns the nearest valid boundary.

**INV-B.HIT5 — Caret placement uses hit-test result directly**

After hit-test returns a byte position, cursor is set to that position.
No additional coordinate transforms apply to the byte position.

---

### B.6 Visual Mapping Invariants

**INV-B.VIS1 — Caret rect is computed in S_content**

Caret position → boundary lookup → `(x_content, y_content, width, height)`

**INV-B.VIS2 — Caret rendering requires S_viewport transform**

Before rendering, caret rect MUST be transformed:
```
caret_viewport_y = caret_content_y - scroll_y
```

**INV-B.VIS3 — Selection rects follow same transform**

All selection rectangles are computed in S_content, then transformed to S_viewport.

**INV-B.VIS4 — Text glyphs follow same transform**

Glyph positions from layout are in S_content.
Rendering applies scroll offset to produce S_viewport positions.

**INV-B.VIS5 — Visual order matches document order**

Transform application MUST NOT reorder visual elements.
Line N appears above Line N+1 in both S_content and S_viewport.

---

### B.7 Clipping Invariants

**INV-B.CLIP1 — Clip rect is defined in S_layout**

```
clip_rect = Rect {
    x: padding_left,
    y: padding_top,
    width: viewport_width,
    height: viewport_height,
}
```

**INV-B.CLIP2 — Clip rect bounds the viewport**

Content outside clip_rect MUST NOT be visible.

**INV-B.CLIP3 — Clipping is visual-only**

Clipping MUST NOT affect:
* Cursor byte position
* Selection anchor/head
* Document text
* Hit-test results (before clipping check)
* Boundary computation

**INV-B.CLIP4 — Caret clipping matches content clipping**

If text on line N is clipped, caret on line N MUST also be clipped.
Partial caret visibility is allowed (caret may be half-visible at edge).

**INV-B.CLIP5 — Clipping does not prevent hit-test**

Even if content is clipped, pointer events within widget bounds
MUST still produce valid hit-test results in S_content.

---

### B.8 The "Red Line" Phenomenon (Explicit)

**Observed bug:** When content_height > viewport_height and scroll_y == 0,
caret or selection drawn beyond viewport appears as a "red line" at viewport edge.

**INV-B.RED1 — Clipping is mandatory for overflow**

When `caret_content_y - scroll_y > viewport_height`:
* Caret MUST be clipped (not drawn at viewport edge)
* Selection MUST be clipped (not clamped to viewport)

**INV-B.RED2 — Hit-test remains valid during overflow**

Even when caret is clipped (not visible), clicking within the widget
MUST correctly map to S_content and place cursor at the correct byte position.

**INV-B.RED3 — Overflow state does not corrupt coordinates**

When content overflows viewport:
* S_content coordinates remain valid
* Transforms remain invertible
* Hit-test mapping remains correct
* Only VISIBILITY is affected, not POSITION

**INV-B.RED4 — Scroll adjustment is separate concern**

Ensuring caret visibility via scroll adjustment is NOT a Stage B concern.
Stage B guarantees coordinate consistency; Stage C handles scroll-to-caret.

---

### B.9 Forbidden Behaviors (Stage B)

**FORBID-B.1 — Coordinate space confusion**

Widget MUST NOT:
* Pass S_world coordinates to substrate expecting S_content
* Render S_content coordinates without scroll transform
* Apply scroll offset to hit-test input twice
* Mix coordinate spaces in a single calculation

**FORBID-B.2 — Implicit transforms**

Widget MUST NOT:
* Assume scroll_y == 0
* Assume viewport == content size
* Assume padding == 0
* Hard-code coordinate offsets

**FORBID-B.3 — Coordinate-dependent clipping**

Widget MUST NOT:
* Clamp cursor position based on viewport
* Reject hit-test based on visual clipping
* Modify byte positions based on scroll state

**FORBID-B.4 — Transform side effects**

Coordinate transforms MUST NOT:
* Modify scroll_y
* Trigger layout
* Emit events
* Mutate any state

---

### B.10 Stage B Test Anchors

Tests for Stage B MUST verify:

1. **T-B.1**: Hit-test at viewport origin maps to content (0 + scroll_y)
2. **T-B.2**: Hit-test at viewport bottom maps to content (viewport_height + scroll_y)
3. **T-B.3**: Caret at content_y=0 with scroll_y=0 renders at viewport_y=0
4. **T-B.4**: Caret at content_y=100 with scroll_y=50 renders at viewport_y=50
5. **T-B.5**: Caret at content_y=100 with scroll_y=0, viewport_height=50 is clipped
6. **T-B.6**: Round-trip transform (content→world→content) preserves position

---

### B.11 Stage B Summary

Stage B establishes that:

* Five coordinate spaces exist with fixed definitions
* Transforms between spaces are explicit and invertible
* Hit-test coordinates map correctly regardless of scroll/clip state
* Visual output coordinates map correctly with scroll transform
* Clipping is visual-only and does not affect coordinate semantics
* The "red line" bug is a clipping enforcement failure, not a coordinate failure
