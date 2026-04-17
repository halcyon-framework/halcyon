# SPEC-HAL-021: Animations & Transitions Engine

**Author:** JC
**Date:** 2025-12-27
**Status:** Draft (Proposed rewrite)
**Layer:** Core runtime utility (time-driven value interpolation)
**Scope:** Value interpolation, easing, transition helpers, screen transition layer integration
**Depends on:** SPEC-HAL-001, SPEC-HAL-002, SPEC-HAL-042, SPEC-HAL-043
**Explicitly does NOT depend on:** SPEC-HAL-131A/B (scroll/virtualization), input fusion, gesture arbitration
**Non-goals:** gesture physics, inertia, momentum, scroll behavior, structural tree mutation, layout policy, final animation storage strategy (typed timelines, enum storage, or monomorphized registries)

---

## 1. Purpose

Halcyon needs subtle, deterministic motion for readability and UI clarity:

* hover fades
* small scale/alpha transitions
* panel expand/collapse visuals
* screen push/pop transitions
* transient highlights (blink/fade)

This SPEC defines a minimal animation subsystem that:

* is trading-safe
* never owns authoritative state
* never introduces a second scheduler/timebase
* is pure utility: “value over time”

---

## 2. Architectural Positioning

**Animation is a consumer of time, not a producer of frames.**

* Time authority: engine ticker / frame timing (SPEC-HAL-043)
* Phase authority: frame phases in the Constitution (SPEC-HAL-002)
* Ownership authority: App/WidgetTree ownership model (SPEC-HAL-001)

The animation system is an engine-owned runtime component. Widgets may start/stop animations, but animations never “run the engine”.

---

## 3. Binding Invariants (Constitution-grade)

These invariants are the contract. Any future feature that violates them requires a new SPEC (or constitutional amendment if it crosses SPEC-HAL-002 boundaries).

### ANIM-INV-1: Non-Ownership of Authoritative State

The animation system MUST NOT own or mutate authoritative engine state, including:

* scroll state (offset/anchor/content extent)
* focus state
* selection state
* navigation stack
* widget tree structure
* layout constraints, layout cache ownership, or layout policy

Animation outputs are values; ownership remains with the caller’s state.

### ANIM-INV-2: No Gesture / No Physics

The animation system MUST NOT implement, emulate, or encode gesture lifetimes or physics:

* inertia, momentum, velocity, friction, decay
* gesture start/update/end lifetimes
* input arbitration or priority

Gestures and scroll are handled elsewhere. Animation is not a gesture engine.

### ANIM-INV-3: Single Time Authority

The animation system MUST use only the engine’s monotonic time source (ticker time from SPEC-HAL-043).
It MUST NOT:

* spawn threads
* sleep
* create OS timers
* schedule frames
* create a competing clock

### ANIM-INV-4: Phase-Safe Snapshot Consumption

Timeline update occurs at a phase boundary chosen by the engine (pre-layout for the frame).
After layout begins, animation state is read-only for the remainder of the frame.
Renderer MUST NOT query or mutate animation state.

### ANIM-INV-5: Identity Through IDs, Not References

Animation handles MUST be ID-based.
They MUST NOT store references to widgets, nodes, or tree structures across frames.

### ANIM-INV-6: No Structural Effects

Animations MUST NOT cause structural changes:

* no insert/remove/reparent
* no realization/virtualization side-effects
* no triggering extra layout passes directly

Animations may only affect visual properties that are already legal to vary per frame.

### ANIM-INV-7: Determinism

Given identical:

* start value
* end value
* easing
* duration
* start timestamp
* query timestamp
  the output MUST be identical.
  No frame-rate dependence, no accumulated drift.

### ANIM-INV-8: Opt-In Only

No implicit or global animation is permitted.
Animations occur only when explicitly started by code.

### ANIM-INV-9: Allocation Discipline

Per-frame timeline update MUST NOT allocate.
Starting/stopping animations MAY allocate depending on implementation, but the intended path is: no allocations after warm-up.

### ANIM-INV-10: Neutral Visual State at Mount

All animation-backed visual state MUST be initialized to neutral values at widget mount time.

Specifically:
* Cached animation values (hover_t, pressed_t, etc.) MUST be zeroed
* Animation handles MUST be cleared (set to None)
* No widget may render non-neutral visuals before first input event

This invariant:
* Forbids relying on paint or first input to "correct" initial state
* Prevents startup visual contamination (e.g., white buttons appearing hovered)
* Applies to all widgets with animation-backed visuals

Enforcement: Widgets with animation state MUST implement `on_mount()` to reset all animation caches to neutral.

---

## 4. Concepts

### 4.1 Animation = value interpolation over time

An animation is defined by:

* start value `from`
* end value `to`
* duration
* easing curve
* start timestamp

### 4.2 Timeline = engine-owned registry of active animations

The Timeline:

* stores active animations
* advances them based on `now`
* makes current values queryable by handle
* retires finished animations

Timeline is not exposed as a global singleton. It is owned by the engine runtime.

### 4.3 Handles = ID references to active animations

Widgets retain handles in their own internal state (WidgetTree state) if they want to keep querying.

---

## 5. Data Model

### 5.1 AnimationId / Handle

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AnimationId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TransitionHandle {
    pub id: AnimationId,
}
```

### 5.2 Easing

```rust
#[derive(Clone, Copy, Debug)]
pub enum Easing {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    CubicBezier { p1: (f32, f32), p2: (f32, f32) },
}
```

### 5.3 Interpolatable

```rust
pub trait Interpolatable: Clone {
    fn lerp(a: &Self, b: &Self, t: f32) -> Self;
}
```

Required implementations (minimum):

* `f32`
* `f64`
* `Vec2` (Halcyon’s vector type)
* `Color` (linear-space interpolation)

---

## 6. Timeline API (Minimal)

```rust
pub struct Animation<T> {
    pub from: T,
    pub to: T,
    pub duration: f32, // seconds, > 0
    pub easing: Easing,
    pub start_time: f64, // monotonic seconds
}

pub struct Timeline {
    next_id: u64,
    active: Vec<ActiveAnimation>, // internal typed storage
}

impl Timeline {
    pub fn start<T: Interpolatable + 'static>(&mut self, anim: Animation<T>) -> TransitionHandle;

    pub fn cancel(&mut self, handle: TransitionHandle);

    pub fn update(&mut self, now: f64);

    pub fn get<T: Interpolatable + 'static>(&self, handle: TransitionHandle) -> Option<T>;

    pub fn is_active(&self, handle: TransitionHandle) -> bool;
}
```

Notes:

* `update(now)` is called by the engine once per frame at the designated phase boundary.
* `get(handle)` is read-only and returns a value snapshot.
* Finished animations are removed during `update`.
* If a handle is queried after completion, `get` returns `None`.

---

## 7. Engine Integration

### 7.1 Frame ordering

The engine already owns time and frame loop (SPEC-HAL-043). The animation engine plugs in as a passive step:

```
tick(now):
    run_due_timers(now)            // SPEC-HAL-043
    decide_frame(now)              // SPEC-HAL-043
    (if frame allowed)
        timeline.update(now_secs)  // SPEC-HAL-021
        apply_deferred_mutations() // SPEC-HAL-002 Phase 2
        rebuild()                  // Phase 3
        layout()                   // Phase 4
        scene_build()              // Phase 5
        render()                   // Phase 6
```

Key rule: timeline update happens before layout so that layout/paint see stable values for the frame (ANIM-INV-4).

### 7.2 Where Timeline lives

Timeline is stored in the engine runtime (AppRunner / runtime object).
Widgets do not own a Timeline instance. They only store handles and cached values.

---

## 8. Widget Usage Pattern

### 8.1 Widget stores only values and handles

Example state:

```rust
struct ButtonState {
    hover_t: f32, // 0..1 cached value for rendering
    hover_anim: Option<TransitionHandle>,
}
```

### 8.2 Start / replace animation (hover)

On pointer enter:

* start animation from current cached value to 1.0
* store handle
* request redraw (normal invalidation path)

On pointer leave:

* start animation from current cached value to 0.0
* store new handle

### 8.3 Value refresh during frame

During rebuild or paint prep (where widget reads runtime services), the widget may do:

* if it has a handle and Timeline returns a value, update cached `hover_t`
* otherwise clear handle

**The widget never computes time.**
It simply consumes the interpolated value snapshot.

---

## 9. Screen Transitions

### 9.1 TransitionLayer widget

A TransitionLayer wraps another widget tree (screen root) and applies:

* alpha fade
* translation
* scale
  based on a single `progress` value `0..1`.

```rust
struct TransitionLayer {
    progress: f32, // derived from Timeline handle
    // child widget
}
```

### 9.2 Navigation integration

Navigation remains event-driven and applied via deferred mutation (SPEC-HAL-002).
Transitions do not change navigation semantics. They only change visuals.

A push/pop sequence:

* engine initiates transition progress animation
* screen stack mutation remains constitutionally correct
* visual layer blends old/new screen during the transition window

This SPEC only defines the motion tool; navigation policy remains elsewhere.

---

## 10. What This SPEC Explicitly Does NOT Do

### 10.1 No scroll inertia

Scroll inertia is not desired and not implemented here.
Any smoothness for scrolling comes from:

* the OS delivering scroll deltas smoothly (trackpad, touchpad)
* Halcyon applying deltas deterministically per event/tick
* optional stable per-frame integration inside the scroll subsystem (not here)

This SPEC will not create conflicting scroll behavior.

### 10.2 No implicit animations

No “animate all layout changes”.
No “auto tween between states”.
No theme-driven motion defaults.

### 10.3 No scheduler

Timeline does not wake the engine. It does not request frames directly.
Frame emission is governed by SPEC-HAL-043.

---

## 11. Performance Requirements

* Timeline update is O(active animations).
* No allocations during `update`.
* Typical active animations count should remain small (<100).
* Easing evaluation must be constant time.
* Cubic bezier evaluation should be efficient and deterministic.

---

## 12. Implementation Checklist

### Core

* Add `Timeline`, `AnimationId`, `TransitionHandle`
* Add `Interpolatable` implementations: `f32`, `f64`, `Vec2`, `Color`
* Implement `Easing` evaluation

### Engine wiring

* Store Timeline in runtime
* Call `timeline.update(now)` at the defined frame phase boundary (pre-layout)
* Ensure no renderer access to Timeline

### Minimal demo / proof

* Hover fade button (alpha)
* Panel expand/collapse (height or scale)
* Screen push transition (fade + slide)

---

## 13. Deferred Design Constraints (Binding)

This section documents **known, deferred design concerns** that are explicitly accepted for the current implementation scope but are **non-final**. These constraints are binding—they cannot be silently bypassed or "grown into" without explicit SPEC amendment.

### 13.1 Current Storage Strategy: Type-Erased (Any + TypeId)

The current Timeline implementation uses **type-erased storage** via `Box<dyn Any>` with `TypeId` discrimination. This approach:

* **Is accepted** for the current scope (visual, per-widget value interpolation)
* **Is explicitly non-final** and known to have limitations
* Requires runtime type checks on every `get<T>()` call
* Prevents compile-time type safety for animation retrieval
* May have performance implications at scale

### 13.2 Hard Triggers Requiring Storage Redesign

The following scenarios **REQUIRE** revisiting the storage design via an SPEC-HAL-021 amendment **before implementation**:

1. **Layout-affecting animations** — Animations that influence widget size, position, or constraints
2. **Scale beyond O(100) concurrent animations** — Performance-critical scenarios requiring more than ~100 simultaneous animations
3. **Cross-widget animation reuse or sharing** — Animations consumed by multiple widgets or shared animation state
4. **Public animation APIs** — Exposing animation types or Timeline access to external crates
5. **Large payload types** — Animations carrying types larger than typical primitives (f32, Color, Point)
6. **Lifecycle/ownership-affecting animations** — Animations that influence widget mount/unmount, realization, or ownership transfer

### 13.3 Forbidden Extension Pattern

**Extending animation behavior beyond visual, per-widget value interpolation without addressing storage strategy is FORBIDDEN.**

Any expansion must:

1. Identify which trigger(s) from §13.2 apply
2. Propose a storage strategy (typed timelines, enum storage, monomorphized registries, or other)
3. Amend SPEC-HAL-021 with the chosen approach
4. Implement only after amendment approval

This constraint ensures the type-erased approach does not silently become load-bearing for use cases it was never designed to support.

---

## 14. Acceptance Criteria

SPEC-HAL-021 is satisfied when all are true:

1. Timeline exists and is engine-owned.
2. Widgets can start an animation and receive interpolated values by handle.
3. No gesture concepts exist in the animation module.
4. Timeline update is phase-safe and allocation-free per frame.
5. Screen transitions can be expressed as a wrapper layer consuming a `progress` value.
6. No scroll inertia, no physics, no hidden scheduler.

### 14.1 Mandatory Amendment Gate

Any expansion of animation scope beyond visual, per-widget value interpolation **requires an explicit amendment to SPEC-HAL-021 addressing storage strategy** (see §13). This gate is automatic—reviewers must reject changes that trigger §13.2 conditions without a corresponding SPEC amendment.

---

## 15. Authoritative Statement

**AUTH-021:**
Halcyon animations are a deterministic value interpolation utility, driven by the engine’s monotonic time, consuming no ownership of authoritative state, and producing only frame-stable value snapshots for visual presentation.

---
