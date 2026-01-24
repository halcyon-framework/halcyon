# RFC-HAL-182: ListView — Composition and Containment Rules

**Status:** Draft
**Layer:** Composition / Containment
**Scope:** Structural placement of ListView in the widget tree
**Depends on:**

* RFC-HAL-001 (Core Architecture)
* RFC-HAL-164 (TabularView Root Abstraction)
* RFC-HAL-179 (ListView Semantic Profile)

**Does NOT depend on:**

* Interaction, geometry, or visualization RFCs
* Legacy List / ListView RFCs (118*)

---

## 1. Purpose

This RFC defines **where ListView is allowed to exist** and **what it is allowed to wrap**.

It exists solely to prevent ListView from re-emerging as a root substrate, layout owner, or interaction boundary.

---

## 2. Core Rule

**ListView is a semantic wrapper, not a container hierarchy.**

It may decorate and interpret an existing TabularView, but it must never become a structural root.

---

## 3. Valid Composition

### 3.1 Required Structure

A ListView instance MUST wrap:

* **exactly one TabularView instance**

The TabularView is the authoritative child.

ListView MUST NOT:

* substitute for TabularView,
* proxy TabularView ownership,
* hide TabularView identity.

---

### 3.2 Scroll Integration

* ListView MUST NOT own or introduce scrolling.
* ScrollArea, if present, wraps **outside** ListView.

Valid example:

```
ScrollArea
  └─ ListView
       └─ TabularView
```

Invalid example:

```
ListView
  └─ ScrollArea
       └─ TabularView
```

---

### 3.3 Decoration Only

ListView MAY:

* apply visual decoration,
* translate interaction meaning,
* emit intents.

ListView MUST NOT:

* insert intermediate layout nodes,
* alter child geometry,
* affect realization order.

---

## 4. Forbidden Composition (Binding)

ListView MUST NOT:

* contain multiple TabularViews
* nest inside another ListView
* be nested by another ListView
* wrap non-TabularView content
* serve as a layout container
* act as an interaction boundary

Any such usage is invalid.

---

## 5. Relationship to Other Views

### 5.1 TreeView

TreeView is expressed via **projection** (RFC-HAL-172).

ListView:

* does not wrap TreeView,
* does not expose Tree-specific containment,
* does not alter Tree projection structure.

---

### 5.2 Other Semantic Views

Other semantic views (e.g., Table, Grid) MUST NOT be layered on top of ListView.

Each semantic specialization wraps TabularView directly.

---

## 6. Authority Model

| Concern     | Authority Owner |
|-------------|-----------------|
| Structure   | Host / Layout   |
| Geometry    | TabularView     |
| Semantics   | ListView        |
| Interaction | Intent System   |
| Scrolling   | ScrollArea      |

ListView owns **no structural authority**.

---

## 7. Invariants (Binding)

**INV-LV-182-COMP-1**
ListView wraps exactly one TabularView.

**INV-LV-182-COMP-2**
ListView never owns scrolling.

**INV-LV-182-COMP-3**
ListView never acts as a layout container.

**INV-LV-182-COMP-4**
ListView is never nested.

**INV-LV-182-COMP-5**
Removing ListView preserves structure.

---

## 8. Acceptance Criteria

This RFC is satisfied if:

* Removing ListView leaves widget structure intact.
* Scroll behavior is unchanged.
* No layout or geometry code references ListView.
* ListView can be replaced with another semantic wrapper without side effects.

---

## 9. Final Law

> **ListView decorates structure.
> It never defines it.**

Closed.
