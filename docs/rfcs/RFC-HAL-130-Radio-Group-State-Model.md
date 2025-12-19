# RFC-HAL-130

**Radio Group State Model & Interaction Contract**

**Status:** Design — In Progress
**Scope:** Mutual-exclusion selection groups (1-of-N)
**Applies to:** RadioGroup, RadioButton members
**Non-Goals:** Styling, theming, animation, accessibility APIs, list/tree integration

---

## 1. Problem Statement

Radio mutual exclusion requires a group-owned selection state. Without a defined group state vector:

* selection devolves into per-widget hacks
* mutual exclusion cannot be enforced at the state level
* focus and active states leak across members
* disabled behavior is inconsistent

This RFC defines a **strict, group-owned state model** for Radio selection (1-of-N), independent of visuals and per-button widget state.

---

## Stage 1: Radio Group State Model

### State Vector (Group-Owned, Complete)

| Field      | Type                | Semantics                                      |
|------------|---------------------|------------------------------------------------|
| `selected` | `Option<RadioId>`   | Sole persistent selection value                |
| `disabled` | `bool`              | Hard override for the entire group             |
| `focused`  | `Option<RadioId>`   | Which member owns focus within the group       |
| `active`   | `Option<RadioId>`   | Which member is armed/pressed                  |

### State Ownership

Selection is **group-owned**, not member-owned.

Individual RadioButton members are **stateless projections** of the group state:
* A member is "selected" iff `group.selected == Some(member.id)`
* A member is "focused" iff `group.focused == Some(member.id)`
* A member is "active" iff `group.active == Some(member.id)`

### Binding Invariants

**INV-G1 — Selected Is Sole Persistent Value**

`selected` is the only state field that represents persistent semantic meaning.
All other fields are transient or modifier states.

**INV-G2 — At Most One Selected**

At most one member may be `selected` at any time.
`selected = Some(id)` implies all other members are unselected.
`selected = None` is legal (no selection).

**INV-G3 — At Most One Focused**

At most one member may be `focused` at any time within the group.
Focus is mutually exclusive across members.

**INV-G4 — At Most One Active**

At most one member may be `active` at any time.
Only one member can be armed/pressed simultaneously.

**INV-G5 — Disabled Overrides All**

When `disabled = true`:
* `focused` MUST be `None`
* `active` MUST be `None`
* No member state transitions permitted except `disabled` itself

**INV-G6 — Selected Survives Disable**

`selected` is never auto-cleared by disable/enable transitions.
Disabling a group preserves the selection value.

### Forbidden (Explicitly Illegal)

* **Multiple Selected Members** — Violates mutual exclusion; illegal by state shape
* **Per-RadioButton Persistent `checked` State** — Selection is group-owned, not member-owned
* **Tri-state / Indeterminate** — RadioGroup is strictly 0-or-1-of-N
* **Selection Derived from Visuals/Layout** — State is authoritative; visuals are projections
* **Implicit "Must Always Have Selection"** — `selected = None` is legal unless explicitly constrained by application

### Scope Boundary

This stage defines **only** the group-owned state model.

**Explicitly not addressed:**
* Member pointer/keyboard mapping
* Focus traversal rules
* Action emission
* Layout, styling, animation
* List/tree integration

---
