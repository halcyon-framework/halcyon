# **RFC-HAL-042 — Frame Loop & Engine Ticker**

**Status:** Draft
**Author:** JC
**Component:** Core Engine
**Depends on:**

* RFC-HAL-030 (Present Mode & Frame Pacing)
* RFC-HAL-033 (Input Fusion Layer)
* RFC-HAL-036 (Input Coalescing & Momentum)
* RFC-HAL-039 (Scene Diff Compression)
* RFC-HAL-115 (Unified Timing & Animation Clock)

---

## **1. Problem Statement**

Halcyon currently uses a decentralized “just call flush before render” pattern scattered across examples.
Subsystems (input fusion, momentum, animations, layout) rely on a conceptual “frame-end” that is **not specified**.

This caused:

* duplicated per-example boilerplate
* inconsistent flush timing
* ambiguous ordering between input → layout → paint
* momentum glued into examples
* no authoritative frame heartbeat
* no centralized animation timing
* no stable redraw invalidation model

The engine requires a **formal, centralized frame loop** that governs all operations.

---

## **2. Goals**

1. Provide a **single authoritative frame tick** for the entire engine.
2. Define the **strict processing order** per frame.
3. Remove all “per-example” boilerplate (update_momentum, flush, etc.).
4. Ensure input, layout, and paint run in deterministic order.
5. Provide a stable point for:

    * coalescing flush
    * momentum integration
    * animations
    * timers
    * scene diff compression
    * widget invalidation
6. Make the frame loop engine-owned, not platform/application-owned.

---

## **3. Non-Goals**

* No changes to the existing widget API.
* No new event types.
* No cross-thread scheduling (future RFC).
* No attempt to do “virtual vs real time” juggling (RFC-HAL-115 handles timing sources).

---

## **4. Engine Loop Overview**

The frame loop introduces a centralized **EngineTicker**, owned by the runtime.

High-level flow:

```
Platform Events  →  RawInput  →  InputFusion
                                 ↓
                         Coalesced/Fused Input
                                 ↓
                           WidgetTree Events
                                 ↓
                        WidgetTree Invalidation
                                 ↓
                         EngineTicker.tick()
                                 ↓
                     Layout → SceneDiff → Paint → Present
```

EngineTicker is invoked:

* when platform sends `RedrawRequested`
* when any subsystem invalidates the tree
* when animations or momentum require another frame

---

## **5. Core Definitions**

### **5.1 EngineTicker**

A struct owned by the runtime, tracking:

* `last_frame_time : Instant`
* `target_frame_time : Duration` (from present mode)
* `needs_redraw : bool`
* `queued_invalidations : Vec<NodeId>`
* `pending_relayout : bool`
* `pending_repaint : bool`

### **5.2 Frame Phases**

1. **Phase 0: Pre-Frame Input Flush**

    * InputFusion.update_momentum()
    * InputFusion.flush()

2. **Phase 1: Event Dispatch**

    * Route all fused events to WidgetTree

3. **Phase 2: Layout Evaluation (if needed)**

    * If widget tree flagged invalid
    * run layout pass

4. **Phase 3: Scene Diff Compression**

    * Diff previous scene graph → compressed command stream

5. **Phase 4: Paint**

    * GPU draw commands

6. **Phase 5: Present**

    * Swapchain present
    * signal frame completion

7. **Phase 6: Tick Scheduling**

    * If animations active OR momentum active OR pending invalidations → schedule another frame
    * Otherwise idle until next input event

---

## **6. Invalidation Model**

Widgets call:

```
ctx.invalidate()
```

Invalidate flags propagate upward to:

* mark affected subtree as requiring layout
* notify EngineTicker that a new frame is needed

Rules:

* Invalidation is **coalesced** per-frame
* Multiple invalidate() calls collapse to a single layout
* Invalidations within the same frame do NOT cause mid-frame layout

---

## **7. Integration Points**

### **7.1 InputFusion Integration**

Momentum and scroll coalescing move **inside** the frame loop:

* The per-example calls (`update_momentum(now, …)`) are removed.
* `EngineTicker::tick()` calls:

```
fusion.update_momentum(frame_now, &mut fused_events)
fusion.flush(&mut fused_events)
```

### **7.2 Animation Clock (RFC-HAL-115)**

EngineTicker calls:

```
animation_clock.update(frame_now)
```

This produces:

* active animations → require relayout or repaint
* finished animations → stop scheduling frames

### **7.3 Scene Diff Compression (RFC-HAL-039)**

After layout:

```
new_scene = widget_tree.build_scene()
diff = scene_diff(old_scene, new_scene)
renderer.apply(diff)
```

This is Phase 3.

### **7.4 Present Mode (RFC-HAL-030)**

EngineTicker selects:

* Mailbox
* FIFO
* Immediate

Ticker respects vsync pacing if present mode requires it.

---

## **8. Detailed Algorithm**

```
fn tick() {
    now = Instant::now();

    // Phase 0: Input Pre-Frame
    input_fusion.update_momentum(now, &mut fused_events);
    input_fusion.flush(&mut fused_events);

    // Phase 1: Route events
    for event in fused_events:
        event_router.route(event)

    // Phase 2: Layout evaluation
    if pending_relayout:
        layout_tree()
        pending_relayout = false
        pending_repaint = true

    // Phase 3: Scene Diff
    if pending_repaint:
        diff = scene_diff(old_scene, new_scene)
        renderer.apply(diff)

    // Phase 4: Paint
    renderer.paint()

    // Phase 5: Present
    renderer.present()

    // Phase 6: Scheduling
    if animation_clock.active() || fusion.is_momentum_active() || pending_relayout:
        request_redraw()
}
```

---

## **9. Platform Hooks**

### **Required Platform Responsibilities**

1. Deliver input events to Halcyon → no change
2. Call `EngineTicker.request_redraw()` when Halcyon asks
3. Call `EngineTicker.tick()` inside Winit’s `RedrawRequested`

Examples no longer contain:

```
update_momentum()
flush()
```

This moves entirely into the engine.

---

## **10. Migration Steps**

### **Engine**

* Add `EngineTicker` struct
* Integrate it with existing runtime loop
* Move input fusion frame-end logic from examples into ticker
* Connect scene diff + paint sequence
* Integrate animation clock
* Add scheduling logic

### **Examples**

* Remove momentum logic
* Remove flush logic
* Replace with:

```
event_loop.run(move |event| {
    match event {
        RedrawRequested => ticker.tick()
        ...
    }
})
```

### **InputFusion**

* update_momentum() now engine-owned
* flush() called automatically inside ticker

---

## **11. Future RFCs**

This RFC opens doors for:

* RFC-HAL-043: Frame Timers, Throttling, Idle Frames
* RFC-HAL-044: Separate UI Thread
* RFC-HAL-045: GPU Triple-Buffer Scene Streaming
* RFC-HAL-046: Unified High-Frequency Scheduler (for charts)

---

## **12. Summary**

RFC-HAL-042 establishes:

* a **single authoritative engine frame**
* deterministic ordering
* integration point for all time-dependent subsystems
* removal of example-level hacks
* proper home for momentum, animation, coalescing flush
* foundational structure for future timing and threading RFCs

This RFC finally gives Halcyon the **spine** it was missing.
