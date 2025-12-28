# RFC-HAL-151: Multi-Window Focus and Interaction Domains

**Status:** Binding
**Layer:** Windowing & Interaction Model
**Scope:** Focus, capture, and interaction isolation across multiple windows
**Depends on:** RFC-HAL-038, RFC-HAL-140, RFC-HAL-142, RFC-HAL-150
**Constrains:** Engine-level semantics only (no OS or platform policy invention)

---

## SECTION A — Problem Statement

Multi-window systems frequently collapse into ambiguity:

* multiple windows appear “focused”
* input leaks across windows
* modal behavior breaks isolation
* background windows react to input
* focus becomes a global, fragile singleton

Most frameworks treat windows as **visual containers**, not **interaction domains**.

Halcyon treats each window as a **hard interaction boundary**.

This RFC defines **how focus, capture, and intent are partitioned across windows**, and makes cross-window leakage architecturally illegal.

---

## SECTION B — Design Principles

**PRINCIPLE-1: Windows are interaction domains**
A window is not just a surface; it is a boundary of authority.

**PRINCIPLE-2: Focus is scoped**
Focus always belongs to exactly one window.

**PRINCIPLE-3: Capture is never global**
Input capture cannot cross window boundaries.

**PRINCIPLE-4: Visibility ≠ activity**
A visible window is not necessarily interactive.

**PRINCIPLE-5: No ambient cross-window behavior**
Nothing reacts “just because another window did”.

---

## SECTION C — Window Interaction Domains

Each window defines an **Interaction Domain** consisting of:

* Focus tree
* Capture state
* Navigation cursor
* Selection state
* Intent routing context

Domains are **mutually isolated**.

---

## SECTION D — Focus Semantics Across Windows

**INV-WIN-FOCUS-SINGLE**
At most one window may be focused at any time.

**INV-WIN-FOCUS-OWNERSHIP**
Focus always belongs to a specific window.

**INV-WIN-FOCUS-NO-SHARE**
Focus MUST NOT be shared across windows.

When window focus changes:

* old window retains internal focus state (frozen)
* new window becomes the active interaction domain

---

## SECTION E — Capture Semantics Across Windows

**INV-WIN-CAPTURE-LOCAL**
Capture is scoped to the focused window only.

**INV-WIN-CAPTURE-NO-TRANSFER**
Capture MUST be released before window focus can change.

**INV-WIN-CAPTURE-NO-STEAL**
A background window MUST NOT acquire capture.

---

## SECTION F — Input Routing Rules

All input events are routed as follows:

1. Determine active window
2. Resolve capture within that window
3. Dispatch intent inside that window only

**INV-WIN-INPUT-ISOLATION**
Input MUST NOT cross window boundaries.

---

## SECTION G — Navigation Cursor Semantics

Each window owns its own navigation cursor.

**INV-WIN-CURSOR-LOCAL**
Navigation cursor state is window-local.

Switching windows:

* suspends cursor state in old window
* resumes cursor state in new window

---

## SECTION H — Selection and State Persistence

**INV-WIN-STATE-PERSISTENCE**
Selection, focus, and cursor state persist per window.

Closing a window:

* destroys its interaction domain
* commits or discards transactional state per policy (outside scope)

---

## SECTION I — Modal and Transient Windows

Modal windows form **nested interaction domains**.

**INV-WIN-MODAL-EXCLUSIVE**
While a modal window is active:

* parent window is non-interactive
* focus and input are blocked at the domain boundary

---

## SECTION J — Forbidden Behaviors

The following are forbidden:

* background windows reacting to input
* shared focus across windows
* global capture
* implicit window activation
* input leakage between windows

---

## SECTION K — Performance and Determinism

**INV-WIN-O1**
Window routing decisions MUST be constant-time.

**INV-WIN-DETERMINISTIC**
Given the same window state and input, routing MUST be identical.

---

## SECTION L — Interaction with Existing RFCs

* Focus & capture: RFC-HAL-140
* Interaction authority: RFC-HAL-142
* Compositor limits: RFC-HAL-150
* Focus routing substrate: RFC-HAL-038

RFC-HAL-151 introduces **no new windowing features**, only isolation rules.

---

## SECTION M — Acceptance Criteria

RFC-HAL-151 is satisfied when:

* [ ] Only one window can be focused
* [ ] Input never crosses windows
* [ ] Capture is always window-local
* [ ] Background windows are inert
* [ ] Modal windows fully isolate parents

---

## SECTION N — Authoritative Statements

**AUTH-151-1:** “A window is an interaction universe.”
**AUTH-151-2:** “Focus never floats; it belongs somewhere.”
**AUTH-151-3:** “If input crosses windows, the model is broken.”
