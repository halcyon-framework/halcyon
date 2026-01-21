# RFC-HAL-161 — Cross-Window Communication and Signals

**Status:** Draft  
**Layer:** Core / Engine Substrate  
**Scope:** Engine-internal cross-window and cross-domain signaling  
**Depends on:** RFC-HAL-002, RFC-HAL-082A, RFC-HAL-150, RFC-HAL-151, RFC-HAL-152  
**Conflicts with:** Any semantic WindowManager, cross-window input routing, compositor authority

---

## 1. Problem Statement

Halcyon supports multiple windows and strict interaction-domain isolation.  
What is missing is a **first-class, engine-native mechanism for cross-window communication** that:

- allows request/response (e.g. dialog → opener),
- allows targeted delivery (to one window or domain),
- allows explicit broadcast,
- optionally allows a custom channel/endpoint to be passed at window creation,

**without** introducing new authority, violating isolation, or creating re-entrancy hazards.

This RFC defines a **pure data signaling substrate**, not an application framework, not a UI policy layer, and not an OS
abstraction.

---

## 2. Design Principles

**P1 — Engine-internal only**  
Cross-window communication is an engine concern, not an OS, compositor, or widget concern.

**P2 — No authority creation**  
Signals carry information only. They do not grant focus, capture, modality, layout, or routing authority.

**P3 — Explicit addressing**  
All delivery is explicit. No implicit fan-out, no “current window” magic.

**P4 — Phase-correct**  
Signal delivery must occur in a dedicated engine phase and must never re-enter routing, layout, scene build, or paint.

**P5 — Deterministic**  
Given identical enqueue order, delivery order is identical.

**P6 — Typed and inspectable**  
Payloads are structurally defined. Hidden dynamic downcasting is forbidden.

---

## 3. Non-Goals

This RFC explicitly does **not** define or solve:

- a semantic `WindowManager`,
- per-window widget trees,
- modal UI policy,
- cross-window drag-and-drop,
- persistence, window taxonomy, or multi-monitor placement,
- application-level dialog frameworks.

---

## 4. Conceptual Model

### 4.1 Signal Bus

A **system-scoped signal bus** owned by Halcyon core.

- Exists once per engine instance.
- Independent of compositor, renderer, widgets, and platform glue.
- Stores messages in a bounded queue.
- Delivers messages only during a dedicated delivery phase.

### 4.2 Addressing

Signals are addressed explicitly to one of:

- a specific `WindowId`,
- a specific `InteractionDomainId`,
- a broadcast scope (`AllWindows`, `AllDomains`).

No implicit inheritance or fallback is permitted.

### 4.3 Endpoints

An **endpoint** is a pure data handle identifying a receiver.

- Endpoints do not own state.
- Endpoints do not imply authority.
- An endpoint may be optionally passed at window creation to allow private channels.

---

## 5. Message Model

### 5.1 Envelope

Every signal is wrapped in a stable envelope:

```rust
struct SignalEnvelope {
    source: SignalSource,
    target: SignalTarget,
    kind: SignalKind,
    payload: SignalPayload,
}
````

### 5.2 Source

```rust
enum SignalSource {
    Window(WindowId),
    Domain(InteractionDomainId),
    System,
}
```

### 5.3 Target

```rust
enum SignalTarget {
    Window(WindowId),
    Domain(InteractionDomainId),
    BroadcastWindows,
    BroadcastDomains,
}
```

### 5.4 Kind

```rust
enum SignalKind {
    Request,
    Response,
    Notification,
}
```

### 5.5 Payload (Typed Payload Law)

Payloads **must be closed and inspectable**.

Allowed forms:

* a closed enum defined in core,
* an application-defined numeric message id + byte payload,
* another explicitly typed, non-dynamic structure.

Forbidden:

* `Any`,
* trait-object downcasting,
* hidden dynamic dispatch.

---

## 6. Delivery Semantics

### 6.1 Queueing

* Signals are enqueued immediately.
* Enqueueing is allowed from any engine-safe context.
* No synchronous delivery is permitted.

### 6.2 Delivery Phase

Signals are delivered **only** during a designated engine step:

> **Signal Delivery Phase**
> Runs after input routing and before frame finalization.
> Never during layout, scene build, or paint.

Delivery may only:

* notify registered handlers,
* enqueue deferred mutations,
* update non-visual state.

### 6.3 No Re-entrancy

Signal delivery **must not**:

* route input events,
* perform hit-testing,
* trigger layout,
* build scene graphs,
* invoke compositor logic.

Violations are fatal invariant breaches.

---

## 7. Backpressure Policy

The signal bus is **bounded**.

Policy (binding):

* **Drop-oldest** when capacity is exceeded.

Rationale:

* Prevents unbounded memory growth.
* Preserves most recent intent.
* Deterministic and testable.

---

## 8. Window Creation Integration

If a window creation API exists:

* it **may** accept an optional `SignalEndpoint`,
* the endpoint is attached as a pure receiver handle,
* no semantic authority is implied.

If no such API exists yet, this RFC introduces **no new window framework**.

---

## 9. Interaction-Domain Compatibility

Signals are **not input**.

* They do not affect focus, capture, modality, or routing.
* They do not cross domain boundaries implicitly.
* A domain may only observe signals explicitly addressed to it.

---

## 10. Engine-Grade Invariants (Binding)

**INV-XWIN-001 — Authority**
Cross-window communication is engine-internal and MUST NOT grant semantic authority to OS windows or platform callbacks.

**INV-XWIN-002 — No implicit fan-out**
Signals MUST NOT deliver to any target not explicitly addressed, except via explicit broadcast APIs.

**INV-XWIN-003 — Phase-correct delivery**
Signals MUST be delivered only during the Signal Delivery Phase.

**INV-XWIN-004 — No re-entrancy**
Signal delivery MUST NOT synchronously invoke routing, layout, scene build, or compositor operations.

**INV-XWIN-005 — Deterministic ordering**
Given identical enqueue order, delivery order MUST be identical.

**INV-XWIN-006 — Isolation compatibility**
Signal delivery MUST NOT alter focus, capture, modality, or cause cross-domain input effects.

**INV-XWIN-007 — Typed payload law**
Payloads MUST be stable and inspectable; dynamic downcasting is forbidden.

**INV-XWIN-008 — Bounded growth**
The bus MUST enforce a bounded queue with drop-oldest semantics.

---

## 11. Examples (Non-Normative)

* A CRUD dialog window sends a `Response` signal to its opener window.
* A settings window broadcasts a `Notification` to all windows.
* A tool window uses a private endpoint passed at spawn to communicate with its parent.

---

## 12. Open Questions

* Whether request/response correlation ids should be standardized or left to payloads.
* Whether domain-level handlers should be pull- or push-registered.

These do not block initial implementation.

---

## 13. Summary

RFC-HAL-161 introduces a **minimal, sovereign, deterministic, and safe** cross-window signaling substrate.

It adds **communication without authority**, **coordination without coupling**, and **flexibility without policy**,
preserving Halcyon’s core sovereignty guarantees.

No UI behavior is implied. No architectural shortcuts are taken.
