# RFC-HAL-172: Tree Projection over TabularView

**Status:** Draft  
**Layer:** Structural Projection / Indentation Semantics  
**Audience:** Engine, Layout, Virtualization  
**Depends on:**  
RFC-HAL-008, RFC-HAL-024, RFC-HAL-037, RFC-HAL-131A/B/C, RFC-HAL-141, RFC-HAL-145, RFC-HAL-146, RFC-HAL-158  
**Parent:** RFC-HAL-164  
**Consumes:** RFC-HAL-165, RFC-HAL-167, RFC-HAL-168

---

## 1. Purpose

This RFC defines how **tree semantics are projected over TabularView** without modifying its core abstractions.

It exists to ensure:

- TreeView is a projection, not a substrate
- columns remain authoritative
- indentation does not affect geometry resolution
- expansion state does not leak into layout authority

TabularView remains unchanged.

---

## 2. Projection Principle

**INVARIANT-1:**  
Tree behavior is a **row-level projection** layered on top of TabularView.

**INVARIANT-2:**  
No tree logic may mutate:

- column model
- column geometry
- header behavior
- horizontal resolution rules

---

## 3. Tree Row Model

Each row may optionally carry tree metadata:

- `node_id` (stable)
- `parent_id` (optional)
- `depth` (non-negative integer)
- `expanded` (boolean)

Tree metadata is **external state**, not owned by TabularView.

---

## 4. Indentation Semantics

Indentation is applied as a **cell-local horizontal offset** within a designated column (typically the first).

Rules:

- indentation is purely visual
- indentation does not affect column width
- indentation must not alter hit-testing bounds outside the cell

**INVARIANT-3:**  
Indentation must not modify column geometry or offsets.

---

## 5. Expansion and Collapse

Expansion state affects **row realization only**.

**INVARIANT-4:**  
Expanded/collapsed state may change which rows are realized, but not how geometry is resolved.

Virtualization integrates via existing row realization rules.

---

## 6. Hit-Testing and Interaction

Tree affordances (expand/collapse toggles):

- are cell-local
- emit intent directives only
- must not mutate realization directly

Body Domain routes interaction as usual.

---

## 7. Rendering Rules

Tree visuals may include:

- disclosure triangles
- guide lines
- branch connectors

All are non-authoritative and derived from row metadata.

---

## 8. Forbidden Behaviors

Explicitly illegal:

- treating tree nodes as columns
- resolving indentation during layout
- header-level tree logic
- column width adjustment based on depth
- storing tree state in TabularView

---

## 9. Scope Boundaries

This RFC does **not** define:

- drag-and-drop reparenting
- animated expand/collapse
- keyboard tree navigation
- selection semantics

Those are layered separately.

---

## 10. Relationship to Deprecated RFCs

This RFC replaces tree-over-list intent from:

- RFC-HAL-116
- RFC-HAL-118
- RFC-HAL-119–121 (structural aspects only)

No substrate assumptions are inherited.

---

## 11. Completion

This RFC completes the **TabularView base series (164–172)**.

Further extensions must not modify RFC-HAL-164 invariants.
