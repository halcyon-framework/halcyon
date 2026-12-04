**SPEC-HAL-162 — Window and Domain Lifecycle and Signal Teardown**

**Status:** Foundation CLOSED / Binding; §17 is a Binding retained-attachment extension with implementation and qualification open.
**Layer:** Core / Engine Substrate
**Scope:** WindowId and InteractionDomainId lifecycle, signal teardown semantics
**Depends on:** SPEC-HAL-002, SPEC-HAL-082A, SPEC-HAL-151, SPEC-HAL-161
**Conflicts with:** Semantic WindowManager, implicit signal rerouting, OS-driven lifecycle authority

---

## 1. Problem Statement

Halcyon now supports binding-grade cross-window signaling (SPEC-HAL-161).
However, without explicit lifecycle and teardown semantics, the following remain undefined:

* Signals targeting windows/domains that are closing or already closed
* Ordering between teardown and pending signal delivery
* Validity of `WindowId`, `InteractionDomainId`, and `SignalEndpoint` over time
* Whether “send-after-close” is an error, a drop, or undefined behavior

These ambiguities will surface under ListView, dialog workflows, and multi-window stress.
This SPEC defines **hard lifecycle laws** so teardown behavior is deterministic, testable, and sovereign.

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
   This SPEC adds rules, not managers.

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

This preserves enqueue safety (SPEC-161) without reviving dead targets.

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

Any of the above requires a new SPEC.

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
* Signal delivery: `core::app::deliver_signals()` (SPEC-161)
* Validity checks: internal to `SignalBus` or its dispatcher

No new public APIs are introduced.

---

## 11. Non-Goals

This SPEC does NOT define:

* UI close confirmations
* Modal stack unwinding
* Persistence or restore
* Cross-window drag-and-drop
* Application-level policies

---

## 12. Implementation (Binding)

### 12.1 Lifecycle State Storage

| Component | Storage | Description |
|-----------|---------|-------------|
| `LifecycleRegistry` | `src/core/lifecycle.rs` | Central registry for WindowId/DomainId state |
| `LifecycleState` | `src/core/lifecycle.rs` | Enum: `Created`, `Alive`, `Closing`, `Closed` |

The registry is owned by the engine core and is the **single source of truth** for identity validity.

### 12.2 State Transitions

| Transition | Trigger | Location |
|------------|---------|----------|
| Created → Alive | `register_window()` / `register_domain()` | `src/core/lifecycle.rs` |
| Alive → Closing | `begin_teardown()` | `src/core/lifecycle.rs` |
| Closing → Closed | `finalize_teardown()` | `src/core/lifecycle.rs` |

**State machine is one-way.** No backward transitions permitted.

### 12.3 Delivery-Time Validation (INV-LIFE-003)

`deliver_signals()` checks target validity before invoking handler:

```rust
// Inside deliver_signals() loop:
for envelope in signals {
    if !lifecycle.is_alive(&envelope.target) {
        // INV-LIFE-002: No post-mortem delivery
        // INV-LIFE-004: Silent drop in release
        #[cfg(debug_assertions)]
        tracing::debug!("Signal dropped: target {:?} not alive", envelope.target);
        continue;
    }
    handler(envelope);
}
```

### 12.4 Identity Finality (INV-LIFE-001)

Once `finalize_teardown()` is called:
- The ID enters `Closed` state
- The registry retains a "tombstone" entry (ID → Closed)
- Any future validity check returns false
- IDs are **never recycled** within a session

### 12.5 Endpoint Invalidation (INV-LIFE-005)

When a window/domain enters `Closing`:
1. `begin_teardown()` marks state as `Closing`
2. `SignalEndpoint::is_valid()` queries the registry
3. Returns `false` for `Closing` or `Closed` states

### 12.6 Frame Ordering (INV-LIFE-007)

Teardown MUST occur in a specific phase:

```
Frame Pipeline:
1. Input processing (input_fusion + event_router)
2. Teardown phase ← NEW: process pending teardowns
3. Signal delivery (deliver_signals)
4. Layout + scene + paint (run_single_frame)
```

This ensures signals enqueued before teardown are dropped at delivery time (step 3),
since teardown (step 2) runs first.

**Wiring point:**

```rust
// In RedrawRequested handler:
input_fusion.process_frame(...);
for fused in fused_events.drain(..) { ... }

// 2. Teardown phase (SPEC-HAL-162)
lifecycle.process_pending_teardowns();

// 3. Signal delivery (SPEC-HAL-161)
deliver_signals(&mut signal_bus, &lifecycle, |envelope| { ... });

// 4. Layout + Paint
run_single_frame(...);
```

### 12.7 Edge Cases

| Scenario | Behavior | Invariant |
|----------|----------|-----------|
| Signal enqueued, window closes before delivery | Signal dropped at delivery | INV-LIFE-002 |
| Signal to window in `Closing` state | Dropped | INV-LIFE-002 |
| Signal to `Closed` window | Dropped (debug: log) | INV-LIFE-002, INV-LIFE-004 |
| Broadcast to mixed alive/closed targets | Alive receive, closed skip | INV-LIFE-006 |
| Enqueue during teardown phase | Allowed, dropped at delivery | INV-LIFE-003 |

### 12.8 Required Test Coverage

| Invariant | Test | Description |
|-----------|------|-------------|
| INV-LIFE-001 | `inv_life_001_identity_finality` | Closed IDs never become valid |
| INV-LIFE-002 | `inv_life_002_no_post_mortem_delivery` | Signals to Closing/Closed dropped |
| INV-LIFE-003 | `inv_life_003_delivery_time_validation` | Validity checked at delivery |
| INV-LIFE-004 | `inv_life_004_silent_drop` | No side effects on drop |
| INV-LIFE-005 | `inv_life_005_endpoint_invalidation` | Endpoint invalid when owner Closing |
| INV-LIFE-006 | `inv_life_006_no_compensation` | No rerouting on drop |
| INV-LIFE-007 | `inv_life_007_deterministic_ordering` | Same order → same drops |

---

## 13. Implementation Questions (Resolved)

### Q1: Where is lifecycle state stored?
**A**: `LifecycleRegistry` in `src/core/lifecycle.rs` — single source of truth.

### Q2: How do transitions happen?
**A**: Explicit function calls: `register_*()`, `begin_teardown()`, `finalize_teardown()`.

### Q3: How is validity checked at delivery?
**A**: `deliver_signals()` calls `lifecycle.is_alive(&target)` before each handler invocation.

### Q4: How is identity finality enforced?
**A**: Tombstone entries remain in registry. IDs never recycled. `is_alive()` returns false for Closed.

### Q5: How does endpoint invalidation work?
**A**: `SignalEndpoint::is_valid()` delegates to `lifecycle.is_alive()`. Returns false for Closing/Closed.

### Q6: Where does teardown fit in the frame?
**A**: After input processing, before signal delivery. Ensures pending signals dropped at delivery.

### Q7: What about signals in flight during close?
**A**: Enqueue always succeeds (safe). Delivery-time validation drops them. No exceptions.

---

## 14. Summary

SPEC-HAL-162 seals lifecycle behavior for windows and interaction domains.

It guarantees:

* No ghost delivery
* No resurrection
* No timing-dependent ambiguity

This closes the last structural hole before ListView-scale pressure.

---

## 15. Status: CLOSED

### 15.1 Implementation Complete

All implementation items have been completed:

- [x] `src/core/lifecycle.rs` with `LifecycleRegistry` and `LifecycleState`
- [x] `register_window()`, `activate_window()`, `register_domain()`, `activate_domain()`
- [x] `begin_window_teardown()`, `finalize_window_teardown()` (and domain equivalents)
- [x] `is_window_alive()`, `is_domain_alive()`, `is_target_alive()`
- [x] `deliver_signals()` accepts `&LifecycleRegistry` and validates targets at delivery time
- [x] All 7 invariant tests implemented and passing

### 15.2 Enforcement Points

| Enforcement | Location | Function |
|-------------|----------|----------|
| Lifecycle state storage | `src/core/lifecycle.rs` | `LifecycleRegistry` |
| State transitions | `src/core/lifecycle.rs` | `begin_*_teardown()`, `finalize_*_teardown()` |
| Delivery-time validation | `src/core/app.rs` | `deliver_signals(&mut signal_bus, &lifecycle, handler)` |
| Identity finality | `src/core/lifecycle.rs` | Tombstone retention, no ID recycling |

### 15.3 Test Coverage

All invariant tests pass (`cargo test --release --lib -- lifecycle::tests`):

| Test | Status |
|------|--------|
| `inv_life_001_identity_finality_window` | ✅ |
| `inv_life_001_identity_finality_domain` | ✅ |
| `inv_life_002_no_post_mortem_closing` | ✅ |
| `inv_life_002_no_post_mortem_closed` | ✅ |
| `inv_life_003_delivery_time_validation` | ✅ |
| `inv_life_004_silent_drop` | ✅ |
| `inv_life_005_endpoint_invalidation` | ✅ |
| `inv_life_006_no_compensation` | ✅ |
| `inv_life_007_deterministic_ordering` | ✅ |

### 15.4 Demo Status

`signal_dialog_demo.rs` is **scene-only by design**. Per-window widget UI requires surface-scoped scene partitioning (INV-BG-PREPASS), which is not implemented. The demo validates signal semantics; visual rendering is secondary.

### 15.5 Closure Confirmation

This SPEC is formally closed with the following confirmations:

1. **LifecycleRegistry is the single source of truth** for WindowId and InteractionDomainId validity.

2. **Identity finality is enforced** — once an ID enters `Closed` state, it cannot resurrect. Tombstone entries prevent ID reuse.

3. **Delivery-time validation is authoritative** — `deliver_signals()` checks `lifecycle.is_target_alive()` before every handler invocation.

4. **Silent drop policy is intentional and final** — dropped signals cause no side effects in release builds. Debug builds log the drop.

5. **No dead-letter queues, no compensation** — signals to dead targets are discarded. No rerouting, no fallback, no retry.

---

## 16. Final Statement

The foundation above remains closed. Lifecycle and teardown semantics remain
owned by this SPEC. Section 17 explicitly adopts the retained-attachment bridge
used by HAL-411; no separate attachment state or receipt may replace
LifecycleRegistry's validity authority.

## 17. Retained attachment teardown

**Binding extension — 2026-12-04.** Applies to the retained native attachment
defined by [HAL-411](SPEC-HAL-411-Retained-Window-View-Attachment.md), including
cleanup of resources actually acquired during failed admission.

### 17.1 Admission and eligibility

Application close policy runs before Closing. Once the engine admits close,
it marks both the Window and its distinct InteractionDomain Closing through
LifecycleRegistry. Their validity is independent: changing only the Window
cannot stop a Domain-targeted signal.

Closing admission precedes signal delivery at the existing teardown boundary.
It stops new destination input, local commands, projection pulls, timed Update,
Layout admission and fresh scene extraction. SignalBus applies its existing
delivery-time drop rules. No queued signal is flushed to rescue closing UI.
Callback-bearing owner cleanup remains admitted; Closing is not permission to
discard domain storage before that cleanup.

A close requested after the frame's teardown boundary waits for the next
ordinary authorized mutation boundary. Until close is actually admitted, the
existing Alive contract applies. No signal handler or OS callback destroys
widgets immediately or creates a second teardown scheduler.

### 17.2 Ordered owner protocol

The App attachment owner coordinates these steps and records their progress:

1. **Remove projection consumers while hosts exist.** Acquire the exact domain
   transition token; enumerate the complete immutable-domain consumer set;
   prepare every removal with the expected epoch, concrete ScreenHost and
   source-participation testimony; commit the prepared removals and clear the
   views through FrameProjectionBindingRegistry. Release the token before
   application or widget callbacks. No partial prepared set is committed.
2. **Cancel interaction while its actual owners remain current.** Outside the
   domain token and before overlay focus restoration, use the existing
   pointer/gesture/kinetic/relative-pointer and keyboard capture/focus
   cancellation owners. Deliver the real cancellation, CaptureLeave and Blur
   callbacks to the actual closing owners. Do not synthesize commits or redirect
   cleanup into the currently active window.
3. **Quiesce an active DomainLocal overlay through its existing owner.** After
   step 2, its ordinary guarded deactivation must finish while owner storage is
   live and before Screen on_leave or widget destruction. Deactivation can
   mechanically restore a superseded base focus target. That target remains
   non-routable while Closing; it receives no fabricated CaptureEnter or second
   cancellation/Blur merely because restoration testimony changed. The existing
   focus owner removes that residual state during destruction/final retirement.
   An active registered-root overlay remains with the final complete
   navigation-domain transaction. Do not weaken that transaction's refusal of
   an active unrelated owner.
4. **Retire Screen and widget lifetimes.** Run the required on_leave callbacks
   for currently entered entries, without re-entering or rebuilding predecessor
   Screens while draining. Remove only the exact attachment subtree through
   WidgetTree, which retires concrete mounts and invokes on_unmount. All such
   callbacks run outside the domain token. Preserve authority-bearing Screen,
   overlay or navigation storage needed by later owner retirement; popping and
   dropping it merely because a callback has finished is insufficient.
5. **Drain removed-widget identities before domain removal.** EventRouter's
   on_widgets_destroyed receives exactly this attachment's removed IDs and its
   matching, still-existing InteractionDomainState. Cancel retired animation and
   other concrete-owner resources through their existing owners. No primary-only
   cleanup and no orphaned capture/focus/gesture identities are permitted.
6. **Retire the remaining authorities.** From the quiesced state, prepare and
   commit the existing complete NavigationApplicationCoordinator domain
   transaction. Its explicitly registered zero-root case is valid. It retains
   responsibility for focus/ports/claims, remaining projection records,
   routing/overlay associations, registered-root surfaces, coordinator and
   InteractionDomains removal. Independently owned standalone navigation
   sources must be retired by their existing owner before its storage is
   destroyed; projection removal alone does not retire them. No application or
   widget callback executes inside a prepared domain token.
7. **Release remaining physical resources and finalize.** Remove this
   attachment's hit/scene/cache/target state and its remaining compositor,
   renderer-target, scale and OS resources through their owners. Surfaces
   already retired by step 6 are not destroyed again. Only after cleanup
   completes are the acquired lifecycle identities finalized Closed.

Partial admission follows the same order for each resource that actually
exists. A queued Screen that was never entered gets no fictitious on_leave or
mount. All non-reused identities remain retired after cancellation/failure.

### 17.3 Failure and transaction boundaries

Closing admission is irreversible. This full protocol is a staged lifecycle
operation, not an atomic rollback transaction around application callbacks.
A failure or busy preparation after admission retains Closing, truthful
diagnostics, the remaining owner resources and the exact unfinished step.
It cannot restore Alive, admit fresh presentation/input, retarget a successor,
replay completed callbacks or report terminal cleanup success.

The existing guarded preparation contracts remain unchanged relative to each
operation's actual entry state. Validation/preparation failure before that
operation's first irreversible change leaves its authorities unchanged;
successful prepared commit remains non-fallible. In particular, failure of the
final domain preparation does not undo an earlier independently committed
projection-removal step and does not revive a Closing lifecycle.

Continuation uses the existing ordinary work/wake owner. No blocking wait,
busy retry loop, user callback under a transition token or hidden disposal path
is introduced. Other live attachments remain eligible for their normal work.

### 17.4 Qualification

Prove projection removal before host destruction, callback execution outside
the domain token, interaction cancellation while widgets exist, destroyed-ID
cleanup while the exact domain still exists, and final non-fallible retirement.
Cover an empty registered domain, an active DomainLocal overlay whose captured
editor differs from its superseded base focus target, admitted navigation
sources, queued cancellation, partial admission failure, a busy or
failed teardown stage, and fresh reopening after closure. Existing
delivery-time checks must drop Window- and Domain-addressed pending results
after Closing without affecting other live destinations. The overlay editor
must receive exactly its real cancellation/CaptureLeave/Blur callbacks before
restoration; the base must not receive a fabricated capture lifecycle.

This section adopts the contract. The foundation's historical implementation
and test claims do not establish implementation of this extension.

**End of SPEC-HAL-162**
