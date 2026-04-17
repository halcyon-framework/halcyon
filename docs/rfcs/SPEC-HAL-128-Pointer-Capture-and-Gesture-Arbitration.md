# SPEC-HAL-128

**Pointer Capture & Gesture Arbitration Contract**

**Status:** Implemented
**Scope:** Pointer capture, multi-gesture arbitration, drag/resize/scroll conflict resolution
**Applies to:** All interactive widgets using pointer input (Scrollbars, Sliders, ResizeHandles, Tree drag, Column resize, Canvas tools)
**Layer:** Input routing / Gesture state machine
**Depends on:**

* SPEC-HAL-127 (Overlay Stack & Input Capture)
* SPEC-HAL-110 (Unified Scroll Overlay & Viewport Contract)
* SPEC-HAL-121 (Tree Drag-and-Drop Reordering), where applicable

**Non-Goals:**

* Touch gesture recognition (pinch/rotate)
* Accessibility narration (SPEC-HAL-125)
* Animation curves or inertia
* Visual affordances

---

## 1. Problem Statement

Pointer-driven UIs fail when multiple gesture candidates compete without a **single arbiter**, causing:

* scroll vs drag conflicts
* resize jitter
* lost pointer-up events
* stuck interaction states
* inconsistent cancellation behavior

This SPEC defines a **global pointer capture model** and a **deterministic gesture arbitration protocol**.

Any widget bypassing this protocol is **incorrect by definition**.

---

## 2. Core Concepts

### 2.1 Pointer

A logical pointing device stream identified by `PointerId`.

* Each pointer has its own lifecycle.
* Mouse = one pointer.
* Touch/stylus may produce multiple pointers (out of scope for recognition, in scope for capture).

---

### 2.2 Pointer Capture

A state where:

* a widget receives **all subsequent pointer events** for a given `PointerId`
* regardless of pointer position

Capture is **explicit**, scoped, and exclusive per pointer.

---

### 2.3 Gesture Candidate

A widget-local interaction that *may* become active, such as:

* drag
* resize
* scrollbar thumb drag
* canvas pan
* selection marquee

Candidates compete until one is committed.

---

## 3. Pointer Capture Invariants

### INV-PC1 — Explicit Capture Only

Pointer capture MUST be requested explicitly.

Implicit capture (based on hover or press alone) is FORBIDDEN.

---

### INV-PC2 — Per-Pointer Exclusivity

At most **one widget** may capture a given `PointerId`.

Different pointers MAY be captured by different widgets.

---

### INV-PC3 — Capture Lifetime

Capture begins:

* only after a gesture is committed

Capture ends:

* on pointer release
* on explicit cancellation
* on widget destruction

Capture MUST NOT survive beyond pointer lifetime.

---

## 4. Gesture Arbitration Model

### INV-GA1 — Candidate Registration on Pointer Down

On pointer down:

* widgets MAY register gesture candidates
* no capture occurs yet

Registration is local and non-exclusive.

---

### INV-GA2 — Movement Threshold Commit

A gesture becomes active only when:

* pointer movement exceeds configured threshold
* candidate declares intent to commit

Before commit:

* no side effects allowed
* no capture allowed

---

### INV-GA3 — Single Winner Rule

At most **one** gesture may commit per pointer.

On commit:

* winning widget captures pointer
* all other candidates are cancelled

---

### INV-GA4 — Deterministic Priority

If multiple candidates request commit simultaneously:

Resolution order is:

1. Explicit resize handles
2. Explicit drag handles
3. Scrollbar thumb drags
4. Content drags
5. Scroll fallback

Priority MUST be fixed and documented.

---

## 5. Scroll Interaction Arbitration

### INV-GA5 — Scroll Is Last Resort

Scrolling is allowed only if:

* no other gesture commits
* scroll axis is valid and scrollable

Scroll MUST NOT preempt explicit drags or resizes.

---

### INV-GA6 — Axis Lock on Commit

Once a gesture commits:

* movement is locked to its axis (if applicable)
* perpendicular movement is ignored

No axis switching allowed mid-gesture.

---

## 6. Cancellation Semantics

### INV-PC4 — Escape Cancels Active Gesture

If Escape is pressed during active gesture:

* gesture is cancelled
* pointer capture is released
* state is restored exactly

---

### INV-PC5 — Lossless Cancellation

On cancellation:

* no partial state changes persist
* no events are emitted
* visual indicators are cleared

---

## 7. Pointer-Up Handling

### INV-PC6 — Guaranteed Pointer-Up Delivery

If a widget captures a pointer:

* it MUST receive the corresponding pointer-up
* even if pointer leaves window bounds

Lost pointer-up is FORBIDDEN.

---

## 8. Overlay Interaction

### INV-PC7 — Overlay Supremacy

If an overlay captures input (SPEC-HAL-127):

* underlying widgets MUST NOT receive pointer events
* gesture arbitration happens **within** overlay only

No cross-layer arbitration allowed.

---

## 9. Responsibility Boundaries

### Input System Owns:

* pointer lifecycle
* capture bookkeeping
* arbitration enforcement
* event delivery guarantees

### Widgets Own:

* candidate declaration
* commit intent
* gesture state machine

### Widgets MUST NOT:

* capture pointer on pointer-down
* steal capture mid-gesture
* synthesize pointer events
* infer intent from velocity alone

---

## 10. Forbidden Behavior

Implementations MUST NOT:

* allow multiple active gestures per pointer
* switch capture between widgets mid-gesture
* scroll while resizing
* resize while dragging
* commit gestures on hover
* ignore Escape cancellation

---

## 11. Test Requirements

Implementations MUST test:

* single-gesture commitment
* priority resolution
* scroll vs drag conflicts
* pointer-up delivery outside bounds
* Escape cancellation
* overlay interaction isolation

---

## 12. Reference Implementation

Planned components:

* `PointerRouter`
* `PointerCaptureManager`
* `GestureArbiter`
* `GestureCandidate`

---

---

## 13. Stage 7 — Pointer Type & Gesture Legality

### INV-PT1 — PointerType is Session-Scoped

Every gesture session has exactly one `PointerType`.

Assigned at `begin_session`.

Immutable for session lifetime.

---

### INV-PT2 — Legality is Static

Gesture legality = (`PointerType`, `GestureKind`, optional `GestureAxis`).

No widget state, focus, capture, or runtime context involved.

---

### INV-PT3 — Reject on Registration

Illegal gesture candidates are rejected at registration time.

No panics.

No side effects.

Session remains valid.

---

### INV-PT4 — Arbiter Sees Only Legal Candidates

Arbiter assumes all candidates are legal.

No legality checks inside arbitration.

---

### INV-PT5 — Mouse Backward Compatibility

`PointerType::Mouse` behavior is unchanged.

`GestureKind::Custom` always allowed.

---

### INV-PT6 — No Defaults

PointerType must be explicitly provided or derived.

Silent defaulting is forbidden.

---

### Stage 7 Legality Matrix

| PointerType | Drag | Scroll | Resize | Select | Pinch | Swipe | Draw | Custom |
|-------------|------|--------|--------|--------|-------|-------|------|--------|
| Mouse       | ✓    | ✓      | ✓      | ✓      | ✗     | ✗     | ✗    | ✓      |
| Touch       | ✓    | ✓      | ✗      | ✗      | ✓     | ✓     | ✗    | ✗      |
| Pen         | ✓    | ✗      | ✗      | ✓      | ✗     | ✗     | ✓    | ✗      |

Legend:
- ✓ = Allowed
- ✗ = Disallowed

---

## 14. Stage 8 — Declarative Gesture Surfaces (Widget Contract Layer)

### INV-GS1 — Widget Declaration is Static

A widget's gesture surface declaration MUST be determinable without runtime input state.

Declaration MUST NOT vary based on:

* current pointer position
* active modifiers
* focus state
* capture state
* PointerType

---

### INV-GS2 — Widget Declares, System Decides

Widgets declare which gesture kinds they support.

Widgets MUST NOT:

* inspect PointerType
* resolve conflicts between candidates
* override arbitration outcomes
* conditionally register based on other widgets' state

---

### INV-GS3 — Registration is the Only Widget Action

Widget participation in gesture arbitration is limited to:

* registering candidates on pointer-down
* declaring commit intent when threshold met
* receiving commit/cancel notifications

Widgets MUST NOT:

* query session state
* enumerate other candidates
* inspect arbiter internals
* modify registration after pointer-down

---

### INV-GS4 — No Pointer-Type Branching

Widget gesture behavior MUST NOT branch on PointerType.

Forbidden:

* "if Mouse then Drag else Scroll"
* "if Touch then enable Pinch"
* "if Pen then enable Draw"

Legality filtering is the system's responsibility (Stage 7).

---

### INV-GS5 — Gesture Surface is Immutable Per Layout

A widget's gesture surface MUST NOT change between layout passes.

Changes require:

* explicit widget reconfiguration
* full re-registration on next pointer-down

Mid-gesture surface changes are FORBIDDEN.

---

### INV-GS6 — No Side Effects Before Commit

Widget MUST NOT mutate application state during:

* candidate registration
* threshold detection
* arbitration

Side effects are permitted only after commit notification.

---

### INV-GS7 — Cancel Restores Exactly

On cancel notification, widget MUST:

* restore all state to pre-registration condition
* release all tentative resources
* emit no events

Partial rollback is FORBIDDEN.

---

### INV-GS8 — Widget Cannot Refuse Commit

If the system commits a gesture to a widget:

* widget MUST accept
* widget MUST NOT reject or defer
* widget MUST NOT delegate to another widget

Commit is final and non-negotiable.

---

### INV-GS9 — Widget Cannot Refuse Cancel

If the system cancels a widget's candidate:

* widget MUST accept
* widget MUST NOT retry
* widget MUST NOT escalate

Cancel is final and non-negotiable.

---

### INV-GS10 — No Cross-Widget Coordination

Widgets MUST NOT:

* communicate with other widgets about gestures
* share gesture state
* coordinate registration timing
* implement distributed arbitration

All coordination flows through the system.

---

### Stage 8 Forbidden Behavior Summary

Widgets MUST NOT:

* inspect PointerType
* branch on pointer device
* query other candidates
* override arbitration
* mutate state before commit
* refuse commit or cancel
* coordinate with other widgets
* change gesture surface mid-gesture
* register after pointer-down

---

## 15. Final Note

Pointer input is **not a stream of pixels**.
It is a **stateful negotiation**.

If gestures fight,
the system has no authority — and no future.
