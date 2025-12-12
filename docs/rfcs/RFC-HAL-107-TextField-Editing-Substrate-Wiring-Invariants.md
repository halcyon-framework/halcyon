### RFC-HAL-107: TextField ↔ Editing Substrate Wiring Invariants

**Status:** Design / Binding
**Scope:** TextField widget only
**Purpose:** Lock down *how* TextField uses the already-implemented editing substrate. No new algorithms. No new abstractions. No redesign.

---

## 1. Motivation

The editing substrate (RFC-HAL-052) is complete and correct.
TextField integration (RFC-HAL-105) is functionally incomplete due to missing **wiring invariants**, not missing logic.

This RFC exists to:

* Eliminate ambiguity in ownership of cursor, selection, and edits
* Prevent regression into char-based logic
* Make selection, navigation, and editing behavior mechanically enforceable

This RFC is **not optional**. Any TextField behavior violating it is a bug.

---

## 2. Non-Goals

This RFC explicitly does **not**:

* Redesign selection behavior
* Add IME, clipboard, or undo/redo
* Change visual styling
* Modify substrate algorithms
* Introduce new public APIs

---

## 3. Terminology

* **Anchor**: Fixed end of a selection
* **Head**: Moving end of a selection
* **Cluster**: Atomic grapheme unit as defined by substrate
* **Substrate**: `src/core/editing.rs`
* **TextField**: `src/widgets/text_field.rs`

---

## 4. Absolute Invariants (Non-Negotiable)

### 4.1 Cursor & Selection Ownership

1. **TextField MUST NOT compute cursor movement itself**
2. **TextField MUST NOT reason about UTF-8 chars**
3. **All cursor movement MUST go through substrate functions**
4. **All document mutation MUST go through substrate functions**

Any violation = RFC breach.

---

## 5. Selection Model Invariants

### 5.1 Anchor Rules

The selection anchor is set **only** in the following cases:

* PointerDown (mouse click)
* Focus acquisition
* Explicit selection clear

The anchor:

* MUST NOT change during keyboard navigation
* MUST NOT be reset on Shift+Arrow
* MUST persist across layout rebuilds

### 5.2 Head Rules

* The head moves via substrate navigation calls
* The head is the only end that moves during selection extension
* Head position MUST always correspond to a valid cluster boundary

---

## 6. Keyboard Navigation Contract

### 6.1 Arrow Keys

| Input | Required Call                               |
| ----- | ------------------------------------------- |
| Left  | `move_left_collapse` / `move_left_select`   |
| Right | `move_right_collapse` / `move_right_select` |
| Home  | `move_home` / `move_home_select`            |
| End   | `move_end` / `move_end_select`              |

Rules:

* Shift decides `_select` vs `_collapse`
* TextField MUST NOT modify cursor/selection directly

### 6.2 Forbidden Behavior

* Clearing selection on arrow navigation
* Recomputing cursor from prefix shaping
* Adjusting anchor implicitly

---

## 7. Editing Operations Contract

### 7.1 Text Insertion

All text insertion MUST go through:

* `apply_insert_op`

Rules:

* If selection is non-empty, insertion replaces selection
* Cursor update is handled by substrate
* TextField MUST NOT post-adjust cursor

### 7.2 Deletion

All deletion MUST go through:

* `apply_edit_op(TextEditOp::Backspace)`
* `apply_edit_op(TextEditOp::Delete)`

Rules:

* Deletion is cluster-safe
* Selection deletion is handled by substrate
* TextField MUST NOT drain strings manually

---

## 8. Mouse Interaction Contract

### 8.1 Pointer Down

* Set cursor via `hit_test_x_y`
* Clear selection **unless Shift is held**
* Set anchor = cursor.pos

### 8.2 Pointer Move (Drag)

* Update selection head only
* Anchor remains unchanged
* Uses substrate cluster positions

### 8.3 Pointer Up

* Finalize selection
* No mutation after release

---

## 9. Layout Cache Invariants

The layout cache MUST be invalidated when **any** of the following change:

* Document content
* Cursor position
* Selection head
* Selection anchor

Selection rendering MUST use cluster boundaries from the cache.

---

## 10. Rendering Invariants

### 10.1 Selection Rendering

* Selection rectangles computed from substrate clusters only
* No prefix shaping
* No char index math

### 10.2 Caret Rendering

* Caret is rendered **only** when selection is empty
* Caret X position derived from `visual_cluster_for_pos`
* Caret visibility logic MUST NOT mutate selection

---

## 11. Explicitly Forbidden Operations

TextField MUST NOT:

* Call `String::insert_str`
* Call `String::drain`
* Iterate `char_indices`
* Compute caret X by shaping prefixes
* Mutate `cursor.pos` directly
* Mutate `selection.anchor/head` directly (except on pointer down)

---

## 12. Compliance Checklist (Mechanical)

A TextField implementation is RFC-HAL-107 compliant **iff**:

* All navigation paths call substrate functions
* All edits call substrate functions
* Selection anchor is never implicitly reset
* Layout cache reflects selection state
* No UTF-8 logic exists in TextField

---

## 13. Relationship to Other RFCs

* **Depends on:** RFC-HAL-052, RFC-HAL-105
* **Constrains:** RFC-HAL-105 implementation
* **Prepares for:** IME, clipboard, undo/redo

---

## 14. Enforcement

Any future TextField change violating this RFC:

* MUST be rejected
* MUST be reverted
* MUST reference this RFC in review
