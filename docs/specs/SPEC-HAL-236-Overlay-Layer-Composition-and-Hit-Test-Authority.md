# SPEC-HAL-236: Overlay Layer Composition and Hit-Test Authority

**Status:** Draft (Binding upon adoption)
**Layer:** Overlay Composition / Input Routing / Hit-Test Authority
**Owner:** Core Architecture
**Depends On:** SPEC-HAL-002, SPEC-HAL-150, SPEC-HAL-228, SPEC-HAL-231, SPEC-HAL-232, SPEC-HAL-235
**Applies To:** Menus, popups, context menus, dropdowns, tooltips, transient overlays, modal layers

---

## 1. Purpose

This SPEC defines overlay layer composition and hit-test authority in Halcyon.

It establishes:
- how overlays are composed relative to base surfaces,
- who owns hit-test decisions when overlays are present,
- how input routing is constrained by overlay presence,
- and how overlay lifetimes interact with navigation and focus.

The goal is to eliminate implicit z-order hacks, widget-local hit-test logic, and compositor-driven heuristics.

---

## 2. Scope

This SPEC governs:
- overlay stacking and ordering
- hit-test ownership and routing
- overlay activation and dismissal
- interaction between overlays and focus domains

This SPEC does not define:
- overlay visuals or animations
- rendering order within a surface
- gesture recognition semantics

---

## 3. Definitions

### Overlay

A transient UI layer rendered above a base surface.

### Overlay Layer

A logical grouping of overlays with a defined priority and scope.

### Hit-Test Authority

The component responsible for determining which entity receives input at a given point.

---

## 4. Authority Model

### 4.1 Centralized Hit-Test Authority

### INV-236-A1

Hit-testing is owned by a centralized authority, not by widgets or surfaces.

Widgets may declare:
- hit-test geometry
- interaction eligibility

Widgets must not:
- short-circuit hit-testing
- override routing decisions

---

### 4.2 Overlay Supremacy

When an overlay is active, it has exclusive hit-test priority over underlying content within its bounds.

### INV-236-A2

Underlying surfaces must not receive hit-test queries through an active overlay.

There is no "click-through" unless explicitly declared.

---

## 5. Overlay Composition Model

### 5.1 Layer Ordering

Overlay layers are ordered strictly above base surfaces.

Within overlays:
- ordering is explicit
- no implicit z-index inference is allowed

### INV-236-C1

Overlay order must be deterministic and explicitly declared.

---

### 5.2 Single Active Overlay Stack

At any moment:
- there is at most one active overlay stack per interaction domain

Nested overlays are allowed but must belong to the same stack.

---

## 6. Hit-Test Resolution Process

Hit-test resolution proceeds in this order:
1. Active overlay stack (top-down)
2. Active surface (if no overlay consumes the event)
3. No target (event ignored)

### INV-236-H1

Hit-testing must stop at the first consuming overlay.

---

## 7. Overlay and Focus Interaction

Overlays establish their own focus domains.

When an overlay becomes active:
- focus is transferred into the overlay domain
- underlying focus domains are suspended

When an overlay is dismissed:
- focus is restored according to SPEC-HAL-235 rules

---

## 8. Input Routing Guarantees

Once hit-testing resolves a target:
- all input for that event is routed exclusively to that target
- no secondary routing or bubbling across layers

### INV-236-R1

Overlay hit-test resolution fully determines input routing.

---

## 9. Navigation Interaction

### 9.1 Overlay During Navigation

Navigation events may:
- dismiss overlays
- invalidate overlay targets
- reassign hit-test authority

Overlay survival across navigation must be explicit.

### INV-236-N1

Overlays must not implicitly persist across navigation transitions.

---

### 9.2 Back Navigation

Back navigation:
- may dismiss the active overlay stack before affecting navigation state

Ordering must be deterministic and declared.

---

## 10. Surface Interaction

Overlays are surface-scoped.

### INV-236-S1

An overlay must not receive hit-tests if its owning surface is inactive or terminated.

Surface destruction immediately invalidates all associated overlays.

---

## 11. Failure Handling

If hit-test resolution yields no valid target:
- the input event is ignored
- no fallback target is selected

Silent rerouting is forbidden.

### INV-236-F1

Hit-test failure must be explicit and terminal.

---

## 12. Forbidden Patterns

### INV-236-F2

No widget-local hit-test overrides.

### INV-236-F3

No compositor-driven hit-test heuristics.

### INV-236-F4

No implicit click-through overlays.

### INV-236-F5

No overlay persistence without declared ownership.

---

## 13. Non-Goals

This SPEC does not cover:
- accessibility hit-testing
- gesture arbitration
- pointer capture semantics
- drag-and-drop (see SPEC-HAL-241)

---

## 14. Summary (Normative)

- Overlays have explicit authority
- Hit-testing is centralized
- Overlays supersede surfaces
- Focus and input are strictly scoped
- Implicit behavior is forbidden
