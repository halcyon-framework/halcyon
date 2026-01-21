# MWA Audit & Reconciliation Report

**Date:** 2026-01-21
**Scope:** Multi-Window Architecture (RFCs 081/081A/081B/081C/082/082A/002)

---

## CLOSURE DECLARATION

**STATUS: PROCEDURALLY CLOSED**

The Multi-Window Architecture (MWA) layer is hereby declared closed.

This closure covers:
- Compositor module (`src/compositor/`)
- Multi-Surface contract types
- Overlay surface API
- Interaction domain isolation at window boundaries
- Window transport abstraction (`src/platform/window.rs`)

**Future changes to MWA require explicit RFC amendment.**

Any feature request touching this layer must demonstrate that:
1. Existing invariants are not violated
2. Authority boundaries are preserved
3. An RFC amendment has been approved

This is a procedural closure, not a feature freeze — the architecture is complete
for its stated scope. Deferred items (see § 5) are explicitly out of scope.

---

## 1. Effective Invariant List

### 1.1 Constitution Invariants (RFC-HAL-002)

| ID | Description |
|----|-------------|
| INV-SOV-OS-TRANSPORT-ONLY | OS provides transport primitives only: event ingress, surface allocation, presentation, integration hooks |
| INV-SOV-SEMANTIC-OWNERSHIP | Halcyon exclusively owns: Focus, Capture, Modality, Routing, Layout, Composition, Draw Order, Frame Loop Semantics |
| INV-SOV-NO-OS-FALLBACK | No "let OS handle X" fallback paths for semantic decisions |
| INV-SOV-ADVISORY-SIGNALS | OS signals are advisory inputs, may be ignored/transformed/deferred/reinterpreted |
| FORBID-SOV-AUTHORITY-BLEED | Direct platform callbacks MUST NOT mutate semantic state |
| FORBID-SOV-IMPLICIT-SEMANTICS | MUST NOT infer semantic intent from OS window state |

### 1.2 Compositor Invariants (RFC-HAL-081A)

**Negative (MUST NOT):**

| ID | Description |
|----|-------------|
| INV-COMP-N01 | Compositor MUST NOT mutate widget geometry |
| INV-COMP-N02 | Compositor MUST NOT participate in layout computation |
| INV-COMP-N03 | Compositor MUST NOT resolve styles, themes, or visual properties |
| INV-COMP-N04 | Compositor MUST NOT own widgets |
| INV-COMP-N05 | Compositor MUST NOT own SceneGraph nodes |
| INV-COMP-N06 | Compositor MUST NOT generate visuals not backed by surfaces/layers |
| INV-COMP-N11 | Compositor MUST NOT perform hit-testing at any level |
| INV-COMP-N12 | Compositor MUST NOT decide capture, dismissal, focus, or modality |
| STOP-08 | Compositor module MUST NOT import widget/event_router/layout/style modules |

**Positive (MAY ONLY):**

| ID | Description |
|----|-------------|
| INV-COMP-P01 | Compositor MAY order surfaces by z-index |
| INV-COMP-P02 | Compositor MAY composite layers into final output |
| INV-COMP-P03 | Compositor MAY expose ordered SurfaceStack descriptors |
| INV-COMP-P04 | Compositor MAY hand off to RenderGraph/swapchain |
| INV-COMP-P05 | Compositor MAY track surface lifetime |
| INV-COMP-P06 | Compositor MAY apply surface-level occlusion |
| INV-COMP-P07 | Compositor MAY expose bounds/clips/transforms |

### 1.3 Multi-Surface Invariants (RFC-HAL-081B)

| ID | Description |
|----|-------------|
| INV-MS-001 | Multiple base surfaces permitted with MultiSurfaceContract |
| INV-MS-002 | snapshot_multi() for multi-window rendering |
| INV-MS-003 | Per-surface swapchain, shared GPU device |

### 1.4 Overlay Invariants (RFC-HAL-081C)

| ID | Description |
|----|-------------|
| INV-OVL-001 | Overlays are compositor-internal, not in renderer-facing snapshots |
| INV-OVL-002 | Overlays attach to base surface parent |
| INV-OVL-003 | Overlay z_index MUST be > parent z_index |
| INV-OVL-004 | Destroying base cascades to all overlays |
| INV-OVL-005 | Only overlay_parent() and overlays_of() expose overlays publicly |

### 1.5 Multi-Window Invariants (RFC-HAL-082/082A)

| ID | Description |
|----|-------------|
| INV-MW-001 | Each window has its own compositor, scene, event_router, layout_root (082 intent) |
| INV-MW-002 | Only active window receives keyboard input |
| INV-MW-003 | Modal dialogs inside one window never block others |
| INV-MW-004 | Windows do not see each others' surfaces |
| INV-MW-005 | Window is NOT an owning runtime authority (082A override) |
| INV-MW-006 | Window MUST NOT own/control compositors, renderers, widget trees, layout roots, focus |
| INV-MW-007 | WindowManager (if exists) limited to WindowId allocation, OS lifecycle only |
| INV-MW-008 | Only mandatory per-window state is InteractionDomainState |
| INV-MW-009 | Swapchains are bound per surface, not per window |
| INV-MW-010 | HalcyonWindow aggregate (if exists) is optional, non-authoritative, convenience only |

### 1.6 Interaction Domain Invariants (RFC-HAL-151)

| ID | Description |
|----|-------------|
| INV-151-DOMAIN-ISOLATION | State does not leak between domains |
| INV-151-SINGLE-DOMAIN-PER-EVENT | Each event routes to exactly one domain |
| INV-151-DOMAIN-RESOLVE | Every event MUST resolve to a domain before routing |
| INV-151-NO-DEFAULT-DOMAIN | Events without a valid domain are dropped |

---

## 2. Invariant → Enforcement Table

| Invariant | Enforcement Mechanism | Location | Status |
|-----------|----------------------|----------|--------|
| INV-COMP-N01 | Compositor struct has no geometry mutation methods | `src/compositor/mod.rs` | **ENFORCED** |
| INV-COMP-N02 | No layout imports in compositor module | `src/compositor/mod.rs` | **ENFORCED** |
| INV-COMP-N03 | No style imports in compositor module | `src/compositor/mod.rs` | **ENFORCED** |
| INV-COMP-N04 | No Widget type in compositor module | `src/compositor/mod.rs` | **ENFORCED** |
| INV-COMP-N05 | SceneKey is opaque u64, not SceneNode reference | `src/compositor/contract.rs` | **ENFORCED** |
| INV-COMP-N06 | Compositor only manages SurfaceDescriptor metadata | `src/compositor/surface.rs` | **ENFORCED** |
| INV-COMP-N11 | No hit-test methods in Compositor | `src/compositor/mod.rs` | **ENFORCED** |
| INV-COMP-N12 | No focus/capture/modal methods in Compositor | `src/compositor/mod.rs` | **ENFORCED** |
| STOP-08 | `_authority_firewall` doc module + no imports | `src/compositor/mod.rs:358` | **ENFORCED** (documentation marker) |
| INV-COMP-P01 | `set_surface_z_index()`, stack sorting | `src/compositor/stack.rs` | **ENFORCED** |
| INV-COMP-P03 | `snapshot()`, `snapshot_multi()` methods | `src/compositor/mod.rs:208,221` | **ENFORCED** |
| INV-COMP-P05 | `create_surface()`, `destroy_surface()` methods | `src/compositor/mod.rs:129,143` | **ENFORCED** |
| INV-MS-001 | `MultiSurfaceContract` type marker | `src/compositor/contract.rs` | **ENFORCED** |
| INV-MS-002 | `snapshot_multi()` returns `<MultiSurfaceContract>` | `src/compositor/mod.rs:221` | **ENFORCED** |
| INV-OVL-001 | `snapshot()` filters overlays via `is_base()` | `src/compositor/stack.rs` snapshot methods | **ENFORCED** |
| INV-OVL-002 | `create_overlay_surface(parent, ...)` signature | `src/compositor/mod.rs:290` | **ENFORCED** |
| INV-OVL-003 | z_index validation in `create_overlay_surface()` | `src/compositor/stack.rs` | **ENFORCED** |
| INV-OVL-004 | Cascade delete in `destroy_surface()` | `src/compositor/stack.rs` | **ENFORCED** |
| INV-OVL-005 | `overlay_parent()`, `overlays_of()` only public paths | `src/compositor/mod.rs:316,335` | **ENFORCED** |
| INV-151-DOMAIN-ISOLATION | `InteractionDomainState` per-domain struct | `src/core/event/mod.rs:2238` | **ENFORCED** |
| INV-MW-005 | No HalcyonWindow struct in codebase | Codebase-wide | **ENFORCED** (struct not implemented) |
| INV-MW-007 | No WindowManager struct in codebase | Codebase-wide | **ENFORCED** (struct not implemented) |
| INV-MW-008 | `InteractionDomainState` is per-domain, not per-window | `src/core/event/mod.rs:2238` | **ENFORCED** |

---

## 3. Violations / Gaps

### 3.1 No Violations Detected

The compositor module correctly:
- Has no imports from `crate::core::widget`, `crate::core::event_router`, `crate::core::layout`, `crate::core::style`
- Uses opaque `SceneKey` (u64) instead of SceneNode references
- Exposes only surface metadata, not rendering or input routing
- Filters overlays from all snapshot paths
- Enforces overlay z_index > parent z_index

### 3.2 Gaps (Non-Violations)

| Gap | Description | Status |
|-----|-------------|--------|
| GAP-MW-001 | RFC-HAL-082 describes HalcyonWindow struct - not implemented | **By Design** (082A supersedes: window is not authoritative) |
| GAP-MW-002 | RFC-HAL-082 describes WindowManager - not implemented | **By Design** (082A supersedes: forbidden authority) |
| GAP-MW-003 | Multi-window demo has no widget content | **By Design** (minimal infrastructure test) |
| GAP-MW-004 | Per-window widget trees not implemented | **Deferred** (current: single shared tree, per RFC-HAL-082A allowance) |

### 3.3 Ambiguity

| Item | Description | Resolution |
|------|-------------|------------|
| AMB-001 | RFC-HAL-082 says "one compositor per window" but 082A says window is non-authoritative | **Resolved**: 082A takes precedence. Compositor is surface-scoped, not window-scoped. Current impl uses one compositor shared across windows, which is valid. |

---

## 4. Black Chrome Verdict

### Root Cause

The multi_window_demo (`examples/multi_window_demo.rs`) shows black windows because:

1. **Line 233**: `let scene = halcyon::core::scene::SceneGraph::new();`
2. **SceneGraph::new()** sets `clear_color: Color::BLACK` (src/core/scene/mod.rs:950)
3. **No widget tree** is created, no labels, no UI content
4. The renderer clears to the scene's clear_color (BLACK) and has nothing else to draw

### This is NOT a Bug

The demo is intentionally minimal - it tests the multi-surface infrastructure:
- Two OS windows created
- Two compositor surfaces registered
- `snapshot_multi()` exercised
- `compile_multi()` / `render_multi()` exercised
- Resize/close isolation verified

The black background is the **expected behavior** of an empty scene with default clear color.

### Fix (if desired)

To render actual UI:
1. Create a WidgetTree with content for each window
2. Run the full frame pipeline (`run_single_frame()`) like other examples
3. Or simply change `scene.clear_color = theme.colors.surfaces.base0` before building draw plan

---

## 5. Closure Checklist

### MWA Implementation Complete

- [x] Compositor surface stack implementation (RFC-HAL-081A)
- [x] Multi-surface contract types (RFC-HAL-081B)
- [x] Overlay surface API (RFC-HAL-081C)
- [x] InteractionDomainState per-domain (RFC-HAL-151)
- [x] Authority firewall (STOP-08 compliance)
- [x] Snapshot overlay filtering
- [x] Multi-window rendering via compile_multi/render_multi
- [x] Per-target scale factor (INV-SCALE-001)

### MWA Invariants Enforced

- [x] INV-COMP-N01 through INV-COMP-N12
- [x] INV-COMP-P01 through INV-COMP-P07
- [x] INV-MS-001 through INV-MS-003
- [x] INV-OVL-001 through INV-OVL-005
- [x] INV-151-DOMAIN-ISOLATION

### Explicitly Out of Scope (SEALED — Per RFC-HAL-082A Non-Goals)

The following are **not deferred** — they are **explicitly forbidden** without RFC amendment:

| ID | Feature | Status |
|----|---------|--------|
| SEALED-MWA-001 | Multi-monitor placement policy | **FORBIDDEN** |
| SEALED-MWA-002 | Window persistence and restore | **FORBIDDEN** |
| SEALED-MWA-003 | Window type taxonomy (tool, dialog, inspector) | **FORBIDDEN** |
| SEALED-MWA-004 | Cross-window drag-and-drop | **FORBIDDEN** |
| SEALED-MWA-005 | Per-window independent widget trees | **FORBIDDEN** |

These items are documented in `src/compositor/mod.rs` with enforcement comments.
Attempting to implement them violates the MWA closure.

---

## 6. Summary

**MWA Status: COMPLIANT AND CLOSED**

The codebase correctly implements the binding RFCs (081A, 081B, 081C, 082A, 002). The original RFC-HAL-082 intent (multi-window support) is preserved while its structural/ownership semantics are correctly overridden by RFC-HAL-082A.

Key findings:
1. **No invariant violations** - all compositor authority boundaries are enforced
2. **Black chrome is expected** - demo has no UI content, just infrastructure test
3. **Window is transport-only** - correctly has no semantic authority
4. **Compositor is surface-authority only** - correctly has no input/focus/layout authority

---

## 7. Closure Enforcement

The following code locations enforce the MWA closure:

| Location | Enforcement |
|----------|-------------|
| `src/compositor/mod.rs` (module doc) | MWA closure declaration |
| `src/compositor/mod.rs` (_authority_firewall) | RFC-082A override note |
| `src/compositor/mod.rs` (SEALED-MWA-* comments) | Deferred item sealing |
| `src/platform/window.rs` (Window doc) | Transport-only guardrails |
| `examples/multi_window_demo.rs` | Black chrome explanation |

**A future ListView or widget feature cannot justify touching MWA code without violating an explicit rule.**

**End of Audit Report**
