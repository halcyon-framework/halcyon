**RFC-HAL-162 — Window and Domain Lifecycle and Signal Teardown**

**Status:** Binding
**Layer:** Core / Engine Substrate
**Scope:** WindowId and InteractionDomainId lifecycle, signal teardown semantics
**Depends on:** RFC-HAL-002, RFC-HAL-082A, RFC-HAL-151, RFC-HAL-161
**Conflicts with:** Semantic WindowManager, implicit signal rerouting, OS-driven lifecycle authority

---

## 1. Problem Statement

Halcyon now supports binding-grade cross-window signaling (RFC-HAL-161).
However, without explicit lifecycle and teardown semantics, the following remain undefined:

* Signals targeting windows/domains that are closing or already closed
* Ordering between teardown and pending signal delivery
* Validity of `WindowId`, `InteractionDomainId`, and `SignalEndpoint` over time
* Whether “send-after-close” is an error, a drop, or undefined behavior

These ambiguities will surface under ListView, dialog workflows, and multi-window stress.
This RFC defines **hard lifecycle laws** so teardown behavior is deterministic, testable, and sovereign.

---

## 2. Design Principles

1. **Lifecycle is engine-owned**
   OS notifications are advisory only. Halcyon decides validity.

2. **Invalid targets never resurrect**
   Once a window or domain is closed, no signal may reach it.

3. **Silence over magic**
   No implicit rerouting, rebinding, or fallback delivery.

4. **Determinism over convenience**
   Same sequence → same drops, every time.

5. **No new authorities**
   This RFC adds rules, not managers.

---

## 3. Terminology

* **Alive**: A window/domain registered and valid for signal delivery
* **Closing**: Teardown initiated but not yet finalized
* **Closed**: Fully torn down; identity permanently invalid
* **Pending Signal**: Enqueued in `SignalBus` but not yet delivered

---

## 4. Lifecycle States

### 4.1 Window Lifecycle

```
Created → Alive → Closing → Closed
```

* **Created**: `WindowId` allocated, not yet exposed
* **Alive**: Eligible for signal delivery
* **Closing**: Teardown initiated; no new delivery permitted
* **Closed**: Identity invalid forever

### 4.2 Interaction Domain Lifecycle

```
Created → Alive → Closing → Closed
```

Domains follow identical semantics, independent of windows.

---

## 5. Signal Delivery Rules (Binding)

### 5.1 Target Validity at Delivery Time

Signal delivery checks validity **at delivery**, not enqueue time.

| Target State | Delivery Result |
|--------------|-----------------|
| Alive        | Delivered       |
| Closing      | Dropped         |
| Closed       | Dropped         |

Dropped signals are **silently discarded** in release builds.

---

### 5.2 Send-After-Close Semantics

* Enqueueing a signal to a **Closed** target:

    * **Debug**: assertion / diagnostic log
    * **Release**: dropped silently

* Enqueueing to **Closing** target:

    * Allowed (enqueue is always safe)
    * Guaranteed to be dropped at delivery

This preserves enqueue safety (RFC-161) without reviving dead targets.

---

### 5.3 Broadcast Semantics

For broadcast targets:

* Each window/domain is evaluated independently
* Closed or closing recipients are skipped
* No partial failure state exists

Broadcast is **best-effort over alive targets only**.

---

## 6. SignalEndpoint Semantics

* `SignalEndpoint` validity is strictly tied to its owner
* When a window/domain enters **Closing**:

    * Its endpoint is immediately invalid for delivery
* Endpoints are never reassigned or recycled

There is no global endpoint registry accessible to user code.

---

## 7. Ordering Guarantees

1. Teardown always precedes delivery in the same frame
2. A signal enqueued **before** teardown but delivered **after** teardown is dropped
3. No signal may observe a half-torn-down target

This is enforced by ordering teardown **before** `deliver_signals()` in the frame.

---

## 8. Forbidden Behaviors (Absolute)

The engine MUST NOT:

* Reroute signals from dead targets
* Auto-rebind endpoints
* Deliver teardown notifications as implicit signals
* Allow OS callbacks to trigger signal delivery
* Delay teardown to “flush” signals

Any of the above requires a new RFC.

---

## 9. Engine-Grade Invariants (Binding)

**INV-LIFE-001 (Identity Finality)**
Once a `WindowId` or `InteractionDomainId` enters `Closed`, it MUST NEVER become valid again.

**INV-LIFE-002 (No Post-Mortem Delivery)**
Signals MUST NOT be delivered to targets in `Closing` or `Closed` state.

**INV-LIFE-003 (Delivery-Time Validation)**
Target validity MUST be checked at delivery, not enqueue.

**INV-LIFE-004 (Silent Drop Policy)**
Dropped signals MUST NOT cause side effects in release builds.

**INV-LIFE-005 (Endpoint Invalidation)**
`SignalEndpoint` becomes invalid immediately when its owner enters `Closing`.

**INV-LIFE-006 (No Implicit Compensation)**
The engine MUST NOT reroute, duplicate, or “make up for” dropped signals.

**INV-LIFE-007 (Deterministic Teardown Ordering)**
Given identical frame ordering, signal drops vs delivery MUST be identical.

---

## 10. Integration Points (Binding)

* Teardown logic: window/domain destruction paths
* Signal delivery: `core::app::deliver_signals()` (RFC-161)
* Validity checks: internal to `SignalBus` or its dispatcher

No new public APIs are introduced.

---

## 11. Non-Goals

This RFC does NOT define:

* UI close confirmations
* Modal stack unwinding
* Persistence or restore
* Cross-window drag-and-drop
* Application-level policies

---

## 12. Summary

RFC-HAL-162 seals lifecycle behavior for windows and interaction domains.

It guarantees:

* No ghost delivery
* No resurrection
* No timing-dependent ambiguity

This closes the last structural hole before ListView-scale pressure.

**End of RFC-HAL-162**
