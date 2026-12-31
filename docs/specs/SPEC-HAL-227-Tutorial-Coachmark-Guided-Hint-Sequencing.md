# SPEC-HAL-227: Tutorial, Coachmark, and Guided Hint Sequencing

**Status:** Draft (Binding upon adoption)
**Layer:** Policy / UX Orchestration
**Scope:** Tutorial flows, coachmarks, guided hints
**Applies To:** Onboarding, tutorials, contextual guidance
**Ground Truth:** SPEC-HAL-201, SPEC-HAL-206, SPEC-HAL-207, SPEC-HAL-208, SPEC-HAL-226

---

## 0. Purpose

Define engine-grade invariants for sequenced instructional guidance built on top of tooltip-like surfaces, without turning guidance into UI controls or hidden state machines.

This SPEC exists to prevent:
- tutorials embedding behavior into widgets
- guidance systems owning application logic
- implicit timing, heuristics, or "smart" UX engines

Guided hints are policy, not controls.

---

## 1. Conceptual Definition

A Guided Hint System is an orchestration layer that:
- sequences informational overlays (tooltips, coachmarks)
- reacts to explicit external signals
- advances deterministically
- never executes application actions

It does not render UI directly.
It commands informational surfaces defined by SPEC-HAL-226.

---

## 2. Architectural Positioning

| Layer | Responsibility |
|-------|----------------|
| SPEC-HAL-226 | Render informational overlays |
| SPEC-HAL-227 | Decide which overlay appears when |
| Application | Decide why and if guidance exists |

SPEC-HAL-227 owns ordering and visibility policy only.

---

## Invariant Class A — Authority & Ownership

### INV-227-A1: No UI Rendering

Guided Hint systems must not:
- draw widgets
- issue paint commands
- create overlay geometry

They only instruct SPEC-226 surfaces.

---

### INV-227-A2: No Application Action Authority

They must not:
- trigger commands
- modify models
- simulate user input

They react to signals only.

---

### INV-227-A3: No Implicit State Discovery

They must not:
- inspect widget internals
- query focus trees
- infer "what the user did"

All signals are explicit.

---

## Invariant Class B — Sequencing Semantics

### INV-227-B1: Explicit Step Graph

Tutorials are defined as:
- a linear sequence, or
- an explicit directed graph

No dynamic restructuring.

---

### INV-227-B2: Single Active Step

At most one guidance step may be active at any time.

---

### INV-227-B3: Deterministic Advancement

Step transitions occur only when:
- an explicit signal is received, or
- an explicit external command is issued

No timers.
No heuristics.

---

## Invariant Class C — Signals & Triggers

### INV-227-C1: External Signals Only

Transitions may react to:
- named application events
- explicit user acknowledgements
- explicit dismissal commands

Never raw input events.

---

### INV-227-C2: No Timing Authority

The system must not:
- delay steps
- auto-advance
- expire steps

Time is not a signal.

---

## Invariant Class D — Persistence & Memory

### INV-227-D1: Optional, Explicit Persistence

Progress persistence:
- is optional
- is external
- must be explicit

The system must not decide what to remember.

---

### INV-227-D2: Stateless by Default

Without an external store, the system is fully ephemeral.

---

## Invariant Class E — Geometry & Anchoring

### INV-227-E1: Anchoring Is Delegated

Each step provides:
- an anchor (point or rect)
- content payload

Rendering and placement are handled by SPEC-226 surfaces.

---

## 3. Minimal Architecture Shape

TutorialStep:
- id
- content payload
- anchor
- advancement conditions (signal IDs)

TutorialController:
- current step id
- explicit transition table
- emits "show / hide" commands to TooltipSurface

No widget access.
No paint access.
No input handling.

---

## 4. Explicit Non-Goals

SPEC-HAL-227 does not define:
- tooltip visuals
- animations
- input capture
- accessibility narration
- analytics
- A/B logic

Those are separate layers.

---

## 5. Acceptance Criteria

- Tutorials cannot execute application actions.
- No widget is aware it is being "tutorialized".
- Same signals → same progression.
- Removing the tutorial system leaves UI behavior unchanged.

---

## 6. Summary (Non-Normative)

- SPEC-227 is policy only
- It sequences informational overlays
- It owns no UI, no logic, no time
- It cannot "help too much"

This SPEC locks tutorials as explicit, deterministic guidance, not magic UX.

## 7. Adopted existing linear tutorial consumer profile (2026-11-30)

**Binding for this scoped profile; no adoption of unimplemented graph or persistence facilities.** The current public TutorialDefinition, TutorialStep, TutorialStepId, TutorialController and TutorialCommand linear implementation in model::tutorial is the policy owner. Its existing start, signal, dismiss, current_step_id and Show/Hide behavior implements the applicable invariants A-E above. Reuse those operations and the existing HAL-226 TooltipSurface, as in the canonical tutorial example. No second tutorial engine, generalized control, timeline, modal, input router or tutorial-aware ordinary widget is authorized.

An application may expose ordinary mounted start, advance/acknowledge and dismiss controls outside the informational surface, and may supply explicit named signals from successful ordinary application actions at their existing settlement boundary. The controller does not observe raw input, execute application commands, infer task completion from geometry, advance on timers, or modify application data. A manual acknowledgement is independent of task success. Application state, action availability and validation remain authoritative.

For a real layout-anchored tour, the application explicitly maps each active step identity to its own current mounted target and supplies the qualified logical anchor to the existing informational surface. The command's step identity and content remain authoritative. The existing Show anchor is an explicit initial placement input; the application may reproject placement of the same active step from its designated live target after layout/resize/scroll, without advancing or restarting the controller. An unavailable or obscured target yields no stale hint; the application may hide the surface until current placement is valid, while ordinary advance/dismiss controls remain reachable. No widget-tree access from TutorialController, extra frame scheduler, hit-test surface, focus capture, independent layout mutation or invented timing policy. This is caller-supplied tutorial placement, not a change to HAL-226A's ordinary hover-tooltip policy. TooltipSurface remains noninteractive; no new interactive tooltip content.

The reference application demonstrates explicit user start, one visible step, ordinary real controls/actions, explicit advance/dismiss, actual anchored placement and removal on leave. Verify deterministic signal progression, restart after dismissal, unchanged task/input semantics when inactive, no timer-driven advance, and actual native and WASM appearance. Removing the application-local tutorial composition must leave the underlying application behavior intact.

## 8. Placing an explicit passive hint (2026-12-31)

**Binding, additive to section 7.** An application can place the existing TooltipSurface beside a live control through a reusable framework placement operation. The application supplies the particular trigger, the qualified workspace and the current instruction. Only a current mounted target in that same workspace may supply geometry. Keep typed identities and geometry resolution in their existing owner. The controller and application widgets never inspect other widgets to discover a step. No controller, widget or data model retains an unrelated widget reference. Existing caller-supplied points and ordinary hover tips keep their own contracts.

Use current completed presentation geometry, including the host viewport, inherited clips and scroll applied once. Qualify the declared workspace, not a global window. Resolve again on target, content, layout, scroll, clip, split, density or scale change. Use existing invalidation and placement ownership. Never wait for another pointer event, introduce a timer or mutate layout from paint. Do not retain a stale coordinate or switch to another mount. If identity, eligibility or current visible geometry cannot be established, suppress the hint. The application must withdraw its offer while an overlay obscures the target.

Measure with the existing hint surface and current text engine. Prefer below, above, right, then left, with an eight-unit gap and twelve-unit workspace inset. Clamp parallel to that edge. An unavailable or oversized offer, or a placement covering the target or essential controls, emits no floating hint. The complete instruction remains available in normal flow. Clipping or moving an anchor never advances, cancels or restarts its step.

Real task steps accept success only for the intended current action and target after its ordinary commit. Informational acknowledgement, dismissal and any explicit skip stay separate. Ordinary application controls carry these actions outside the passive hint. No synthetic input, generic annotation system, automatic application navigation or second step state machine is admitted. Respect HAL-232 for any separately requested semantic navigation.
