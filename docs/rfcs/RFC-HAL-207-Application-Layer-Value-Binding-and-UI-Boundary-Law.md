# RFC-HAL-207: Application-Layer Value Binding & UI Boundary Law

**Status:** Binding
**Layer:** Application / State Integration
**Scope:** All widget → application data flows
**Ground Truth:** RFC-HAL-188A, RFC-HAL-201, RFC-HAL-206

---

## 0. Purpose

This RFC defines the only legal mechanism by which application state may observe and synchronize widget-produced values.

It exists to:

- eliminate implicit widget state access
- prevent deadlocks and re-entrancy bugs
- formalize UI-visible boundaries
- make value propagation explicit, deterministic, and frame-safe
- provide a user-facing API that is usable without leaking low-level mechanics

This RFC is binding law, not a convenience API description.

---

## 1. Definitions

### 1.1 UI-Visible Boundary

A UI-visible boundary is any execution context that:

- is entered by the UI framework
- may re-enter in the same frame or next frame
- may call user code
- may traverse the widget tree
- may trigger layout, paint, or event dispatch

Examples (non-exhaustive):

- `Widget::handle_event`
- `Widget::layout`
- `Widget::paint`
- `bind`, `sync`, `take_changed`
- `flush_pending_actions`
- any closure passed to `ScreenContext`

### 1.2 Application Layer

The application layer is all code that:

- owns mutable domain state
- owns models, forms, view-models
- may use locks, async, background threads
- is not part of widget execution

---

## 2. Core Law: UI Boundary Isolation

### INV-207-A1: No Locks Across UI Boundaries

Locks must never be held when crossing a UI-visible boundary.

Forbidden:

```rust
let guard = model.lock();

cx.bind(|b| {
    b.text("email").sync(&mut guard.email);
});
```

Legal:

```rust
let snapshot = {
    let guard = model.lock();
    guard.clone_for_ui()
};

cx.bind(|b| {
    b.text("email").sync(&mut snapshot.email);
});
```

### INV-207-A2: Widgets Must Never Observe Locks

UI APIs must not accept:

- `MutexGuard`
- `RwLockGuard`
- any lock-carrying reference

Widgets are lock-agnostic by law.

---

## 3. Widget Responsibility Boundary

### INV-207-B1: Widgets Do Not Own Application State

Widgets:

- render
- accept input
- emit value changes

They do not:

- store application state
- synchronize models
- manage ownership
- coordinate async behavior

### INV-207-B2: Widgets Emit Values, Not Effects

Widgets produce value deltas, not mutations.

Example:

```rust
checkbox.take_changed() -> Option<bool>
```

No widget ever writes into a model directly.

---

## 4. Application-Layer Binding Model

### 4.1 Binding Is Application-Owned

All binding logic lives outside widgets.

Widgets are identified by stable identifiers (string keys), not `NodeId`.

Example:

```rust
form.bind(cx, |b| {
    b.bool("accept_terms").sync(&mut model.accepted);
    b.text("email").sync(&mut model.email);
});
```

### 4.2 .sync() Semantics (Normative)

`.sync(target)` means:

> If the widget identified by this key produced a value change since the last sync, copy that value into target exactly once.

Properties:

- edge-triggered
- idempotent per frame
- no replay
- no duplication
- no mutation if unchanged

### INV-207-C1: Single-Transfer Rule

Each value change may be observed at most once per binding cycle.

### INV-207-C2: Snapshot Semantics

Bindings observe a snapshot of widget outputs.

They do not:

- hold references into widgets
- pull values reactively
- poll continuously

---

## 5. No Synthetic Coupling

### INV-207-D1: No Widget-Embedded Bindings

Widgets must never:

- store binding metadata
- store references to application values
- carry smart pointers to application state

All binding is external and isolated.

### INV-207-D2: No Event Bus for Primitive Values

Primitive widget values must not be emitted via a global event bus.

Reason:

- breaks locality
- destroys determinism
- complicates ownership
- encourages hidden coupling

---

## 6. Deadlock Prevention Law

### INV-207-E1: No Blocking in UI Execution

UI-visible code must be:

- non-blocking
- lock-free
- allocation-stable (steady state)

### INV-207-E2: Lock Scope Containment

Locks may only exist:

- entirely before UI execution
- entirely after UI execution

Never overlapping.

### INV-207-E3: No User-Controlled Locking in Bindings

Users must not be able to:

- manually lock inside bindings
- hold locks across bind / sync
- inject blocking behavior

The API must make this structurally impossible.

---

## 7. Required API Shape (Implications)

This RFC requires the existence of:

- an application-layer binding facade
- string-keyed widget lookup
- per-frame change aggregation
- explicit sync / take semantics

It forbids:

- immediate-mode value pulling
- widget-scoped state queries
- implicit global observers

---

## 8. Invariant Supremacy

### INV-207-Z1: Supremacy Clause

No UX improvement, convenience feature, or shortcut may violate these invariants.

If new behavior is needed, a new RFC must be written.

---

## 9. Summary (Non-Normative)

- Widgets emit values
- Application synchronizes state
- UI execution is sacred
- Locks and UI never overlap
- Binding is explicit, external, deterministic

This is not optional.
This is how Halcyon stays sane at scale.
