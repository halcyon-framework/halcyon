# RFC-HAL-179: ListView — Semantic Profile over TabularView

**Status:** Draft
**Layer:** Semantic Specialization
**Scope:** ListView meaning only
**Depends on:**

* RFC-HAL-164 (TabularView Root Abstraction)
* RFC-HAL-167 (Body & Row Projection)
* RFC-HAL-172 (Tree Projection over TabularView)
* RFC-HAL-175 (Cell Focus and Navigation Semantics)
* RFC-HAL-176 (Explicit Keyboard Authority Modes)
* RFC-HAL-178 (Selection Semantics)

**Does NOT depend on:**

* Legacy List / ListView RFCs (118*)
* Column layout RFCs
* Header / resize / sort RFCs

---

## 1. Purpose

This RFC defines **ListView** as a **semantic profile over TabularView**.

ListView introduces **no new mechanics**.
It constrains and interprets existing TabularView behavior to express *list semantics*.

---

## 2. Definition

**ListView is not a widget substrate.**
**ListView is not a layout system.**
**ListView is not a data model.**

**ListView = TabularView + list-oriented meaning.**

---

## 3. Semantic Constraints

When operating in ListView mode, TabularView is constrained as follows.

### 3.1 Row Semantics

* Each effective row represents a **single list item**.
* There is no column-level semantic distinction.
* All interaction meaning is **row-oriented**, never cell-oriented.

---

### 3.2 Column Semantics

* ListView operates with **exactly one semantic column**.
* Additional columns, if present, are **purely visual** and carry no interaction meaning.
* No column-level interaction is introduced by ListView.

ListView MUST NOT:

* define headers,
* define column resize,
* define column sorting,
* define column pinning,
* define column visibility rules.

---

### 3.3 Identity

* Row identity is **RowId**, as defined by TabularView.
* ListView MUST NOT introduce:

    * alternate row identifiers,
    * wrapper identity layers,
    * positional identity.

---

## 4. Interaction Meaning

ListView does not invent interaction mechanics.
It **maps user intent onto existing TabularView intents**.

Examples (non-exhaustive):

* Pointer interaction targets **rows**, not cells.
* Activation intent applies to the **row as a whole**.
* Selection semantics are exactly RFC-HAL-178.

ListView MUST NOT:

* own selection state,
* modify selection algorithms,
* intercept navigation authority,
* reinterpret keyboard modes.

---

## 5. Relationship to TreeView

TreeView is a **projection** (RFC-HAL-172).

ListView:

* does not change Tree semantics,
* does not introduce Tree-specific rules,
* does not expose Tree-only APIs.

If Tree projection is active, ListView semantics apply to the **effective row order** only.

---

## 6. Visual Responsibility

ListView may define **visual affordances only**, such as:

* row highlight
* row separators
* activation feedback

These affordances:

* are paint-only,
* do not affect geometry,
* do not participate in hit-testing,
* do not introduce interaction state.

---

## 7. Explicit Non-Goals (Binding)

ListView MUST NOT:

* own geometry
* own scrolling
* own virtualization
* own layout
* own focus
* own selection
* own editing lifecycle
* own column structure
* introduce headers
* introduce resize logic
* introduce sorting
* introduce grouping
* introduce drag-and-drop

Any attempt to do so is an architectural violation.

---

## 8. Authority Model

| Concern            | Owner                 |
|--------------------|-----------------------|
| Geometry           | TabularView           |
| Virtualization     | TabularView           |
| Selection          | RFC-HAL-178           |
| Focus / Navigation | RFC-HAL-175 / 176     |
| Editing            | RFC-HAL-174           |
| Tree Structure     | RFC-HAL-172           |
| Visual Styling     | ListView (paint-only) |

ListView owns **no authority outside semantics and visuals**.

---

## 9. Invariants (Binding)

**INV-LV-179-SEM-1**
ListView introduces no new mechanics.

**INV-LV-179-SEM-2**
All interaction meaning is row-oriented.

**INV-LV-179-SEM-3**
ListView owns no persistent state.

**INV-LV-179-SEM-4**
ListView never mutates TabularView behavior.

**INV-LV-179-SEM-5**
Any required behavior not expressible here requires a new RFC.

---

## 10. Acceptance Criteria

This RFC is satisfied if:

* Removing ListView leaves TabularView behavior unchanged.
* Selection, focus, navigation, and editing behave identically.
* ListView code can be deleted without breaking invariants.
* No legacy ListView concepts are required to explain behavior.

---

## 11. Final Law

> **TabularView is the machine.
> ListView is the meaning.**

Nothing else.
