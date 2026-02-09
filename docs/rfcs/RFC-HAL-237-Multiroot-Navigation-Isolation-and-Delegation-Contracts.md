# RFC-HAL-237: Multiroot Navigation Isolation and Delegation Contracts

**Status:** Draft (Binding upon adoption)
**Layer:** NavigationHost Infrastructure / Domain Isolation
**Owner:** Core Architecture
**Depends On:** RFC-HAL-228 through HAL-236
**Applies To:** Embedded applications, inspector panels, dashboards, previews, multiroot surface domains

---

## 0. Purpose

This RFC defines how multiple NavigationHost instances may coexist in the runtime without violating projection authority, surface lifecycle, or input/focus isolation.

It introduces Multiroot Isolation Contracts and Delegation Semantics, preventing navigation contamination or cross-domain leakage.

---

## 1. Motivation

Advanced Halcyon use cases require embedding or layering:
- In-app preview surfaces
- Embedded editors
- Inspector panels with local navigation
- Nested apps inside a dashboard

Each must maintain its own independent navigation stack while still interoperating under global input, layout, and rendering contracts.

---

## 2. Multiroot Authority Model

Each NavigationHost instance defines a navigation domain. Within a domain:
- All surfaces are governed by a single projection + guard system
- All inputs are routed locally unless explicitly delegated
- Lifecycle and overlays are scoped

No implicit cross-host projection is permitted.

---

## 3. Binding Invariants

### INV-237-A: Navigation domains are isolated by default

No surface, input, or projection may cross NavigationHost boundaries without explicit delegation.

### INV-237-B: Input events are routed per host

Focus, pointer, and keyboard input are scoped to the active NavigationHost unless delegated through the input fusion layer.

### INV-237-C: Surface projection is scoped

A surface projected by Host A cannot resolve paths in Host B.

### INV-237-D: Delegation requires contract

Host A may delegate resolution to Host B only via an explicit contract. The delegated host must be declared and scoped.

### INV-237-E: Overlays are local

Overlay stacks are per-domain. Modal overlays must not span hosts.

### INV-237-F: NavigationIntents are non-global

A NavigationIntent must be scoped to its origin host. Forwarding or rebinding across domains is illegal unless delegated.

---

## 4. Use Cases and Topologies

- **Split Navigation:** Application with independent left and right panels, each with its own surface stack
- **Embedded Inspector:** Widget or view projects a nested NavigationHost for editing context
- **Live Preview Surface:** NavigationHost used to simulate sub-app navigation in parallel to the real one
- **Popup with Local Flow:** Dialog or overlay projects its own surface graph for contained progression

---

## 5. Delegation Contracts

Hosts may establish delegation rules via:
- Registered delegation handlers
- Scoped bridge paths (e.g., `/app/editor/preview`)
- Guard-level approval of cross-domain intents

Delegation is always application-defined. No implicit fallthrough.

---

## 6. Enforcement Mechanisms

- NavigationHost registry must track all active domains
- Host ID is bound to all paths and intents
- Input fusion layer must isolate per-domain focus/input channels
- Surface graph and overlay stack are scoped to each host instance

---

## 7. Forbidden Patterns

- A surface resolving `/some/path` globally without host context
- Cross-host view injection
- Overlay spawned by Host A projected inside Host B
- Global NavigationIntent dispatch without scoping
- Multiroot widget hierarchy mixing unrelated hosts

---

## 8. Future Extensions

- Cross-host undo/redo contracts
- Multiroot state synchronization
- Global search with scoped projection
- Host federation model for runtime shell environments

---

## 9. Status

Draft. To become Binding upon adoption.
