# RFC-HAL-182: ListView — Composition and Containment Rules

**Status:** Active / Canonical
**Layer:** Composition / Containment
**Scope:** Structural placement of ListView in the widget tree
**Depends on:**

* RFC-HAL-001 (Core Architecture)
* RFC-HAL-164 (TabularSubstrate Root Abstraction)
* RFC-HAL-179 (ListView Semantic Profile)
* **RFC-PM-001 (Virtualization Identity Law) — BINDING**

**Does NOT depend on:**

* Interaction, geometry, or visualization RFCs
* Legacy List / ListView RFCs (118*) — OBSOLETE

**Obsoletes:**

* RFC-HAL-114 (List and ListItem Selection Model)
* RFC-HAL-117 (Columnar Views Headers and Resize Contract)
* RFC-HAL-118 series (A through Q) — entire series

---

## 1. Purpose

This RFC defines **where ListView is allowed to exist** and **what it is allowed to wrap**.

It exists solely to prevent ListView from re-emerging as a root substrate, layout owner, or interaction boundary.

---

## 2. Core Rule

**ListView is a semantic wrapper, not a container hierarchy.**

It may decorate and interpret an existing TabularSubstrate, but it must never become a structural root.

---

## 3. Valid Composition

### 3.1 Required Structure

A ListView instance MUST wrap:

* **exactly one TabularSubstrate instance**

The TabularSubstrate is the authoritative child.

ListView MUST NOT:

* substitute for TabularSubstrate,
* proxy TabularSubstrate ownership,
* hide TabularSubstrate identity.

---

### 3.2 Scroll Integration

* ListView MUST NOT own or introduce scrolling.
* ScrollArea, if present, wraps **outside** ListView.

Valid example:

```
ScrollArea
  └─ ListView
       └─ TabularSubstrate
```

Invalid example:

```
ListView
  └─ ScrollArea
       └─ TabularSubstrate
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

* contain multiple TabularSubstrates
* nest inside another ListView
* be nested by another ListView
* wrap non-TabularSubstrate content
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

TreeView wraps TabularSubstrate directly. It does not reference ListView.

---

### 5.2 Grid and Other Semantic Views

Other semantic views (e.g., Table, Grid, PropertyEditor) MUST NOT be layered on top of ListView.

Each semantic specialization wraps TabularSubstrate directly.

This ensures:

* No semantic view depends on another semantic view
* All semantic views can be developed independently
* Removing one semantic view does not affect others

---

## 6. Authority Model

| Concern     | Authority Owner |
|-------------|-----------------|
| Structure   | Host / Layout   |
| Geometry    | TabularSubstrate     |
| Semantics   | ListView        |
| Interaction | Intent System   |
| Scrolling   | ScrollArea      |
| Identity    | RFC-PM-001      |

ListView owns **no structural authority**.

---

## 7. Escalation Rule (STOP Condition)

**If ListView needs structural capability not expressible here:**

```
STOP.
Do not extend ListView composition rules.
Write a TabularSubstrate RFC instead.
```

ListView decorates structure. It does not own or define structure.

---

## 8. Invariants (Binding)

**INV-LV-182-COMP-1**
ListView wraps exactly one TabularSubstrate.

**INV-LV-182-COMP-2**
ListView never owns scrolling.

**INV-LV-182-COMP-3**
ListView never acts as a layout container.

**INV-LV-182-COMP-4**
ListView is never nested.

**INV-LV-182-COMP-5**
Removing ListView preserves structure.

**INV-LV-182-COMP-6**
TreeView and Grid wrap TabularSubstrate directly, not ListView.

---

## 9. Acceptance Criteria

This RFC is satisfied if:

* Removing ListView leaves widget structure intact.
* Scroll behavior is unchanged.
* No layout or geometry code references ListView.
* ListView can be replaced with another semantic wrapper without side effects.
* TreeView and Grid can be implemented without referencing ListView.

---

## 10. Final Law

> **ListView decorates structure.
> It never defines it.**

Closed.
