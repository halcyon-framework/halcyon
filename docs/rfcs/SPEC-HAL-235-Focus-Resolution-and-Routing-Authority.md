# SPEC-HAL-235: Focus Resolution and Routing Authority

**Status:** Draft (Binding upon adoption)
**Layer:** Input / Focus Authority / Navigation Coordination
**Owner:** Core Architecture
**Depends On:** SPEC-HAL-002, SPEC-HAL-038, SPEC-HAL-150, SPEC-HAL-228, SPEC-HAL-231, SPEC-HAL-232
**Applies To:** Keyboard focus, pointer focus, focus traversal, routed input, surface-local focus domains

---

## 1. Purpose

This SPEC defines focus resolution and routing authority within Halcyon.

It establishes:
- who decides where focus goes,
- how focus is scoped,
- how focus moves across surfaces and navigation boundaries,
- and how input is routed once focus is resolved.

The primary goal is to eliminate implicit, widget-driven, or compositor-driven focus behavior and replace it with explicit, authority-based focus resolution.

---

## 2. Scope

This SPEC governs:
- focus ownership
- focus routing
- cross-surface focus transitions
- focus invalidation on navigation or surface termination

This SPEC does not define:
- visual focus indicators
- accessibility semantics
- IME behavior
- text editing rules

---

## 3. Definitions

### Focus Target

A logical endpoint eligible to receive input.

### Focus Domain

A bounded scope within which focus may move freely.

### Focus Resolver

The authority responsible for selecting the active focus target.

### Focus Route

The path input events follow after focus resolution.

---

## 4. Authority Model

### 4.1 Singular Focus Authority

### INV-235-A1

At any moment, there is exactly one authoritative focus target per interaction domain.

There is no distributed or shared focus state.

---

### 4.2 Resolution Authority

Focus resolution is owned by a central focus resolver, not by widgets.

Widgets may:
- declare focus eligibility
- declare traversal relationships

Widgets must not:
- assign focus
- steal focus
- persist focus state independently

### INV-235-A2

Widgets are declarative participants, not focus authorities.

---

### 4.3 Navigation Interaction

Navigation events may:
- invalidate focus
- relocate focus
- restrict focus scope

Focus resolution must occur after navigation decisions, never before.

### INV-235-A3

Navigation state constrains focus, not the other way around.

---

## 5. Focus Domains

### 5.1 Domain Definition

A focus domain is typically associated with:
- a navigation surface
- an overlay
- a modal context

Domains are hierarchical but non-overlapping.

---

### 5.2 Domain Isolation

Focus must not cross domain boundaries implicitly.

### INV-235-D1

Cross-domain focus transitions require explicit authorization.

---

### 5.3 Active Domain

Only one focus domain is active at a time per interaction channel.

Inactive domains:
- retain declarative structure
- do not receive routed input

---

## 6. Focus Resolution Process

Focus resolution occurs in phases:
1. Determine active focus domain
2. Enumerate eligible focus targets
3. Apply resolution rules (order, priority, constraints)
4. Select a single focus target
5. Route input to that target

This process is deterministic.

### INV-235-R1

Given identical state, focus resolution must yield identical results.

---

## 7. Input Routing

Once focus is resolved:
- all input events are routed exclusively to the active focus target
- bubbling or capture must respect domain boundaries

There is no "broadcast" input.

### INV-235-R2

Input routing follows focus resolution strictly.

---

## 8. Surface Interaction

### 8.1 Surface Activation

When a surface becomes active:
- its focus domain may become active
- previous domain may be suspended

Focus transfer must be explicit.

---

### 8.2 Surface Termination

When a surface is destroyed:
- any focus target within it is invalidated
- resolver must select a new valid target or none

### INV-235-S1

No focus target may survive surface termination.

---

## 9. Overlay Interaction

Overlays (menus, dialogs, popups):
- establish their own focus domains
- may temporarily supersede underlying domains

Overlay dismissal restores prior domain.

Implicit focus leakage is forbidden.

---

## 10. Failure and Denial

If focus resolution fails:
- no focus is assigned
- input is ignored or deferred

Silent fallback to arbitrary targets is forbidden.

### INV-235-F1

Focus failure must be explicit, not masked.

---

## 11. Forbidden Patterns

### INV-235-F2

No widget-driven focus stealing.

### INV-235-F3

No compositor-driven focus heuristics.

### INV-235-F4

No implicit focus inheritance across navigation.

### INV-235-F5

No persistent focus IDs across destroyed surfaces.

---

## 12. Non-Goals

This SPEC does not cover:
- accessibility APIs
- screen readers
- focus visuals
- platform-specific shortcuts

---

## 13. Summary (Normative)

- Focus is centralized
- Resolution is deterministic
- Domains are explicit
- Navigation constrains focus
- Widgets declare, never decide
