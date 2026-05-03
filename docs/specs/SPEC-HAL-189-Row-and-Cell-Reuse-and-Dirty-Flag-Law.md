# SPEC-HAL-189: Row and Cell Reuse & Dirty-Flag Law

**Status:** Binding
**Layer:** Widget Lifecycle / Identity Management
**Scope:** ListView, TreeView, Grid, PropertyEditor, all TabularSubstrate consumers
**Parent:** SPEC-HAL-187, SPEC-HAL-188
**Depends on:** SPEC-HAL-164 (TabularSubstrate), SPEC-HAL-187 (Lock-In Laws), SPEC-HAL-188 (Data Contracts)
**Non-Goals:** Rendering details, styling, editor behavior, virtualization strategy

---

## 1. Purpose

To formally lock the architectural decision that:

**Row and cell widgets are reused by identity and updated via dirty-flagging.
Recreation is permitted ONLY when identity dies.**

This SPEC exists to prevent:

- accidental widget recreation
- identity churn
- broken nested widgets
- scroll-induced rebuilds
- reorder-induced rebuilds
- lazy "just rebuild" compromises

---

## 2. Foundational Statement

This SPEC is foundational. All future work (TreeView, Grid, PropertyEditor, inline editors, nested widgets) MUST comply.

These are not suggestions. They are architectural invariants. Violation is not a bug — it is an SPEC breach.

---

## 3. Identity Law (Hard Invariants)

### 3.1 Row Identity

**INV-189-ROW-IDENTITY:** A row widget is uniquely identified by **RowId**.

**INV-189-ROW-STABLE:** RowId is stable for the lifetime of the row.

**INV-189-ROW-REUSE:** Row widgets MUST be reused across ALL of the following:

- scroll
- reorder
- visibility changes
- value updates
- policy updates

### 3.2 Cell Identity

**INV-189-CELL-IDENTITY:** A cell widget is uniquely identified by **(RowId, ColumnId)**.

**INV-189-CELL-REUSE:** Cell widgets MUST be reused across ALL of the following:

- scroll
- reorder
- value updates
- policy updates
- geometry changes

### 3.3 Identity Death (ONLY valid recreation triggers)

**INV-189-RECREATION:** Widget recreation is permitted ONLY when identity dies.

Valid identity death triggers (exhaustive list):

- `BaseOrderReplaced`
- RowId removal
- ColumnId removal (future)
- Full data source replacement

**All other cases MUST use reuse + dirty flags.**

---

## 4. Forbidden Behaviors (Absolute)

**INV-189-FORBIDDEN:** The following behaviors are explicitly forbidden:

| Forbidden Behavior | Why |
|---|---|
| Recreating widgets on scroll | Identity survives scroll |
| Recreating widgets on reorder | Identity survives reorder |
| Recreating widgets on visibility change | Identity survives visibility |
| Recreating widgets on value change | Use BindingDirty |
| Recreating widgets on policy change | Use PolicyDirty |
| Keying widgets by index | Index is ephemeral |
| Keying widgets by visible position | Position is ephemeral |
| Evicting widgets due to viewport exit | Identity survives viewport |
| Diff-based index recovery logic | SPEC-HAL-187 forbids this |

Any code performing the above is invalid by definition.

---

## 5. Dirty Flag Model (Closed Set)

**INV-189-DIRTY-EXHAUSTIVE:** Dirty flags are mandatory and exhaustive. No additional flags may be introduced without amending this SPEC.

### 5.1 Dirty Flags

#### BindingDirty

- **Meaning:** Underlying data value changed
- **Requires:** Rebind data to existing widget
- **Does NOT:** Affect identity or geometry

#### PolicyDirty

- **Meaning:** Permissions / capabilities / editability changed
- **Requires:** Capability re-evaluation
- **Does NOT:** Recreate widgets

#### GeometryDirty

- **Meaning:** Layout-affecting change (row height, column width)
- **Requires:** Layout recomputation
- **Does NOT:** Recreate widgets

#### PresentationDirty

- **Meaning:** Purely visual change (theme, style, selection highlight)
- **Requires:** Repaint only
- **Does NOT:** Recreate widgets

#### FullDirty

- **Meaning:** Composite dirtiness (equivalent to all above flags)
- **Still does NOT:** Permit recreation

### 5.2 Non-Dirtiness

**INV-189-CLEAN-NOOP:** No dirty flag ⇒ no work. Clean widgets MUST NOT be touched.

This is a performance invariant.

---

## 6. Dirty Propagation Law

### 6.1 Source of Dirtiness

| Component | Role |
|---|---|
| `DataAdapter` | Emits invalidation events |
| `TabularSubstrate` | Interprets invalidation semantically |
| `ListView` | Forwards dirtiness, owns no semantics |
| `RowHost` / CellHost | Marks concrete widgets dirty |

### 6.2 Mapping Rules

**INV-189-CELLS-INVALIDATED:** `CellsInvalidated` → `BindingDirty` for affected (RowId, ColumnId).

**INV-189-POLICY-INVALIDATED:** `PolicyInvalidated` → `PolicyDirty`.

**INV-189-EXTENT-CHANGED:** `ExtentChanged` → NO rebuild. May imply `GeometryDirty`.

**INV-189-BASE-ORDER-REPLACED:** `BaseOrderReplaced` → Identity death → Full teardown + rebuild (the ONLY allowed rebuild path).

No other path may cause recreation.

---

## 7. RowHost Law

**INV-189-ROWHOST:** RowHost MUST satisfy ALL of the following:

| Requirement | Reason |
|---|---|
| Keyed strictly by `RowId` | Identity stability |
| No index storage | Index is ephemeral |
| No visibility-based eviction | Identity survives visibility |
| No scroll-based eviction | Identity survives scroll |
| No reorder-based eviction | Identity survives reorder |
| Cleared ONLY on identity death | Reuse, not recreate |

**RowHost is an identity cache, not a view cache.**

---

## 8. Cell Hosting Law

**INV-189-CELLHOST:** Cell widgets are owned by a dedicated host keyed by **(RowId, ColumnId)**.

Cell widgets:

- Inherit row identity stability
- Follow the same dirty-flag discipline
- MUST survive: scroll, reorder, partial invalidation

Ownership must be explicit and centralized.

---

## 9. Nested Widget Guarantee

**INV-189-NESTED:** Any widget nested inside a row or cell MUST satisfy:

| Guarantee | Meaning |
|---|---|
| Preserve identity across scroll | Nested widget survives scroll |
| Preserve identity across reorder | Nested widget survives reorder |
| NOT be recreated due to dirtiness | Use dirty flags instead |
| Recreated ONLY if owning RowId/ColumnId dies | Identity death is the only trigger |

This guarantee is required for:

- TreeView
- Property editors
- Inline editors
- Composite cells

---

## 10. Test Enforcement Requirement

**INV-189-TESTS:** Implementations MUST include tests proving:

- Row widgets survive reorder
- Row widgets survive scroll
- Cell widgets survive invalidation
- Nested widgets survive reorder + scroll
- Widgets are recreated ONLY on identity death

Tests are not optional documentation. **They are enforcement.**

---

## 11. Finality Clause

This SPEC is binding.

Future work must build on it. Shortcuts, exceptions, or "temporary" rebuilds are violations.

If a future feature requires breaking this law, a new SPEC must:

- Explicitly supersede this one
- List exact breakage
- Justify the architectural cost

Until then, this law stands.
