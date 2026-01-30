# RFC-HAL-179: Canonical Row-Centric ListView

**Status:** Draft (Foundational)
**Layer:** Core Widget / Interaction Component
**Scope:** ListView identity, responsibility, and boundaries
**Supersedes:** None (first lawful definition of ListView in Halcyon)
**Related:** RFC-HAL-178 (TabularView Selection Semantics — structural reference only)
**Non-Goals:** Mechanics, APIs, rendering contracts, TreeView, Grid, editing lifecycle

---

## 1. Purpose

This RFC defines ListView as a complete, canonical interaction component in Halcyon.

ListView is not:

* a thin wrapper,
* a partial view,
* a demo scaffold,
* a compatibility layer,
* or a substrate validation tool.

ListView is a first-class component intended to serve as the foundation for:

* tabular lists,
* multi-column lists,
* tree views,
* property editors,
* data inspection surfaces,
* and other row-oriented interaction structures.

This RFC establishes identity, responsibility, and boundaries only.
Mechanics, APIs, and rendering contracts are defined in subsequent RFCs or amendments.

---

## 2. Component Identity

### 2.1 What ListView Is

ListView is a row-centric interaction surface that presents an ordered set of rows, each row being projected into one or more columns.

ListView:

* owns row identity
* owns the row ordering contract (provider-driven and/or comparator-driven), but does not mutate row order directly during interaction dispatch
* owns selection policy/exposure at component boundary (selection semantics contract is defined by TabularSubstrate per RFC-HAL-178)
* owns column interaction policy and column configuration inputs (TabularSubstrate owns the Column Model and resolved horizontal geometry per RFC-HAL-165/168)
* owns header semantics
* owns column resize and sort intent emission
* coordinates horizontal and vertical scrolling

ListView is the unit of composition, not its internal parts.

---

### 2.2 What ListView Is Not

ListView does not:

* own business data
* own permission logic
* evaluate access policy
* own storage, caching, or persistence
* infer or derive domain meaning
* mutate external state directly

ListView does not delegate its core identity to a substrate.

---

## 3. Mandatory Structural Characteristics

### 3.1 Row-Centric Model (Non-Negotiable)

* Rows are the primary unit of identity.
* Every interaction targets a RowId, never an index.
* Columns are projections over rows, not independent lists.
* Cells do not own identity.

There is no cell-centric ListView variant.

---

### 3.2 Column Projection Model

* Columns define how a row is projected, not what a row is.
* Column count is independent of row count.
* Columns may be reordered, resized, hidden, or sorted without changing row identity.
* Column interaction emits intent, never performs mutation.

---

### 3.3 Header and Footer Semantics

* Header is mandatory.
* Footer is optional.
* Header is part of ListView's canonical structure.
* Header does not scroll vertically with the body.
* Header participates in horizontal scrolling alignment.

Header behavior (sorting, resizing, affordances) is ListView behavior, not substrate behavior.

---

## 4. Ownership Boundaries

### 4.1 ListView Owns

* Structural composition (header + body [+ footer])
* Row identity
* Row ordering contract (provider-driven and/or comparator-driven)
* Column interaction policy and column configuration inputs
* Selection policy/exposure at component boundary
* Scroll coordination (horizontal + vertical)
* Emission of intent (selection, activation, sort, resize)

---

### 4.2 ListView Does Not Own

* Data fetching
* Data mutation
* Permission evaluation
* Access policy
* Validation logic
* Business rules

Those are provided externally via a presentation / provider layer.

---

### 4.3 Authority Delegation Boundary

ListView MUST NOT duplicate or shadow TabularSubstrate structural state.

ListView MUST NOT maintain a second authoritative column geometry or selection store.

TabularSubstrate owns:

* Column Model (RFC-HAL-165)
* Resolved horizontal geometry (RFC-HAL-168)
* Selection semantics contract (RFC-HAL-178)

ListView owns policy and composition above the substrate.

---

## 5. Permission and Access Model (Foundational Constraint)

* ListView never evaluates permissions.
* Rows that are not accessible do not exist from ListView's perspective.
* Rows that are visible but restricted are marked as such by the model.
* Capability gating is preferred over structural removal when layout stability matters.
* Permission affects forking of the presentation model, not live mutation.

This is a hard boundary.

---

## 6. Stability Guarantees

ListView guarantees:

* stable layout under permission changes
* stable identity under sorting, resizing, and virtualization
* no hide-and-seek UI behavior
* no late structural mutation

---

## 7. Non-Goals (Explicit)

This RFC does not define:

* TreeView behavior
* Grid / spreadsheet semantics
* Editing lifecycle
* Column grouping
* Performance optimizations
* Substrate APIs

Those are explicitly deferred.

---

## 8. Minimal Demo Objective (Constraint Anchor)

A minimal lawful demo for this RFC MUST demonstrate:

* A ListView with:
    * mandatory header
    * multiple columns
    * fixed row height
    * stable row identity
* Row selection via RowId
* Column resizing via header interaction
* Column sorting intent emission
* Horizontal + vertical scrolling
* No permission logic in UI
* No data mutation in ListView

Anything outside this scope is forbidden in the demo.
