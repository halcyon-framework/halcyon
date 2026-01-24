# RFC-HAL-178: TabularView — Row Selection Semantics

**Status:** Implemented / Closed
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

When a SelectionIntent arrives during an active edit session, the edit system cancels the edit and restores pre-edit focus **before** the selection handler executes. This is a prerequisite side-effect owned by the edit system (RFC-HAL-174), not by selection. Selection never observes or causes FocusState mutation.

Any direct coupling between selection logic and FocusState is illegal.

---

### INV-178-3 — Identity Stability

Selection is **identity-sticky**.

* Sort changes do not alter selection
* Tree expand/collapse does not alter selection
* Scrolling / virtualization does not alter selection
* Column visibility does not alter selection

Visibility != existence.

---

### INV-178-4 — Anchor Semantics

Selection may have an **anchor** (`Option<RowId>`).

* Anchor is owned by `SelectionState`
* Anchor is set only by explicit selection intents
* Anchor is cleared only by `ClearSelection` or edit begin (INV-178-5)

Anchor is **not** focus. Anchor is **not** geometry.

**Anchor assignment rules per intent:**

| Intent | Anchor behavior |
|--------|----------------|
| `SelectRow` | Anchor = target row |
| `ExtendToRow` (anchor None) | Anchor = target row |
| `ExtendToRow` (anchor Some) | Anchor unchanged |
| `ToggleRow` (adding) | Anchor unchanged if already set; anchor = added row if None |
| `ToggleRow` (removing, removed row != anchor) | Anchor unchanged |
| `ToggleRow` (removing, removed row == anchor) | Anchor = first remaining selected row, or None if empty |
| `ClearSelection` | Anchor = None |

---

### INV-178-5 — Edit Boundary

Entering edit mode **clears selection** (anchor and set).

Rationale:

* Editing is single-row, single-cell authority
* Multi-row selection during edit is undefined and forbidden

Edit begin is a **hard boundary**.

Selection during active edit triggers edit cancellation (RFC-HAL-174 destabilization) **before** the selection intent executes. The edit system owns focus restoration; selection does not participate.

---

### INV-178-6 — Monotonic Versioning

Selection changes are versioned.

* Version increments **exactly once** per accepted semantic change
* No-op operations do not increment
* Version monotonicity is strict

Versioning exists solely for downstream invalidation.

---

### INV-178-7 — Range Computation Order

Range selection (`ExtendToRow`) is computed over:

```
effective_row_order()
```

Which is defined as:

* tree-visible order (when tree active)
* with active sort applied (when sort active)
* natural model order (when neither active)

`effective_row_order()` ensures fresh tree indices before computing order.

Range is **semantic**, not positional.

---

### INV-178-8 — Non-Mutation Rule

Selection logic **must not mutate**:

* RowModel
* ColumnModel
* Geometry tables
* Layout state
* Scroll state
* FocusState

Selection is a **pure projection over identity**.

---

## 2. What Selection *Is*

Selection is:

* a **set of RowId** (ordered by insertion, not by model order)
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

## 5. Range and Fallback Semantics

### 5.1 ExtendToRow — Normal Case

When anchor exists and **both** anchor and target are found in `effective_row_order()`:

* Select the inclusive range from anchor to target in effective order
* Anchor is unchanged
* Direction is irrelevant (min..=max)

### 5.2 ExtendToRow — Anchor Missing (None)

When anchor is `None`:

* Anchor = target
* Selection = `[target]`

### 5.3 ExtendToRow — Anchor Not in Effective Order

When anchor exists but is not found in `effective_row_order()` (tree-collapsed, etc.):

* Selection = `[target]`
* Anchor is unchanged (remains stale)

### 5.4 ExtendToRow — Target Not in Effective Order

When target is not found in `effective_row_order()`:

* Selection = `[target]`
* Anchor is unchanged

### 5.5 ExtendToRow — Both Missing from Effective Order

* Selection = `[target]`
* Anchor is unchanged

### 5.6 Rationale

In all fallback cases, the target row is selected unconditionally. This preserves INV-178-3 (identity stability): a row may be selected regardless of its visibility in the current effective order. No implicit resurrection of hidden rows into the range occurs — only the explicit target is selected.

---

## 6. Interaction With Other Systems

### Focus

* Independent
* No coupling
* No side effects
* Edit cancellation may restore focus as a prerequisite to selection dispatch, but this is RFC-HAL-174 authority, not selection authority

### Sort

* Reorders effective order
* Does not alter selection set

### Tree

* Visibility affects range computation only
* Hidden rows remain selected logically

### Virtualization

* Selection persists regardless of realization

### Editing

* Edit begin clears selection (INV-178-5)
* Selection intent during edit cancels edit first (RFC-HAL-174 destabilization), then selection proceeds normally

---

## 7. Implementation Notes (Non-Normative)

* `SelectionState` owns `anchor: Option<RowId>`, `selected_rows: Vec<RowId>`, `version: u64`
* All mutation funnels through `handle_selection_intent`
* Selection is read-only everywhere else
* `compute_row_range` resolves effective order and performs fallback per Section 5

These are **constraints**, not suggestions.

---

## 8. Closure

**This RFC is fully implemented and closed.**

Implementation: `src/widgets/tabular_view/mod.rs` (SelectionState, handle_selection_intent, compute_row_range), `intents.rs` (SelectionIntent enum).

Enforcement:

- **INV-178-1:** `SelectionState.selected_rows: Vec<RowId>` — row identity only. No cell/column/index API.
- **INV-178-2:** `handle_selection_intent` never reads or writes `FocusState`. Edit cancellation (focus restoration) is dispatched by `handle_intent` before selection handler, owned by RFC-HAL-174.
- **INV-178-3:** No sort/tree/scroll/column operation touches `SelectionState`.
- **INV-178-4:** Anchor assignment per intent follows the table in Section 1 exactly. ToggleRow removal reassigns anchor to `selected_rows.first().copied()`.
- **INV-178-5:** `handle_edit_intent(RequestBeginEdit)` clears anchor and selected_rows unconditionally.
- **INV-178-6:** Version incremented only when state actually changes. SelectRow/ExtendToRow compare new state vs current before incrementing. ClearSelection checks has_selection()/anchor before incrementing.
- **INV-178-7:** `compute_row_range` calls `effective_row_order()` which ensures fresh tree indices. Fallback returns `vec![target]` for all cases where anchor or target is not in effective order.
- **INV-178-8:** `handle_selection_intent` and `compute_row_range` do not mutate RowModel, ColumnModel, geometry, layout, scroll, or FocusState.

26 integration tests in `selection.rs`.

Selection semantics are frozen. No further work permitted under this RFC. Any change to selection unit, anchor policy, range semantics, multi-anchor, column selection, or gesture interpretation requires a new RFC.
