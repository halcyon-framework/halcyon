# SPEC-HAL-182: Column Reorder Semantics

**Status:** Draft (Binding upon adoption)
**Layer:** TabularSubstrate Column System / Interaction Law
**Scope:** ListView, TabularView, TreeView projections
**Parent:** SPEC-HAL-164 (TabularSubstrate — semantic engine authority)
**Depends on:** SPEC-HAL-164, SPEC-HAL-165, SPEC-HAL-168, SPEC-HAL-169, SPEC-HAL-177, SPEC-HAL-180, SPEC-HAL-181
**Non-Goals:** Persistence format, animation, UX polish, rendering effects

---

## 1. Purpose

This SPEC defines the only lawful model for column reordering.

Column reorder is not geometry manipulation.
It is identity permutation under strict interaction arbitration rules, executed exclusively by TabularSubstrate via intent (SPEC-HAL-177).

This SPEC exists because prior failures treated reorder as:

* index shuffling,
* widget movement,
* geometry mutation,
* or ad-hoc drag behavior.

All of those are forbidden.

---

## 2. Definition

Column reorder is a structural permutation of ColumnId order within the Column Model.

Formally:

```
Reorder := Permutation<ColumnId>
```

Reorder:

* does not change ColumnId
* does not touch bindings
* does not mutate widgets
* does not directly manipulate geometry

---

## 3. Authority Placement

**INV-COL-REORDER-AUTH-1 — Single Authority**

* Column reorder is owned by TabularSubstrate (SPEC-HAL-164 semantic engine authority).
* Embedding components (ListView, TreeView) MAY emit reorder intent.
* Embedding components MUST NOT mutate column order directly.
* Geometry resolution remains governed by SPEC-HAL-168.
* Intent execution flows through SPEC-HAL-177.

There is exactly one authoritative column order at any time.

---

## 4. Interaction Origin and Capture

**INV-COL-REORDER-ORIGIN-1 — Header Only**

* Column reorder MAY originate only from header interaction.
* Body, cells, or content widgets MUST NOT initiate reorder.

**INV-COL-REORDER-CAP-1 — Exclusive Capture**

* Reorder interaction MUST acquire pointer capture.
* While active:
    * resize is suppressed
    * horizontal scroll is suppressed
    * selection is suppressed

Resize and reorder MUST NOT be active simultaneously.

---

## 5. Reorder Lifecycle

Column reorder follows a strict lifecycle:

1. **Begin**
    * Pointer down on reorder handle / header drag zone
    * Capture acquired
    * Initial ColumnId recorded
2. **Update**
    * Pointer move updates candidate permutation
    * No geometry mutation
    * No widget mutation
    * No binding mutation
3. **Commit**
    * `ColumnReorderIntent { permutation }` emitted
    * Intent is queued per SPEC-HAL-177
    * Capture released
4. **Cancel**
    * No structural changes
    * Capture released

At no point is column order mutated directly during pointer move.

---

## 6. Geometry Resolution

**INV-COL-REORDER-GEOM-1 — Post-Commit Only**

* Geometry recalculation occurs only after commit
* Per SPEC-HAL-168, geometry is recomputed from:
    * new column order
    * preferred widths
    * constraints

During Update:

* hit-testing uses existing geometry
* visual indicators MAY be rendered
* layout is frozen

---

## 7. Binding Stability Law

**INV-COL-REORDER-BIND-1 — Zero Binding Mutation**

Column reorder MUST satisfy:

* `(RowId, ColumnId) → WidgetBinding` remains unchanged
* Widgets remain row-owned
* No widget reparenting
* No widget recreation
* No focus reassignment

This is enforced by SPEC-HAL-181.

If reorder causes widget movement, the implementation is wrong.

---

## 8. Interaction with Inline Editing

**INV-COL-REORDER-EDIT-1 — Editing Gate**

* Column reorder MUST NOT commit while inline editing is active.
* If reorder is initiated during edit:
    * intent MUST be deferred (SPEC-HAL-177)
    * or reorder MUST be cancelled

Reorder and edit are mutually exclusive structural operations.

---

## 9. Interaction with Sorting

**INV-COL-REORDER-SORT-1 — Orthogonality**

* Column reorder MUST NOT:
    * trigger sorting
    * alter comparator association
    * reorder rows

Sorting semantics are owned by TabularSubstrate (SPEC-HAL-171); intent mapping is governed by SPEC-HAL-179A §4.2.

Column order and row order are orthogonal.

---

## 10. Forbidden Patterns (Hard Law)

The following are architecturally illegal:

* index-based reorder
* widget movement between columns
* geometry mutation during drag
* cell-level reorder logic
* reorder originating from body
* mixing resize and reorder
* reparenting widgets
* rebuilding bindings
* committing reorder mid-event dispatch

Violations are SPEC breaches, not bugs.

---

## 11. Minimal Guarantees

Any compliant implementation MUST guarantee:

* Column identity stability
* Binding stability
* Widget identity stability
* Deterministic reorder outcome
* No interaction cross-talk

---

## 12. Acceptance Criteria

SPEC-HAL-182 is satisfied when:

* Column reorder is identity-based, not index-based
* Geometry changes only after commit
* Bindings survive reorder unchanged
* Editing blocks reorder commit
* Only one column order authority exists

---

## 13. Strategic Note (Non-Normative)

Column reorder is a structural mutation with UI affordance, not a UI effect.

This SPEC specializes the column reorder intent execution defined by TabularSubstrate. Embedding components emit intents; TabularSubstrate owns execution. This is not a parallel authority — it is a semantic specialization under SPEC-HAL-164.

If it feels "heavy", good — that means it's safe.

## 14. Adopted: non-reorderable column position invariant (2026-11-30)

**Status: Binding scoped correction.** The TODO task-list completion column is authored first but can currently be dragged into ordinary task-data columns. The existing `Column::reorderable` flag prevents only direct drag initiation in ListView, while a different dragged column or configuration order can displace the non-reorderable column. The maintainer requires the completion column to retain its authored leading position during reordering, with the other task-data columns still reorderable.

**INV-COL-REORDER-LOCK-1:** The existing `Column::with_reorderable(false)` means the column is not an eligible drag source AND its position in the complete authoritative ColumnId permutation cannot be changed by reorder. Default `true` is unchanged. For a live model, a candidate permutation is admissible only if it preserves the exact current logical index of every non-reorderable ColumnId. Check the complete sequence including hidden columns. Structural addition/removal and explicit model replacement remain their existing separate operations. This is a position invariant for the reorder operation, not a new identity, state owner, resize, visibility, sorting or scroll-domain policy. Do not select horizontal pinning merely to simulate reorder immobility.

**INV-COL-REORDER-LOCK-2:** ColumnModel owns validation of this constraint together with existing identity/permutation checks. Every existing reorder path through that model (including direct reorder intents, ListView header drop, configuration move/reset and restored configuration order) must reject a permutation which would displace a locked column, with no order mutation/version change or false successful publication. An otherwise well-formed permutation that violates the lock is an ordinary refusal, not an assertion failure. Retain the existing malformed-permutation handling. Expose a read-only model predicate or model-owned candidate helper as necessary; do not duplicate authoritative policy in a view or create an independent ordering store. This supersedes the former drag-initiation-only description of the flag, not any other column policy.

**INV-COL-REORDER-LOCK-3:** ListView header drag must not preview a permutation that displaces a non-reorderable column. The existing capture, closed geometry, slide-preview and commit path must share the same admissible candidate. Select the nearest legal insertion to the pointer's proposed insertion, preferring the candidate nearest the original position on a tie; clamp to the legal interval for ordinary single-column movement. Use current full-model identities and current admitted visible slots. For a model containing a locked column, construct the candidate over the existing full sequence without appending hidden columns in a way that displaces locked positions; replace visible members in their existing full-order slots where needed. A legal reorder of ordinary visible columns must not fail merely because the old reconstruction appended an unrelated hidden locked column. Respect the existing independent scroll-domain projection and do not manufacture a new pin state. If no admissible movement is possible, preview the original order. Derive slide targets from the same admitted candidate and existing domain geometry. Preserve existing behavior for unconstrained models, capture cleanup, cancellation, sorting, geometry resolution, cell bindings and identities. No layout mutation during pointer move.

**INV-COL-REORDER-LOCK-4:** Column configuration up/down affordances must not advertise or emit an illegal adjacent exchange involving a non-reorderable column. Derive their availability from the model's existing order and the same lock rule, rather than a separate mutable state. Revalidate at application through the authoritative model. Do not persist or invalidate layout as if a refused reorder succeeded. Visibility and pin/unpin affordances, width/selection and existing reset/persistence structure stay intact.

TODO selects the existing flag on its leading `DONE` column, preserving its current 24 logical-unit fixed width and non-sortability. No change to horizontal scrolling, column widths, sorting, row selection, checkbox editing, ListView exterior edges, other TODO columns or any TreeView reorder capability. Existing EventLog and Showcase flag users receive the corrected policy, with their other existing capabilities unchanged. A broad tabular refactor is not authorized.

Acceptance: focused model proof of locked source/displacement refusal, stable version and legal ordinary permutation (including hidden locked position); actual mounted TODO trusted header drag of DONE is inert, dragging another column to its leading side never displaces DONE in preview or commit, legal rearrangement of the remaining columns continues to work, and checkbox interaction/real cell identities remain intact. Verify the configuration move guard at the existing owner and actual relevant mounted behavior. Correct source and inspect actual rendered result; no broad regression campaign or duplicate consumer build.
