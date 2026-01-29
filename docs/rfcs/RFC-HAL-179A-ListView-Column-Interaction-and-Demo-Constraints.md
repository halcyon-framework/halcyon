# RFC-HAL-179A: Column Interaction, Resizing, Sorting, and Demo Constraints

**Status:** Draft (Amendment)
**Layer:** Core Widget / Interaction Component
**Scope:** Column interaction semantics and demo constraints
**Amends:** RFC-HAL-179 (Canonical ListView Component)
**Non-Goals:** TreeView, editing lifecycle, column grouping, permission/provider

---

## 1. Motivation

RFC-HAL-179 deliberately established identity and boundaries but left two risks unresolved:

1. Column interactions (resize, sort) could be incorrectly delegated downward (substrate leakage).
2. Demo implementations could drift into partial, misleading, or non-representative behavior.

This amendment locks column interaction semantics and demo constraints to prevent repeat failure.

---

## 2. Column Interaction Authority (Hard Law)

### 2.1 Authority Ownership

ListView is the sole authority for column interaction semantics.

This includes:

* column resize intent
* column sort intent
* column reorder intent (future)
* column visibility intent (future)

No substrate, helper, or internal domain may:

* decide interaction meaning
* mutate column definitions
* apply sorting
* apply resizing

Substrates may only:

* report geometry
* provide hit regions
* forward raw interaction signals

---

## 3. Column Resizing Semantics

### 3.1 Resize Model

* Column resizing is header-originated only
* Resize interaction emits:
    * `ColumnResizeIntent { column_id, delta_px }`
* Resize intent does not mutate column widths directly

### 3.2 Width Resolution

* Column width is a ListView-owned resolved value
* ListView may:
    * clamp
    * quantize
    * persist externally
* Substrate never stores authoritative width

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

1. User interacts with column header
2. ListView emits sort intent
3. External provider reorders rows
4. ListView receives new ordered RowId set
5. Identity stability is preserved

Any shortcut around this flow is forbidden.

---

## 5. Horizontal Scrolling Contract

### 5.1 Unified Horizontal Axis

* Header and body must share a single horizontal scroll state
* Horizontal scroll is owned by ListView
* Substrates must accept externally provided horizontal offset

### 5.2 Forbidden Patterns

* Independent header/body horizontal scroll
* Geometry inference inside header widgets
* Substrate-owned scroll state

---

## 6. Demo Objective (Binding Constraint)

This amendment defines a mandatory demo objective for RFC-HAL-179 compliance.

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
* Allowing substrate to apply sorting
* Allowing substrate to store column width
* Header implemented as a separate widget tree
* Header scrolling vertically with rows

---

## 8. Relationship to Future RFCs

This amendment intentionally leaves space for:

* TreeView projection RFC
* Editing lifecycle RFC
* Column grouping RFC
* Permission/provider RFC

No future RFC may contradict the authority rules defined here.

---

## 9. Amendment Summary (Non-Negotiable)

* Columns are projections, not containers
* All column interaction meaning lives in ListView
* Substrate is geometry + signal only
* Sorting and resizing are intent-only
* Demo scope is now locked and enforceable
