# **RFC-HAL-041 — Unified Timing / Animation Clock**

**Author:** Daedalus
**Date:** 2025-11-24
**Status:** Draft
**Scope:** Timing, Input, Animation, Frame Pacing
**Purpose:** Define a **single, global, deterministic, monotonic time source** used for *all* time-dependent systems in Halcyon: animations, throttling, input coalescing, frame pacing, double-click logic, fling/scroll inertia, chart interactions, and interpolation. Remove all ad-hoc timestamps. Prevent drift, jitter, stutter, and timing desyncs across systems.

---

# **1. Problem Statement**

Right now Halcyon has no unified timing model.
Different subsystems implicitly rely on:

* `Instant::now()` in many places
* Winit timestamps for pointer events
* Internal counters for animations
* Manual deltas for scroll inertia
* Ad-hoc logic for double-click detection
* Renderer frame pacing logic separate from input timing
* No global "frame time" identity

This creates **desynchronization**, such as:

* cursor jitter when UI lags,
* animations running too fast/slow during resize stalls,
* scroll inertia stuttering due to mismatched timestamps,
* inconsistent drag interaction timing,
* "double-click" firing inconsistently at high FPS,
* chart zoom behavior becoming unstable at high DPI.

Trading UI absolutely requires **stable, unified time**.

---

# **2. Core Design Goal**

Halcyon must use:

```
ONE CLOCK
ONE TIMESTAMP PER FRAME
ONE DELTA PER FRAME
```

Everything else — all animations, all inertial scrolls, all double-click logic, all throttling, all fusion layers — derive from these values.

No subsystem calls `Instant::now()` on its own.

---

# **3. The Unified Clock Model**

The clock consists of **three values** updated every frame:

```
struct FrameTime {
    /// Monotonic timestamp for this frame
    now: Instant,

    /// Time delta between the last two frames
    dt: Duration,

    /// Frame index (monotonically increasing)
    frame_index: u64,
}
```

To obtain float seconds for animation/easing math:

```
dt_secs = frame_time.dt.as_secs_f32()
```

**Note:** There is no `dt_secs` field in `FrameTime`. Systems that need float seconds must call `.as_secs_f32()` on the `Duration`.

Only **one component** in the whole engine computes this.

That component is:

```
EngineTicker
```

The `EngineTicker` produces a fresh `FrameTime` once per frame *before* layout/paint.

---

# **4. Precise Update Sequence**

Every rendering cycle:

```
1. Winit event loop wakes the app
2. Renderer acquires next frame
3. EngineTicker updates the timestamp (begin_frame)
4. Input coalescing layer consumes dt
5. Widgets perform event handling using frame_time
6. Animation Tick (global animation update phase)
7. Layout
8. Paint
9. Render
```

Every part of the pipeline receives the **same `now` and `dt`**.

---

# **5. Death to `Instant::now()`**

The following uses are banned:

* In pointer handlers (`PointerMoveEvent`)
* In click detection
* In gesture recognition (drag, flick)
* In animations (scroll inertia, opacity, transitions)
* In chart interactions (zoom momentum)
* In diffing (change detection)
* In layout (timeouts, debouncing)

These become:

```
event.timestamp = frame_time.now
```

or

```
let dt_secs = frame_time.dt.as_secs_f32();
```

No more direct timestamp calls.

---

# **6. Clock Responsibilities**

## **6.1 Core timing for the entire UI**

* Animation progression
* Scroll momentum
* Fling physics
* Cursor blink
* Focus caret animation
* Tooltip delay
* Long-press detection
* Double-click & triple-click windows
* Continuous pointer repeat

## **6.2 Input Coalescing (RFC-HAL-036)**

Uses `dt` to merge high-frequency events.

## **6.3 Frame Pacing (RFC-HAL-030)**

Ensures stable frame rhythm.

## **6.4 Animation Scheduler (Action System)**

Simple, deterministic, no jitter.

---

# **7. Clock Types (Soft vs Hard)**

We define two timing domains:

### **Soft Clock (UI Clock)**

Driven by actual frame dt, used for all user-visible animations.

Behaves like:

* Faster FPS → smoother
* Lower FPS → dt increases → animation catches up smoothly

### **Hard Clock (Physical Time Source)**

Monotonic, but used only for:

* double-click windows
* drag-hold thresholds
* timeout filters
* input gating

Everything else stays on *Soft Clock*.

This prevents visibly inconsistent animation speeds when FPS fluctuates.

---

# **8. Consumption Rules**

All subsystems obtain timing exclusively through:

```
frame_time.now           // Instant - current frame timestamp
frame_time.dt            // Duration - time since last frame
frame_time.dt.as_secs_f32()  // f32 - float seconds for animation math
```

**No widget, renderer, or subsystem is allowed to call `Instant::now()` for frame-time-relative calculations.**

The frame loop guarantees a single `dt` per frame. All animation systems use:

```
dt_secs = frame_time.dt.as_secs_f32()
```

---

# **9. Widget Animation Prohibition**

**Widgets must not perform animation, smoothing, or momentum inside event handlers.**

All time-based progression is executed by the frame loop's global **Animation Tick** phase (see RFC-HAL-042 Section 6.5).

Widgets express only the **target state** (e.g., scroll target offset). The Animation Tick updates **visual state** globally each frame.

This ensures:

* Consistent animation timing across all widgets
* No per-widget `Instant::now()` calls
* Deterministic frame behavior
* Centralized animation control

---

# **10. EngineTicker Implementation**

```
pub struct EngineTicker {
    last_frame_time: Instant,
    frame_index: u64,
}
```

### On each frame start:

```
let now = Instant::now();
let dt = now - self.last_frame_time;
self.last_frame_time = now;
self.frame_index += 1;

FrameTime { now, dt, frame_index }
```

### During entire frame:

* `frame_time` is immutable.
* No recalculation.

### Guarantees:

* Consistent values across all subsystems
* No drift
* No jitter from multi-sample timestamp calls
* One source of truth

---

# **11. Event Timestamp Model**

Winit timestamps are ignored except as fallback.

Halcyon overrides them:

```
PointerEvent.timestamp = frame_time.now
```

Same for keyboard, wheel, gesture events.

---

# **12. Required Invariants**

### Invariant 1 — Clock Updated Before Layout

Before each frame's layout run, EngineTicker must be updated exactly once.

### Invariant 2 — No Other Timing Sources Allowed

Any attempt to read Instant directly is considered a bug.

### Invariant 3 — Duration Conversions Go Through FrameTime

Never compute your own dt.

### Invariant 4 — Animations Use dt.as_secs_f32() Only

No integer durations inside easing math.

### Invariant 5 — Physics-Motion Code Uses Soft Clock Only

Scroll inertia must be stable across frame spikes.

### Invariant 6 — No Per-Widget Animation in Event Handlers

All smoothing/animation happens in Animation Tick phase, not inside widget code.

---

# **13. Implementation Checklist**

### Core

* [x] Add `EngineTicker` in `core/app.rs`
* [x] Add `FrameTime` struct
* [x] Add `EngineTicker::begin_frame()` call at start of every frame
* [x] Expose `frame_time` to all subsystems

### Input

* [ ] Update all `Event` structs to store internal timestamps
* [ ] Replace all timestamp logic with `frame_time.now`
* [ ] Integrate with Input Coalescing (RFC-HAL-036)

### Animation

* [ ] Create Animation Tick phase in frame loop
* [ ] Ensure predictable easing using `dt.as_secs_f32()`

### Renderer

* [ ] Synchronize frame pacing with `frame_time.dt`

### Widgets

* [ ] TextField caret blink uses `now`
* [ ] ScrollArea inertia uses Animation Tick phase
* [ ] Tooltip delays use `now`
* [ ] Button long-press logic uses `now`

---

# **14. End**

This RFC unifies **the entire timing system** under one deterministic, monotonic clock — eliminating jitter, stutter, desync, and timestamp fragmentation.
It is the **final pillar** that makes Halcyon's event/input/animation model coherent and production-grade.
