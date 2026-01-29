# RFC-HAL-179: ListView — Semantic Profile over TabularSubstrate

**Status:** Active / Canonical
**Layer:** Semantic Specialization
**Scope:** ListView meaning only
**Depends on:**

* RFC-HAL-164 (TabularSubstrate Root Abstraction)
* RFC-HAL-167 (Body & Row Projection)
* RFC-HAL-172 (Tree Projection over TabularSubstrate)
* RFC-HAL-175 (Cell Focus and Navigation Semantics)
* RFC-HAL-176 (Explicit Keyboard Authority Modes)
* RFC-HAL-178 (Selection Semantics)
* **RFC-PM-001 (Virtualization Identity Law) — BINDING**

**Does NOT depend on:**

* Legacy List / ListView RFCs (118*) — OBSOLETE
* Column layout RFCs
* Header / resize / sort RFCs

**Obsoletes:**

* RFC-HAL-114 (List and ListItem Selection Model)
* RFC-HAL-117 (Columnar Views Headers and Resize Contract)
* RFC-HAL-118 series (A through Q) — entire series

---

## 0. Canonical Positioning

### ListView Is Not List v1

`list.rs` (List v1) is **architecturally obsolete**. It exists solely for backward compatibility.

ListView is a **new semantic view**, not a continuation of List v1. No List v1 concept, API, or behavior applies to ListView.

### ListView Is Not List2

`list2.rs` (List2) is a **mechanical substrate validator**. It exists to prove that TabularSubstrate works correctly.

List2 is not a semantic view. It has no long-term design role beyond validation.

ListView and List2 are unrelated:

| Concern | List2 | ListView |
|---------|-------|----------|
| Purpose | Substrate validation | Semantic expression |
| Owns state | No | No |
| Owns behavior | No | No |
| Design role | Temporary / mechanical | Canonical (but replaceable) |
| Replaceable | Yes (disposable) | Yes (semantic layer only) |

### ListView Role

ListView is the **canonical semantic interpretation** of TabularSubstrate for list-style UX.

It introduces no mechanics. It expresses meaning.

---

## 1. Purpose

This RFC defines **ListView** as a **semantic profile over TabularSubstrate**.

ListView introduces **no new mechanics**.
It constrains and interprets existing TabularSubstrate behavior to express *list semantics*.

---

## 2. Definition

**ListView is not a widget substrate.**
**ListView is not a layout system.**
**ListView is not a data model.**

**ListView = TabularSubstrate + list-oriented meaning.**

---

## 3. Semantic Constraints

When operating in ListView mode, TabularSubstrate is constrained as follows.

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

* Row identity is **RowId**, as defined by TabularSubstrate.
* ListView MUST NOT introduce:

    * alternate row identifiers,
    * wrapper identity layers,
    * positional identity.

**RFC-PM-001 BINDING:** Selection and focus must use RowId exclusively. Index-based identity is forbidden.

---

## 4. Interaction Meaning

ListView does not invent interaction mechanics.
It **maps user intent onto existing TabularSubstrate intents**.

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

TreeView wraps TabularSubstrate directly. It does not reference or layer on ListView.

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
* own keyboard interpretation
* own realization logic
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
| Geometry           | TabularSubstrate           |
| Virtualization     | TabularSubstrate           |
| Selection          | RFC-HAL-178           |
| Focus / Navigation | RFC-HAL-175 / 176     |
| Editing            | RFC-HAL-174           |
| Tree Structure     | RFC-HAL-172           |
| Identity Law       | RFC-PM-001            |
| Visual Styling     | ListView (paint-only) |

ListView owns **no authority outside semantics and visuals**.

---

## 9. Escalation Rule (STOP Condition)

**If ListView needs power not expressible here:**

```
STOP.
Do not extend ListView.
Write a TabularSubstrate RFC instead.
```

ListView is a semantic layer. It does not acquire mechanical capability.

Any feature request that requires ListView to own state, behavior, or lifecycle is a substrate concern.

---

## 10. Invariants (Binding)

**INV-LV-179-SEM-1**
ListView introduces no new mechanics.

**INV-LV-179-SEM-2**
All interaction meaning is row-oriented.

**INV-LV-179-SEM-3**
ListView owns no persistent state.

**INV-LV-179-SEM-4**
ListView never mutates TabularSubstrate behavior.

**INV-LV-179-SEM-5**
Any required behavior not expressible here requires a new RFC.

**INV-LV-179-SEM-6**
RFC-PM-001 identity law is binding. Violations are bugs.

---

## 11. Acceptance Criteria

This RFC is satisfied if:

* Removing ListView leaves TabularSubstrate behavior unchanged.
* Selection, focus, navigation, and editing behave identically.
* ListView code can be deleted without breaking invariants.
* No legacy ListView concepts are required to explain behavior.
* TreeView and Grid can wrap TabularSubstrate without referencing ListView.

---

## 12. Final Law

> **TabularSubstrate is the machine.
> ListView is the meaning.**

Nothing else.
