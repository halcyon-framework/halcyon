# RFC-HAL-110

**Unified Scroll Overlay & Viewport Contract**

**Status:** Implemented
**Scope:** Scrollable widgets using overlay scrollbars
**Applies to:** TextArea (now), ListView, CodeEditor, CanvasViewport (future)
**Non-Goals:** No rendering style, no animation policy, no theming

---

## 1. Problem Statement

Scrollable widgets historically fail due to **implicit, duplicated, or divergent assumptions** between:

* layout
* painting
* hit-testing
* wheel routing
* drag handling

This RFC formalizes a **single, invariant contract** for overlay scrollbars and viewport behavior to eliminate geometry drift, input bugs, and Flex-interaction regressions.

---

## 2. Core Definitions

### 2.1 Widget Rect

The full allocated rectangle of the widget, including padding and scrollbar overlays.

### 2.2 Text / Content Viewport

The **effective renderable content area**, derived from widget rect minus:

* padding
* scrollbar gutters (only when scrollbars are visible)

This viewport is authoritative for:

* clipping
* caret visibility
* selection painting
* scroll math

---

## 3. Gutter Reservation Invariant

### INV-G1 — Conditional Gutter Reservation

Scrollbar gutters **MUST be reserved only when the scrollbar is visible**.

* Vertical scrollbar visible → reduce viewport **width**
* Horizontal scrollbar visible → reduce viewport **height**
* Both visible → reserve both, leaving a corner exclusion zone

No scrollbar → no gutter reservation.

---

## 4. Geometry Parity Invariant

### INV-G2 — Paint = Hit-Test Geometry

Any geometry used to:

* paint scrollbar tracks/thumbs
  **MUST be bit-identical** to geometry used for:
* hit-testing
* hover detection
* drag initiation

No independent calculations allowed.

---

## 5. Corner Exclusion Invariant

### INV-C1 — Bottom-Right Corner Is Non-Interactive

When **both scrollbars are visible**, the overlapping bottom-right rectangle:

```
x ≥ widget_width  − v_scrollbar_thickness
y ≥ widget_height − h_scrollbar_thickness
```

**MUST NOT**:

* initiate drag
* respond to hover
* consume pointer events

This area is inert.

---

## 6. Drag Exclusivity Invariant

### INV-D1 — Single Active Drag

At most **one scrollbar drag** may be active at a time.

* If vertical drag active → horizontal drag initiation blocked
* If horizontal drag active → vertical drag initiation blocked

No drag stealing. No handover.

---

## 7. Wheel Routing Invariant

### INV-W1 — Consume Only When Scrollable

Wheel events **MUST be consumed only if scrolling is possible**:

* Vertical wheel → consumed only if vertical scrollbar visible
* Horizontal wheel / Shift+wheel → consumed only if horizontal scrollbar visible

Otherwise:

* return `false`
* allow parent scroll containers to handle

---

## 8. Wheel Delta Semantics

### INV-W2 — No Hidden Scaling

Wheel deltas are already in **logical pixels**.

* `scroll_by(dx, dy)` must apply deltas **directly**
* No multipliers
* No acceleration hacks

Smoothing belongs to the scroll container, not the widget.

---

## 9. Height Policy Invariant

### INV-H1 — Height Policy Modes

Scrollable widgets must support exactly one of:

1. **Fixed Height**

    * Widget height constant
    * Scrolling active immediately when content exceeds viewport

2. **Auto-Grow with Max**

    * Height grows with content until `max_height`
    * Scrolling activates once max reached

3. **Unbounded Auto-Grow**

    * Height grows with content indefinitely
    * Internal scrolling never activates

---

## 10. Flex Second-Pass Immunity

### INV-F1 — Bounded Height Stabilization

Once a widget resolves to a **bounded height**, that height:

* MUST be cached
* MUST survive subsequent layout passes
* MUST ignore `max_height = INFINITY` from Flex second pass

Flex is not allowed to retroactively change scrolling semantics.

---

## 11. Hover Semantics

### INV-H2 — Hover Mirrors Drag Geometry

Hover detection:

* Uses the same geometry as paint
* Is disabled while dragging
* Resets to normal state when pointer leaves scrollbar area

Hover must never flicker or desync.

---

## 12. Test Requirements

Any widget claiming compliance with this RFC **MUST** have tests covering:

* gutter reservation
* corner exclusion
* drag exclusivity
* wheel consumption rules
* height policy transitions
* Flex second-pass immunity

TextArea is the reference implementation.

---

## 13. Reference Implementation

Reference implementation: TextArea (master)
Normative tests: tests/text_area_scroll_semantics.rs

---

## 14. Future Work (Explicitly Out of Scope)

* Scrollbar theming
* Scroll inertia curves
* Touch gesture semantics
* Scroll snapping

---

## 15. Scrollbar Responsibility Boundary

### Scrollbar Module Owns:

* Geometry computation (track, thumb, hit_rect)
* Hit expansion rules (direction, bounds)
* Corner exclusion via track_limit parameter
* Drag state machine
* Color selection based on state

### Widgets Own:

* Visibility decisions (when to show each scrollbar)
* track_limit computation (applying corner exclusion)
* Local-to-global coordinate translation
* Passing correct viewport/content dimensions to layout()

### Widgets MUST NOT:

* Compute scrollbar geometry independently
* Bypass layout() for paint or hit-test
* Apply different geometry for paint vs hit-test
* Implement custom hit expansion logic

---

---

## 16. Scroll Locality & Viewport Authority Invariants

These invariants formalize the architectural boundary between ScrollArea and its context.

### INV-SCROLL-LOCALITY

> A ScrollArea defines an isolated scroll context.
> Scrollbars, clipping, viewport size, and scroll offsets are strictly local to the ScrollArea rect.

* ScrollArea MUST NOT assume window dimensions.
* Scrollbar height/position is derived from ScrollArea's rect, not from parent/window.
* Placing ScrollArea inside a fixed-size container: scrollbar remains inside that container.
* Window resize does NOT change scrollbar geometry unless the container changes.

### INV-VIEWPORT-AUTHORITY

> ScrollArea is the sole authority over viewport_extent.
> Child widgets MUST NOT infer or override viewport dimensions.

* Viewport rect = ScrollArea layout rect.
* Content (e.g., List) receives viewport_height via constraints.max_height.
* Content MUST NOT derive viewport from window, parent tree, or external state.
* Content MUST NOT store viewport geometry as mutable runtime state.

### INV-CONTENT-OFFSET-ONCE

> Scroll offset may be applied exactly once in the render pipeline.

* Either via paint transform OR via origin shift — never both.
* ScrollArea applies translation via `scene.begin_scroll(offset)`.
* Content widgets paint at their layout-assigned positions.
* No widget may apply additional scroll compensation.

### INV-CONTENT-HEIGHT-EXACT

> content_extent.height MUST exactly equal logical content height.

* For fixed-height: content_height = item_count × item_height
* For variable-height: content_height = sum(all item heights)
* Content extent is set by content widget's LayoutResult.content_size.
* ScrollArea accepts this value without modification.

### INV-VIEWPORT-CLIP

> Content painting MUST be clipped to viewport rect.

* ScrollArea returns clip_bounds() = viewport extent.
* paint_node() wraps children in ClipNode at this rect.
* No content may paint outside the viewport rect.
* Scrollbars are painted in overlay, on top of clipped content.

---

## 17. Final Note

This RFC exists because scrolling bugs are **structural**, not accidental.
From this point forward, any new scrollable widget that violates this contract is **incorrect by definition**.
