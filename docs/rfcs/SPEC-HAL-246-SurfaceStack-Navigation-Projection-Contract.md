# SPEC-HAL-246: SurfaceStack → Navigation Projection Contract

**Status:** Binding
**Series:** SPEC-HAL (Navigation)
**Depends On:** SPEC-HAL-233, SPEC-HAL-234, SPEC-HAL-235, SPEC-HAL-236, SPEC-HAL-237
**Layer:** Core / Navigation → Rendering Boundary
**Authority Owner:** NavigationSurfaceOrchestrator

---

## 1. Purpose

Define the read-only projection that SurfaceStack consumes from NavigationSurfaceOrchestrator.

SurfaceStack is a passive consumer. It renders what is, never what it thinks should be. This SPEC specifies the exact shape of what SurfaceStack receives, how it receives it, and what it is forbidden from doing with it.

---

## 2. Naming

**NavigationProjection**

Justification: The struct projects navigation orchestrator state into a rendering-consumable shape; the authority source is navigation, not the surface stack.

---

## 3. Projection Struct Definition

```rust
pub struct NavigationProjection {
    /// Ordered navigation surfaces from path bottom to top.
    /// Index 0 = root surface. Index N-1 = active navigation surface.
    /// Directly sourced from orchestrator's node_surface_map
    /// iterated in nav_host.path() order.
    pub navigation_surfaces: Vec<CompositorSurfaceId>,

    /// Currently active (topmost visible) navigation surface.
    /// Directly sourced from orchestrator's active_surface field.
    /// None only if orchestrator is torn down.
    pub active_surface: Option<CompositorSurfaceId>,

    /// Overlay surfaces in LIFO stack order (bottom to top).
    /// Index 0 = first overlay opened. Index N-1 = topmost overlay.
    /// Directly sourced from orchestrator's overlay_stack (ids only, no OverlayKind).
    pub overlay_surfaces: Vec<CompositorSurfaceId>,

    /// Currently focused surface.
    /// Directly sourced from orchestrator's focused_surface field.
    /// This is the output of focus routing (SPEC-HAL-235).
    /// SurfaceStack must not derive this from other fields.
    pub focused_surface: Option<CompositorSurfaceId>,
}
```

### Field Sourcing

| Field | Orchestrator Source | Transformation |
|---|---|---|
| `navigation_surfaces` | `nav_host.path()` → `node_surface_map` lookup per node | Order preserved, None entries skipped |
| `active_surface` | `self.active_surface` | Direct copy |
| `overlay_surfaces` | `self.overlay_stack` | Extract `CompositorSurfaceId`, discard `OverlayKind` |
| `focused_surface` | `self.focused_surface` | Direct copy |

Every field is directly sourced. No field is computed, inferred, or combined from multiple authorities.

---

## 4. Access API

Single pull-based accessor on `NavigationSurfaceOrchestrator`:

```rust
pub fn project(&self) -> NavigationProjection
```

### Access Rules

- Pull-only. Caller requests projection when needed.
- No callbacks.
- No observers.
- No events.
- No subscriptions.
- No change detection.
- Returns owned value. No lifetime coupling to orchestrator.
- May be called zero or more times per frame.
- Two consecutive calls with no intervening mutation return identical values.

### Multiroot Access

For `NavigationRootRegistry` consumers: call `registry.root(id)?.project()`. No registry-level projection API. Each root projects independently.

---

## 5. Binding Invariants

**INV-246-01: Zero Authority**
NavigationProjection has zero authority. It cannot cause any state change in NavigationHost, NavigationSurfaceOrchestrator, Compositor, or any other system.

**INV-246-02: No Outlive**
NavigationProjection must not outlive the orchestrator state it was derived from. It is a snapshot, not a reference. The returned struct is owned; the data it contains (CompositorSurfaceIds) may become stale if the orchestrator mutates after projection.

**INV-246-03: No Encoded Behavior**
NavigationProjection must not encode behavior. It contains identifiers and ordering. It does not contain callbacks, closures, trait objects, channels, or any executable content.

**INV-246-04: No Collapsed Authorities**
Each field maps to exactly one authority source. `active_surface` is navigation authority. `focused_surface` is focus routing authority. `overlay_surfaces` is overlay composition authority. No field merges decisions from multiple authorities.

**INV-246-05: Frame Reconstructibility**
NavigationProjection can be reconstructed every frame by calling `project()`. No information is lost between frames. No accumulation is required. No prior projection is needed to compute the next one.

**INV-246-06: Idempotent Read**
Calling `project()` has no side effects. It does not mutate the orchestrator. It does not allocate compositor resources. It does not change focus, z-index, visibility, or any other state.

---

## 6. Forbidden Patterns

SurfaceStack must NEVER:

1. **Infer active surface.** Use `projection.active_surface` directly. Do not scan `navigation_surfaces` to guess which is active.

2. **Infer focus.** Use `projection.focused_surface` directly. Do not derive focus from active surface, overlay presence, or any other field.

3. **Infer z-order meaning.** The order of `navigation_surfaces` and `overlay_surfaces` is authoritative. Do not assign z-indices. Do not reorder. Do not interpret gaps.

4. **Infer navigation intent.** The projection contains current state only. Do not compare projections across frames to infer direction, transitions, or intent.

5. **Mutate anything upstream.** SurfaceStack must not hold `&mut` references to orchestrator, compositor, or navigation host. The projection is the only data channel.

6. **Cache projections across mutations.** A projection is valid only until the next orchestrator mutation. Do not store projections and assume they remain correct.

7. **Reconstruct projection fields from other fields.** Each field is independently authoritative. Do not derive `focused_surface` from `overlay_surfaces.last()`. Do not derive `active_surface` from `navigation_surfaces.last()`. The orchestrator owns these decisions.

8. **Filter, reorder, or transform projection contents.** Render what is given. Do not skip surfaces. Do not change their order. Do not apply local policy to projection data.

---

## 7. What SurfaceStack Becomes

With this contract, SurfaceStack is a mechanical renderer of projection data:

- It receives `NavigationProjection`.
- It iterates surfaces in the provided order.
- It delegates to the compositor for actual rendering.
- It uses `focused_surface` to apply focus indicators.
- It holds no navigation state.
- It makes no navigation decisions.

SurfaceStack is boring. That is correct.

**Terminology note:** "Resolution" as used in this SPEC and in SPEC-HAL-247 §6 and SPEC-HAL-248 §10 means mapping-only: `Compositor::apply_projection()` maps `SurfaceId` values to `SurfaceDescriptor` records, preserving the order received from the projection input. Resolution does not infer, reorder, filter, or interpret navigation semantics.

---

## 8. Stability Declaration

This SPEC defines a closed authority boundary. The projection data shape, access API, invariants, and forbidden patterns specified herein are permanent.

Extension of this boundary requires a new SPEC. No new SPEC may alter the authority ownership defined in this document. No new SPEC may add fields to `NavigationProjection` that merge authorities. No new SPEC may introduce alternative access patterns (events, observers, subscriptions) to replace or supplement the pull-based `project()` API.

Guard tests in `src/tests/navigation_projection_boundary_guard.rs` enforce this boundary at the code level. Violations that compile are violations of this SPEC.
