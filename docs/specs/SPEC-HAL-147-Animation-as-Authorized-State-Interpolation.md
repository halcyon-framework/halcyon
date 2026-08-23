# SPEC-HAL-147: Animation as Authorized Geometry-State Interpolation

**Status:** Satisfied by Enforcement
**Layer:** Post-layout geometry-transition projection
**Scope:** Visual interpolation between authorized layout geometry states only; generic value sampling/playback remains owned by SPEC-HAL-021
**Depends on:** SPEC-HAL-021, SPEC-HAL-078, SPEC-HAL-145, SPEC-HAL-146
**Constrains:** Engine-level semantics only (no widget policy invention)

---

## SECTION A — Problem Statement

Traditional UI geometry-animation systems treat transition projection as a
**free-form pixel driver**:

* animations push rects directly
* geometry drifts from layout truth
* hit-testing desyncs from visuals
* transitions fight reflow
* bugs appear only under motion

Halcyon explicitly rejects this model for layout geometry. This SPEC does not
constrain generic non-geometry value interpolation, handle lifecycle, or playback;
SPEC-HAL-021 owns those contracts.

In Halcyon:

> **Animation does not create geometry.
> Animation interpolates between authorized geometry states.**

This SPEC makes that rule binding and mechanically enforceable.

---

## SECTION B — Design Principles

**PRINCIPLE-1: Geometry animation is not authority**
Geometry-transition projection never owns canonical geometry.

**PRINCIPLE-2: Authorized geometry states, not free pixels**
Geometry transitions interpolate between declared geometry states, not
independently authored pixel rects.

**PRINCIPLE-3: Authorization first**
Only geometry states produced by authorized owners may be animated.

**PRINCIPLE-4: Visual-only projection**
Geometry-transition projection affects rendering, never layout, hit-testing, or
state truth.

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

Geometry-transition projection is defined as:

```
AnimatedRect(t) = interpolate( State_A, State_B, t )
```

Where:

* `State_A` and `State_B` are authorized geometry states
* `t ∈ [0, 1]`
* interpolation is pure and side-effect-free

**INV-ANIM-PURE**
Geometry-transition interpolation MUST NOT mutate state.

---

## SECTION E — Ownership and Time

Per SPEC-HAL-146:

* Geometry-transition projection owns **no time slice** of canonical geometry
* Geometry-transition projection operates strictly after ownership resolution

**INV-ANIM-TEMPORAL-SECONDARY**
Geometry-transition projection MUST run after layout and transition resolution.

---

## SECTION F — Interaction with Reflow

Reflow terminates active geometry-transition projection immediately.

**INV-ANIM-REFLOW-CANCEL**
Any reflow cancels active geometry transitions.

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
* writing projected geometry values back to canonical state
* interpolating from non-authorized states
* animation-driven hit-testing

---

## SECTION I — Interaction with Existing SPECs

* SPEC-HAL-021 defines generic Timeline timing, playback, lifecycle, and sampling
* SPEC-HAL-078 defines layout transitions
* SPEC-HAL-145 defines geometry authority
* SPEC-HAL-146 defines temporal ownership

SPEC-HAL-147 constrains only how animation may project layout-authorized geometry
after layout. It neither narrows nor duplicates SPEC-HAL-021 generic value
sampling.

---

## SECTION J — Performance and Predictability

**INV-ANIM-O1**
Animation interpolation MUST be constant-time per frame.

**INV-ANIM-REPLAYABLE**
Given the same inputs and time, animation output is deterministic.

---

## SECTION K — Acceptance Criteria

SPEC-HAL-147 is satisfied when:

* [ ] Geometry transitions interpolate only between authorized states
* [ ] Canonical geometry is never mutated by transition projection
* [ ] Reflow cancels geometry transition immediately
* [ ] Hit-testing ignores animated geometry
* [ ] Geometry-transition output is deterministic and inspectable

---

## SECTION L — Authoritative Statements

**AUTH-147-1:** "Geometry animation is a lens, not a force."
**AUTH-147-2:** "If geometry-transition projection writes canonical state, the
system is already broken."
**AUTH-147-3:** "Geometry is decided once; animation only explains it visually."

---

## SECTION M — Enforcement Note

Animation as authorized interpolation is mechanically enforced by the transition authority system (SPEC-HAL-145).
`lerp_rect` is pure interpolation; `set_rect` is forbidden under transition authority.
