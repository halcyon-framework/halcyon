# RFC-HAL-180: ListView — Interaction Semantics

**Status:** Active / Canonical
**Layer:** Interaction Semantics
**Scope:** Meaning of user interaction in ListView
**Depends on:**

* RFC-HAL-164 (TabularSubstrate Root Abstraction)
* RFC-HAL-175 (Cell Focus and Navigation Semantics)
* RFC-HAL-176 (Explicit Keyboard Authority Modes)
* RFC-HAL-178 (Selection Semantics)
* RFC-HAL-179 (ListView Semantic Profile)
* **RFC-PM-001 (Virtualization Identity Law) — BINDING**

**Does NOT depend on:**

* Legacy List / ListView RFCs (118*) — OBSOLETE
* Geometry, layout, or virtualization RFCs
* Header / column interaction RFCs

---

## 1. Purpose

This RFC defines **how user input is interpreted in ListView context**.

It introduces **no new mechanics**.
It constrains the *meaning* of pointer and keyboard interaction using existing intent systems.

---

## 2. Core Principle

**ListView interprets input; it does not execute behavior.**

All outcomes are expressed exclusively via existing intent pathways defined elsewhere.

---

## 3. Pointer Interaction Semantics

### 3.1 Primary Click

* Primary pointer click on a row emits **row-targeted selection intent**.
* Selection behavior is exactly as defined in RFC-HAL-178.

ListView MUST NOT:

* alter modifier semantics,
* suppress selection intents,
* introduce custom click handling.

---

### 3.2 Modifier Keys

* Modifier keys (Shift, Ctrl, Cmd) are passed through unchanged.
* Interpretation is delegated entirely to RFC-HAL-178.

ListView MUST NOT reinterpret modifiers.

---

### 3.3 Double Click / Activation

* Double click on a row emits **RowActivateIntent**.
* Activation intent is **purely declarative**.

ListView MUST NOT:

* perform activation,
* assume side effects,
* mutate state.

---

### 3.4 Pointer Hover

* Hover MAY be used for visual affordance only.
* Hover MUST NOT:

    * change selection,
    * change focus,
    * emit intents.

Hover is paint-only.

---

## 4. Keyboard Interaction Semantics

### 4.1 Navigation Keys

* Arrow keys, PageUp/Down, Home/End follow RFC-HAL-175.
* Navigation authority is governed by RFC-HAL-176.

ListView MUST NOT override navigation logic.

---

### 4.2 Selection via Keyboard

* Keyboard-driven selection uses RFC-HAL-178 exclusively.
* ListView does not special-case keyboard selection.

---

### 4.3 Activation Keys

* Enter / Return emits **RowActivateIntent** for the focused row.
* Space MAY be treated as selection toggle if RFC-HAL-178 permits.

ListView does not define new key bindings.

---

## 5. Focus Semantics

* Focus ownership is unchanged from TabularSubstrate.
* ListView does not introduce:

    * row-level focus models,
    * focus grouping,
    * focus trapping.

Focus remains cell-based internally; semantics are row-oriented externally.

---

## 6. Interaction Exclusions (Binding)

ListView MUST NOT:

* introduce drag-and-drop semantics
* introduce range selection logic
* introduce custom gesture recognition
* introduce long-press behavior
* capture pointer outside existing mechanisms
* consume events that TabularSubstrate would handle
* interpret keyboard meaning (delegate to RFC-HAL-176)

---

## 7. Authority Table

| Concern              | Authority Owner      |
|----------------------|----------------------|
| Selection            | RFC-HAL-178          |
| Navigation           | RFC-HAL-175 / 176    |
| Focus                | TabularSubstrate          |
| Identity Law         | RFC-PM-001           |
| Activation Intent    | ListView (emit only) |
| Execution of Actions | External / Host      |

---

## 8. Escalation Rule (STOP Condition)

**If ListView needs interaction power not expressible here:**

```
STOP.
Do not extend ListView interaction handling.
Write a TabularSubstrate RFC instead.
```

ListView interprets intent semantics, not raw input. It never owns interaction machinery.

---

## 9. Invariants (Binding)

**INV-LV-180-INT-1**
ListView emits intents only; it never executes behavior.

**INV-LV-180-INT-2**
All pointer and keyboard semantics reuse existing RFC-defined logic.

**INV-LV-180-INT-3**
No interaction meaning is cell-specific.

**INV-LV-180-INT-4**
Removing ListView does not alter interaction behavior.

**INV-LV-180-INT-5**
RFC-PM-001 identity law applies to all interaction. Index-based targeting is forbidden.

---

## 10. Acceptance Criteria

This RFC is satisfied if:

* Pointer and keyboard behavior match TabularSubstrate semantics.
* Activation produces intents without side effects.
* No new interaction code paths exist outside intent emission.
* Legacy ListView interaction logic is unnecessary.

---

## 11. Final Law

> **ListView interprets intent.
> It never performs action.**

Closed.
