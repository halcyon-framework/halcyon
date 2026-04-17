# SPEC-HAL-147: Animation as Authorized State Interpolation

**Status:** Satisfied by Enforcement
**Layer:** Animation, Geometry Projection
**Scope:** Animation constrained to authorized geometry states only
**Depends on:** SPEC-HAL-021, SPEC-HAL-078, SPEC-HAL-145, SPEC-HAL-146
**Constrains:** Engine-level semantics only (no widget policy invention)

---

## SECTION A — Problem Statement

Traditional UI animation systems treat animation as a **free-form pixel driver**:

* animations push rects directly
* geometry drifts from layout truth
* hit-testing desyncs from visuals
* transitions fight reflow
* bugs appear only under motion

Halcyon explicitly rejects this model.

In Halcyon:

> **Animation does not create geometry.
> Animation interpolates between authorized geometry states.**

This SPEC makes that rule binding and mechanically enforceable.

---

## SECTION B — Design Principles

**PRINCIPLE-1: Animation is not authority**
Animation never owns canonical geometry.

**PRINCIPLE-2: State, not pixels**
Animations interpolate between declared states, not arbitrary values.

**PRINCIPLE-3: Authorization first**
Only geometry states produced by authorized owners may be animated.

**PRINCIPLE-4: Visual-only projection**
Animation affects rendering, never layout, hit-testing, or state truth.

**PRINCIPLE-5: Determinism over expressiveness**
Predictable systems outrank flashy motion.

---

## SECTION C — Canonical Geometry States

A **canonical geometry state** is defined as:

* produced by the layout engine, or
* produced by a layout transition (SPEC-HAL-078)

Only these states are valid animation endpoints.

**INV-ANIM-ENDPOINT-AUTH**
Animation endpoints MUST be authorized geometry states.

---

## SECTION D — Animation Model

Animation is defined as:

```
AnimatedRect(t) = interpolate( State_A, State_B, t )
```

Where:

* `State_A` and `State_B` are authorized geometry states
* `t ∈ [0, 1]`
* interpolation is pure and side-effect-free

**INV-ANIM-PURE**
Animation interpolation MUST NOT mutate state.

---

## SECTION E — Ownership and Time

Per SPEC-HAL-146:

* Animation owns **no time slice** of canonical geometry
* Animation operates strictly after ownership resolution

**INV-ANIM-TEMPORAL-SECONDARY**
Animation MUST run after layout and transition resolution.

---

## SECTION F — Interaction with Reflow

Reflow terminates animation immediately.

**INV-ANIM-REFLOW-CANCEL**
Any reflow cancels active animations.

No blending, no catch-up, no continuity preservation.

---

## SECTION G — Hit Testing and Input

Hit-testing and input routing use **canonical geometry only**.

**INV-ANIM-NO-HITTEST**
Animated geometry MUST NOT affect hit-testing.

**INV-ANIM-NO-INPUT**
Input MUST NOT follow animated visuals.

Visual drift does not imply interaction drift.

---

## SECTION H — Forbidden Behaviors

The following are categorically forbidden:

* animating layout-owned rects
* animating during reflow
* writing back animated values to state
* interpolating from non-authorized states
* animation-driven hit-testing

---

## SECTION I — Interaction with Existing SPECs

* SPEC-HAL-021 defines animation timing
* SPEC-HAL-078 defines layout transitions
* SPEC-HAL-145 defines geometry authority
* SPEC-HAL-146 defines temporal ownership

SPEC-HAL-147 constrains **how animation is allowed to exist**.

---

## SECTION J — Performance and Predictability

**INV-ANIM-O1**
Animation interpolation MUST be constant-time per frame.

**INV-ANIM-REPLAYABLE**
Given the same inputs and time, animation output is deterministic.

---

## SECTION K — Acceptance Criteria

SPEC-HAL-147 is satisfied when:

* [ ] Animations interpolate only between authorized states
* [ ] Canonical geometry is never mutated by animation
* [ ] Reflow cancels animation immediately
* [ ] Hit-testing ignores animated geometry
* [ ] Animation output is deterministic and inspectable

---

## SECTION L — Authoritative Statements

**AUTH-147-1:** "Animation is a lens, not a force."
**AUTH-147-2:** "If animation writes state, the system is already broken."
**AUTH-147-3:** "Geometry is decided once; animation only explains it visually."

---

## SECTION M — Enforcement Note

Animation as authorized interpolation is mechanically enforced by the transition authority system (SPEC-HAL-145).
`lerp_rect` is pure interpolation; `set_rect` is forbidden under transition authority.
