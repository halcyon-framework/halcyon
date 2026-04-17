# SPEC-HAL-234: Surface Lifecycle and Termination Authority

**Status:** Draft (Binding upon adoption)
**Layer:** Navigation / Surface Orchestration Authority
**Owner:** Core Architecture
**Depends On:** SPEC-HAL-150, SPEC-HAL-163, SPEC-HAL-228
**Enables:** SPEC-HAL-233, SPEC-HAL-235, SPEC-HAL-236, SPEC-HAL-237

---

## 1. Purpose

This SPEC defines surface lifecycle and termination authority in Halcyon.

It establishes:
- which subsystem may request surface termination
- which subsystem may execute surface termination
- when termination is legal
- when termination is forbidden

This SPEC explicitly prevents lifecycle logic from leaking into the compositor and prevents widgets, focus logic, or overlays from destroying surfaces.

---

## 2. Definitions

### Surface

A compositor-managed rendering unit identified by compositor::SurfaceId, hosting a scene subtree.

### Navigation Surface

A surface created as a result of navigation path resolution.

### Orchestrator

The NavigationSurfaceOrchestrator that translates navigation state changes into compositor mutations.

### Termination

Permanent destruction of a surface via Compositor::destroy_surface.

---

## 3. Authority Model

### 3.1 Exclusive Execution Authority

### INV-234-A1

Only the NavigationSurfaceOrchestrator may execute surface destruction.

Execution is defined as calling:
- Compositor::destroy_surface(...)

No other subsystem may call this for navigation-managed surfaces.

---

### 3.2 Request Authority

The following subsystems may request termination:

| Subsystem | May Request | Notes |
|---|---|---|
| NavigationHost | Yes | Via navigation path change |
| Step Controller (SPEC-233) | Yes | Semantic only |
| Application Layer | Yes | Through navigation intents |
| Focus System | No | Explicitly forbidden |
| Widget Layer | No | Explicitly forbidden |
| Compositor | No | No semantic knowledge |

### INV-234-A2

A request to terminate a surface does not imply execution.

---

## 4. Lifecycle States

Each navigation-managed surface is in exactly one lifecycle state:

Created -> Active -> Inactive -> Terminating -> Destroyed

### State Semantics

- **Created** — Surface exists in compositor but is not visible.
- **Active** — Surface is visible and corresponds to the current navigation node.
- **Inactive** — Surface exists but is hidden (ancestor surfaces).
- **Terminating** — Surface is scheduled for destruction; no interaction allowed.
- **Destroyed** — Surface no longer exists in compositor.

### INV-234-S1

A destroyed surface must never re-enter any other state.

---

## 5. Legal Termination Conditions

Termination is legal only if all conditions hold:
1. Surface is not the root surface
2. Surface is not present in the new navigation path
3. Surface is not hosting an active overlay
4. Surface is not the current active surface

### INV-234-T1

If any condition fails, termination is forbidden.

---

## 6. Termination Triggers

### 6.1 Navigation Path Shrink

When navigation path transitions from:

`[A, B, C, D] -> [A, B]`

Surfaces corresponding to C and D become eligible for termination.

Execution:
- performed only by the orchestrator
- ordered from deepest to shallowest

---

### 6.2 Redirected Navigation

When a redirect replaces a target node:

`NavigateTo(X) -> RedirectTo(Y)`

Any surface created for X must not survive.

### INV-234-T2

No "ghost" surfaces may exist for redirected nodes.

---

## 7. Explicitly Forbidden Behaviors

### Hard Prohibitions

### INV-234-F1

Widgets must never destroy surfaces.

### INV-234-F2

Focus routing must never destroy surfaces.

### INV-234-F3

Overlays must never destroy parent surfaces.

### INV-234-F4

Compositor must never infer lifecycle decisions.

### INV-234-F5

NavigationHost must not call compositor APIs.

---

## 8. Compositor Boundary Guarantee

This SPEC does not add:
- lifecycle state to compositor
- semantic flags to compositor
- navigation knowledge to compositor

The compositor remains mechanical only.

All lifecycle authority lives above it.

### INV-234-C1

Violation of compositor semantic-freedom is a hard architectural failure.

---

## 9. Observability (Read-Only)

Allowed read-only queries:
- active surface id
- surface existence
- surface visibility

No subsystem may infer lifecycle transitions from compositor state alone.

---

## 10. Non-Goals

This SPEC does not define:
- animation
- visual transitions
- timing
- resource cleanup policies
- OS-level windowing behavior

---

## 11. Summary (Normative)

- NavigationSurfaceOrchestrator is the sole execution authority
- NavigationHost is semantic only
- Termination is explicit, ordered, and constrained
- Compositor remains purely mechanical
- Lifecycle leaks are structurally forbidden
