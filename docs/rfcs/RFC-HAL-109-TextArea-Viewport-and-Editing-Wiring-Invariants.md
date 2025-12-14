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

If TextArea “mostly works” but:

* text escapes viewport
* caret disappears
* Enter stops working
* Ctrl/Opt navigation breaks

then **TextArea is broken**, regardless of demo appearance.

This RFC exists to prevent exactly that.
