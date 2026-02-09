# RFC-HAL-235: Focus Resolution and Routing Authority

**Status:** Draft (Binding upon adoption)
**Layer:** Input Routing / Navigation Lifecycle
**Owner:** Core Architecture
**Depends On:** RFC-HAL-038, RFC-HAL-228 through RFC-HAL-234
**Applies To:** All projected surfaces, overlays, step-based flows, modal containers

---

## 0. Purpose

This RFC defines how focus is claimed, assigned, and returned across all projected UI surfaces within Halcyon's navigation model.

It elevates focus behavior from heuristics ("first focusable") to a governed system under NavigationHost coordination. It enforces authority boundaries between focus origin, propagation, and resolution.

---

## 1. Motivation

Current systems often rely on implicit or local-first focus:
- First focusable widget gets it
- Modals hijack focus and forget to return it
- Navigation into new surfaces breaks continuity

This leads to invisible focus, input loss, broken tab cycles, and inaccessible flows.

Focus is part of structural authority. It must be governed.

---

## 2. Authority Ownership

Focus resolution belongs to NavigationHost. Controls may:
- Request focus
- Accept focus
- Forward focus

...but they do not assign it independently.

---

## 3. Binding Invariants

### INV-235-A: Surface entry focus is declarative

Each surface must declare its `focus_entry_policy`:
- `first_focusable`
- `explicit_binding(id)`
- `defer_to_parent`

### INV-235-B: Focus return path is maintained by the host

When a surface exits, its prior focus path must be restored unless explicitly overridden.

### INV-235-C: Focus capture must be explicit

No component may absorb focus or trap it without declaring `focus_capture_policy`.

### INV-235-D: Overlays inherit or suspend focus chain

Tooltips, popovers, dialogs must declare if they suspend or participate in focus traversal.

### INV-235-E: Focus state is a host-managed field, not local state

A control may not track its own focus as a side-channel. It must derive from host-routed state.

---

## 4. Focus Path Chain

Focus routing is a chain:
- NavigationHost resolves entry target
- Target widget receives routed focus event
- Widget may forward, reject, or capture focus
- Host tracks last-focus path per surface
- On exit, previous path is restored (unless invalid)

---

## 5. Cross-Surface Focus Semantics

- Back navigation restores last-focus path
- Reentry may apply `revalidate_focus_policy`
- Focus may be blocked by guard, visibility, or disabled state
- Multiroot environments must isolate focus per domain (see HAL-237)

---

## 6. Use Cases Governed

- **Wizard step entry:** Step declares entry focus target
- **Dialog popover:** May suspend host focus chain, then restore
- **Coachmark overlay:** Must not steal focus unless declared
- **Back from settings screen:** Focus returns to invoking control

---

## 7. Forbidden Patterns

- `.focus()` inside widget `on_mount`
- `has_focus: bool` as internal field
- Local tab key handling that bypasses routed intent
- Forgetting to restore focus on overlay dismissal
- Assumption that first focusable = entry focus

---

## 8. Event Flow Binding

- All focus claims are routed via InputFusionLayer → NavigationHost
- Host emits `FocusChangeEvent`
- Controls react via declarative focus roles

---

## 9. Status

Draft. To become Binding upon adoption.
