# SPEC-HAL-247: Runtime Authority Map (Post-Navigation)

**Status:** Binding
**Series:** SPEC-HAL (Governance)
**Layer:** Runtime / Authority Classification
**Scope:** Audit and codification of runtime-resident subsystems after Navigation v2 completion

---

## 1. Runtime Residency Table

| System | Permanent Runtime Resident | Instantiated by User Code | Headless-Capable |
|---|---|---|---|
| NavigationHost | No | Yes | Yes |
| NavigationSurfaceOrchestrator | No | Yes | Yes |
| NavigationRootRegistry | No | Yes | Yes |
| SurfaceStack | Yes | No | Yes |
| ScreenHost | Yes | Yes | Yes |
| Compositor | Yes | Yes | Yes |

**Definitions:**
- *Permanent runtime resident* — lives for the duration of the application window. Destruction is abnormal.
- *Instantiated by user code* — application or test code calls the constructor directly.
- *Headless-capable* — functions without a renderer, window, or event loop attached.

---

## 2. Authority Statements

**NavigationHost** is the sole semantic authority for navigation path resolution and guard evaluation.

**NavigationSurfaceOrchestrator** is the sole semantic authority for translating navigation decisions into compositor surface lifecycle mutations.

**NavigationRootRegistry** is the sole semantic authority for isolating multiple navigation roots within a shared compositor.

**SurfaceStack** is the sole semantic authority for z-ordered surface storage and snapshot production.

**ScreenHost** is the sole semantic authority for root-level widget tree hosting and layout delegation.

**Compositor** is the sole semantic authority for surface creation, destruction, and property mutation as exposed to external callers.

---

## 3. Lifetime Rules

### NavigationHost
- **Created:** By application code, before orchestrator construction.
- **Destroyed:** When its owning orchestrator is destroyed, or when explicitly dropped by application code if standalone.
- **Destroyed by:** NavigationSurfaceOrchestrator (owns it) or application code.

### NavigationSurfaceOrchestrator
- **Created:** By application code or NavigationRootRegistry. Requires a Compositor reference and a NavigationHost.
- **Destroyed:** When its owning registry calls `destroy_root()`, or when explicitly dropped by application code if standalone.
- **Destroyed by:** NavigationRootRegistry or application code.

### NavigationRootRegistry
- **Created:** By application code when multiroot navigation is needed. Optional — single-root applications use NavigationSurfaceOrchestrator directly.
- **Destroyed:** When the application window closes or application code drops it.
- **Destroyed by:** Application code.

### SurfaceStack
- **Created:** Internally by Compositor::new(). Not independently constructible by external code (`pub(crate)`).
- **Destroyed:** When the owning Compositor is destroyed.
- **Destroyed by:** Compositor (owns it).

### ScreenHost
- **Created:** By application code as the root widget of the widget tree. Typically once per window.
- **Destroyed:** When the widget tree is torn down at application exit.
- **Destroyed by:** Widget tree ownership (drop).

### Compositor
- **Created:** By application framework (`App`) during window initialization, or by application/test code directly.
- **Destroyed:** When the application window closes or application code drops it.
- **Destroyed by:** App framework or application code.

---

## 4. Dependency Direction

```
NavigationHost         → (nothing)
NavigationSurfaceOrchestrator → NavigationHost, Compositor
NavigationRootRegistry → NavigationSurfaceOrchestrator, Compositor
SurfaceStack           → (nothing)
ScreenHost             → (nothing)
Compositor             → SurfaceStack
```

DAG verified. No cycles.

**Reading:** "A → B" means A depends on B. B has no knowledge of A.

---

## 5. Forbidden Authority Leaks

### NavigationHost
- Must not create, destroy, or mutate compositor surfaces.
- Must not hold compositor references.
- Must not store focus state.
- Must not know SurfaceStack exists.

### NavigationSurfaceOrchestrator
- Must not reinterpret NavigationHost decisions.
- Must not bypass NavigationHost for path resolution.
- Must not expose compositor internals to consumers.
- Must not deliver signals or events.
- Must not own widget-layer state.

### NavigationRootRegistry
- Must not dispatch to a root other than the one specified.
- Must not share state between roots.
- Must not impose cross-root z-ordering policy beyond band allocation.
- Must not intercept or modify navigation decisions.

### SurfaceStack
- Must not import from navigation, widget, event, layout, or style modules.
- Must not infer navigation intent.
- Must not retain focus state.
- Must not initiate surface creation or destruction (responds to Compositor commands only).

### ScreenHost
- Must not hold compositor references.
- Must not hold navigation references.
- Must not manage surface lifecycle.
- Must not interpret navigation state.
- Must not own focus routing logic.

### Compositor
- Must not import from navigation, widget, event, layout, or style modules.
- Must not interpret surface semantics (navigation, overlay, focus).
- Must not initiate navigation decisions.
- Must not know NavigationHost, NavigationSurfaceOrchestrator, or NavigationRootRegistry exist.

### Renderer
- Must not import from navigation, orchestrator, or projection modules.
- Must not reference `NavigationProjection`, `ProjectedSurfaceView`, or any projection type.
- Must not reference `ScreenHost` or `projected_view`.
- Must not infer navigation semantics from surface properties (z-order, visibility, count, SceneKey patterns).
- Must not reorder, filter, or prioritize surfaces based on meaning.
- Consumes compositor-native `SurfaceStackSnapshot` only. Projection does not enter the renderer domain.

---

## 6. Pipeline Stage Definitions

The navigation-to-rendering pipeline consists of five stages. Each stage has a single authority owner and a precise scope.

| Stage | Authority Owner | Scope |
|---|---|---|
| Navigation | NavigationHost | Path resolution, guard evaluation, structural decisions |
| Orchestration | NavigationSurfaceOrchestrator | Translating navigation decisions into compositor surface lifecycle mutations |
| Resolution | Compositor (`apply_projection`) | Mapping `SurfaceId` to `SurfaceDescriptor`. Order preserved from projection input. No semantic inference. No reordering. No filtering. |
| Storage | ScreenHost | Storing the resolved `ProjectedSurfaceView` for the current frame. No interpretation. No comparison. No retained state across frames. |
| Rendering | Renderer | Consuming compositor-native `SurfaceStackSnapshot` via `Compositor::snapshot()`. No access to projection types. No navigation semantics. Execution-only. |

**Resolution** is defined as mapping-only: the compositor resolves `SurfaceId` values to `SurfaceDescriptor` records, preserving the order received from the projection input. Resolution does not infer, reorder, filter, or interpret. It is a mechanical identity lookup.

**Rendering** is defined as execution-only: the renderer reads `SurfaceStackSnapshot` from the compositor, iterates surfaces in compositor-provided order, and delegates to GPU pipelines. The renderer has no knowledge that projection, navigation, or orchestration exist.

The projection data path (NavigationProjection → ProjectedSurfaceView → ScreenHost) and the rendering data path (SurfaceStackSnapshot → Renderer) are separate. They share no types, no state, and no communication channel.

---

## 7. Sealed Boundary: Navigation vs Rendering

The boundary between navigation authority and rendering execution is sealed. Navigation semantics do not cross into the renderer. Projection types do not enter the renderer domain. The renderer does not infer navigation state from any source.

This boundary is enforced by:
- Type-level isolation: the renderer imports zero navigation or projection types.
- Guard tests in `src/tests/navigation_projection_boundary_guard.rs` (SPEC-HAL-246, SPEC-HAL-248).
- The governance constitution (SPEC-HAL-232 §7).

Any change to this boundary requires an explicit new SPEC. No incidental edit, refactor, or "cleanup" may introduce navigation awareness into the renderer.

Cross-references: SPEC-HAL-232 §7, SPEC-HAL-246 §8, SPEC-HAL-248 §9.
