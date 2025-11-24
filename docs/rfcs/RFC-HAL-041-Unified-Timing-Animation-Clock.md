# **RFC-HAL-115 — Unified Timing / Animation Clock**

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
* No global “frame time” identity

This creates **desynchronization**, such as:

* cursor jitter when UI lags,
* animations running too fast/slow during resize stalls,
* scroll inertia stuttering due to mismatched timestamps,
* inconsistent drag interaction timing,
* “double-click” firing inconsistently at high FPS,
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
    /// Monotonic, ever-increasing timestamp since app start
    t: Duration,

    /// Time delta between the last two frames
    dt: Duration,

    /// High-precision float seconds (for GPU and easing math)
    dt_secs: f32,
}
```

Only **one component** in the whole engine computes this.

That component is:

```
AppClock
```

The `AppClock` produces a fresh `FrameTime` once per frame *before* layout/paint.

---

# **4. Precise Update Sequence**

Every rendering cycle:

```
1. Winit event loop wakes the app
2. Renderer acquires next frame
3. AppClock updates the timestamp
4. Input coalescing layer consumes dt
5. Widgets perform event handling using AppClock::frame_time()
6. Layout
7. Paint
8. Render
```

Every part of the pipeline receives the **same `t` and `dt`**.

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
event.timestamp = clock.t
```

or

```
let dt = clock.dt_secs;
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

## **6.2 Input Coalescing (RFC-HAL-110)**

Uses `dt` to merge high-frequency events.

## **6.3 Frame Pacing (RFC-HAL-104)**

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

# **8. AppClock Implementation**

```
pub struct AppClock {
    last: Instant,
    pub frame: FrameTime,
}
```

### On each frame start:

```
let now = Instant::now();
let dt = now - self.last;
self.last = now;

self.frame.t += dt;
self.frame.dt = dt;
self.frame.dt_secs = dt.as_secs_f32();
```

### During entire frame:

* `clock.frame` is immutable.
* No recalculation.

### Guarantees:

* Consistent values across all subsystems
* No drift
* No jitter from multi-sample timestamp calls
* One source of truth

---

# **9. Event Timestamp Model**

Winit timestamps are ignored except as fallback.

Halcyon overrides them:

```
PointerEvent.timestamp = clock.t
```

Same for keyboard, wheel, gesture events.

---

# **10. Required Invariants**

### Invariant 1 — Clock Updated Before Layout

Before each frame’s layout run, AppClock must be updated exactly once.

### Invariant 2 — No Other Timing Sources Allowed

Any attempt to read Instant directly is considered a bug.

### Invariant 3 — Duration Conversions Go Through FrameTime

Never compute your own dt.

### Invariant 4 — Animations Use dt_secs Only

No integer durations inside easing math.

### Invariant 5 — Physics-Motion Code Uses Soft Clock Only

Scroll inertia must be stable across frame spikes.

---

# **11. Implementation Checklist**

### Core

* [ ] Add `AppClock` in `core/app.rs`
* [ ] Add `FrameTime` struct
* [ ] Add `App::update_clock()` call at start of every frame
* [ ] Expose `clock.frame()` to all subsystems

### Input

* [ ] Update all `Event` structs to store internal timestamps
* [ ] Replace all timestamp logic with `clock.t`
* [ ] Integrate with Input Coalescing (RFC-HAL-110)

### Animation

* [ ] Create `AnimationDriver` using `clock.frame.dt_secs`
* [ ] Ensure predictable easing

### Renderer

* [ ] Synchronize frame pacing with `clock.dt`

### Widgets

* [ ] TextField caret blink uses `t`
* [ ] ScrollArea inertia uses `dt`
* [ ] Tooltip delays use `t`
* [ ] Button long-press logic uses `t`

---

# **12. End**

This RFC unifies **the entire timing system** under one deterministic, monotonic clock — eliminating jitter, stutter, desync, and timestamp fragmentation.
It is the **final pillar** that makes Halcyon’s event/input/animation model coherent and production-grade.

