# RFC-HAL-188: Data Source & Mutation Contract Layer

**Status:** Draft (Binding upon adoption)
**Layer:** Presentation / Data Boundary
**Scope:** TabularSubstrate consumers (ListView v2, TreeView, Grid, PropertyEditor)
**Parent:** RFC-HAL-164, RFC-HAL-187
**Non-Goals:** Storage model, transport, caching strategy, backend architecture

---

## 1. Purpose

This RFC defines a data source abstraction layer for Halcyon.

Halcyon is a presentation system, not a data container.
UI components MUST NOT assume where data comes from, how it is stored, or whether it is resident in memory.

This RFC establishes orthogonal contracts for:

- reading data
- mutating data
- permissions
- invalidation

All contracts are designed to co-exist with virtualization and RowId-based identity.

---

## 2. Core Principles (Binding)

1. **No data ownership**
   UI components never own domain data.

2. **Identity over position**
   All data access is keyed by RowId (+ ColumnId), never by index.

3. **Lazy by default**
   Data may be remote, paged, partial, delayed, or denied.

4. **Policy-separable**
   Readability, mutability, and visibility are independent concerns.

5. **Virtualization-safe**
   No contract may require contiguous indices, full materialization, or stable row counts.

---

## 3. Contract Set Overview

This RFC defines five logically independent contracts.

They MAY be implemented by a single type or split across layers.

---

## 4. Row Universe Contract (Required)

Defines what rows exist and their stable identities.

```rust
trait RowUniverse {
    fn row_ids(&self) -> RowIdStream;
}
```

**Rules:**

- Order is provider-defined.
- Replacement of the RowId sequence is a base-order replacement (RFC-HAL-187).
- No partial reorders.

**Virtualization note:**
The stream may be infinite, paged, or windowed.

---

## 5. Data Read Contract (Required)

Defines how cell values are resolved.

```rust
trait CellReader {
    fn read_cell(&self, row: RowId, column: ColumnId) -> CellValue;
}
```

`CellValue` MAY represent:

- concrete value
- loading / pending
- denied
- error

**Rules:**

- No synchronous guarantees.
- No index-based access.
- No caching assumptions.

---

## 6. Mutation Contract (Optional)

Defines how edits are requested.

```rust
trait CellMutator {
    fn mutate_cell(
        &self,
        row: RowId,
        column: ColumnId,
        value: CellValue,
    ) -> MutationResult;
}
```

**Rules:**

- Mutations are requests, not guarantees.
- Rejection is valid.
- Side effects are external to Halcyon.

---

## 7. Permission / Policy Contract (Optional)

Defines whether operations are allowed.

```rust
trait CellPolicy {
    fn can_read(&self, row: RowId, column: ColumnId) -> bool;
    fn can_write(&self, row: RowId, column: ColumnId) -> bool;
}
```

**Rules:**

- Policies are advisory to UI behavior.
- Enforcement may still occur server-side.
- Policy MAY change over time.

---

## 8. Invalidation & Change Notification Contract (Required)

Defines how the UI learns that data changed.

```rust
trait DataInvalidation {
    fn subscribe(&self, sink: InvalidationSink);
}
```

Invalidation events MAY indicate:

- specific RowId(s)
- column-level changes
- full base-order replacement

**Rule:**
Any base-order replacement MUST trigger epoch invalidation in TabularSubstrate.

---

## 9. ListView / TabularSubstrate Integration Rules

**ListView:**

- consumes projections only
- never touches data contracts directly

**TabularSubstrate:**

- owns ordering, navigation, selection
- bridges RowId → visible projections

**Data contracts:**

- never see indices
- never see geometry
- never see viewport

---

## 10. Virtualization Compatibility (Explicit)

All contracts in this RFC are virtualization-compatible by design.

**Virtualization:**

- operates on visible RowId windows
- never persists RowId ↔ index mappings
- re-queries data lazily per frame

Any implementation that violates this is non-conforming.

---

## 11. Forbidden Patterns (Binding)

The following are architecturally illegal:

- `get_row(i)`
- `read_cell_at_index(i, j)`
- `mutate_row_at(i)`
- storing row indices in adapters
- caching visible index lists across epochs

These violations reintroduce PM-001.

---

## 12. Acceptance Criteria

This RFC is satisfied when:

- All data access is RowId-based
- Read, write, policy, invalidation are separable
- No API requires full materialization
- ListView remains a pure consumer
- Virtualization works without special cases

---

## 13. Strategic Note (Non-Normative)

This RFC exists to prevent data assumptions from leaking into UI code.

Once violated, the system becomes untestable, unscalable, and hostile to real backends.

There will be no retrofit later.
