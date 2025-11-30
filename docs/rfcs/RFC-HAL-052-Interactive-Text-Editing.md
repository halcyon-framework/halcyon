# RFC-HAL-052: Interactive Text Editing Model

Cursor, Selection, Graphemes, Clusters, Navigation, Editing Semantics

Status: Design – Not Implemented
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

## Implementation Status

This RFC describes the **planned** interactive text editing model (cursor, selection, cluster-safe editing, text hit-testing).

Current implementation status:

| Component | Status |
|-----------|--------|
| Paragraph layout (RFC-HAL-048) | Implemented |
| Font resolution & fallback (RFC-HAL-049) | Implemented |
| Shaping architecture (RFC-HAL-050) | Implemented |
| rustybuzz integration (RFC-HAL-065) | Implemented |
| Cluster byte offsets (`ShapedCluster.cluster` / `ShapedGlyph.cluster`) | Implemented |
| Interactive editing structures (`TextCursor`, `TextSelection`, `EditingState`, `ClusterBoundary`) | **Not implemented** |
| TextField widget and editing behavior | **Not implemented** |
| Text hit-testing (coords → cluster) | **Not implemented** |
| Cursor movement logic | **Not implemented** |
| Selection management | **Not implemented** |

---

## 1. Summary

This RFC defines Halcyon's **interactive text editing model**, establishing authoritative rules for:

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

This RFC defines the **design specification** for all interactive text editing in Halcyon.

---

## 2. Motivation

Halcyon needs a deterministic editing model that:

* Matches cluster boundaries from rustybuzz (RFC-HAL-065)
* Supports multi-language, multi-script text
* Handles RTL/LTR runs correctly
* Defines exact cursor motion semantics
* Ensures deletion/backspace never corrupt clusters
* Provides selection behavior consistent with modern editors
* Integrates with ParagraphEngine's visual line layout
* Works identically across platforms

Current state:

* Read-only TextBlock widget only.
* No cursor logic exists.
* No cluster-aware editing.
* No multi-line navigation.
* No selection model.
* No TextField widget.

This RFC establishes the complete, platform-independent editing model that future implementations must follow.

---

## 3. Requirements & Invariants

### 3.1 Functional requirements

* R1: The editing model must operate in **grapheme-aware** terms.
* R2: Cursor movement must obey **cluster boundaries** (rustybuzz).
* R3: Selection must follow standard "anchor/head" behavior.
* R4: Editing operations must produce valid UTF-8.
* R5: Backspace/Delete must remove full clusters, not codepoints.
* R6: Hit-testing must map physical coordinates → nearest text position reliably.
* R7: Multi-line navigation must use ParagraphEngine line metrics.
* R8: Movement across bidi runs must be correct and predictable.

### 3.2 Invariants

These invariants are **design requirements** for future editing implementations. They are not currently enforced by the code.

* I1: The editing position is always an index into UTF-8 text **between clusters**.
* I2: No cursor may sit inside a grapheme cluster.
* I3: Selection ranges always align to cluster boundaries.
* I4: Deletion of part of a cluster is forbidden.
* I5: The ParagraphEngine's shaped glyphs are the sole authority for cluster boundaries.
* I6: Line navigation uses visual-order glyphs, not logical order.

### 3.3 Safety invariants

* S1: Inserting invalid UTF-8 is prohibited.
* S2: Grapheme-break handling must not trust user input blindly.
* S3: Multi-line navigation must avoid infinite loops on empty lines or RTL boundary conditions.

---

## 4. Data Model

> **Implementation status: Not implemented yet.** This section defines the planned data structures.

### 4.1 TextCursor

> Status: Planned type. Not present in the current codebase.

This struct defines the contract that future TextField / editing engines must implement.

```rust
pub struct TextCursor {
    pub position: usize,       // UTF-8 byte index, always at cluster boundary
}
```

### 4.2 TextSelection

> Status: Planned type. Not present in the current codebase.

This struct defines the contract that future selection handling must implement.

```rust
pub struct TextSelection {
    pub anchor: usize,         // fixed boundary
    pub head: usize,           // moving boundary
}
```

If `anchor == head` → no selection.

### 4.3 EditingState

> Status: Planned type. Not present in the current codebase.

This struct defines the contract that future editing state management must implement.

```rust
pub struct EditingState {
    pub text: String,
    pub cursor: TextCursor,
    pub selection: Option<TextSelection>,
}
```

### 4.4 ClusterBoundary

> Status: Planned type. Not present in the current codebase.

This struct will expose cluster boundary information from ParagraphEngine to editing code.

```rust
pub struct ClusterBoundary {
    pub byte_start: usize,
    pub byte_end: usize,        // exclusive
    pub line_index: usize,
    pub x_logical: f32,
}
```

Cluster boundaries will define legal cursor positions.

---

## 5. Cluster Model

Halcyon's cluster model comes from rustybuzz (RFC-HAL-065):

A cluster may contain:

* base codepoint
* combining marks
* ZWJ + emoji sequences
* ligatures (multiple codepoints → one glyph)

Cursor movement and editing will operate **on clusters**, not Unicode grapheme algorithm alone.
Reason: rustybuzz cluster boundaries reflect shaping decisions (ligatures), which override grapheme rules.

### 5.1 Current Implementation

Text shaping (RFC-HAL-065) produces `ShapedCluster` / `ShapedGlyph` values with:

* `cluster: u32` = byte offset into the original UTF-8 paragraph text.

Paragraph layout (RFC-HAL-048) uses these cluster offsets for line breaking and glyph placement.

There is **no API yet** to expose structured `ClusterBoundary` values to widgets or editing code. This is required before implementing the editing model.

---

## 6. Cursor Movement Rules

> **Implementation status: Not implemented yet.** This section defines the planned behavior.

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

* Determine current cluster's **x_logical**.
* Move to previous line.
* Choose cluster whose x_logical is closest to original.

### 6.4 Move Down (↓)

* Mirror of ↑, but next line.

### 6.5 Bidi considerations

Visual order will be authoritative:

* Cursor moves visually, not logically.
* Logical index is computed from cluster.byte_start.

If moving left/right across RTL/LTR boundaries:

* movement stays visual
* cluster boundaries ensure correctness

---

## 7. Selection Rules

> **Implementation status: Not implemented yet.** This section defines the planned behavior.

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

> **Implementation status: Not implemented yet.** This section defines the planned behavior.

All operations must respect cluster boundaries.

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

> **Implementation status: Not implemented yet.** This section defines the planned behavior.

### 9.0 Current State

* `src/core/hit_test.rs` defines **widget-level** hit testing (node rectangles).
* There is **no** text-level hit-testing that maps physical coords → line → cluster → byte position.

This section defines the planned text hit-testing API and behavior for future work.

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

> **Implementation status: Not implemented.** Current ParagraphLayoutEngine only handles layout and painting. Cursor/selection mapping across re-layout is future work.

Planned behavior:

* Cursor movement between lines will use nearest x position.
* Selections will continue across lines.
* Delete/backspace can merge lines:

    * backspace at start of line → merge with previous
    * delete at end of line → merge with next
* Insert `\n` splits line.

ParagraphEngine fully owns line-breaking; editor will never manipulate visual lines directly—it will only manipulate the underlying text.

---

## 12. Paragraph Re-Layout Triggers

> **Implementation status: Not implemented.** This section defines the planned behavior for cursor/selection preservation across re-layout.

Any of these will cause paragraph to be reshaped:

* text mutation
* style change
* width constraint change
* font change / hot-swap
* scale factor change

On re-layout:

* cluster boundaries will be re-generated
* cursor.position and selection ranges must be mapped using nearest surviving cluster boundary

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

* Cursor movement will be O(1) with precomputed cluster array.
* Hit-testing will be O(log N) per line using binary search on clusters.
* Re-layout costs are dominated by shaping (rustybuzz).
* Caches reduce shaping frequency.

---

## 16. Security Considerations

* UTF-8 validation must occur at every insert.
* No unbounded backtracking on cluster determination.
* Prevent cursor from landing outside text range.

---

## 17. Relationships

| RFC | Description | Status |
|-----|-------------|--------|
| RFC-HAL-048 | Paragraph & Text Layout Engine | Implemented |
| RFC-HAL-049 | Font Collections & Fallback Rules | Implemented |
| RFC-HAL-050 | Unified Text Shaping Architecture | Implemented |
| RFC-HAL-065 | Complex Text Shaping (rustybuzz) | Implemented |
| RFC-HAL-053 | IME Composition Model | Future |
| RFC-HAL-054 | TextField Widget | Future – will consume this RFC's editing model |
| RFC-HAL-055 | Clipboard & Undo/Redo | Future |

This RFC (052) serves as the **design foundation** for interactive editing. It defines contracts and invariants that RFC-054 (TextField) and future editing implementations must follow.
