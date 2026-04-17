# SPEC-HAL-150: Compositor Authority and Limits

**Status:** Binding
**Layer:** Rendering & Composition
**Scope:** Authority boundaries of the compositor and its interaction with layout, animation, and input
**Depends on:** SPEC-HAL-040, SPEC-HAL-145, SPEC-HAL-146, SPEC-HAL-147
**Constrains:** Engine-level semantics only (no widget or OS policy invention)

---

## SECTION A — Problem Statement

In many UI systems, the compositor becomes a **silent superpower**:

* it moves things “just visually”
* it applies transforms that layout doesn’t know about
* it animates geometry independently
* it masks state inconsistencies instead of exposing them

This leads to:

* hit-testing desync
* input mismatch
* animation/layout fights
* debugging by coincidence
* visual truth diverging from logical truth

Halcyon requires the compositor to be **powerful but obedient**.

This SPEC defines **what the compositor is allowed to do — and what it is absolutely forbidden to do**.

---

## SECTION B — Design Principles

**PRINCIPLE-1: Compositor is a projection layer**
It renders authorized state; it does not invent it.

**PRINCIPLE-2: No semantic authority**
The compositor owns no meaning, intent, or interaction.

**PRINCIPLE-3: Geometry truth is singular**
There is exactly one authoritative geometry source.

**PRINCIPLE-4: Visual tricks must be reversible**
Anything the compositor does must be explainable and unwindable.

**PRINCIPLE-5: Desync is a bug, not a feature**
The compositor must never “paper over” inconsistencies.

---

## SECTION C — Compositor Definition

The **Compositor** is the stage that:

* receives finalized render primitives
* applies GPU transforms
* batches, layers, and blends
* submits frames to the GPU

It does **not**:

* compute layout
* decide interaction
* mutate state
* resolve input

---

## SECTION D — Authority Boundaries

**INV-COMP-NO-STATE**
The compositor MUST NOT mutate engine state.

**INV-COMP-NO-INTENT**
The compositor MUST NOT generate or reinterpret user intent.

**INV-COMP-NO-GEOM-OWNERSHIP**
The compositor MUST NOT own geometry.

All geometry must originate from:

* layout engine (SPEC-HAL-145)
* animation interpolation (SPEC-HAL-147)

---

## SECTION E — Allowed Operations

The compositor MAY:

* apply visual transforms (translate, scale, opacity)
* clip and mask
* reorder draw layers
* batch draw calls
* interpolate frames already authorized by animation

**INV-COMP-VISUAL-ONLY**
All compositor operations MUST be visual-only.

---

## SECTION F — Forbidden Operations

The compositor MUST NOT:

* move hit-test regions independently
* animate geometry without authorization
* override layout results
* create “visual-only” positions
* correct logical bugs visually

**INV-COMP-NO-LIES**
Rendered geometry MUST match logical geometry.

---

## SECTION G — Animation Interaction

Animations are resolved **before** the compositor.

**INV-COMP-ANIM-BOUNDARY**
The compositor receives animation output; it does not run animations.

**INV-COMP-ANIM-CONSISTENT**
Animation frames MUST be hit-test consistent.

---

## SECTION H — Input and Hit-Testing

Input resolution is upstream of the compositor.

**INV-COMP-NO-HITTEST**
The compositor MUST NOT perform hit-testing.

Rendered transforms MUST NOT invalidate hit-testing results.

---

## SECTION I — Debugging and Inspection

**INV-COMP-INSPECTABLE**
All compositor inputs MUST be inspectable and replayable.

**INV-COMP-NO-HIDDEN-STATE**
No internal compositor state may affect interaction semantics.

---

## SECTION J — Failure Modes (Explicit)

If the compositor receives invalid or conflicting data:

* it MUST render exactly what it was given
* it MUST NOT “fix” it
* errors must surface upstream

**INV-COMP-FAIL-LOUD**
Silently correcting invalid state is forbidden.

---

## SECTION K — Performance Guarantees

**INV-COMP-O1**
Compositor operations MUST be linear or better relative to primitives.

**INV-COMP-DETERMINISTIC**
Given identical inputs, output MUST be identical.

---

## SECTION L — Interaction with Existing SPECs

* Geometry authority: SPEC-HAL-145, SPEC-HAL-146
* Animation authority: SPEC-HAL-147
* Rendering substrate: SPEC-HAL-040

SPEC-HAL-150 introduces **no new rendering features**, only constraints.

---

## SECTION M — Acceptance Criteria

SPEC-HAL-150 is satisfied when:

* [ ] Compositor never mutates state
* [ ] Visual output matches logical geometry
* [ ] Hit-testing never desyncs from visuals
* [ ] Animations are fully authorized upstream
* [ ] Debugging reveals exact compositor inputs

---

## SECTION N — Authoritative Statements

**AUTH-150-1:** “The compositor paints truth; it does not create it.”
**AUTH-150-2:** “If it moves, someone authorized it.”
**AUTH-150-3:** “Visual correctness without logical correctness is a lie.”
