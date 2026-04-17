# SPEC-HAL-179A: Column Interaction, Resizing, Sorting, and Demo Constraints

**Status:** Draft (Amendment)
**Layer:** Core Widget / Interaction Component
**Scope:** Column interaction intent mapping and demo constraints
**Amends:** SPEC-HAL-179 (Canonical ListView Component)
**Parent:** SPEC-HAL-164 (TabularSubstrate — semantic engine authority)
**Non-Goals:** TreeView, editing lifecycle, column grouping, permission/provider

---

## 1. Motivation

SPEC-HAL-179 deliberately established identity and boundaries but left two risks unresolved:

1. Column interactions (resize, sort) could bypass intent mapping and mutate state directly.
2. Demo implementations could drift into partial, misleading, or non-representative behavior.

This amendment locks column interaction intent mapping and demo constraints to prevent repeat failure.

---

## 2. Column Interaction Intent Mapping

### 2.1 Intent Mapping Responsibility

ListView is responsible for mapping raw gestures and input events to column interaction intents.

ListView maps input to:

* column resize intent
* column sort intent
* column reorder intent (future)
* column visibility intent (future)

This is policy and gesture decoding, not semantic authority.

TabularSubstrate (SPEC-HAL-164–178) owns:

* Column Model and resolved horizontal geometry (SPEC-HAL-165, SPEC-HAL-168)
* Sort projection and effective row order (SPEC-HAL-171)
* Intent execution and deferral (SPEC-HAL-177)

ListView emits intents; TabularSubstrate owns semantic meaning, validation, and execution.

---

## 3. Column Resizing Semantics

### 3.1 Resize Model

* Column resizing is header-originated only
* Resize lifecycle is Begin/Update/Commit/Cancel per SPEC-HAL-169
* Resize interaction must acquire capture and suppress scroll per SPEC-HAL-169
* Resize interaction emits:
    * `ColumnResizeIntent { column_id, delta_px }`
* Resize intent does not mutate column widths directly

### 3.2 Width Resolution

* ListView owns preferred width inputs and persistence
* TabularSubstrate owns resolved column geometry (x_offset, width) via SPEC-HAL-165/168
* Geometry table is authoritative for hit-testing and rendering
* ListView may apply clamp/quantize only when committing a structural width preference update, not during pointer move dispatch, and never by reading/writing live geometry inside the interaction loop

### 3.3 Fixed Guarantees

Column resizing must not:

* reassign row identity
* invalidate selection
* reorder rows
* cause vertical layout shift

---

## 4. Column Sorting Semantics

### 4.1 Sorting Is Intent-Only

* Header interaction may emit:
    * `ColumnSortIntent { column_id, direction }`
* ListView never sorts data
* ListView never mutates row order directly

### 4.2 Sorting Flow (Canonical)

Two lawful fulfillment modes exist:

**Mode 1: Provider-Driven Reorder**

1. User interacts with column header
2. ListView emits sort intent
3. External provider reorders rows
4. ListView receives new ordered RowId set
5. Identity stability is preserved

**Mode 2: Comparator-Driven Reorder**

1. User interacts with column header
2. ListView emits sort intent
3. TabularSubstrate applies comparator to stable row set
4. Comparator application is gated by deferred comparator rules during edit (SPEC-HAL-174A)
5. Intent deferral rules apply (SPEC-HAL-177)
6. Identity stability is preserved

Mixing modes within a single ListView instance is forbidden.

---

## 5. Horizontal Scrolling Contract

### 5.1 Unified Horizontal Axis

* Header and body must share a single horizontal scroll state
* Horizontal scroll state may be owned at ListView composition boundary
* TabularSubstrate MUST be the single consumer/propagator of the offset across Header/Body domains, as a post-resolution transform (SPEC-HAL-168)

### 5.2 Forbidden Patterns

* Independent header/body horizontal scroll
* Geometry inference inside header widgets
* ListView distributing scroll offset directly to domains (must go through TabularSubstrate)

---

## 6. Demo Objective (Binding Constraint)

This amendment defines a mandatory demo objective for SPEC-HAL-179 compliance.

### 6.1 Demo Must Demonstrate

The demo must include:

* One ListView instance
* Mandatory header
* >= 3 columns
* Fixed row height
* >= 100 rows (virtualized)
* Vertical scrolling
* Horizontal scrolling
* Column resizing via header
* Column sorting intent emission
* Row selection by RowId
* External data source (mock acceptable)

### 6.2 Demo Must NOT Include

* Data mutation inside ListView
* Permission logic
* Conditional widget creation
* Cell-level identity
* Editing lifecycle
* Tree behavior
* Grid semantics

If any of the above appear, the demo is invalid.

---

## 7. Explicit Anti-Regression Rules

The following are explicitly forbidden and constitute regression:

* Treating columns as independent lists
* Treating cells as identity carriers
* ListView applying sorting directly (must emit intent to TabularSubstrate)
* ListView mutating column geometry directly (must provide configuration inputs to TabularSubstrate)
* ListView maintaining parallel column geometry or selection state
* Header implemented as a separate widget tree with independent geometry authority
* Header scrolling vertically with rows

---

## 8. Relationship to Other SPECs

This amendment is subordinate to SPEC-HAL-164 (TabularSubstrate semantic engine authority).

This amendment intentionally leaves space for:

* TreeView projection SPEC
* Editing lifecycle SPEC
* Column grouping SPEC
* Permission/provider SPEC

Intent mapping rules defined here must not contradict TabularSubstrate semantic authority (SPEC-HAL-164–178).

---

## 9. Amendment Summary (Non-Negotiable)

* Columns are projections, not containers
* ListView maps gestures to intents; TabularSubstrate owns semantic authority
* Sorting and resizing are intent-only from ListView's perspective
* TabularSubstrate owns geometry resolution, sort projection, and intent execution
* Demo scope is now locked and enforceable
