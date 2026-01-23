# RFC-HAL-174: TabularView — Inline Editing Lifecycle and Intent Model

**Status:** Draft  
**Layer:** Interaction Semantics / Intent Routing (Non-Mutating)  
**Audience:** Engine, Interaction, State  
**Depends on:**  
RFC-HAL-009, RFC-HAL-037, RFC-HAL-079, RFC-HAL-140, RFC-HAL-144, RFC-HAL-158  
**Parent:** RFC-HAL-164
**Consumes:** RFC-HAL-167, RFC-HAL-173
**Addenda:** RFC-HAL-174A (Deferred Comparator Application During Edit)

---

## 1. Purpose

This RFC defines the **inline editing model** for TabularView as a strictly **intent-driven, projection-only**
mechanism.

It exists to prevent:

- editors becoming structural residents
- focus and layout authority bleed
- virtualization-unsafe editor lifetimes
- data mutation inside UI code

Editing is a **mode**, not a structure.

---

## 2. Editing Principle

**INVARIANT-1:**  
Inline editing is a **cell content substitution**, not a layout change.

**INVARIANT-2:**  
TabularView does not own edit state.

**INVARIANT-3:**  
All edit actions are expressed as **intent directives**.

---

## 3. Edit Lifecycle States

A cell may be in one of the following projection states:

- `Display`
- `Editing`

This state is **external** to TabularView and supplied during projection.

TabularView never stores or infers edit mode.

---

## 4. Edit Initiation

Edit initiation occurs via intent emission only.

Allowed triggers:

- pointer activation (e.g. double click)
- keyboard activation (e.g. Enter)
- programmatic request

Emitted intent:

```

RequestBeginEdit(row_id, column_id)

```

**INVARIANT-4:**  
Edit initiation must not mutate:

- data
- selection
- geometry
- focus ownership

---

## 5. Editor Projection

When external state authorizes editing:

- the cell projection swaps display content for an editor projection
- geometry remains unchanged
- row realization remains unchanged

**INVARIANT-5:**  
Editor widgets must comply fully with RFC-HAL-173 constraints.

---

## 6. Edit Commit and Cancel

Editors emit one of:

```

RequestCommitEdit(row_id, column_id, payload)
RequestCancelEdit(row_id, column_id)

```

TabularView does not interpret payloads.

Upstream state decides:

- validation
- data mutation
- persistence
- projection transition back to Display

---

## 7. Focus Semantics During Editing

While editing:

- focus is **projected** into the editor
- focus loss may emit `RequestCancelEdit`
- TabularView does not retain focus memory

No implicit commit on blur is permitted.

---

## 8. Virtualization Constraints

**INVARIANT-6:**  
If a row is virtualized out, any active editor is destroyed.

Upstream state must tolerate:

- edit interruption
- delayed commit
- re-projection on re-realization

Editors must externalize partial state if needed.

---

## 9. Interaction Isolation

During editing:

- resize capture may supersede editing
- scroll gestures may interrupt editing
- modal capture cancels editing

No editor may block higher-priority interaction domains.

---

## 10. Forbidden Behaviors

Explicitly illegal:

- mutating data directly from editor
- resizing columns from editor
- forcing row realization
- preventing virtualization
- storing editor state inside TabularView

---

## 11. Scope Boundaries

This RFC does **not** define:

- editor widget APIs
- validation rules
- undo/redo semantics
- multi-cell editing

Those are layered elsewhere.

---

## 12. Relationship to Deprecated RFCs

This RFC replaces inline-edit assumptions from:

- RFC-HAL-118*
- RFC-HAL-135*

No semantics are inherited.

---

## 13. Next RFC

RFC-HAL-175 will define:

**Cell Focus and Navigation Semantics**
