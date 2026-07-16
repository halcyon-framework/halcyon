# SPEC-HAL-248: Runtime Navigation Projection Pull Contract

**Status:** Binding
**Series:** SPEC-HAL (Navigation / Runtime)
**Layer:** Runtime Frame Loop / Projection Consumption
**Authority Owner:** Application `FrameProjectionBindingRegistry` plus mechanical runtime glue (`App::run_ui_loop`)
**Depends On:** SPEC-HAL-233, SPEC-HAL-234, SPEC-HAL-235, SPEC-HAL-236, SPEC-HAL-237, SPEC-HAL-246, SPEC-HAL-247

---

## 1. Purpose

This SPEC codifies the target runtime frame-projection pull pipeline and records the live single-orchestrator path that must migrate to it.

Navigation state is produced by NavigationHost and translated into compositor surface mutations by one `NavigationSurfaceOrchestrator` per context. Overlay composition and focus are independent authorities. The frame-projection pull pipeline reads every explicitly bound navigation context plus the overlay and focus authorities for one interaction domain, mechanically resolves their surface identifiers through the compositor, and deposits one coherent result in ScreenHost.

The pipeline is a read-only testimony-composition boundary. It does not choose visible roots, control visual or z-order composition, select an effective navigation root, infer overlay activity, resolve focus, or participate in rendering.

ScreenHost is the sole terminal widget consumer of resolved projection data because:
- It is a permanent runtime resident (SPEC-HAL-247).
- It is navigation-agnostic — it imports zero navigation types.
- It is the root widget of the widget tree and the sole terminal storage point for the resolved frame projection.
- It already exists as the mount point for screen and modal subtrees.

No widget observes `NavigationProjection` or `NavigationFrameProjection`; they exist only inside the bounded runtime-glue/compositor pull operation.

---

## 2. Runtime Role of ScreenHost

ScreenHost is:
- A permanent runtime resident that lives for the duration of the application window.
- The root widget of the widget tree.
- A projection sink: it receives `ProjectedSurfaceView` and stores it for root-host coordination and runtime inspection.
- Navigation-agnostic: it imports only `crate::compositor::ProjectedSurfaceView`. Zero navigation imports.

ScreenHost does not know:
- That NavigationHost exists.
- That NavigationSurfaceOrchestrator exists.
- That NavigationRootRegistry exists.
- What navigation path is active.
- Which surfaces are "active" in navigation terms (it stores per-context active-surface testimony opaquely as received from the compositor).
- Whether overlays are open.
- What focus routing decided (it stores focused-surface testimony opaquely).
- Whether the current frame's projection differs from the previous frame's.

ScreenHost's projection-related API consists of exactly three methods:
- `set_projected_view(view: ProjectedSurfaceView)` — called by runtime glue once per successful frame pull.
- `clear_projected_view()` — called by runtime glue when the current binding epoch changes or its pull fails; removes every previously resolved surface identity.
- `projected_view() -> Option<&ProjectedSurfaceView>` — available to ScreenHost-owned coordination and runtime verification; renderer code must not call it.

### 2.1 Explicit Frame Projection Binding

Application runtime glue owns one `FrameProjectionBindingRegistry` outside the
widget tree. It is the sole storage and lifecycle owner for every ScreenHost
projection binding:

```text
FrameProjectionBindingRegistry {
    bindings: HashMap<ScreenHostProjectionKey, VersionedFrameProjectionBinding>,
    root_consumers: HashMap<NavigationRootId, Set<ScreenHostProjectionKey>>,
    domain_consumers: HashMap<InteractionDomainId, Set<ScreenHostProjectionKey>>,
    next_epoch: FrameProjectionEpoch,
}

ScreenHostProjectionKey {
    window_id: WindowId,
    node_id: NodeId,
}

VersionedFrameProjectionBinding {
    epoch: FrameProjectionEpoch,
    binding: FrameProjectionBinding,
}

FrameProjectionBinding {
    interaction_domain_id: InteractionDomainId,
    navigation_sources: ordered Vec<NavigationProjectionSource>,
}

NavigationProjectionSource =
    StandaloneOrchestrator {
        bound_domain_id: InteractionDomainId,
        orchestrator: NavigationSurfaceOrchestratorHandle,
    }
    | RegisteredRoot(NavigationRootId)
```

The registry exposes only explicit lifecycle operations:

```text
install_or_replace(widget_tree, screen_host_key, binding, domain_guard_token) -> Result<FrameProjectionEpoch>
remove(widget_tree, screen_host_key, domain_guard_token) -> Result<()>
root_consumers(root_id) -> Set<ScreenHostProjectionKey>
domain_consumers(domain_id) -> Set<ScreenHostProjectionKey>
binding(screen_host_key) -> Option<&VersionedFrameProjectionBinding>
```

`widget_tree` is a call-scoped mutable access capability used only to validate
the named ScreenHost and call its projection API; the registry never stores the
tree or widget reference. `window_id` selects that window's widget tree and
prevents tree-local `NodeId` values from colliding across windows. Installation
validates that `InteractionDomains::domain_for_window(window_id)` equals the
binding's `interaction_domain_id`. A binding's domain is immutable for the life
of its ScreenHost key; moving composition to another window/domain removes the
old record and installs a record for the destination ScreenHost. Installation
and removal require that one domain's already-acquired guard token. Epoch allocation is checked and never wraps or reuses
a value; exhaustion rejects replacement without mutation. `remove` clears the ScreenHost view and updates
both reverse indexes atomically. A ScreenHost node must be removed from the
registry before that node is destroyed or its `(WindowId, NodeId)` can be reused. Registry
queries return complete snapshots under the domain transition guard, never live
iterators that can be invalidated during teardown.

The registry key names exactly one live ScreenHost in one window widget tree. A
binding names every navigation context whose authority testimony must be
represented in that ScreenHost's `ProjectedSurfaceView` and declares testimony
order within that view. This order has no rendering or z-order effect;
`SurfaceStack` remains the sole visual-order authority. A multiroot source is
resolved only through the explicitly bound `NavigationRootRegistry`; a
standalone source names its orchestrator directly. The binding does not derive
sources or order from focus, navigation priming, delegation, visibility,
widget ancestry, z-order, hover, or compositor state.

A standalone source's `bound_domain_id` must equal the frame binding's domain.
A registered root must be associated with that domain by
`NavigationDomainRouter`. These memberships are validated before every pull;
they are not inferred from the orchestrator or compositor.

Changing the set/order of projected contexts is an explicit registry replacement
between frame pulls. Replacement validates the
ScreenHost key plus every source and domain authority, reserves a fresh epoch,
and updates the binding and both reverse indexes atomically while holding the
bound domain guard. Failed validation
leaves the old registry record and its complete resolved view current. A
successful replacement synchronously calls `clear_projected_view()` for that
ScreenHost before returning; the old epoch's view is never current under the new
binding. Root/domain teardown enumerates `root_consumers`/`domain_consumers` and
must remove or replace every referencing binding, clear each affected
ScreenHost, and update the reverse indexes before a source becomes non-resident.
A committed binding may never intentionally name a terminated source.

### 2.2 Frame Projection Shape

```text
NavigationFrameProjection {
    navigation_contexts: ordered Vec<NavigationProjection>,
    overlay: OverlayProjection,
    focus: FocusProjection,
}

OverlayProjection {
    surfaces: ordered Vec<SurfaceId>,
}

FocusProjection {
    focused_surface: Option<SurfaceId>,
}

ProjectedNavigationContext {
    navigation_surfaces: ordered Vec<SurfaceDescriptor>,
    active_surface: Option<SurfaceId>,
}

ProjectedSurfaceView {
    navigation_contexts: ordered Vec<ProjectedNavigationContext>,
    overlay_surfaces: ordered Vec<SurfaceId>,
    focused_surface: Option<SurfaceId>,
}
```

Each `NavigationProjection` is the navigation-only context snapshot from
SPEC-HAL-246. `OverlayProjection` is returned by
`OverlayDomainCoordinator::active_projection(interaction_domain_id)` through
the admitted owner's registered lifecycle port. `FocusProjection` is read from
`FocusResolver::focus_projection(interaction_domain_id)`, backed by that same
interaction domain's authoritative `FocusManager`. Runtime glue owns no field authority; it only preserves these
snapshots in the declared frame shape.

`Compositor::apply_frame_projection()` maps only navigation surface IDs to
descriptors, validates every referenced active/overlay/focus ID, and otherwise
preserves that testimony verbatim. The resolved shape retains context grouping
so simultaneous roots cannot be collapsed into a single active navigation
surface.

---

## 3. Projection Pull Sequence (Normative)

The projection pull occurs in the frame loop (`App::run_ui_loop`), at step 7.5, between navigation queue processing (step 7) and view rebuild (step 8). Authority mutation for the bound interaction domain is serialized for the duration of the pull, so every reader observes one coherent post-navigation state. The sequence is:

**Step 1.** Runtime glue snapshots one `(screen_host_key, epoch, binding)` record from `FrameProjectionBindingRegistry`. It resolves every declared navigation source without mutation. An unknown ScreenHost, unknown root, torn-down source, wrong-domain source, or missing authority record fails the whole pull; no source may be skipped and no partial frame may be published.

**Step 2.** In declared order, runtime glue calls `NavigationSurfaceOrchestrator::project() -> Result<NavigationProjection, ProjectionError>` once for each resolved source. Every call is read-only under INV-246-06. Any error fails the whole pull before frame assembly.

**Step 3.** Runtime glue reads `OverlayDomainCoordinator::active_projection(interaction_domain_id)` and `FocusResolver::focus_projection(interaction_domain_id)`. Those reads return `OverlayProjection` and `FocusProjection`; runtime glue neither verifies them by inference nor substitutes local state.

**Step 4.** Runtime glue assembles one `NavigationFrameProjection` by preserving the binding order and the three authority-owned snapshot classes exactly. Assembly is mechanical and has no policy branch.

**Step 5.** Runtime glue calls `Compositor::apply_frame_projection(&NavigationFrameProjection) -> Result<ProjectedSurfaceView, ProjectionError>`. This read-only operation resolves every navigation `SurfaceId` to its `SurfaceDescriptor`, validates that overlay/focus IDs still exist, and preserves navigation-context grouping, within-context order, context order, overlay order, and focus testimony. No compositor state is mutated. Any unresolved ID fails the whole operation; no missing ID is silently skipped.

**Step 6.** Runtime glue revalidates that the registry still contains the same `ScreenHostProjectionKey` and epoch. A mismatch discards the resolved value. Otherwise it writes that complete `ProjectedSurfaceView` into the bound ScreenHost via `set_projected_view()`, atomically replacing the previously stored view.

**Step 7.** Any failure in steps 1–6 for the still-current epoch calls `clear_projected_view()` for that ScreenHost before returning the error. No other widget or storage point receives `NavigationFrameProjection` or `ProjectedSurfaceView`. ScreenHost is the terminal sink. Renderer input remains the separate `Compositor::snapshot() -> SurfaceStackSnapshot` path.

The target runtime glue function is `pull_navigation_frame_projection()`. It selects the widget tree for `screen_host_key.window_id`, accesses `widget_tree.node_mut(screen_host_key.node_id)`, and downcasts to `ScreenHost`.

---

## 4. Authority Ownership Table

| Concern | Sole Authority Owner | ScreenHost Role |
|---|---|---|
| Navigation path resolution | NavigationHost | None |
| Surface lifecycle (create/destroy) | NavigationSurfaceOrchestrator | None |
| Per-ScreenHost projection-testimony set/order and binding epoch | Application `FrameProjectionBindingRegistry` | None |
| Visual surface presence/order | Compositor `SurfaceStack` | None |
| Focus-domain/target routing | Focus Resolver over `InteractionDomainState::focus_manager` (SPEC-HAL-235) | None |
| Overlay active-stack admission and projection | OverlayDomainCoordinator plus admitted owner's lifecycle port (SPEC-HAL-236) | None |
| Surface identity resolution | Compositor (SurfaceStack) | None |
| Per-context navigation projection shape | NavigationProjection (SPEC-HAL-246) | None |
| Frame projection assembly | Runtime glue (mechanical, zero semantic authority) | None |
| Projection consumption | ScreenHost | Sole consumer |
| Rendering | Renderer reading `SurfaceStackSnapshot` only | None |

No authority is shared. No authority is delegated to ScreenHost beyond storage and retrieval.

---

## 5. Binding Invariants

**INV-248-01: Pull-Only Consumption.**
ScreenHost receives projection data exclusively through `set_projected_view()` called by runtime glue. ScreenHost never initiates a pull. ScreenHost never queries the orchestrator, compositor, or any navigation system.

**INV-248-02: Zero Authority.**
The `ProjectedSurfaceView` stored in ScreenHost has zero authority. Reading it causes no state change in any system. Writing it causes no state change outside ScreenHost's own `projected_view` field.

**INV-248-03: No Navigation Inference.**
ScreenHost does not infer navigation state from projection data. It does not compare per-context active surfaces across frames, derive focus from surface ordering, or interpret overlay surfaces as modal state. It stores and returns exactly what it receives.

**INV-248-04: Sole Consumer.**
ScreenHost is the only widget that stores `ProjectedSurfaceView`. No other widget, layout node, event handler, or rendering subsystem holds or receives `ProjectedSurfaceView`. `FrameProjectionBindingRegistry` stores only bindings, epochs, and reverse-reference indexes, never resolved views. Runtime glue composes every context named by one binding and writes the single result to exactly one ScreenHost instance per successful pull.

**INV-248-05: Per-Frame Replacement.**
Each successful projection pull replaces the previous `ProjectedSurfaceView` entirely. No accumulation occurs. No diff is computed. No history is retained. A binding-epoch change or failed pull publishes no partial result and clears the prior view; authority testimony from an older epoch is never exposed as current.

**INV-248-06: Frame Reconstructibility.**
The projection pull sequence can be executed at any time, any number of times per frame, with identical results given an identical `FrameProjectionBinding` and identical navigation, overlay, focus, and compositor authority state. No frame counter or prior projection is required.

**INV-248-07: Zero Navigation Imports.**
ScreenHost's source file imports zero types from `crate::model::navigation_host`, `crate::core::navigation_orchestrator`, or any navigation module. Its only projection-related import is `crate::compositor::ProjectedSurfaceView`.

**INV-248-08: Headless Operation.**
The projection pull pipeline functions without a renderer, window, or event loop. Navigation, overlay, and focus reads, `Compositor::apply_frame_projection()`, and `ScreenHost::set_projected_view()` are headless-capable.

**INV-248-09: Explicit Multiroot Composition.**
Zero, one, or many navigation contexts may be present in one frame binding. Every declared source is projected exactly once in declared testimony order. Runtime glue must not reduce the set to the primed, delegated, focused, topmost, or most recently changed root. This ordering does not reorder, filter, show, or hide compositor surfaces.

**INV-248-10: Atomic Cross-Authority Read.**
Navigation, overlay, and focus authority mutation for the bound interaction domain must not interleave with the projection pull. Readers observe one complete old state or one complete new state. Any failure before ScreenHost replacement publishes no frame.

**INV-248-11: No Authority Collapse.**
`NavigationFrameProjection` groups testimony from independent authorities without transferring ownership to runtime glue, compositor, or ScreenHost. Each field class must be sourced only from its owner named in Section 4.

---

## 6. Forbidden Patterns

**FP-248-01: Push-Based Projection.**
Projection must not be delivered to ScreenHost through callbacks, events, observers, subscriptions, channels, or any mechanism other than direct method call from runtime glue. ScreenHost must not register for projection updates.

**FP-248-02: Event or Observer Models.**
No system may emit events when projection changes. No system may subscribe to projection changes. The pull model is the only model.

**FP-248-03: Projection Caching.**
Runtime glue must not cache context projections, `NavigationFrameProjection`, or `ProjectedSurfaceView` across frames. Each frame pulls fresh. ScreenHost must not compare the incoming view with the previous view. No dirty-checking is permitted.

**FP-248-04: Widget-Level Navigation Reads.**
No widget other than ScreenHost may store resolved frame projection data. Widgets must not hold references to `NavigationProjection`, `NavigationFrameProjection`, `ProjectedSurfaceView`, orchestrators, authority projection ports, or compositor projection methods. Renderer code does not read ScreenHost.

**FP-248-05: ScreenHost Inferring Focus or Active Surface.**
ScreenHost must not determine focus from navigation-surface ordering, determine a context's active surface from overlay presence, or collapse multiple context-active surfaces into one selected root. All such testimony remains opaque.

**FP-248-06: NavigationProjection Exposure Outside Runtime Glue.**
`NavigationProjection` and `NavigationFrameProjection` must not be passed to widgets, stored in the widget tree, or exposed through any API accessible to renderer or layout code. Only runtime glue handles them. ScreenHost sees only `ProjectedSurfaceView`.

**FP-248-07: Retained Surface Identity.**
ScreenHost must not store `SurfaceId` values outside its one current complete `ProjectedSurfaceView`. Successful pulls replace that view wholesale; a binding-epoch change or failed pull clears it. ScreenHost must not create a second snapshot, history, identity tracker, comparison, or animation state.

**FP-248-08: Multiple Projection Consumers.**
No second consumer of `ProjectedSurfaceView` may be introduced. The pipeline terminates at ScreenHost. Adding a second storage point for projection data is a violation of this SPEC.

**FP-248-09: Inferred Context Selection.**
Runtime glue must not choose projected contexts from focus, priming, delegation, visibility, z-order, hover, ancestry, or recent mutation. The current registry binding is the sole projection-testimony context-set/order source; it is not visual-order authority.

**FP-248-10: Authority Substitution.**
Runtime glue must not read focus or overlay fields retained by `NavigationSurfaceOrchestrator`, derive either from compositor state, or replace missing authority testimony with defaults. A missing bound authority fails the pull.

**FP-248-11: Partial Publication.**
Runtime glue must not skip an unresolved bound root or surface, publish only the sources that succeeded, or combine a current authority snapshot with a cached snapshot from another frame.

---

## 7. Headless and Determinism Guarantees

The projection pull pipeline is deterministic:
- Given an identical `FrameProjectionBinding`, identical bound orchestrator states yield the same ordered context projections.
- Identical coordinator/owner-port and Focus Resolver states yield identical overlay and focus projections.
- Given an identical `NavigationFrameProjection` and compositor state, `apply_frame_projection()` returns an identical `ProjectedSurfaceView`.
- Given identical `ProjectedSurfaceView` input, `set_projected_view()` stores identical state.

The pipeline has no timing dependencies:
- It does not consult frame counters, wall clocks, or animation timers.
- It does not require a previous frame's projection to compute the current one.
- It does not require a minimum or maximum call frequency.

The pipeline is headless:
- No renderer is required. No window is required. No event loop is required.
- All authority reads, frame assembly, compositor resolution, and ScreenHost replacement operate on in-memory data structures.
- Migration proof must cover standalone, zero-root, multiroot, active-overlay, focused-target, unresolved-source, and binding-replacement cases without windowing.

---

## 8. Relationship to SPEC-HAL-246

SPEC-HAL-246 defines:
- The context-local, navigation-only `NavigationProjection` struct and its field sourcing.
- The `project()` access API on `NavigationSurfaceOrchestrator`.
- Invariants governing projection data shape, authority, and idempotency.
- The prohibition on folding focus or overlay authority back into an orchestrator projection.

SPEC-HAL-248 defines:
- The application-owned `FrameProjectionBindingRegistry`, its reverse-reference lifecycle, and the explicit binding that names all context testimony stored for one ScreenHost.
- The runtime pull sequence that composes context, overlay, and focus projections into one frame.
- ScreenHost's role as the sole runtime consumer of resolved projection data (`ProjectedSurfaceView`).
- The frame-loop integration point (step 7.5).
- Prohibitions on alternative consumption patterns.

The boundary is:
- SPEC-HAL-246 governs what one navigation-context projection contains and how it is produced.
- SPEC-HAL-235/236 govern focus and overlay projection testimony.
- SPEC-HAL-248 governs explicit frame source binding, mechanical composition, flow, and termination.
- `SurfaceStack` mechanically resolves `SurfaceId` to `SurfaceDescriptor` inside `apply_frame_projection()` without selecting or flattening authority.
- ScreenHost stores the resolved `ProjectedSurfaceView` for root-host coordination; renderer input remains separate.
- Neither `NavigationProjection` nor `NavigationFrameProjection` reaches ScreenHost. `ProjectedSurfaceView` never reaches an authority source.

---

## 9. Stability Declaration

This SPEC defines a closed authority boundary. Explicit source binding, pull-based mechanical composition, ScreenHost's sole-consumer role, and the renderer separation are binding.

Extension requires an explicit amendment or successor SPEC. No change may:
- Add a second consumer of `ProjectedSurfaceView`.
- Introduce push-based, event-based, or observer-based projection delivery.
- Allow any widget other than ScreenHost to store or read projection data.
- Expose authority projections outside runtime glue.
- Cache projection data across frames.
- Reassign focus or overlay authority to `NavigationSurfaceOrchestrator`.
- Infer the projected context set/order instead of using the current registry binding.

Existing guard tests in `src/tests/navigation_projection_boundary_guard.rs` enforce the renderer/module boundary. Migration proof must extend them and the headless integration suite to cover explicit multiroot source composition, independent focus/overlay sourcing, and no partial publication.

---

## 10. Sealed Boundary: Projection vs Rendering

The projection pipeline terminates at ScreenHost. The renderer operates on a separate data path.

Runtime glue pulls every explicitly bound context projection plus overlay and focus projections from their separate authorities, assembles `NavigationFrameProjection`, passes it to `Compositor::apply_frame_projection()` for mapping-only resolution, and stores the resulting `ProjectedSurfaceView` in ScreenHost. This is the projection data path.

The renderer consumes `SurfaceStackSnapshot` produced by `Compositor::snapshot()`. This is the rendering data path. The renderer iterates surfaces in compositor-provided order and delegates to GPU pipelines. The renderer does not import, reference, or receive `NavigationProjection`, `ProjectedSurfaceView`, or any type from the navigation or orchestrator modules. The renderer has no knowledge that projection exists.

These two data paths share no projection types, state, or communication channel. `ProjectedSurfaceView` never enters the renderer. `SurfaceStackSnapshot` is not derived from projection. Resolution (SPEC-HAL-246, SPEC-HAL-247 §6) is mapping-only and does not introduce navigation, overlay, or focus semantics into compositor-native renderer input.

This boundary is sealed. It is enforced by guard tests in `src/tests/navigation_projection_boundary_guard.rs` and by the governance constitution (SPEC-HAL-232 §7, SPEC-HAL-247 §7).

---

## 11. Projection Flow (Normative)

```text
FrameProjectionBindingRegistry[WindowId + ScreenHost NodeId] --> (epoch, FrameProjectionBinding)
     |
     +--> NavigationSurfaceOrchestrator[0..N] --> NavigationProjection[0..N]
     |
     +--> OverlayDomainCoordinator + admitted owner port --> OverlayProjection
     |
     +--> FocusResolver / FocusManager --------------------> FocusProjection
                                      |
                                      v
                         NavigationFrameProjection
                                      |
                                      v
                    Compositor::apply_frame_projection
                                      |
                                      v
                         ProjectedSurfaceView
                                      |
                                      v
                    ScreenHost (sole terminal sink)

Compositor::snapshot() --> SurfaceStackSnapshot --> Renderer
```

The projection and rendering flows remain separate. No feedback loop or inferred source branch is lawful. Authority does not move into runtime glue, compositor, ScreenHost, or renderer.

---

## 12. Runtime Migration Note (0.160.0-beta)

The live runtime still pulls exactly one `NavigationSurfaceOrchestrator::project()` containing navigation, overlay, and focus fields; `Compositor::apply_projection()` and `ProjectedSurfaceView` also retain the single-context shape. It therefore cannot satisfy centralized focus/overlay sourcing or simultaneously project multiple navigation roots through one ScreenHost. Migration must introduce `FrameProjectionBindingRegistry` with epoch and reverse-reference handling, make the per-context projection navigation-only, add coordinator/focus read projections, resolve one atomic `NavigationFrameProjection`, clear stale ScreenHost views on replacement/failure, and preserve the existing separate renderer path. Existing single-orchestrator tests prove compatibility behavior only; they are not multiroot or cross-authority proof.

---

## 13. Non-Normative Summary

Every navigation context represented in ScreenHost projection testimony is named explicitly. Navigation, overlay, and focus authorities each provide their own immutable testimony. Runtime glue combines those snapshots mechanically, the compositor resolves identities, and ScreenHost stores one complete frame view for coordination/inspection only. SurfaceStack independently owns actual rendering presence and order. No event is emitted and no projection cache persists across frames.
