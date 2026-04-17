# SPEC-HAL-233: Step-Oriented Surface Progression Contract

**Status:** Draft (Binding upon adoption)
**Layer:** Navigation Authority / UI Orchestration
**Owner:** Core Architecture
**Depends On:** SPEC-HAL-228, SPEC-HAL-229, SPEC-HAL-230, SPEC-HAL-231, SPEC-HAL-232
**Applies To:** Wizard flows, multi-step surfaces, onboarding flows, guided progression systems

---

## 1. Purpose

This SPEC defines a step-oriented progression contract for navigation-driven surfaces.

It formalizes how multi-step UI flows (wizards, onboarding, guided processes) advance, regress, and terminate without embedding progression logic into widgets, compositor, or navigation resolution itself.

The goal is to:
- make step progression explicit
- keep navigation semantics authoritative
- avoid ad-hoc "current step" flags scattered across UI code

---

## 2. Scope

This SPEC governs:
- step sequencing
- forward / backward step transitions
- completion and cancellation semantics
- interaction between step progression and navigation paths

This SPEC does not define:
- visual layout
- animations
- validation logic
- data persistence
- domain-specific step meaning

---

## 3. Definitions

### Step

A discrete, ordered stage in a progression flow, represented by a navigation node.

### Step Flow

A navigation subtree representing an ordered progression of steps.

### Step Controller

An application-level component that requests step transitions.

### Completion

A terminal transition indicating successful end of the step flow.

### Cancellation

A terminal transition indicating aborted progression.

---

## 4. Authority Model

### 4.1 Navigation Authority

### INV-233-A1

NavigationHost remains the sole authority over navigation state.

Step progression does not bypass navigation resolution.

---

### 4.2 Step Control Authority

Step progression requests may originate from:
- application logic
- domain controllers
- orchestration code

Widgets may request progression but never execute it.

### INV-233-A2

Widgets must not mutate step state directly.

---

### 4.3 Execution Authority

Actual navigation changes resulting from step progression are executed by:
- NavigationSurfaceOrchestrator

Step logic never calls compositor APIs.

---

## 5. Step Representation

Each step corresponds to:
- a unique NavigationNodeId
- a stable position within an ordered sequence

The ordered list of steps is explicit, not inferred.

### INV-233-S1

Step order must be defined declaratively.

---

## 6. Legal Step Transitions

### 6.1 Forward Progression

A forward step transition:
- moves from step N to step N+1
- is represented as NavigateTo(step[N+1])

### INV-233-T1

Skipping steps implicitly is forbidden unless explicitly declared.

---

### 6.2 Backward Progression

Backward transition:
- moves from step N to step N-1
- uses standard navigation back semantics

No special "step back" API exists.

---

### 6.3 Jump Transitions

Explicit jumps:
- must be declared by the step controller
- must target a valid step node

### INV-233-T2

Implicit jumps based on UI state are forbidden.

---

## 7. Completion Semantics

Completion is modeled as:
- navigation away from the step subtree
- termination of all step-associated surfaces (per SPEC-HAL-234)

Completion:
- must be explicit
- must not leave residual step surfaces

### INV-233-C1

A completed step flow must leave no active step surfaces.

---

## 8. Cancellation Semantics

Cancellation is modeled identically to completion but semantically distinct.

Cancellation:
- exits the step subtree
- may return to a caller-defined node

### INV-233-C2

Cancellation must not partially complete the flow.

---

## 9. Surface Implications

Step progression:
- creates surfaces for new steps
- deactivates or terminates surfaces for exited steps

All surface lifecycle effects are delegated to:
- NavigationSurfaceOrchestrator
- governed by SPEC-HAL-234

### INV-233-S2

Step logic must never manage surface visibility or destruction.

---

## 10. Failure Handling

If a step transition is denied (guarded):
- navigation state remains unchanged
- no surface mutation occurs

Step controllers must handle denial explicitly.

---

## 11. Forbidden Patterns

### INV-233-F1

No hidden step counters in widgets.

### INV-233-F2

No implicit "current step" derived from UI focus.

### INV-233-F3

No compositor-driven progression logic.

### INV-233-F4

No mutation of navigation path outside NavigationHost.

---

## 12. Non-Goals

This SPEC does not define:
- validation rules
- error messaging
- async step loading
- progress indicators
- UX affordances

---

## 13. Summary (Normative)

- Step progression is navigation-driven
- Order is explicit and declarative
- Execution is centralized
- Widgets are request-only
- Surfaces follow navigation, never lead it
