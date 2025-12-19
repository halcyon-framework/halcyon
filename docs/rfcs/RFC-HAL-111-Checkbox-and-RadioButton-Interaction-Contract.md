# RFC-HAL-111

**Checkbox & RadioButton Interaction Contract**

**Status:** Design — Approved
**Scope:** Discrete boolean / single-choice input widgets
**Applies to:** Checkbox, RadioButton
**Non-Goals:** Styling, theming, animation, layout containers, accessibility APIs (handled separately)

---

## 1. Problem Statement

Checkboxes and radio buttons appear trivial but routinely break due to:

* ambiguous toggle semantics
* inconsistent keyboard behavior
* state desynchronization between visual, logical, and focus state
* incorrect grouping rules for radio buttons
* accidental drag / pointer jitter toggles

This RFC defines a **strict, invariant-driven interaction contract** for Checkbox and RadioButton widgets, ensuring deterministic behavior across mouse, keyboard, and programmatic control.

---

## Stage 1: Checkbox State Definition

### State Vector (Complete, Minimal)

| Field      | Type   | Semantics                                      |
|------------|--------|------------------------------------------------|
| `checked`  | `bool` | Persistent semantic value                      |
| `disabled` | `bool` | Hard override — blocks all interaction         |
| `focused`  | `bool` | Focus ownership                                |
| `active`   | `bool` | Transient pressed/armed state                  |

### State Invariants (Binding)

**INV-S1 — Checked is Sole Persistent Value**

`checked` is the only state field that represents persistent semantic meaning.
All other fields are transient or modifier states.

**INV-S2 — Active is Transient**

`active` is transient and MUST NOT survive cancellation.
When pointer exits bounds during press, or activation is otherwise cancelled, `active` resets to `false`.

**INV-S3 — Focused is Orthogonal to Checked**

Focus state has no causal relationship to checked state.
Gaining or losing focus MUST NOT alter `checked`.

**INV-S4 — Disabled Overrides All**

When `disabled = true`:
* `focused` MUST be `false`
* `active` MUST be `false`
* No state transitions permitted except `disabled` itself

### Forbidden (Explicitly Illegal)

* **Tri-state / Indeterminate** — Checkbox is strictly binary
* **Derived or Implicit State** — No state may be computed from other state or external sources
* **Visual-Driven State** — State MUST NOT be inferred from rendering output
* **External Mutation of Checked Without Semantic Event** — Direct assignment to `checked` without going through the activation path is illegal for user-initiated changes

### Scope Boundary

This stage defines **only** state existence and invariants.

**Explicitly not addressed:**
* Input handling
* Pointer or keyboard logic
* Focus acquisition rules
* Action emission
* Layout, styling, animation
* Grouping or radio semantics

---

## 2. Core Definitions

### 2.1 Logical State

* **Checkbox:** `checked: bool`
* **RadioButton:** `selected: bool` within a group

Logical state is authoritative and must never be inferred from visuals.

---

### 2.2 Visual State

Derived exclusively from logical + focus + hover state.

Visual state MUST NOT mutate logical state.

---

### 2.3 Activation

An **activation** is a user action that may change logical state.

Activation sources:
* primary mouse button click
* keyboard activation key
* programmatic trigger

---

## 3. Activation Semantics

### INV-A1 — Click-to-Toggle (Checkbox)

A checkbox **toggles state exactly once** on activation.

* `checked = !checked`
* No multi-toggle
* No press/release ambiguity

Dragging after press MUST NOT toggle again.

---

### INV-A2 — Select-Only (RadioButton)

A radio button **may only transition from unselected → selected**.

* Clicking an already-selected radio button does **nothing**
* Deselection occurs **only** via another radio button in the same group

---

### INV-A3 — Activation on Release

Activation MUST occur on **pointer release**, not press.

* Press inside → release inside → activate
* Press inside → release outside → cancel
* Press outside → release inside → no activation

This prevents accidental toggles during drag.

---

## 4. Keyboard Semantics

### INV-K1 — Space Activates

When focused:

* `Space` activates checkbox / radio button
* `Enter` MUST NOT activate (reserved for default buttons)

---

### INV-K2 — Arrow Navigation (Radio Groups Only)

Within a radio group:

* Arrow keys move focus **and selection**
* Movement wraps at ends
* Direction is layout-agnostic (no RTL assumptions)

Checkboxes do **not** respond to arrow navigation.

---

## 5. Focus & Hover Semantics

### INV-F1 — Focus Is Independent of State

Focus changes MUST NOT change logical state.

* Tabbing to a checkbox does nothing
* Hover does nothing
* Focus ring is purely visual

---

### INV-F2 — Hover Is Non-Authoritative

Hover state:
* may affect visuals
* MUST NOT affect logical state
* MUST NOT trigger activation

---

## 6. Radio Group Contract

### INV-R1 — Explicit Group Ownership

Radio buttons MUST belong to exactly one group.

* Group identity is explicit (ID or container-provided)
* No implicit grouping by proximity

---

### INV-R2 — Single Selection Guarantee

Within a group:

* At most **one** radio button may be selected
* Selecting one **must deselect all others atomically**

No intermediate states allowed.

---

### INV-R3 — Group Integrity

A radio button without a group is **invalid by definition**.

* Must assert in debug
* Must no-op in release

---

## 7. Disabled State

### INV-D1 — Disabled Is Absolute

When disabled:

* No activation
* No focus
* No hover effects
* No keyboard interaction

Visuals may reflect disabled state but MUST NOT imply interactivity.

---

## 8. Programmatic Control

### INV-P1 — State Change Is Silent

Programmatic state changes:

* MUST NOT emit activation events
* MUST update visuals immediately
* MUST respect group invariants (radio)

---

### INV-P2 — Event Emission Only on User Action

Only user-triggered activations emit:

* `on_toggle` (checkbox)
* `on_select` (radio)

---

## 9. Pointer Robustness

### INV-M1 — Jitter Immunity

Small pointer movement during press MUST NOT:

* cancel activation
* retrigger activation

Hit-testing is evaluated **only** at press and release.

---

## 10. Layout Independence

### INV-L1 — Geometry-Agnostic Interaction

Interaction semantics MUST NOT depend on:

* widget size
* shape
* visual style
* DPI scaling

Only hit-test rect matters.

---

## 11. Responsibility Boundaries

**Checkbox/RadioButton** owns:

* logical state (`checked` / `selected`)
* activation handling
* keyboard response
* focus acceptance

**Checkbox/RadioButton** MUST NOT own:

* visual rendering (delegated to painter)
* layout calculations (delegated to layout system)
* group membership logic (RadioGroup owns this)
* accessibility announcements (delegated to accessibility layer)

**Delegated responsibilities:**

* RadioGroup: manages group membership and exclusivity
* Layout system: determines widget rect
* Input system: delivers normalized input events

---

## 12. Forbidden Behavior

Checkbox/RadioButton MUST NOT:

* toggle state on hover
* toggle state on focus gain/loss
* allow multiple toggles per click
* activate on key press (only key release)
* ignore disabled state
* emit events on programmatic state change

---

## 13. Test Requirements

Any implementation MUST include tests for:

* single-click toggle
* press-drag-release cancellation
* keyboard activation
* radio group exclusivity
* arrow navigation
* disabled behavior
* programmatic state changes

---

## 14. Reference Implementation Plan

* Implement Checkbox first
* Implement RadioButton reusing Checkbox activation core
* Group logic owned by RadioGroup helper (not widget tree)

---

## 15. Future Work (Out of Scope)

* Accessibility roles / ARIA
* Visual theming
* Indeterminate checkbox state
* Touch gesture extensions

---

## 16. Final Note

Checkboxes and radio buttons are **state machines**, not decorations.

Any deviation from this contract introduces ambiguity and user mistrust.
Violations are bugs, not stylistic choices.

---

## Validation Checklist

- [ ] Scope is non-overlapping with other RFCs
- [ ] Ownership boundaries are explicit
- [ ] All cross-RFC references are valid
- [ ] Forbidden behaviors are explicitly listed
- [ ] Behavior is mechanically testable
