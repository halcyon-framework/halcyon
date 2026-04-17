# SPEC-HAL-188: Data Source & Mutation Contract Layer

**Status:** Draft (Binding upon adoption)
**Layer:** Presentation / Data Boundary
**Scope:** TabularSubstrate consumers (ListView, TreeView, Grid, PropertyEditor)
**Parent:** SPEC-HAL-164, SPEC-HAL-187
**Non-Goals:** Storage model, transport, caching strategy, backend architecture

---

## 1. Purpose

This SPEC defines a data source abstraction layer for Halcyon.

Halcyon is a presentation system, not a data container.
UI components MUST NOT assume where data comes from, how it is stored, or whether it is resident in memory.

This SPEC establishes orthogonal contracts for:

- reading data
- mutating data
- capabilities (visibility, edit, commit)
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
   Visibility, readability, editability, and commit-ability are independent concerns.

5. **Virtualization-safe**
   No contract may require contiguous indices, full materialization, or stable row counts.

6. **Backend is authority**
   UI may request; backend decides.

---

## 3. Contract Set Overview

This SPEC defines six logically independent contracts:

1. **RowUniverse** — what rows exist (Required)
2. **CellReader** — how cell values are resolved (Required)
3. **CellMutator** — how edits are requested (Optional)
4. **CellCapabilities** — what operations are permitted (Optional)
5. **DataInvalidation** — how UI learns data changed (Required)
6. **EditSession** — lifecycle for inline editing (Optional)

They MAY be implemented by a single type or split across layers.

---

## 4. ValueState Model (Normative)

All cell reads return a `ValueState`, not a raw value.

```rust
enum ValueState<T> {
    Ready(T),
    Pending,
    Denied { reason: Option<DenialReason> },
    Error { error: Option<DataError> },
    Missing,
}
```

**Semantic definitions:**

- `Ready(T)` — Value is resolved and available.
- `Pending` — Value is not yet available; may arrive later.
- `Denied` — Value exists but access is forbidden. Reason is advisory.
- `Error` — Read failed. Error is advisory.
- `Missing` — Row exists but cell has no value (sparse data).

**Rules:**

- UI MUST handle all variants gracefully.
- `Pending` MUST NOT block rendering; UI displays placeholder.
- `Denied` and `Error` are distinct: denied is policy, error is failure.
- `Missing` is distinct from `Ready(None)`: missing means no cell, not null value.

**Transition guarantees:**

- `Pending` may transition to any other state via invalidation.
- `Ready`, `Denied`, `Error`, `Missing` are stable until explicitly invalidated.
- No state may transition without an invalidation event.

---

## 5. Row Universe Contract (Required)

Defines what rows exist, their stable identities, and universe characteristics.

```rust
trait RowUniverse {
    fn row_ids(&self) -> RowIdStream;
    fn extent(&self) -> Extent;
    fn mode(&self) -> UniverseMode;
}
```

### 5.1 Row Identity

**Rules:**

- Order is provider-defined.
- Replacement of the RowId sequence is a base-order replacement (SPEC-HAL-187).
- No partial reorders.

**Virtualization note:**
The stream may be infinite, paged, or windowed.

### 5.2 Extent Model (Normative)

```rust
enum Extent {
    Exact(usize),
    LowerBound(usize),
    UpperBound(usize),
    Bounded { lower: usize, upper: usize },
    Unknown,
    Streaming,
}
```

**Semantic definitions:**

- `Exact(n)` — Exactly n rows exist.
- `LowerBound(n)` — At least n rows exist; may be more.
- `UpperBound(n)` — At most n rows exist; may be fewer.
- `Bounded` — Row count is within range.
- `Unknown` — Row count cannot be determined.
- `Streaming` — Rows arrive continuously; no finite count.

**Rules:**

- Virtualization MUST operate correctly with `Unknown` and `Streaming`.
- `Exact` count may change via invalidation; it is not a promise of stability.
- UI MUST NOT assume `Exact` means "all rows are materialized".

### 5.3 Universe Mode (Normative)

```rust
enum UniverseMode {
    Live,
    Snapshot,
}
```

**Semantic definitions:**

- `Live` — Universe may change; emits invalidations.
- `Snapshot` — Universe is frozen; no invalidations will be emitted.

**Rules:**

- A `Snapshot` universe MUST NOT emit any invalidation events.
- A `Live` universe MUST emit invalidations for any change.
- Mixed behavior (sometimes emits, sometimes doesn't) is forbidden.
- Mode is fixed for the lifetime of the universe instance.

---

## 6. Data Read Contract (Required)

Defines how cell values are resolved.

```rust
trait CellReader {
    fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue>;
}
```

**Rules:**

- Return type is `ValueState`, not raw value.
- No synchronous guarantees.
- No index-based access.
- No caching assumptions.
- `Pending` result means UI should re-query after invalidation.

---

## 7. Mutation Contract (Optional)

Defines how edits are requested.

### 7.1 Single-Shot Mutation (Convenience)

```rust
trait CellMutator {
    fn mutate_cell(
        &self,
        row: RowId,
        column: ColumnId,
        value: CellValue,
    ) -> MutationResult;
}

enum MutationResult {
    Applied,
    Rejected { reason: Option<RejectionReason> },
    Pending,
}
```

**Rules:**

- Mutations are requests, not guarantees.
- `Rejected` is a valid, expected outcome.
- `Pending` means mutation is in flight; await invalidation.
- Side effects are external to Halcyon.

### 7.2 Edit Lifecycle (Normative)

For inline editing, UI requires structured edit sessions.

```rust
trait EditSession {
    fn begin_edit(&self, row: RowId, column: ColumnId) -> EditResult;
    fn propose(&self, token: EditToken, value: CellValue) -> ValidationResult;
    fn commit(&self, token: EditToken) -> CommitResult;
    fn cancel(&self, token: EditToken);
}

enum EditResult {
    Granted { token: EditToken },
    Denied { reason: Option<DenialReason> },
}

enum ValidationResult {
    Valid,
    Invalid { errors: Vec<ValidationError> },
}

enum CommitResult {
    Applied,
    Rejected { reason: Option<RejectionReason> },
    Pending,
}
```

**Semantic definitions:**

- `begin_edit` — Request permission to edit a cell. Returns token if granted.
- `propose` — Submit a candidate value for validation without committing.
- `commit` — Finalize the edit. Backend applies or rejects.
- `cancel` — Abandon the edit session.

**Rules:**

- `EditToken` is opaque and backend-defined.
- Multiple `propose` calls with same token are allowed (iterative editing).
- `commit` without prior `propose` is allowed (backend validates on commit).
- `commit` is idempotent: repeated calls with same token return same result.
- `cancel` is idempotent: repeated calls are no-op.
- After `commit` or `cancel`, the token is invalidated.
- Backend is authority; UI owns no transactional semantics.

**Relationship to single-shot:**

- `mutate_cell` is equivalent to `begin_edit` + `commit` with implicit token.
- Edit lifecycle is the canonical path for inline editing.
- Single-shot is convenience for programmatic mutations.

---

## 8. Capability Contract (Optional)

Defines what operations are permitted for a cell.

```rust
trait CellCapabilities {
    fn capabilities(&self, row: RowId, column: ColumnId) -> Capabilities;
}

struct Capabilities {
    visible: bool,
    readable: bool,
    editable: bool,
    committable: bool,
    redacted: bool,
}
```

**Semantic definitions:**

- `visible` — Cell may be rendered at all. If false, UI should not display.
- `readable` — Cell value may be read. If false, read returns `Denied`.
- `editable` — Cell may enter edit mode. If false, edit UI is suppressed.
- `committable` — Cell edit may be committed now. May be false during validation.
- `redacted` — Cell is visible but content is masked (e.g., password field).

**Rules:**

- Capabilities are advisory to UI behavior.
- Backend enforcement may still occur.
- Capabilities MAY change over time; changes emit `PolicyInvalidated`.
- `!visible` implies `!readable`, `!editable`, `!committable`.
- `redacted` is orthogonal to readable: value may be read but displayed masked.

**Default behavior:**

If no `CellCapabilities` is provided, all cells are assumed:
- `visible: true`
- `readable: true`
- `editable: false`
- `committable: false`
- `redacted: false`

---

## 9. Invalidation & Change Notification Contract (Required)

Defines how the UI learns that data changed.

```rust
trait DataInvalidation {
    fn subscribe(&self, sink: InvalidationSink);
}
```

### 9.1 Invalidation Event Taxonomy (Normative)

```rust
enum InvalidationEvent {
    BaseOrderReplaced,
    RowsAdded { rows: Vec<RowId> },
    RowsRemoved { rows: Vec<RowId> },
    CellsInvalidated { rows: Vec<RowId>, columns: ColumnScope },
    PolicyInvalidated { scope: PolicyScope },
    ExtentChanged,
}

enum ColumnScope {
    All,
    Specific(Vec<ColumnId>),
}

enum PolicyScope {
    All,
    Rows(Vec<RowId>),
    Columns(Vec<ColumnId>),
    Cells(Vec<(RowId, ColumnId)>),
}
```

**Semantic definitions:**

- `BaseOrderReplaced` — The RowId sequence has been replaced. MUST trigger epoch bump (SPEC-HAL-187 INV-ROW-BASE-REPLACE).
- `RowsAdded` — New rows exist. Optional; backend may emit `BaseOrderReplaced` instead.
- `RowsRemoved` — Rows no longer exist. Optional; backend may emit `BaseOrderReplaced` instead.
- `CellsInvalidated` — Specific cell values have changed. UI must re-read.
- `PolicyInvalidated` — Capabilities have changed. UI must re-query.
- `ExtentChanged` — Row count has changed without base-order replacement.

**Rules:**

- Consumers MUST treat invalidation as advisory.
- Consumers MUST re-resolve by RowId after any invalidation.
- Any event that changes base order MUST be representable as `BaseOrderReplaced`.
- `RowsAdded` / `RowsRemoved` are optimizations; if unsure, emit `BaseOrderReplaced`.
- `CellsInvalidated` with empty rows means "all rows" for specified columns.
- `Snapshot` universes MUST NOT emit any events.

**Epoch binding:**

- `BaseOrderReplaced` MUST cause TabularSubstrate to bump `base_row_order_epoch`.
- All cached RowId → index mappings MUST be invalidated on epoch bump.

---

## 10. Sort/Filter Authority Boundary (Normative)

Defines who owns ordering semantics.

**TabularSubstrate authority:**

- Owns effective order for navigation and selection.
- Owns visible projection (which rows are rendered, in what order).
- Owns focus and anchor management.

**Data layer authority:**

- Owns base universe: what rows exist.
- Owns base order: provider-defined RowId sequence.
- Owns query semantics: how sort/filter requests are interpreted.

**Request flow:**

1. UI/TabularSubstrate may request sort/filter via data layer API.
2. Data layer decides whether to accept, reject, or partially apply.
3. If accepted and base order changes, data layer emits `BaseOrderReplaced`.
4. TabularSubstrate receives event, bumps epoch, re-queries.

**Rules:**

- Sort/filter requests are requests, not commands.
- Data layer may apply server-side, client-side, or hybrid.
- Data layer may reject requests it cannot fulfill.
- Data layer may reinterpret requests (e.g., approximate sort for streaming).
- Any accepted change affecting base order MUST emit `BaseOrderReplaced`.
- TabularSubstrate MUST NOT assume sort/filter was applied; it re-queries.

**Forbidden:**

- TabularSubstrate reordering rows without data layer involvement.
- UI caching "sorted indices" across epochs.
- Dual authority (two systems both believing they own order).

---

## 11. Error Containment Rules (Normative)

Defines stability guarantees when failures occur.

### 11.1 Read Failures

When `read_cell` returns `Error`:

- Other cells remain readable.
- Focus remains stable (RowId-based, not index-based).
- Selection remains stable.
- UI displays error state for affected cell only.

### 11.2 Policy Changes Mid-Focus

When capabilities change for focused cell:

- If `!editable` during edit: cancel edit, remain focused.
- If `!visible`: move focus to nearest visible row (by RowId traversal).
- If `!readable`: display denied state, remain focused.

### 11.3 Row Disappears During Edit

When edited row is removed:

- Edit session is implicitly cancelled.
- Focus moves to nearest surviving row (by RowId traversal).
- UI MUST NOT crash or enter undefined state.
- Selection removes the disappeared row.

### 11.4 Backend Rejects Commit

When `commit` returns `Rejected`:

- Edit session remains active (user may retry or cancel).
- Cell displays rejection feedback.
- No data is modified.
- Focus remains on cell.

### 11.5 General Rules

- All error handling is RowId-based.
- Index-based recovery is forbidden.
- UI MUST NOT assume contiguous indices after error.
- Partial failures do not corrupt unaffected state.

---

## 12. ListView / TabularSubstrate Integration Rules

**ListView:**

- consumes projections only
- never touches data contracts directly

**TabularSubstrate:**

- owns ordering, navigation, selection
- bridges RowId → visible projections
- handles invalidation events
- manages epoch

**Data contracts:**

- never see indices
- never see geometry
- never see viewport

---

## 13. Virtualization Compatibility (Explicit)

All contracts in this SPEC are virtualization-compatible by design.

**Virtualization:**

- operates on visible RowId windows
- never persists RowId ↔ index mappings
- re-queries data lazily per frame
- handles `Unknown` and `Streaming` extents

Any implementation that violates this is non-conforming.

---

## 14. Forbidden Patterns (Binding)

The following are architecturally illegal:

- `get_row(i)`
- `read_cell_at_index(i, j)`
- `mutate_row_at(i)`
- storing row indices in adapters
- caching visible index lists across epochs
- assuming `Exact` extent means materialized
- mixed Live/Snapshot behavior

These violations reintroduce PM-001.

---

## 15. Test Oracle Requirement (Normative)

Implementations MUST be testable against a reference oracle.

### 15.1 Baseline Oracle

A canonical in-memory implementation that:

- Satisfies all contracts in this SPEC.
- Uses synchronous, in-memory data.
- Has no permissions (all capabilities true).
- Has no failures (no `Error` or `Denied` states).
- Provides `Exact` extent.
- Operates in `Live` mode.

This oracle is the behavior reference for all tests.

### 15.2 Failure Oracle (Optional)

A secondary oracle that:

- Injects `Pending`, `Error`, `Denied` states on demand.
- Simulates policy changes mid-operation.
- Simulates row removal during edit.
- Simulates commit rejection.

Used for error-path testing.

### 15.3 Rules

- All UI components MUST pass tests using baseline oracle.
- Error-path tests use failure oracle.
- Oracles are not production code; they are test infrastructure.
- Oracle behavior defines correct behavior for ambiguous cases.

---

## 16. Acceptance Criteria

This SPEC is satisfied when it contains explicit normative definitions for:

- ValueState model (§4)
- Invalidation event taxonomy including BaseOrderReplaced → epoch (§9)
- Capability model: visibility, readability, editability, committability, redaction (§8)
- Edit lifecycle: begin_edit, propose, commit, cancel (§7.2)
- Sort/filter authority boundary (§10)
- Extent model: Exact, LowerBound, UpperBound, Unknown, Streaming (§5.2)
- Snapshot vs Live semantics (§5.3)
- Error containment rules (§11)
- Test oracle requirement (§15)

And when:

- All data access is RowId-based
- Read, write, capability, invalidation are separable
- No API requires full materialization
- ListView remains a pure consumer
- Virtualization works without special cases

---

## 17. Strategic Note (Non-Normative)

This SPEC exists to prevent data assumptions from leaking into UI code.

Once violated, the system becomes untestable, unscalable, and hostile to real backends.

There will be no retrofit later.
