# SPEC-HAL-228: NavigationHost — Navigation State Authority & Resolution

**Status:** Draft (Binding upon adoption)
**Layer:** Application Navigation / State Authority
**Scope:** Navigation state ownership and resolution
**Applies To:** Breadcrumbs, TabBar, future NavigationRail, navigation-aware content
**Ground Truth:** SPEC-HAL-201, SPEC-HAL-207, SPEC-HAL-219, SPEC-HAL-220

---

## 0. Purpose

Define a single, explicit authority responsible for navigation state, separating:
- navigation intent emission (controls)
- from navigation state ownership and resolution (application policy)

This SPEC exists to prevent:
- navigation controls drifting out of sync
- widgets guessing or caching navigation state
- implicit navigation "fixups" inside UI components
- double-activation and focus/selection desync bugs

The Breadcrumbs double-click bug is a direct consequence of this authority not existing.

---

## 1. Problem Statement (Observed Failure)

With SPEC-219 (TabBar) and SPEC-220 (Breadcrumbs):
- Controls emit navigation intents correctly
- Controls do not own navigation state (by design)

Observed failures:
- Breadcrumb visual focus can diverge from actual navigation state
- Re-navigation does not mutate breadcrumb path
- Multiple controls cannot converge on a single truth
- Widgets remain correct individually, but system behavior is wrong

This is not a widget bug.
This is a missing layer.

---

## 2. Conceptual Definition

NavigationHost is:
- the single source of truth for navigation state
- non-visual
- non-widget
- intent-driven
- deterministic

It:
- receives navigation intents
- resolves them into a canonical navigation state
- exposes that state to navigation controls
- never renders UI
- never handles input directly

---

## 3. Architectural Positioning

| Layer | Responsibility |
|-------|----------------|
| Navigation Controls (219, 220) | Emit navigation intents |
| NavigationHost (228) | Own and resolve navigation state |
| Application | Provide routes, content, persistence |

Controls never talk to each other.
They only talk to the host.

---

## Invariant Class A — Authority

### INV-228-A1: Single Navigation Authority

Exactly one NavigationHost owns navigation state.

---

### INV-228-A2: Controls Are Stateless

Breadcrumbs, TabBar, etc. must not cache or infer navigation state.

---

## Invariant Class B — Intent Resolution

### INV-228-B1: Explicit Intent Input

NavigationHost reacts only to explicit navigation intents.

---

### INV-228-B2: Deterministic Resolution

Same current state + same intent → same resulting state.

---

## Invariant Class C — State Exposure

### INV-228-C1: Push, Not Pull

Navigation state is pushed to controls explicitly.

---

### INV-228-C2: No Widget Querying

NavigationHost never inspects widgets or focus trees.

---

## Invariant Class D — Synchronization

### INV-228-D1: All Navigation Controls Are Projections

Breadcrumbs, TabBar, etc. are projections of NavigationHost state.

---

### INV-228-D2: No Partial Updates

Navigation state updates atomically.

---

## 4. Minimal Architecture Shape

NavigationIntent:
- NavigateTo(id)
- NavigateBack
- NavigateForward (optional, future)

NavigationState:
- current node
- optional path (for breadcrumbs)
- optional selection (for tabs)

NavigationHost:
- current state
- apply(intent) -> new state
- subscribe / publish state updates

No widgets.
No layout.
No rendering.

---

## 5. Non-Goals

SPEC-HAL-228 does NOT define:
- routing tables
- URL handling
- history persistence
- animations
- content mounting
- deep linking

Those are future layers.

---

## 6. Acceptance Criteria

- Breadcrumbs update when navigation changes
- TabBar selection stays in sync
- Double-activation does not desync visuals
- Removing NavigationHost reintroduces the observed bug
- Widgets remain unchanged
