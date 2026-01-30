# RFC-HAL-164: TabularSubstrate — Root Abstraction and Invariants

**Status:** Implemented / Closed
**Layer:** Widget / Structural Composition  
**Audience:** Engine, Widget, Layout, Virtualization  
**Depends on:**  
RFC-HAL-008, RFC-HAL-024, RFC-HAL-037, RFC-HAL-079, RFC-HAL-086, RFC-HAL-131A/B/C, RFC-HAL-141, RFC-HAL-145,
RFC-HAL-146, RFC-HAL-158, RFC-HAL-159  
**Supersedes:** RFC-HAL-117, RFC-HAL-118*, RFC-HAL-114 (as substrate)

---

## 1. Purpose

This RFC introduces **TabularSubstrate** as a **root structural abstraction** for all column-based views.

TabularSubstrate is **not** a List with columns.  
It is a **first-class columnar structure** with explicit geometry domains.

ListView, TableView, and TreeView are **projections over TabularSubstrate**, not extensions of List.

---

## 2. Core Failure Being Corrected

The deprecated RFC-HAL-117/118 series attempted to:

* treat List as a substrate
* layer columns, headers, and interactions on top
* retrofit geometry after layout

This violated:

* Rect Mutation Authority
* Temporal Geometry Ownership
* Single-Layout-Per-Frame
* Stable Widget Identity
* Explicit domain separation

TabularSubstrate fixes this by making **columns structural**, not decorative.

---

## 3. Root Structural Model

TabularSubstrate is composed of **three immutable geometry domains**:

1. **Header Domain**
2. **Body Domain**
3. **(Optional) Footer Domain**

These domains:

* are siblings, not overlays
* participate in layout independently
* share column geometry via a single authority

There is **exactly one column model** per TabularSubstrate instance.

---

## 4. TabularSubstrate Is Not a Widget Tree

TabularSubstrate is a **structural coordinator**, not a content container.

It does **not**:

* own arbitrary child widgets
* perform rendering
* implement interaction semantics directly

It **does**:

* define column geometry
* resolve horizontal extents
* coordinate vertical projection
* expose stable identity hooks for projections

---

## 5. Column Geometry Authority (Binding Law)

**INVARIANT-1:**  
Column geometry is resolved **once per frame** by TabularSubstrate.

**INVARIANT-2:**  
Header, Body, Footer **must not compute column widths independently**.

**INVARIANT-3:**  
No projection may mutate column geometry during paint or input handling.

Violations are fatal.

---

## 6. Projection Model

TabularSubstrate exposes **projection slots**, not children:

* Header Projection
* Row Projection
* Cell Projection

Projections:

* receive resolved column geometry
* may not alter it
* may cache only frame-local derived data

Tree indentation, row expansion, inline editors, etc. live **entirely inside projections**.

---

## 7. Virtualization Boundary

TabularSubstrate defines **horizontal structure** only.

Vertical concerns are delegated:

* row realization
* variable height
* scroll windowing

Virtualization is layered **on top**, not baked in.

TabularSubstrate must remain functional with:

* zero virtualization
* full virtualization
* mixed strategies

---

## 8. Interaction Neutrality

TabularSubstrate itself:

* does not handle pointer events
* does not own focus
* does not route actions

It exposes **geometry and hit regions** for projections to bind against.

All interaction contracts are defined in later RFCs.

---

## 9. Explicit Non-Goals

TabularSubstrate does **not**:

* implement selection
* implement sorting
* implement resizing
* assume scrolling
* assume tree semantics
* assume window or surface identity

Those belong to downstream RFCs.

---

## 10. Survivors This RFC Relies On

This RFC explicitly relies on the continued validity of:

* RFC-HAL-008 — Layout Engine
* RFC-HAL-024 — Coordinate Model
* RFC-HAL-037 — Widget Identity Lifecycle
* RFC-HAL-079 — Unified Event Flow v3
* RFC-HAL-086 — Scroll and Viewport System
* RFC-HAL-131A/B/C — Virtualization Substrate
* RFC-HAL-141 — Rect Mutation Authority
* RFC-HAL-145 — Layout Transitions and Reflow Authority
* RFC-HAL-146 — Temporal Ownership of Geometry
* RFC-HAL-158 — Layout Authority and Invalidation Law
* RFC-HAL-159 — Text Ownership and Layout Authority

None of these are extended or modified here.

---

## 11. What Comes Next

This RFC defines **only the root abstraction**.

Follow-up RFCs will define:

* column model
* header domain
* body/row projection
* resize interaction
* sorting affordances
* tree projection

No implementation work is permitted until **RFC-HAL-165** is written and accepted.

---

## 12. Closure

**This RFC is fully implemented and closed.** Implementation: `src/widgets/tabular_view/mod.rs` (TabularSubstrate struct, domain coordination), with Header, Body, and Column domains as sibling modules. All invariants enforced by structural separation and geometry authority wiring. No further work permitted under this RFC.
