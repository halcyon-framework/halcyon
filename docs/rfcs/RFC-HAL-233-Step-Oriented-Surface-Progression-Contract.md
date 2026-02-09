# RFC-HAL-233: Step-Oriented Surface Progression Contract

**Status:** Draft (Binding upon adoption)
**Layer:** Navigation Authority / UI Orchestration
**Owner:** Core Architecture
**Depends On:** RFC-HAL-228 through RFC-HAL-232
**Applies To:** Wizard flows, multi-step surfaces, onboarding flows, guided progression systems

---

## 0. Purpose

This RFC defines the formal contract for any system that presents a sequence of projected UI steps, such as wizards, onboarding flows, setup dialogs, or tutorial sequences.

It establishes a hosted step graph model where each step is:
- A surface projected through NavigationHost
- Declared statically or semi-dynamically
- Progressed via guarded NavigationIntent
- Resolved conditionally or sequentially

This RFC bans control-owned progression logic and enforces application-level authority over step definition, gating, and transition.

---

## 1. Motivation

Common step-based UIs — wizards, installers, onboarding — frequently leak projection authority into widget-local logic. This leads to:
- Local `.next()` / `.back()` methods bypassing guards
- Internal surface construction outside NavigationHost
- State-managed view trees rather than projection chains

HAL-233 eliminates these patterns by making step-based navigation a declarative projection contract, subject to host and guard resolution.

---

## 2. Terminology

- **Step Graph:** A directed graph or linear list of step nodes, each resolving to a NavigationPath.
- **Step Node:** A declarative representation of a surface-bound step.
- **Step Intent:** A NavigationIntent to move forward, backward, skip, or restart.
- **Step Context:** Host-resolved data required for guard, projection, or precondition evaluation.

---

## 3. Core Authority Model

- Step graphs are declared, not built at runtime
- Transitions occur via `NavigationIntent::NextStep`, `PreviousStep`, `SkipTo`, or `Restart`
- Resolution is guard-gated (RFC-HAL-231)
- Each step is a NavigationPath resolved through NavigationHost
- Projection is stateless and host-controlled — not pushed by the widget

---

## 4. Binding Invariants

### INV-233-A: All steps are projected surfaces

Every step is resolved via a NavigationPath, not constructed or owned by a widget.

### INV-233-B: Step transition is an application-level intent

Progression must occur through dispatched NavigationIntent, not via method calls on controls.

### INV-233-C: Guards may block, skip, or fork transitions

Steps are resolved conditionally. Guards may enforce preconditions, validation, or flow branching.

### INV-233-D: Step teardown policy must be declared

Each step must specify its lifecycle: `persist`, `destroy_on_exit`, or `revalidate_on_return`.

### INV-233-E: Step graphs are not runtime state machines

Transition logic must not mutate internal UI state to switch views. NavigationHost governs the resolution chain.

---

## 5. Required Application Integration

Applications declaring step-based UIs must:
1. Provide a declarative step graph structure
2. Register it with the NavigationHost scope
3. Declare all paths, labels, and optional guard hooks
4. Drive progression via NavigationIntents only

Widget-level `.advance()` or `.go_back()` APIs are illegal unless they dispatch proper NavigationIntent.

---

## 6. Supported Topologies

- **Linear Sequences** (e.g., Step 1 → Step 2 → Step 3)
- **Forked Branches** (e.g., Path A → B1/B2 depending on input)
- **Skippable Steps** (via guard or intent)
- **Loopback Paths** (e.g., Retry flows)

All such flows must be declared statically, or semi-dynamically with revalidation at the guard level.

---

## 7. Implementation Notes

- Step graphs may be plain data (Vec, DAG, etc.)
- Transitions may be animated, but animation does not imply resolution authority
- Guards may introspect global state, form state, or host bindings
- Projection errors or blocked guards must return visible failure state or fallback surface

---

## 8. Prohibited Patterns

- Inlined `match step_state { ... }` to swap views
- `.set_current_step(x)` in widgets
- View components holding references to other views
- Manual instantiation of step surfaces
- Local progression logic unaware of NavigationHost

---

## 9. Forward RFC Dependencies

- HAL-234 (Lifecycle / Teardown) will define step disposal semantics
- HAL-235 (Focus Routing) will govern entry focus per step
- HAL-236 (Overlay Layer) may apply if steps spawn child surfaces

---

## 10. Status

Draft. To become Binding upon acceptance.
