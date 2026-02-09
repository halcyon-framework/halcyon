# RFC-HAL-234: Surface Lifecycle and Termination Authority

**Status:** Draft (Binding upon adoption)
**Layer:** Navigation Infrastructure / Projection Engine
**Owner:** Core Architecture
**Depends On:** RFC-HAL-228 through RFC-HAL-233
**Applies To:** All projected surfaces, step flows, modal overlays, embedded navigation hierarchies

---

## 0. Purpose

This RFC defines the legal lifecycle of all projected UI surfaces — from entry to termination — under NavigationHost governance.

It introduces termination authority and bans implicit or widget-local destruction of surfaces. It formalizes how surfaces are deactivated, removed, or persisted, and under what policies teardown, revalidation, and reentry may occur.

---

## 1. Motivation

With HAL-228–233 in place, all surface creation and progression are governed. However, surface termination remains ambiguous:
- Who decides when a surface is removed?
- What happens when a user navigates backward?
- Should a dismissed overlay be destroyed or cached?
- Can a surface be reentered with previous state?

HAL-234 resolves this by defining explicit lifecycle modes and tying them to projection authority.

---

## 2. Lifecycle States

Every projected surface transitions through the following states:
- **Projected:** Resolved and actively rendered
- **Active:** Receives input/focus
- **Hidden:** Temporarily suppressed (e.g., overlay obscured)
- **Terminated:** Permanently removed from the runtime
- **Reentered:** Re-projected after prior termination or hiding

---

## 3. Termination Authority

Surfaces may only be terminated by one of the following:
- `NavigationIntent::Pop`
- Step completion with teardown policy = `destroy_on_exit`
- Overlay dismissal resolved via NavigationHost
- Application-level override via NavigationGuard

Widgets may request termination (e.g., close button) but must dispatch an intent — they do not own lifecycle.

---

## 4. Binding Invariants

### INV-234-A: Surfaces may not self-terminate

A widget may not destroy its own projection. All terminations are host-executed.

### INV-234-B: All terminations are explicit

A surface cannot be removed via implicit state mutation, view replacement, or control-local logic.

### INV-234-C: Teardown behavior must be declared

Each surface must declare one of:
- `destroy_on_exit`
- `persist_in_memory`
- `revalidate_on_reentry`

### INV-234-D: Back navigation is not surface-specific

Back intent (`NavigationIntent::Pop`) unwinds projection stack, not component tree. Back logic must not be scoped to a widget.

### INV-234-E: All surface exits must be audit-traceable

Termination must leave a trace in host state or audit log for post-hoc resolution validation.

---

## 5. Teardown Policies

Each surface must be bound to a teardown mode:

| Mode | Description |
|------|-------------|
| `destroy_on_exit` | Drops surface state and memory immediately on termination |
| `persist_in_memory` | Keeps surface in memory for fast reentry (used in wizards) |
| `revalidate_on_reentry` | Keeps state but re-triggers guards and projections |

---

## 6. Backstack Resolution Model

The NavigationHost maintains a projection stack. Popping a surface:
- Removes its entry
- Triggers teardown policy
- Emits a lifecycle event (optional)
- Resolves to prior surface unless blocked by guard

Widgets may not manage this stack directly.

---

## 7. UI Overlay and Embedded Surface Notes

- Modal dialogs are terminated via `NavigationIntent::Dismiss`
- Overlays that host internal views (coachmarks, tooltips) must also declare teardown policy
- Embedded navigation contexts (e.g., wizard inside a surface) must comply recursively

---

## 8. Violations and Forbidden Patterns

- `self.terminate()` or similar logic in a control
- View switching via `Some(self.state)` replacing surface identity
- Silent drop of a surface due to local state mutation
- Bypassing teardown policies via unmount hacks

---

## 9. Forward Enforcement

Future RFCs (e.g., HAL-237 Multiroot) must honor HAL-234's lifecycle law. All navigation systems layered above or below must delegate lifecycle enforcement back to the host.

---

## 10. Status

Draft. To become Binding upon adoption.
