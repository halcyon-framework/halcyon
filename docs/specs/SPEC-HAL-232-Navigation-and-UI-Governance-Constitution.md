# SPEC-HAL-232: Navigation and UI Governance Constitution

**Status:** Foundational / Binding
**Layer:** System Constitution / Authority Model
**Owner:** Core Architecture
**Depends On:** SPEC-HAL-001, SPEC-HAL-002, SPEC-HAL-228 through SPEC-HAL-231
**Applies To:** All surface-hosting controls, navigation systems, and projected UI

---

## 0. Purpose

This SPEC seals the NavigationHost system (HAL-228–231) as the sole lawful authority for UI surface projection, navigation resolution, and structural composition across the runtime. It forbids implicit surface creation, manual view pushing, or ad-hoc resolution logic. It formalizes jurisdiction boundaries for navigation, projection, and UI lifecycle.

This SPEC elevates HAL-228–231 from implementation to constitutional law.

---

## 1. Motivation

The introduction of NavigationHost, ApplicationGuard, and the structural override model (HAL-230/231) provided a coherent, gateable architecture for runtime UI projection. However, without formal constitutional elevation, these mechanisms remain optional conventions, susceptible to circumvention by:
- Direct calls to NavigationHost::resolve() from controls
- Manual widget instantiation from imperative logic
- Inlined view switching logic within stateful widgets
- Surface creation bypassing projection or guard evaluation

Such patterns fatally compromise hierarchy consistency, lifecycle safety, and resolution auditability.

This SPEC closes all such escape hatches.

---

## 2. Authority Law and Binding Invariants

### INV-232-A: All UI surfaces must be projected via NavigationHost

No surface may be instantiated, composed, or bound into the active UI tree outside a NavigationHost resolution pipeline.

### INV-232-B: Projection must occur through declared, explicit path binding

Surfaces are bound via data-driven projection inputs. Runtime surfaces do not hold, request, or infer their own NavigationHost.

### INV-232-C: Surface resolution is always gated

No surface may be resolved unless permitted by an active NavigationGuard. Guards must be declared and registered at the application level.

### INV-232-D: All authority over navigation resolution is held by NavigationHost

No control, widget, helper, or view may perform resolution logic outside the host pipeline. Lookup, override, and fallback are host-internal only.

### INV-232-E: Application overrides are first-class

Guard-based overrides are lawful. Imperative resolution hacks are not. Any dynamic resolution must pass through guard policy evaluation.

### INV-232-F: Surface identity implies no authority

Surface IDs, types, or labels must not be used to imply resolution or projection rights. Identity != authority.

### INV-232-G: All UI projection paths must be auditable

Projection chains must be reconstructable from NavigationHost and must leave no hidden surface origins.

---

## 3. Forbidden Patterns (Effective Immediately)

- `SomeView::new()` inside runtime widget code paths
- `.with_navigation_host(host.clone())` on a surface
- Manually calling `host.resolve("/some/path")` in a UI control
- Inlined match arms with local resolution logic
- Widget-owned surface construction bypassing NavigationHost
- Control-dependent dynamic view logic (e.g., dropdowns, tab views) not routed through guard+projection

---

## 4. Downstream Enforcement and Dependencies

All future SPECs involving:
- Wizard, Stepper, Onboarding sequences
- Overlay, Tooltip, Coachmark, Dialog surfaces
- Multiroot or NestedHost structures

...must explicitly conform to HAL-232 authority law. Resolution, projection, or UI advancement is not valid without:
1. Declared NavigationPath
2. Host-governed resolution
3. Guard-gated execution

---

## 5. Constitutional Elevation

Upon adoption, HAL-232 becomes a constitutional override over any prior SPECs that suggest or permit imperative resolution, surface inference, or widget-owned view instantiation.

All existing components must be audited for compliance.

---

## 6. Transition and Legacy Components

A one-time audit exception may be granted for legacy widgets authored prior to HAL-228, provided they:
- Do not control navigation outside their domain
- Do not instantiate multi-surface hierarchies
- Are stateless and layout-only

Any such components must be locked from future projection behavior.

---

## 7. Sealed Boundary: Navigation Semantics vs Rendering

Navigation semantics — path resolution, guard evaluation, surface lifecycle decisions, focus routing, and overlay composition — are owned exclusively by the navigation subsystem (NavigationHost and NavigationSurfaceOrchestrator). No rendering code participates in, observes, or infers navigation semantics.

Rendering is execution-only. The renderer consumes compositor-native surface snapshots (`SurfaceStackSnapshot`) produced by `Compositor::snapshot()`. It iterates surfaces in compositor-provided order, delegates to GPU pipelines, and terminates. The renderer does not import, reference, or receive `NavigationProjection`, `ProjectedSurfaceView`, or any type from the navigation or orchestrator modules.

Projection types (`NavigationProjection`, `ProjectedSurfaceView`) exist on a separate data path that terminates at ScreenHost (SPEC-HAL-248). They are not part of the renderer domain. The renderer has no knowledge that projection exists.

This boundary is sealed. Any change to it — introducing navigation awareness into the renderer, exposing projection types to rendering code, or allowing the renderer to infer navigation state from surface properties — requires an explicit new SPEC that states the new boundary. Incidental edits to existing SPECs do not constitute boundary changes.

Guard tests in `src/tests/navigation_projection_boundary_guard.rs` enforce this boundary at the code level.

Cross-references: SPEC-HAL-246 §7 (terminology note), SPEC-HAL-247 §6–§7 (pipeline stage definitions, sealed boundary), SPEC-HAL-248 §10 (sealed boundary: projection vs rendering).

---

## 8. Enforcement Status

Binding. Non-optional. Foundational.

All systems layered on top of Halcyon must assume HAL-232 as law.
No future component, control, or subsystem may override this without formal constitutional amendment.
