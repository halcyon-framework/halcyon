# RFC-HAL-078 — Layout Transitions v1

**Status:** Design / Not Implemented
**Layer:** Core / Layout / Transition
**Scope:** Engine-level geometry transitions only
**Audience:** Engine implementers
**Policy:** No widget-level policy, no style animation policy

---

## 1. Motivation

Modern UI systems frequently suffer from **visual discontinuities** during structural layout changes:

* list insertions/removals snapping
* tree expand/collapse popping
* panels resizing abruptly
* reflow caused by content changes appearing as teleports

These issues are not caused by incorrect layout, but by the absence of a **temporal continuity layer** between successive layout solutions.

The purpose of Layout Transitions is to introduce **purely visual interpolation of geometry** across frames, **without modifying layout semantics, routing, focus, capture, or input authority**.

This RFC defines the **engine-level contract** for layout transitions. It explicitly does **not** define widget APIs, animation policies, durations, or stylistic effects.

---

## 2. Core Principle

> **Layout transitions are paint-only geometry interpolation between two authoritative layout states.**

The layout engine remains the single source of truth.
Transitions never feed back into layout, routing, or input logic.

---

## 3. Definitions

* **from_rect**
  Geometry produced by the previous authoritative layout.

* **to_rect**
  Geometry produced by the current authoritative layout.

* **interpolated_rect**
  A visual-only rect derived from `(from_rect → to_rect)` as a function of time.

* **target geometry**
  The authoritative geometry (`to_rect`) used for all non-paint decisions.

* **ghost**
  An engine-owned paint record representing a widget that no longer exists in the layout tree but is still visually transitioning out.

---

## 4. High-Level Flow

For each frame:

1. Routing and input resolution operate on **target geometry**.
2. Layout produces authoritative `to_rect` values.
3. Transition system matches nodes between frames.
4. Transition system evaluates interpolated geometry.
5. Paint uses interpolated geometry (or ghosts) where applicable.
6. When no transitions remain, system becomes a no-op.

---

## 5. Phase Placement (Authoritative)

Layout transitions operate across **strict engine phases**:

```
raw input
→ input fusion
→ routing
→ transition evaluation (pre-layout)
→ layout
→ transition capture (post-layout)
→ paint
→ present
```

No phase reordering is permitted.

---

## 6. Binding Invariants (LAW)

### LT-INV-1 — Target geometry is authoritative

The layout engine’s `to_rect` is the **only geometry allowed** to influence:

* hit-testing
* routing
* focus decisions
* capture decisions
* spatial acceleration structures
* scroll substrate math
* accessibility mapping

**Interpolated geometry is paint-only.**

---

### LT-INV-2 — No layout feedback

Interpolated geometry **must never** be used as input to:

* layout computation
* constraint resolution
* size measurement
* intrinsic sizing
* scroll offset calculation

Layout is a pure function of widget state + constraints + style.

---

### LT-INV-3 — Phase legality

* Pre-layout snapshot capture:

    * may read last-frame geometry
    * may write transition bookkeeping
    * may not mutate widget state

* Transition evaluation:

    * may interpolate geometry
    * may not mutate widget semantic state
    * may not run during layout or paint

* Layout:

    * may not read interpolated geometry

* Paint:

    * may read interpolated geometry
    * may not start, stop, or mutate transitions

---

### LT-INV-4 — Single time authority

All transition evaluation must use **engine frame time** only.

* No `Instant::now()`
* No OS timestamps
* No wall-clock sampling

Time source must be the same as all other engine animations.

---

### LT-INV-5 — Identity matching is strict

Transition matching rules:

* Primary key: **TreeWidgetId**
* Scope: **sibling set under the same parent**
* Matching is deterministic or dropped

Rules:

* Duplicate IDs in a sibling set → affected nodes are excluded
* Missing IDs → excluded
* Parent mismatch → excluded
* No heuristics
* No fuzzy matching

If identity cannot be proven, **no transition occurs**.

---

### LT-INV-6 — Transition state is non-authoritative

* Transition system does not own widget state
* Transition system does not mutate widget state
* Transition state is engine-internal bookkeeping only

---

### LT-INV-7 — Exit transitions require ghosts

A disappearing widget may animate **only if**:

* its last painted geometry is captured
* a ghost paint record is created

Ghost record must include:

* last rect
* clip chain
* paint payload handle (or cached scene fragment reference)

Ghosts are engine-owned and not part of the widget tree.

---

### LT-INV-8 — Ghost lifetime

A ghost is destroyed when **any** of the following occurs:

* its transition completes
* its clip context becomes invalid
* global transitions are disabled
* frame budget enforcement requires eviction (future extension)

No ghost may persist indefinitely.

---

### LT-INV-9 — Clip correctness

* Interpolated paint uses **target clip chain**
* Ghosts use the clip chain captured at creation
* Clip chains must never be recomputed from interpolated geometry

---

### LT-INV-10 — Input coherence during motion

* Routing, capture, focus use **target geometry**
* Hover/pressed visuals may follow interpolated geometry **only if** no contradiction occurs

If contradiction would occur (pointer appears over item visually but is not hit-testable):

> Visuals must snap to target geometry.

Input correctness overrides visual smoothness.

---

### LT-INV-11 — Continuous frame scheduling

If **any** layout transition (including ghosts) is active:

* the engine **must** request continuous frames
* idle throttling must be suspended until completion

---

### LT-INV-12 — Zero cost when idle

When no layout transitions are active:

* no per-frame heap allocation
* no full-tree scans beyond existing layout/paint passes
* transition system must be a fast no-op

---

### LT-INV-13 — Deterministic completion

Transition progress is a pure function of:

```
(start_time, duration, easing, frame_time.now)
```

No frame-rate dependent stepping.

---

## 7. Transition Eligibility Rules

A node may transition only if:

* it existed in the previous frame
* it exists in the current frame
* its identity matches under LT-INV-5
* its layout rect changed

Nodes that appear or disappear use **entry/exit rules**.

---

## 8. Entry Transitions (v1 behavior)

v1 does **not** define entry transitions by default.

* Newly appearing nodes render directly at `to_rect`
* Future RFCs may define optional entry behavior

---

## 9. Exit Transitions (v1 behavior)

* Exiting nodes may animate via ghosts
* Ghosts are paint-only
* Ghosts do not participate in routing or input
* Ghosts respect captured clip chains

---

## 10. Scroll Interaction Semantics

* Transitions operate in **logical (pre-scroll) space**
* Scroll offset is applied **after** interpolation
* Transition system must not modify scroll state
* Scroll virtualization may exclude off-screen nodes from transitions (future RFC)

---

## 11. Performance Contract

* Transition bookkeeping must scale with:

    * number of transitioned nodes
    * not total scene size
* No O(n) scans per frame unless layout already does so
* Buffer reuse is mandatory

---

## 12. Explicit Non-Goals (v1)

This RFC does **not** define:

* durations
* easing curves
* style interpolation
* opacity animation
* transform animation
* widget APIs
* user preferences
* accessibility animation policies

Those are layered on top.

---

## 13. Dependencies (Updated)

Hard dependencies:

* Unified frame timing
* Engine ticker / frame loop
* Stable widget identity
* Layout epochs
* Scene build pipeline

Non-dependencies:

* Style animation system
* Reactive signals
* Widget policy layers

---

## 14. Failure Mode Philosophy

When in doubt:

> **Drop the transition. Never guess.**

Visual smoothness must never compromise correctness, determinism, or input integrity.

---

## 15. Summary

Layout Transitions v1 introduce **visual continuity** without touching **semantic truth**.

They are:

* deterministic
* engine-driven
* identity-strict
* input-correct
* paint-only
* zero-cost when idle

This RFC defines the **law** that all future layout transition behavior must obey.

---

## 16. Implementation Status

* Execution substrate now exists (RFC-HAL-145 execution wiring complete)
* Authorization rules (RFC-HAL-078A) pending implementation
* Conflict resolution laws (RFC-HAL-078B) pending implementation

