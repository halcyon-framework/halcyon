# RFC-HAL-052: Interactive Text Editing Model

Cursor, Selection, Graphemes, Clusters, Navigation, Editing Semantics

Status: Draft
Author: Daedalus
Depends on:

* **RFC-HAL-048** (Paragraph & Text Layout Engine)
* **RFC-HAL-050** (HarfBuzz Integration / Complex Shaping)
* **RFC-HAL-051** (Font Loading & Runtime Injection)
* **RFC-HAL-033/036** (Input Fusion & Coalescing)
* **RFC-HAL-007/009** (State Model & Event Routing)

Planned follow-ups:

* RFC-HAL-053 (IME Composition Model)
* RFC-HAL-054 (TextField Architecture & Editable Paragraph Node)
* RFC-HAL-055 (Clipboard Integration & Undo/Redo Model)

---

## 1. Summary

This RFC defines Halcyon’s **interactive text editing model**, establishing authoritative rules for:

* Cursor movement
* Selection formation & extension
* Grapheme and cluster navigation
* Hit-testing into text
* Editing operations (insert, delete, backspace)
* Multi-line navigation
* Cluster-safe text modification
* Integration with the ParagraphEngine
* Engine emits canonical text events (no backend-specific logic)

This RFC does **not** define IME (input method editor) behavior; that is RFC-HAL-053.
This RFC also does not define the TextField widget; that is RFC-HAL-054.

This RFC defines the **ground truth** for all interactive text editing in Halcyon.

---

## 2. Motivation

Halcyon needs a deterministic editing model that:

* Matches cluster boundaries from HarfBuzz
* Supports multi-language, multi-script text
* Handles RTL/LTR runs correctly
* Defines exact cursor motion semantics
* Ensures deletion/backspace never corrupt clusters
* Provides selection behavior consistent with modern editors
* Integrates with ParagraphEngine’s visual line layout
* Works identically across platforms

Current state:

* Single-line text only.
* Cursor logic is ad-hoc.
* No cluster awareness.
* No multi-line navigation.
* No explicit selection model.

We need a complete, platform-independent editing model.

---

## 3. Requirements & Invariants

### 3.1 Functional requirements

* R1: The editing model must operate in **grapheme-aware** terms.
* R2: Cursor movement must obey **cluster boundaries** (HarfBuzz).
* R3: Selection must follow standard “anchor/head” behavior.
* R4: Editing operations must produce valid UTF-8.
* R5: Backspace/Delete must remove full clusters, not codepoints.
* R6: Hit-testing must map physical coordinates → nearest text position reliably.
* R7: Multi-line navigation must use ParagraphEngine line metrics.
* R8: Movement across bidi runs must be correct and predictable.

### 3.2 Invariants

* I1: The editing position is always an index into UTF-8 text **between clusters**.
* I2: No cursor may sit inside a grapheme cluster.
* I3: Selection ranges always align to cluster boundaries.
* I4: Deletion of part of a cluster is forbidden.
* I5: The ParagraphEngine’s shaped glyphs are the sole authority for cluster boundaries.
* I6: Line navigation uses visual-order glyphs, not logical order.

### 3.3 Safety invariants

* S1: Inserting invalid UTF-8 is prohibited.
* S2: Grapheme-break handling must not trust user input blindly.
* S3: Multi-line navigation must avoid infinite loops on empty lines or RTL boundary conditions.

---

## 4. Data Model

### 4.1 TextCursor

```
pub struct TextCursor {
    pub position: usize,       // UTF-8 byte index, always at cluster boundary
}
```

### 4.2 TextSelection

```
pub struct TextSelection {
    pub anchor: usize,         // fixed boundary
    pub head: usize,           // moving boundary
}
```

If `anchor == head` → no selection.

### 4.3 EditingState

```
pub struct EditingState {
    pub text: String,
    pub cursor: TextCursor,
    pub selection: Option<TextSelection>,
}
```

### 4.4 Cluster Map (authoritative)

ParagraphEngine produces:

```
pub struct ClusterBoundary {
    pub byte_start: usize,
    pub byte_end: usize,        // exclusive
    pub line_index: usize,
    pub x_logical: f32,
}
```

Cluster boundaries define legal cursor positions.

---

## 5. Cluster Model

Halcyon’s cluster model comes from HarfBuzz (RFC-050):

A cluster may contain:

* base codepoint
* combining marks
* ZWJ + emoji sequences
* ligatures (multiple codepoints → one glyph)

Cursor movement and editing operate **on clusters**, not Unicode grapheme algorithm alone.
Reason: HarfBuzz cluster boundaries reflect shaping decisions (ligatures), which override grapheme rules.

---

## 6. Cursor Movement Rules

### 6.1 Move Left (←)

* If current cluster is at line start:

    * Move to last cluster of previous line (if any).
* Else:

    * Move to previous cluster in **visual order**.

### 6.2 Move Right (→)

* If current cluster is at line end:

    * Move to first cluster of next line (if any).
* Else:

    * Move to next cluster in **visual order**.

### 6.3 Move Up (↑)

* Determine current cluster’s **x_logical**.
* Move to previous line.
* Choose cluster whose x_logical is closest to original.

### 6.4 Move Down (↓)

* Mirror of ↑, but next line.

### 6.5 Bidi considerations

Visual order is authoritative:

* Cursor moves visually, not logically.
* Logical index is computed from cluster.byte_start.

If moving left/right across RTL/LTR boundaries:

* movement stays visual
* cluster boundaries ensure correctness

---

## 7. Selection Rules

### 7.1 Start selection

When user presses Shift + movement:

```
if no existing selection:
    anchor = cursor.position
head = new_cursor_position
```

### 7.2 Extend selection

Repeated Shift+movement updates only `head`.

### 7.3 Collapse selection

Single movement without Shift → cursor moves, selection cleared.

---

## 8. Editing Operations

All operations respect cluster boundaries.

### 8.1 Insert text

```
delete selection if exists
insert text at cursor.position
advance cursor to end of inserted text
```

Inserted text must form valid UTF-8.

### 8.2 Backspace

* If selection exists:

    * delete selection
    * move cursor to selection.anchor
* Else:

    * remove cluster before cursor.position

### 8.3 Delete (forward-delete)

* If selection exists:

    * identical to backspace
* Else:

    * remove cluster starting at cursor.position

### 8.4 Replace selection

Equivalent to:

* delete selection
* insert new text

### 8.5 Enter (newline)

Multi-line insertion:

* Insert `\n` at cursor.position
* ParagraphEngine handles new line creation

---

## 9. Hit-Testing Model

### 9.1 Input → logical space

Hit test coordinates:

```
x_logical = physical_x / scale
y_logical = physical_y / scale
```

### 9.2 Determine line

Find line where:

```
line.top <= y_logical < line.bottom
```

If out of range:

* y above → first line
* y below → last line

### 9.3 Determine cluster

For glyph clusters in that line:

Find cluster whose `x_logical` is nearest to the x_logical of pointer.

Cursor position = cluster.byte_start.

---

## 10. IME Interaction (concept only, detailed in RFC-053)

IME composition must:

* Temporarily replace cluster boundaries with composition spans
* Provide caret position inside composition region
* Finalize into normal text after commit

But this RFC does not implement IME logic.

---

## 11. Multi-Line Editing Semantics

* Cursor movement between lines uses nearest x position.
* Selections continue across lines.
* Delete/backspace can merge lines:

    * backspace at start of line → merge with previous
    * delete at end of line → merge with next
* Insert `\n` splits line.

ParagraphEngine fully owns line-breaking; editor never manipulates visual lines directly—it only manipulates the underlying text.

---

## 12. Paragraph Re-Layout Triggers

Any of these cause paragraph to be reshaped:

* text mutation
* style change
* width constraint change
* font change / hot-swap
* scale factor change

On re-layout:

* cluster boundaries re-generated
* cursor.position and selection ranges mapped using nearest surviving cluster boundary

---

## 13. Migration Plan

### Phase 0

Introduce EditingState and cluster handling in isolation.

### Phase 1

Integrate ParagraphEngine cluster output into EditingState.

### Phase 2

Implement navigation:

* left/right
* up/down

### Phase 3

Implement editing:

* insert
* backspace
* delete
* replace

### Phase 4

Integrate with TextField widget (RFC-054).

### Phase 5

Introduce undo/redo model (RFC-055).

---

## 14. Testing Strategy

* Cluster-edge movement tests.
* ZWJ emoji cluster deletion.
* RTL movement across boundaries.
* Multi-line navigation.
* Selection formation tests.
* Hit-testing alignment tests.
* Copy/paste round-trip logic (no corruption).
* Invalid UTF-8 rejection tests.

---

## 15. Performance Notes

* Cursor movement is O(1) with precomputed cluster array.
* Hit-testing is O(log N) per line using binary search on clusters.
* Re-layout costs dominated by shaping (HarfBuzz).
* Caches reduce shaping frequency.

---

## 16. Security Considerations

* UTF-8 validation must occur at every insert.
* No unbounded backtracking on cluster determination.
* Prevent cursor from landing outside text range.
