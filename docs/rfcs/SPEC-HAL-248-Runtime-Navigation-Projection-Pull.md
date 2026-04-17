# SPEC-HAL-248: Runtime Navigation Projection Pull Contract

**Status:** Binding
**Series:** SPEC-HAL (Navigation / Runtime)
**Layer:** Runtime Frame Loop / Projection Consumption
**Authority Owner:** Runtime Glue (frame loop in `App::run_ui_loop`)
**Depends On:** SPEC-HAL-233, SPEC-HAL-234, SPEC-HAL-235, SPEC-HAL-236, SPEC-HAL-237, SPEC-HAL-246, SPEC-HAL-247

---

## 1. Purpose

This SPEC codifies the runtime navigation projection pull pipeline as implemented in the frame loop.

Navigation state is produced by NavigationHost and translated into compositor surface mutations by NavigationSurfaceOrchestrator. Rendering code requires a stable, per-frame snapshot of this state. The projection pull pipeline bridges these two worlds: it reads orchestrator state, resolves surface identifiers through the compositor, and deposits the result in ScreenHost for render consumption.

This SPEC documents existing behavior. It introduces no new features, no alternative designs, and no extensibility points.

ScreenHost is the sole runtime consumer of projection data because:
- It is a permanent runtime resident (SPEC-HAL-247).
- It is navigation-agnostic — it imports zero navigation types.
- It is the root widget of the widget tree, positioned at the boundary between navigation authority and rendering.
- It already exists as the mount point for screen and modal subtrees.

No other widget, system, or subsystem observes NavigationProjection at runtime.

---

## 2. Runtime Role of ScreenHost

ScreenHost is:
- A permanent runtime resident that lives for the duration of the application window.
- The root widget of the widget tree.
- A projection sink: it receives `ProjectedSurfaceView` and stores it for render consumption.
- Navigation-agnostic: it imports only `crate::compositor::ProjectedSurfaceView`. Zero navigation imports.

ScreenHost does not know:
- That NavigationHost exists.
- That NavigationSurfaceOrchestrator exists.
- That NavigationRootRegistry exists.
- What navigation path is active.
- Which surface is "active" in navigation terms (it stores `active_surface` as an opaque `Option<SurfaceId>` received from the compositor).
- Whether overlays are open.
- What focus routing decided (it stores `focused_surface` as an opaque `Option<SurfaceId>`).
- Whether the current frame's projection differs from the previous frame's.

ScreenHost's projection-related API consists of exactly two methods:
- `set_projected_view(view: ProjectedSurfaceView)` — called by runtime glue once per frame.
- `projected_view() -> Option<&ProjectedSurfaceView>` — called by rendering code to read current frame state.

---

## 3. Projection Pull Sequence (Normative)

The projection pull occurs in the frame loop (`App::run_ui_loop`), at step 7.5, between navigation queue processing (step 7) and view rebuild (step 8). The sequence is:

**Step 1.** Runtime glue calls `NavigationSurfaceOrchestrator::project()`. This is a read-only operation (INV-246-06). It returns an owned `NavigationProjection` containing `navigation_surfaces`, `active_surface`, `overlay_surfaces`, and `focused_surface` as compositor `SurfaceId` values.

**Step 2.** Runtime glue calls `Compositor::apply_projection()`, passing all four fields from the `NavigationProjection`. This is a read-only operation. The compositor resolves `SurfaceId` values to `SurfaceDescriptor` records and returns an owned `ProjectedSurfaceView`. No compositor state is mutated.

**Step 3.** Runtime glue writes the `ProjectedSurfaceView` into ScreenHost via `set_projected_view()`. This replaces any previously stored view. ScreenHost now holds the current frame's render-visible navigation state.

**Step 4.** No other system, widget, or subsystem observes the `NavigationProjection` or the `ProjectedSurfaceView` during or after this sequence. ScreenHost is the terminal sink.

The runtime glue function that executes this sequence is `pull_navigation_projection()`. It accesses ScreenHost through the widget tree via `widget_tree.node_mut(screen_host_node)` and downcast to `ScreenHost`.

---

## 4. Authority Ownership Table

| Concern | Sole Authority Owner | ScreenHost Role |
|---|---|---|
| Navigation path resolution | NavigationHost | None |
| Surface lifecycle (create/destroy) | NavigationSurfaceOrchestrator | None |
| Focus routing | NavigationSurfaceOrchestrator (SPEC-HAL-235) | None |
| Overlay composition | NavigationSurfaceOrchestrator (SPEC-HAL-236) | None |
| Surface identity resolution | Compositor (SurfaceStack) | None |
| Projection data shape | NavigationProjection (SPEC-HAL-246) | None |
| Projection consumption | ScreenHost | Sole consumer |
| Rendering of projection data | Rendering code reading ScreenHost | Reader only |

No authority is shared. No authority is delegated to ScreenHost beyond storage and retrieval.

---

## 5. Binding Invariants

**INV-248-01: Pull-Only Consumption.**
ScreenHost receives projection data exclusively through `set_projected_view()` called by runtime glue. ScreenHost never initiates a pull. ScreenHost never queries the orchestrator, compositor, or any navigation system.

**INV-248-02: Zero Authority.**
The `ProjectedSurfaceView` stored in ScreenHost has zero authority. Reading it causes no state change in any system. Writing it causes no state change outside ScreenHost's own `projected_view` field.

**INV-248-03: No Navigation Inference.**
ScreenHost does not infer navigation state from projection data. It does not compare `active_surface` across frames. It does not derive focus from surface ordering. It does not interpret `overlay_surfaces` as modal state. It stores and returns exactly what it receives.

**INV-248-04: Sole Consumer.**
ScreenHost is the only widget that stores `ProjectedSurfaceView`. No other widget, layout node, event handler, or rendering subsystem holds or receives `ProjectedSurfaceView`. The runtime glue writes to exactly one ScreenHost instance per frame.

**INV-248-05: Per-Frame Replacement.**
Each projection pull replaces the previous `ProjectedSurfaceView` entirely. No accumulation occurs. No diff is computed. No history is retained. The stored value after `set_projected_view()` is always the most recent call's argument.

**INV-248-06: Frame Reconstructibility.**
The projection pull sequence can be executed at any time, any number of times per frame, with identical results given identical orchestrator and compositor state. No timing assumption exists. No frame counter is consulted. No prior projection is required to compute the current one.

**INV-248-07: Zero Navigation Imports.**
ScreenHost's source file imports zero types from `crate::model::navigation_host`, `crate::core::navigation_orchestrator`, or any navigation module. Its only projection-related import is `crate::compositor::ProjectedSurfaceView`.

**INV-248-08: Headless Operation.**
The projection pull pipeline functions without a renderer, window, or event loop. `NavigationSurfaceOrchestrator::project()`, `Compositor::apply_projection()`, and `ScreenHost::set_projected_view()` are all headless-capable. Integration tests exercise this pipeline without any windowing system.

---

## 6. Forbidden Patterns

**FP-248-01: Push-Based Projection.**
Projection must not be delivered to ScreenHost through callbacks, events, observers, subscriptions, channels, or any mechanism other than direct method call from runtime glue. ScreenHost must not register for projection updates.

**FP-248-02: Event or Observer Models.**
No system may emit events when projection changes. No system may subscribe to projection changes. The pull model is the only model.

**FP-248-03: Projection Caching.**
Runtime glue must not cache `NavigationProjection` or `ProjectedSurfaceView` across frames. Each frame pulls fresh. ScreenHost must not compare the incoming view with the previous view. No dirty-checking is permitted.

**FP-248-04: Widget-Level Navigation Reads.**
No widget other than ScreenHost may read projection data. Widgets must not hold references to `NavigationProjection`, `ProjectedSurfaceView`, orchestrator, or compositor projection methods. Rendering code reads `ScreenHost::projected_view()` through the widget tree; individual widgets do not.

**FP-248-05: ScreenHost Inferring Focus or Active Surface.**
ScreenHost must not determine focus from `navigation_surfaces` ordering. ScreenHost must not determine active surface from `overlay_surfaces` presence. ScreenHost stores `focused_surface` and `active_surface` as received. These are opaque identifiers to ScreenHost.

**FP-248-06: NavigationProjection Exposure Outside Runtime Glue.**
`NavigationProjection` (the orchestrator-produced struct) must not be passed to widgets, stored in the widget tree, or exposed through any API accessible to rendering or layout code. Only runtime glue handles `NavigationProjection`. Widgets see only `ProjectedSurfaceView`.

**FP-248-07: Retained Surface Identity.**
ScreenHost must not store `SurfaceId` values as retained state across frames. The `projected_view` field is replaced wholesale each frame. No surface identity tracking, comparison, or animation state is derived from stored `SurfaceId` values within ScreenHost.

**FP-248-08: Multiple Projection Consumers.**
No second consumer of `ProjectedSurfaceView` may be introduced. The pipeline terminates at ScreenHost. Adding a second storage point for projection data is a violation of this SPEC.

---

## 7. Headless and Determinism Guarantees

The projection pull pipeline is deterministic:
- Given identical `NavigationSurfaceOrchestrator` state and identical `Compositor` state, `project()` returns identical `NavigationProjection` (INV-246-05, INV-246-06).
- Given identical `NavigationProjection` input, `apply_projection()` returns identical `ProjectedSurfaceView`.
- Given identical `ProjectedSurfaceView` input, `set_projected_view()` stores identical state.

The pipeline has no timing dependencies:
- It does not consult frame counters, wall clocks, or animation timers.
- It does not require a previous frame's projection to compute the current one.
- It does not require a minimum or maximum call frequency.

The pipeline is headless:
- No renderer is required. No window is required. No event loop is required.
- All three steps (`project()`, `apply_projection()`, `set_projected_view()`) operate on in-memory data structures.
- Integration tests in `tests/screen_host_projection.rs` and `tests/navigation_projection_consumption.rs` exercise the full pipeline without windowing.

---

## 8. Relationship to SPEC-HAL-246

SPEC-HAL-246 defines:
- The `NavigationProjection` struct and its field sourcing.
- The `project()` access API on `NavigationSurfaceOrchestrator`.
- Invariants governing projection data shape, authority, and idempotency.
- SurfaceStack's role as a passive consumer within the compositor.

SPEC-HAL-248 defines:
- The runtime pull sequence that connects `project()` output to ScreenHost.
- ScreenHost's role as the sole runtime consumer of resolved projection data (`ProjectedSurfaceView`).
- The frame-loop integration point (step 7.5).
- Prohibitions on alternative consumption patterns.

The boundary is:
- SPEC-HAL-246 governs what projection data contains and how it is produced.
- SPEC-HAL-248 governs how projection data flows through the runtime and where it terminates.
- SurfaceStack (SPEC-HAL-246 scope) resolves `SurfaceId` to `SurfaceDescriptor` inside `apply_projection()`.
- ScreenHost (SPEC-HAL-248 scope) stores the resolved `ProjectedSurfaceView` for rendering.
- `NavigationProjection` never reaches ScreenHost. `ProjectedSurfaceView` never reaches the orchestrator.

---

## 9. Stability Declaration

This SPEC defines a closed authority boundary. The runtime projection pull pipeline, ScreenHost's sole-consumer role, and all forbidden patterns specified herein are permanent.

Extension of this boundary requires a new SPEC. No new SPEC may:
- Add a second consumer of `ProjectedSurfaceView`.
- Introduce push-based, event-based, or observer-based projection delivery.
- Allow any widget other than ScreenHost to store or read projection data.
- Expose `NavigationProjection` outside runtime glue.
- Cache projection data across frames.

Guard tests in `src/tests/navigation_projection_boundary_guard.rs` enforce this boundary at the code level. Violations that compile are violations of this SPEC.

---

## 10. Sealed Boundary: Projection vs Rendering

The projection pipeline terminates at ScreenHost. The renderer operates on a separate data path.

Runtime glue pulls `NavigationProjection` from the orchestrator, passes it to `Compositor::apply_projection()` for resolution (mapping `SurfaceId` to `SurfaceDescriptor`, order preserved, no inference), and stores the resulting `ProjectedSurfaceView` in ScreenHost. This is the projection data path.

The renderer consumes `SurfaceStackSnapshot` produced by `Compositor::snapshot()`. This is the rendering data path. The renderer iterates surfaces in compositor-provided order and delegates to GPU pipelines. The renderer does not import, reference, or receive `NavigationProjection`, `ProjectedSurfaceView`, or any type from the navigation or orchestrator modules. The renderer has no knowledge that projection exists.

These two data paths share no types, no state, and no communication channel. `ProjectedSurfaceView` never enters the renderer. `SurfaceStackSnapshot` is not derived from projection. Resolution (SPEC-HAL-246, SPEC-HAL-247 §6) is mapping-only and does not introduce navigation semantics into compositor-native types.

This boundary is sealed. It is enforced by guard tests in `src/tests/navigation_projection_boundary_guard.rs` and by the governance constitution (SPEC-HAL-232 §7, SPEC-HAL-247 §7).

---

## 11. Projection Flow (Normative)

```
NavigationHost
     |
     v
NavigationSurfaceOrchestrator
     |
     v
NavigationProjection          (SPEC-HAL-246 data shape)
     |
     v
Compositor::apply_projection  (read-only resolution)
     |
     v
ProjectedSurfaceView          (compositor-native)
     |
     v
ScreenHost                    (sole consumer, terminal sink)
     |
     v
Renderer                      (blind executor, reads ScreenHost)
```

No alternative flows. No optional branches. No feedback loops. Data moves downward. Authority does not move upward.

---

## 12. Non-Normative Summary

Navigation state flows in one direction: NavigationHost decides, NavigationSurfaceOrchestrator translates, Compositor resolves, ScreenHost stores. The runtime glue executes this sequence once per frame as a pull. ScreenHost is the terminal sink. No widget reads navigation state. No event is emitted. No cache persists across frames. The pipeline is deterministic, headless, and reconstructible at any point.
