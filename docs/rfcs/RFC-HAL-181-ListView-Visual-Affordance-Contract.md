# RFC-HAL-181: ListView — Visual Affordance Contract

**Status:** Draft
**Layer:** Visual Presentation
**Scope:** Paint-only affordances for ListView
**Depends on:**

* RFC-HAL-164 (TabularView Root Abstraction)
* RFC-HAL-178 (Selection Semantics)
* RFC-HAL-179 (ListView Semantic Profile)

**Does NOT depend on:**

* Geometry, layout, or measurement RFCs
* Interaction or intent RFCs
* Legacy List / ListView RFCs (118*)

---

## 1. Purpose

This RFC defines **what ListView is allowed to draw**.

It explicitly restricts ListView to **paint-only visual affordances** that do not influence layout, geometry,
hit-testing, or interaction.

---

## 2. Core Rule

**ListView visuals are descriptive, never operative.**

Visuals reflect existing state; they do not create, alter, or infer behavior.

---

## 3. Allowed Visual Affordances

ListView MAY render the following, based solely on existing state:

### 3.1 Row Backgrounds

* Selection highlight
* Focus indication (if exposed by TabularView state)
* Hover highlight (visual-only)

All row backgrounds:

* are rectangular,
* align to row geometry provided by TabularView,
* do not alter row bounds.

---

### 3.2 Row Separators

* Optional horizontal separators between rows
* Separator thickness and style are visual-only

Separators:

* do not participate in hit-testing,
* do not encode interaction meaning,
* do not affect layout or scroll extent.

---

### 3.3 Activation Feedback

* Temporary visual feedback for activation (e.g., pressed state)
* Must be transient and non-persistent

Activation feedback:

* reflects emitted activation intent,
* does not assume execution.

---

### 3.4 Styling Hooks

* Theme-driven colors
* Opacity
* Corner radius
* Padding **inside paint bounds only**

Styling MUST NOT:

* change measured size,
* request layout,
* affect geometry resolution.

---

## 4. Forbidden Visual Behaviors (Binding)

ListView MUST NOT:

* affect layout or measurement
* define hit zones
* intercept pointer events
* alter scroll behavior
* create visual elements that imply interaction not backed by intent
* introduce column visuals (headers, separators, resize guides)
* encode state not present in TabularView or Selection state

If a visual suggests interaction, that interaction must already exist elsewhere.

---

## 5. Visual State Sources

ListView visuals MAY depend on:

* Selection state (RFC-HAL-178)
* Focus state (via TabularView)
* Hover state (ephemeral, local)
* Activation intent emission (momentary)

ListView MUST NOT:

* store persistent visual state,
* infer hidden interaction state.

---

## 6. Authority Model

| Concern           | Authority Owner  |
|-------------------|------------------|
| Geometry          | TabularView      |
| Selection State   | RFC-HAL-178      |
| Focus State       | TabularView      |
| Visual Rendering  | ListView (paint) |
| Interaction Logic | External         |

---

## 7. Invariants (Binding)

**INV-LV-181-VIS-1**
All ListView visuals are paint-only.

**INV-LV-181-VIS-2**
Visuals do not alter geometry, layout, or hit-testing.

**INV-LV-181-VIS-3**
No visual affordance introduces new interaction meaning.

**INV-LV-181-VIS-4**
Removing ListView removes visuals only.

---

## 8. Acceptance Criteria

This RFC is satisfied if:

* Removing ListView changes only visuals.
* Selection, focus, and navigation remain identical.
* No layout recomputation is triggered by ListView visuals.
* No hit-testing logic references ListView paint elements.

---

## 9. Final Law

> **ListView draws state.
> It never defines it.**

Closed.
