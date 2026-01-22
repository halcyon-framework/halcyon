# RFC-HAL-175: TabularView — Cell Focus and Navigation Semantics

**Status:** Draft  
**Layer:** Focus Projection / Navigation Semantics  
**Audience:** Engine, Interaction, Accessibility  
**Depends on:**  
RFC-HAL-009, RFC-HAL-037, RFC-HAL-038, RFC-HAL-079, RFC-HAL-140, RFC-HAL-158  
**Parent:** RFC-HAL-164  
**Consumes:** RFC-HAL-167, RFC-HAL-173, RFC-HAL-174

---

## 1. Purpose

This RFC defines **focus projection and navigation semantics within TabularView**.

It exists to prevent:

- focus ownership leaks
- cell widgets hijacking global focus
- navigation coupled to widget trees
- virtualization-unsafe focus memory

Focus is **projected**, not owned.

---

## 2. Focus Projection Principle

**INVARIANT-1:**  
TabularView does not own global focus.

**INVARIANT-2:**  
TabularView projects focus **into exactly one cell at a time**.

**INVARIANT-3:**  
Cell focus is represented externally as:

```

FocusedCell := (row_id, column_id) | None

```

TabularView never infers focus.

---

## 3. Focus Eligibility

A cell may receive focus only if:

- its row is realized
- its column is visible
- it exposes a focusable content projection

Non-focusable cells are skipped.

---

## 4. Navigation Model

Navigation is expressed via **intent directives** only.

Supported directions:

- Left / Right (column-wise)
- Up / Down (row-wise)
- Home / End (row-local)
- PageUp / PageDown (viewport-relative)

Emitted intents reference **target cell coordinates**, not widgets.

---

## 5. Navigation Resolution

Navigation resolution is upstream.

Upstream logic decides:

- wrapping behavior
- column skipping rules
- tree-aware movement (if RFC-HAL-172 applies)
- interaction with selection policies

TabularView consumes the resolved target and re-projects focus.

---

## 6. Focus and Inline Editing

If the focused cell is in `Editing` state:

- navigation intents may be suppressed or rerouted
- edit commit/cancel may precede focus movement

**INVARIANT-4:**  
Navigation must not implicitly commit edits.

Commit/cancel is explicit via RFC-HAL-174 intents.

---

## 7. Virtualization Interaction

**INVARIANT-5:**  
If the focused cell’s row is virtualized out, focus is cleared.

Optional upstream behavior:

- remember last focused cell
- restore focus when row re-enters realization

TabularView does not retain focus memory.

---

## 8. Pointer vs Keyboard Focus

Pointer interaction may request focus projection via intent.

**INVARIANT-6:**  
Pointer focus requests must not override modal capture or higher-priority focus domains.

Keyboard focus remains authoritative when active.

---

## 9. Accessibility Projection

TabularView exposes:

- logical focus position
- navigation order
- role information per cell

No accessibility state is stored locally.

---

## 10. Forbidden Behaviors

Explicitly illegal:

- storing focus state inside cell widgets
- index-based focus tracking
- focus-driven layout invalidation
- preventing virtualization to preserve focus
- global shortcut registration by cell content

---

## 11. Scope Boundaries

This RFC does **not** define:

- selection semantics
- clipboard behavior
- text navigation inside editors
- global focus traversal

Those are layered elsewhere.

---

## 12. Relationship to Deprecated RFCs

This RFC replaces focus/navigation assumptions from:

- RFC-HAL-114
- RFC-HAL-135B
- RFC-HAL-126 (Tabular aspects only)

No semantics are inherited.

---

## 13. Completion

RFC-HAL-175 completes the **TabularView extension set (173–175)**.

No further TabularView RFCs may weaken RFC-HAL-164 invariants.
