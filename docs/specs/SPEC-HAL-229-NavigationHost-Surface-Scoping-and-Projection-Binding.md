# SPEC-HAL-229: NavigationHost Surface Scoping & Projection Binding

**Status:** Draft (Binding upon adoption)
**Layer:** Application Navigation / Surface Architecture
**Scope:** NavigationHost scoping, projection binding, multi-surface rules
**Applies To:** NavigationHost, Breadcrumbs, TabBar, future navigation controls, overlays
**Ground Truth:** SPEC-HAL-201, SPEC-HAL-220, SPEC-HAL-226, SPEC-HAL-227, SPEC-HAL-228

---

## 0. Purpose

SPEC-HAL-228 defines NavigationHost as the single source of truth for navigation state. It does not define how NavigationHost relates to surfaces (windows, modals, overlays) or how controls bind to a host.

Halcyon is multi-surface and overlay-heavy. Without explicit scoping rules:
- implementations will assume a single global navigation state
- overlays will inherit or corrupt parent navigation by accident
- controls will scan widget trees or focus trees to "find" a host
- multi-window configurations will share state that must be independent

This SPEC locks surface-scoping and explicit projection binding before those assumptions enter code.

---

## 1. Definitions (Binding)

### Surface

A surface is an independent rendering and event root. Surfaces include:
- a window
- a modal root
- an overlay root

Each surface is a boundary for navigation authority. Surfaces do not share navigation state unless explicitly bound.

### Projection

A projection is a navigation control (Breadcrumbs, TabBar, etc.) that renders state from a NavigationHost. A projection has no navigation authority. It reads state and emits intents.

### Binding

Binding is the explicit wiring of a projection to a specific NavigationHost instance. Binding is always caller-provided. It is never discovered, inferred, or inherited.

---

## Invariant Class A — Authority & Scope

### INV-229-A1: NavigationHost Is Surface-Scoped

A NavigationHost owns navigation state for one surface. It does not own navigation state across surfaces. A NavigationHost must not outlive the surface that owns it.

---

### INV-229-A2: Multiple NavigationHosts May Exist Simultaneously

Multiple surfaces may each own a NavigationHost. These hosts are independent. No synchronization occurs between them unless explicitly implemented by application code outside the host.

---

### INV-229-A3: No Implicit Cross-Surface Propagation

Navigation state changes in one host must not propagate to another host. There is no broadcast, no event bus, no shared state between hosts unless application code explicitly creates it.

---

## Invariant Class B — Projection Binding

### INV-229-B1: Controls Never Query Ambient Navigation State

No navigation control may:
- search for a NavigationHost in the widget tree
- query a global or singleton host
- infer host identity from context, focus, or ancestry

Controls receive state explicitly or render nothing.

---

### INV-229-B2: Controls Receive Host Projection Explicitly

A navigation control must be given its projection data (path, current node) by the caller. The caller is responsible for reading from the correct NavigationHost and providing the data.

The control never holds a reference to the host. It holds projected data. Binding occurs through projected data, not through references to NavigationHost itself.

---

### INV-229-B3: No Silent Rebinding

A control instance must not silently change which host it projects. If the caller provides data from a different host across frames, the control renders whatever it receives — but the caller owns that decision. The control must not detect, prevent, or react to the change.

---

## Invariant Class C — Overlays

### INV-229-C1: Overlays Are Surfaces

An overlay root is a surface. It may:
- own its own NavigationHost (independent navigation within the overlay)
- project a parent surface's NavigationHost (if explicitly bound by the caller)
- own no NavigationHost (no navigation state within the overlay)

All three are valid. The choice is made by the caller, never by the overlay.

---

### INV-229-C2: Overlay Closure Must Not Mutate Parent Host Implicitly

Closing, dismissing, or destroying an overlay must not:
- mutate the parent surface's NavigationHost state
- emit navigation intents to the parent host
- trigger NavigateBack or any other intent

If an overlay must affect parent navigation on close, the application code must emit that intent explicitly after overlay dismissal.

---

### INV-229-C3: Tooltip/Menu Overlays Must Not Introduce Navigation Authority

Overlays governed by SPEC-HAL-226 (TooltipSurface) and SPEC-HAL-227 (Tutorial) are informational and policy surfaces. They must not:
- own a NavigationHost
- project navigation state
- emit navigation intents

Menu overlays (DropdownMenu, PopupMenu) may emit selection intents that the caller maps to navigation intents. The menu itself has no navigation authority. Menu overlays must not directly emit NavigationIntent.

---

## Invariant Class F — Forbidden Behaviors

### INV-229-F1: No Singleton/Global NavigationHost

There must be no globally accessible NavigationHost instance. No static, no thread-local, no service locator. Hosts are owned by the surface or application code that creates them.

---

### INV-229-F2: No Widget-Tree Scanning

No code may traverse the widget tree to locate a NavigationHost. Host identity is never structural.

---

### INV-229-F3: No Focus-Tree Inference

No code may use focus state, focus ancestry, or keyboard focus to determine which NavigationHost a control should project. Focus and navigation are independent concerns.

---

## 2. Canonical Scenarios

### Two Windows, Two Hosts

Window A owns HostA. Window B owns HostB. Each window contains Breadcrumbs. BreadcrumbsA projects HostA state. BreadcrumbsB projects HostB state. Navigating in Window A has no effect on Window B.

### Modal Wizard With Its Own Host

A modal overlay owns HostModal for wizard step navigation. The parent window owns HostParent. Breadcrumbs inside the modal project HostModal. Closing the modal destroys HostModal. HostParent is unchanged.

### Overlay Breadcrumbs Bound to Parent Host

An overlay contains Breadcrumbs that the caller explicitly wires to HostParent. The overlay does not own a host. Clicking a crumb in the overlay emits an intent that the caller routes to HostParent. This is valid because the binding is explicit.

---

## 3. Acceptance Criteria

- Any navigation control instantiated without projection data renders nothing (zero visual, zero layout, zero hit regions) — consistent with SPEC-HAL-220 absent-authority behavior
- No spec language in SPEC-HAL-228 or SPEC-HAL-229 implies a single global navigation state
- Multiple NavigationHost instances can coexist without interference
- Overlay creation and destruction does not mutate any NavigationHost unless application code explicitly emits an intent
- No navigation control discovers its host — all binding is caller-provided
- Removing NavigationHost wiring from a surface must not degrade into implicit or cached navigation behavior
