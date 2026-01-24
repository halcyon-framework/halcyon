# RFC-HAL-178: TabularView — Row Selection Semantics

**Status:** Draft (Authoritative Rewrite)
**Layer:** Engine / Interaction Semantics
**Owner:** Core Architecture
**Audience:** Engine, Interaction, Widget Composition
**Parent:** RFC-HAL-164 (TabularView Core)
**Depends on:** RFC-HAL-174 (Edit Authority), RFC-HAL-175 (Focus Semantics)

---

## 0. Scope and Intent

This RFC defines **row selection semantics at the TabularView engine layer**.

TabularView is an **abstraction substrate**, not a widget:
it exists to support ListView, TreeView, PropertyView, and future tabular constructs.

Selection defined here is therefore:

* **structural**
* **identity-based**
* **projection-only**
* **completely UI-agnostic**

Anything visual, stylistic, or gesture-driven is **explicitly out of scope**.

---

## 1. Binding Invariants (Law)

### INV-178-1 — Selection Unit

Selection operates **exclusively on `RowId`**.

* No cell-level selection
* No column-level selection
* No index-based selection
* No geometry-based selection

`RowId` is the sole identity.

---

### INV-178-2 — Selection / Focus Separation

Selection **must not read, mutate, or depend on `FocusState`**.

* Focus may move without affecting selection
* Selection may change without affecting focus
* No implicit synchronization is permitted

Any coupling is illegal.

---

### INV-178-3 — Identity Stability

Selection is **identity-sticky**.

* Sort changes do not alter selection
* Tree expand/collapse does not alter selection
* Scrolling / virtualization does not alter selection
* Column visibility does not alter selection

Visibility ≠ existence.

---

### INV-178-4 — Anchor Semantics

Selection may have an **anchor** (`RowId`).

* Anchor is owned by `SelectionState`
* Anchor is set only by explicit selection intents
* Anchor is cleared only by explicit clearing or edit begin

Anchor is **not** focus. Anchor is **not** geometry.

---

### INV-178-5 — Edit Boundary

Entering edit mode **clears selection**.

Rationale:

* Editing is single-row, single-cell authority
* Multi-row selection during edit is undefined and forbidden

Edit begin is a **hard boundary**.

---

### INV-178-6 — Monotonic Versioning

Selection changes are versioned.

* Version increments **exactly once** per accepted semantic change
* No-op operations do not increment
* Version monotonicity is strict

Versioning exists solely for downstream invalidation.

---

### INV-178-7 — Range Computation Order

Range selection (`Extend`) is computed over:

```
effective_row_order()
```

Which is defined as:

* tree-visible order
* with active sort applied
* excluding non-visible rows

Range is **semantic**, not positional.

---

### INV-178-8 — Non-Mutation Rule

Selection logic **must not mutate**:

* RowModel
* ColumnModel
* Geometry tables
* Layout state
* Scroll state

Selection is a **pure projection over identity**.

---

## 2. What Selection *Is*

Selection is:

* a **set of RowId**
* plus an optional anchor
* plus a version counter

It is **not** a view, not a highlight, not a widget concern.

---

## 3. What Selection Is *Not*

Explicitly forbidden at this layer:

* Cell-level selection
* Visual styling rules
* Hit-testing
* Modifier interpretation (Shift/Ctrl/etc.)
* Drag selection
* Clipboard semantics
* Commit / accept / apply semantics

Those belong **upstream**.

---

## 4. Intent-Driven Model

TabularView does **not** interpret input.

It consumes **already-decoded intents**.

The engine recognizes exactly these semantic directives:

```rust
SelectRow { row_id }
ExtendToRow { row_id }
ToggleRow { row_id }
ClearSelection
```

Anything else is upstream policy.

---

## 5. Range Semantics

When extending selection:

* If anchor exists and both anchor + target are visible:

    * select inclusive range in `effective_row_order`
* If anchor is missing:

    * anchor = target
    * select target only
* If anchor is not in visible set:

    * fallback to selecting target only

No implicit resurrection of hidden rows.

---

## 6. Interaction With Other Systems

### Focus

* Independent
* No coupling
* No side effects

### Sort

* Reorders effective order
* Does not alter selection set

### Tree

* Visibility affects range computation only
* Hidden rows remain selected logically

### Virtualization

* Selection persists regardless of realization

### Editing

* Edit begin clears selection
* Selection during edit cancels edit first

---

## 7. Implementation Notes (Non-Normative)

* `SelectionState` owns anchor, set, version
* All mutation funnels through a single handler
* Selection is read-only everywhere else

These are **constraints**, not suggestions.

---

## 8. Status

**Draft.**

This RFC is **not closed**, regardless of existing code.

Existing implementation is considered **provisionally targeting** this RFC and must be audited for exact compliance.

Closure requires **explicit confirmation by the owner**.

---

## 9. Enforcement Direction

Any future changes to:

* selection unit
* cell-level semantics
* clipboard interaction
* gesture models

**require a new RFC**.

No amendments by implementation.

---

## Final Authority Statement

* This RFC supersedes all prior text labeled “RFC-HAL-178”.
* Claude has **zero authority** to modify, reinterpret, or close it.
* Implementation must conform **after the fact**.
