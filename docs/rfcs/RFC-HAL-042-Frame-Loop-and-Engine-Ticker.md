# RFC-HAL-042: Frame Loop & Engine Ticker

Status: Draft  
Author: JC / Daedalus  
Depends on: RFC-HAL-032 (Hit-Test Acceleration), RFC-HAL-033 (Input Fusion Layer), RFC-HAL-036 (Input Coalescing)  
Planned follow-ups: RFC-HAL-043/044/045/046

---

## 1. Summary

This RFC defines the **authoritative frame loop** for Halcyon and introduces the **Engine Ticker** as the single source of timing for:

- input fusion (including momentum)
- layout and scene updates
- rendering and presentation
- future timers, throttling, and high-frequency subsystems

The goal is to move from ad-hoc per-example event loops to a **single, well-specified frame contract** that all platforms, examples, and later engine layers must follow.

This RFC does **not** introduce advanced throttling, timers, or multi-threaded rendering. Those are defined in RFC-HAL-043 through RFC-HAL-046 and hook into the frame loop defined here.

---

## 2. Motivation

Right now, examples manually wire:

- `InputFusion::process_raw`
- `InputFusion::update_momentum`
- `InputFusion::flush`
- event routing
- layout + paint
- renderer calls

This leads to:

- subtle differences between examples
- unclear ordering between input, momentum, layout, and rendering
- difficulty introducing global frame-rate control, timers, or a separate UI thread

We need a **single, canonical frame loop** that:

1. Guarantees a stable order of operations per frame.
2. Centralizes time (now/dt) so all subsystems agree.
3. Provides clean extension points for:
   - frame throttling and idle frames (043)
   - a dedicated UI thread (044)
   - triple-buffered scene streaming (045)
   - high-frequency chart scheduler (046)

---

## 3. Requirements & Invariants

### 3.1 Functional requirements

- R1: Every frame has a **single timestamp (`now`)** and a **delta (`dt`)** used across:
  - coalescing / momentum
  - animations (later)
  - scheduling (later)
- R2: Input fusion is always updated in this order:
  1. process all raw input events
  2. update momentum once per frame
  3. flush coalesced events
  4. route fused events to widgets
- R3: Layout and scene building run only when needed but, when they run, they use the **same `now`** as the rest of the frame.
- R4: Rendering and presentation happen **after** routing fused input and layout/scene updates for that frame.

### 3.2 Ordering invariants

Within a single frame:

1. **OS events drain** before any engine work.
2. All **raw → fused input** happens before layout.
3. All **layout** happens before scene build.
4. All **scene build** happens before render.
5. All **GPU work** happens before frame is considered complete.

### 3.3 Safety/consistency invariants

- I1: No subsystem is allowed to call `Instant::now()` for frame logic directly. All time-based decisions must use the `now` from the Engine Ticker.
- I2: `InputFusion::update_momentum` must be called at most **once per frame**.
- I3: No fused events from frame *N* may be delivered in frame *N+1* except those explicitly coalesced and flushed at frame start from the coalescing layer.
- I4: If the renderer reports the window as unfocused, the frame loop may skip GPU work but must still be able to:
  - drain events
  - update input state
  - resume cleanly when focus returns

---

## 4. Design Overview

The frame loop is driven by an **Engine Ticker** which owns:

- the current frame time (`now`)
- the previous frame time (`last_frame_time`)
- the frame delta (`dt`)
- a **frame reason** enum describing why this frame exists (input, redraw, timer, idle, etc.)

At a high level:

```text
while running:
    // 1) Tick time
    tick = engine_ticker.next_frame()

    // 2) Drain platform events → raw input, window events, quit signals
    drain_platform_events()

    // 3) Feed raw input into InputFusion
    input_fusion.process_raw(...)

    // 4) Per-frame momentum and coalescing
    input_fusion.update_momentum(tick.now, &mut fused)
    input_fusion.flush(&mut fused)

    // 5) Route fused events
    event_router.route_input_event(&mut widget_tree, fused_event)

    // 6) If dirty: layout, scene build
    if frame_needs_layout_or_scene:
        layout_tree(...)
        build_scene(...)

    // 7) Render & present (if focused / visible)
    renderer.render_frame(...)

    // 8) Loop; ticker decides when the next frame is allowed (future RFCs)
````

This RFC locks down **what must happen and in what order**, but leaves **how we schedule the next frame** flexible for follow-up RFCs.

---

## 5. Engine Ticker API

### 5.1 Types

```rust
/// Why did we enter a frame?
pub enum FrameReason {
    /// OS requested a redraw (e.g., `RedrawRequested`)
    OsRedraw,
    /// At least one input event was processed since the last frame
    Input,
    /// A timer or animation requested a frame (RFC-HAL-043/046)
    Timer,
    /// Periodic frame produced while idle (e.g., for subtle animations)
    Idle,
    /// Explicit request from engine code (e.g., resize, debug)
    Force,
}

/// Per-frame time snapshot used by all engine subsystems.
pub struct FrameTick {
    pub now: std::time::Instant,
    pub dt: std::time::Duration,
    pub reason: FrameReason,
}
```

### 5.2 EngineTicker responsibilities (in this RFC)

For RFC-042, `EngineTicker` is a **simple, local component**:

* Keeps `last_frame_time` and computes `dt` as `now - last_frame_time`.
* Determines a `FrameReason` based on:

    * whether any input has been seen since last frame
    * whether the OS requested a redraw
    * an optional `force_next_frame` flag (e.g., resize)
* Returns a `FrameTick` for each frame.

It does **not** yet:

* enforce min/max FPS
* run a timer wheel
* manage independent high-frequency clocks

That behavior is added in RFC-HAL-043 and RFC-HAL-046.

### 5.3 Expected minimal interface

```rust
pub struct EngineTicker {
    last_frame_time: Instant,
    pending_reason: FrameReason, // merged reason from previous loop
}

impl EngineTicker {
    pub fn new() -> Self { ... }

    /// Called by the platform loop when something *may* require a frame.
    pub fn notify_reason(&mut self, reason: FrameReason) {
        // merges reasons; Input dominates Idle, etc.
    }

    /// Called once per frame, just before frame processing.
    pub fn next_frame(&mut self) -> FrameTick {
        let now = Instant::now();
        let dt = now - self.last_frame_time;
        let reason = self.pending_reason.take_or_default();
        self.last_frame_time = now;
        FrameTick { now, dt, reason }
    }
}
```

The exact merging priority of reasons is part of RFC-043; for 042 it is enough that:

* `Input` dominates `Idle`
* `OsRedraw` dominates `Idle`
* `Force` dominates everything

---

## 6. Canonical Frame Loop

This section defines the **exact order of operations** within a frame. All platforms and examples must follow this order logically, even if their concrete code is slightly different.

### 6.1 Event drain phase

1. Platform layer (winit) produces events:

    * `WindowEvent::CloseRequested`
    * `WindowEvent::Resized`
    * `WindowEvent::ScaleFactorChanged`
    * `WindowEvent::Focused`
    * pointer / keyboard events
    * `RedrawRequested`

2. Platform adapter converts them to Halcyon events:

    * `RawInputEvent` (for pointer/keyboard, wheel, focus)
    * `HalcyonEvent::Resize`, `HalcyonEvent::ScaleChanged`, etc.
    * engine control events (`ExitRequested`)

3. All platform events for this iteration are drained into:

    * a `Vec<RawInputEvent>`
    * a `Vec<HalcyonEvent>` for non-input engine events
    * a boolean `os_requested_redraw`

4. For every input-related event, the platform adapter also calls:

```rust
engine_ticker.notify_reason(FrameReason::Input);
```

For every OS redraw event:

```rust
engine_ticker.notify_reason(FrameReason::OsRedraw);
```

Resizes and explicit internal requests may call:

```rust
engine_ticker.notify_reason(FrameReason::Force);
```

### 6.2 Frame tick

At the start of the frame loop body:

```rust
let tick = engine_ticker.next_frame();
// tick.now and tick.dt are now the authoritative time for this frame.
```

This `tick` object is passed (or made visible) to any subsystem that needs `now` / `dt`.

### 6.3 Input Fusion phase

For each `raw` in drained raw input:

```rust
input_fusion.process_raw(raw, &mut fused_events);
```

Then per frame:

```rust
input_fusion.update_momentum(tick.now, &mut fused_events);
input_fusion.flush(&mut fused_events);
```

Notes:

* `update_momentum` **must** be called exactly once per frame, before `flush`.
* `flush` must be called before any event routing.
* `flush` is responsible for:

    * emitting coalesced pointer moves
    * emitting coalesced scrolls
    * emitting coalesced drag updates

### 6.4 Event routing phase

For each `event` in `fused_events`:

```rust
event_router.route_input_event(&mut widget_tree, event);
```

This phase may:

* update widget internal state
* request layout or paint invalidation
* start or stop animations (future)
* schedule new timers (future)

The routing phase **must not** perform layout, scene build, or GPU work directly. It only marks state and dirty flags.

### 6.5 Layout and scene phase

After all events have been routed:

1. Query the widget tree and/or engine state to see if layout or scene updates are needed (dirty flags).
2. If yes:

```rust
let constraints = ...; // root constraints from window size
layout_tree(&mut widget_tree, root, constraints, &theme, text_engine);
// layout_tree uses tick.now only if needed for size animations later.

let scene = scene_builder.build(&widget_tree, &theme, text_engine);
// scene_builder uses the layout results and theme.
```

Any animations or future layout-time time-based effects use `tick.now` and/or `tick.dt`.

### 6.6 Render and present phase

If the window is focused or otherwise allowed to render:

```rust
renderer.set_focused(window_is_focused);

if renderer.is_focused() {
    renderer.begin_frame(window_size, scale_factor);
    renderer.render_scene(&scene);
    renderer.end_frame();
}
```

If the window is **not** focused:

* renderer is allowed to skip GPU work entirely, but the frame loop still proceeds so that internal state (input, timers) remains consistent.
* `EngineTicker` may later be integrated with throttling (043) to reduce work when unfocused.

---

## 7. Integration with Existing Systems

### 7.1 InputFusion (RFC-HAL-036)

This RFC formalizes the place of `InputFusion` in the frame:

1. `process_raw` is called **per event** when events are drained.
2. `update_momentum(now, out)` is called **once per frame** with `tick.now`.
3. `flush(out)` is called **once per frame**, **after** `update_momentum`.
4. All fused events are routed before layout / scene.

Existing examples that manually call `update_momentum` and `flush` in their `RedrawRequested` handlers must be migrated to use the Engine Ticker driven frame loop.

### 7.2 Event routing & widget tree

Event routing already exists as:

```rust
event_router.route_input_event(&mut widget_tree, fused);
```

The RFC requires that:

* Routing happens only after all fusion for the frame is complete.
* Routing sets dirty flags instead of doing layout/paint directly.

### 7.3 Renderer & WgpuRenderer focus fix

The earlier Metal focus throttling fix introduced:

* `WgpuRenderer::set_focused(bool)`
* `WgpuRenderer::is_focused()` and early return in `render()` when unfocused

This RFC simply requires that:

* The **render phase** respects these flags.
* The frame loop never blocks on GPU if `is_focused() == false`.

---

## 8. Interaction with Follow-Up RFCs

This RFC intentionally stops short of advanced behavior. The later RFCs plug into the same skeleton:

* **RFC-HAL-043: Frame Timers, Throttling, Idle Frames**

    * Extends `EngineTicker` with:

        * timer wheel or scheduled callbacks
        * min/max FPS logic
        * explicit idle frame scheduling
    * Adds new `FrameReason::Timer` and `FrameReason::Idle` semantics.
* **RFC-HAL-044: Separate UI Thread**

    * Moves this frame loop into a dedicated UI/engine thread.
    * Defines how platform events are forwarded and how shutdown works.
* **RFC-HAL-045: GPU Triple-Buffer Scene Streaming**

    * Splits the render phase so scene build happens on the UI thread and GPU submission on a render thread.
    * Reuses the same `FrameTick` but changes where the scene is consumed.
* **RFC-HAL-046: Unified High-Frequency Scheduler (for charts)**

    * Adds high-frequency sub-tick scheduling inside the same frame envelope.
    * Uses `tick.dt` and timers from 043.

The key point: all of these features build on the **same frame order** defined here. None of them are allowed to reorder:

`events → fusion → routing → layout → scene → render → present`.

---

## 9. Testing Strategy

### 9.1 Unit-level

* Basic `EngineTicker` tests:

    * `dt` non-zero, monotonically advancing
    * `FrameReason` merge rules
* InputFusion conformance:

    * Verify that one call to `update_momentum` + `flush` per frame yields the same events as the existing tests assume.

### 9.2 Integration-level

New example: `examples/frame_loop_debug.rs` (later):

* Logs each frame as:

    * `now`, `dt`, `reason`
    * counts of raw and fused events
    * flags: `did_layout`, `did_scene`, `did_render`

Manual testing:

* rapid scrolling with and without focus
* click / double-click / drag correctness with coalescing on
* alt-tab / cmd-tab focus loss and recovery
* resize behavior (scene and layout recomputed exactly when needed)

---

## 10. Migration Notes

1. **Examples**

    * Replace per-example calls to:

        * `InputFusion::update_momentum(Instant::now(), ...)`
        * `InputFusion::flush(...)`
    * with calls driven by the shared frame loop using `EngineTicker::next_frame()`.

2. **Time usage**

    * Any subsystem currently using `Instant::now()` directly inside the frame loop must instead take `FrameTick` or `now/dt` from the ticker.

3. **Future changes**

    * Once 043–046 are implemented, the core loop will remain the same; only the ticker’s internals and how frames are scheduled will change.
    * The contract defined in Sections 6.1–6.6 must stay stable unless a future RFC explicitly revises it.

---

This RFC becomes the **ground truth** for how a Halcyon frame is produced. Every platform adapter, example, and future scheduling feature must follow this order and timing model.
