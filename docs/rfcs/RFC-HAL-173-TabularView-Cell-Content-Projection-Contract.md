# RFC-HAL-173: TabularView — Cell Content Projection Contract

**Status:** Draft  
**Layer:** Content Projection / Virtualization-Safe Embedding  
**Audience:** Engine, Widget, Virtualization  
**Depends on:**  
RFC-HAL-024, RFC-HAL-037, RFC-HAL-086, RFC-HAL-131A/B/C, RFC-HAL-141, RFC-HAL-158  
**Parent:** RFC-HAL-164  
**Consumes:** RFC-HAL-167, RFC-HAL-168

---

## 1. Purpose

This RFC defines **what may be projected inside a TabularView cell** and the strict limits under which such content may
exist.

It exists to prevent:

- structural contamination by widgets
- layout feedback loops
- virtualization-unsafe editors
- hidden geometry authority leaks

Cells are **slots**, not containers.

---

## 2. Cell Content Definition

A **Cell Content Projection** is any renderable or interactive entity hosted inside a cell rect.

Examples:

- text renderer
- checkbox
- dropdown
- date picker
- inline editor
- composite widget

TabularView treats all of them as opaque.

---

## 3. Geometry Contract

Each cell is assigned a **fixed rect**:

```

(row_id, column_id) → Rect

```

**INVARIANT-1:**  
Cell content must render strictly within its assigned rect.

**INVARIANT-2:**  
Cell content must not read or modify:

- column geometry
- row geometry
- viewport geometry

---

## 4. Lifecycle and Virtualization

Cell content lifecycle is tied to **row realization**.

**INVARIANT-3:**  
Cell content may be destroyed and recreated at any time due to virtualization.

**INVARIANT-4:**  
Cell content must not assume persistence across frames.

Stateful editors must externalize state.

---

## 5. Interaction Constraints

Cell content may:

- receive pointer events
- receive keyboard events when focused
- emit intent directives

Cell content must not:

- capture pointer globally
- mutate scroll state
- trigger layout invalidation
- assume modal authority

---

## 6. Focus and Ownership

Focus ownership is external.

**INVARIANT-5:**  
Cell content must not claim global focus ownership.

Focus is projected into the cell by TabularView.

---

## 7. Rendering Isolation

Cell content rendering:

- occurs in body rendering pass
- respects clipping
- respects scroll transforms

Forbidden:

- absolute positioning outside the cell
- z-order escalation
- cross-cell drawing

---

## 8. Forbidden Behaviors

Explicitly illegal:

- resizing columns from cell content
- modifying row height
- caching geometry across frames
- registering global shortcuts
- storing state keyed by row index

---

## 9. Scope Boundaries

This RFC does **not** define:

- inline editing lifecycle
- focus navigation
- selection semantics
- widget APIs

Those are layered separately.

---

## 10. Relationship to Deprecated RFCs

This RFC replaces implicit cell-widget assumptions from:

- RFC-HAL-118*
- RFC-HAL-135*

No semantics are inherited.

---

## 11. Next RFC

RFC-HAL-174 will define:

**Inline Editing Lifecycle and Intent Model**
