# SPEC-HAL-207: Application-Layer Value Binding & UI Boundary Law

**Status:** Binding
**Layer:** Application / State Integration
**Scope:** All widget → application data flows
**Ground Truth:** SPEC-HAL-188A, SPEC-HAL-201, SPEC-HAL-206, SPEC-HAL-235, SPEC-HAL-236, SPEC-HAL-246, SPEC-HAL-247, SPEC-HAL-248

---

## 0. Purpose

This SPEC defines the only legal mechanism by which application state may consume widget-produced values.

It exists to:

- eliminate implicit widget state access
- prevent deadlocks and re-entrancy bugs
- formalize UI-visible boundaries
- make value transfer explicit, deterministic, and frame-safe
- provide a user-facing API that is usable without leaking low-level mechanics

This SPEC is binding law, not a convenience API description.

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
- store navigation state (owned by NavigationHost — SPEC-HAL-247)
- store authoritative focus state (owned by the interaction domain's Focus Resolver/FocusManager — SPEC-HAL-235/247)
- store authoritative surface identity (owned by Compositor; navigation lifecycle references remain with NavigationSurfaceOrchestrator — SPEC-HAL-247)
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

All binding logic lives outside widgets. FormBinder owns the binding authority.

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

This SPEC requires the existence of:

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

If new behavior is needed, a new SPEC must be written.

---

## 9. Concrete API Specification (Normative)

### 9.1 Module Location

`src/model/form_binder.rs`

Exported via `halcyon::model::form_binder`.

### 9.2 BindingKey

Interned identifier for a binding slot. Opaque to application code.

```rust
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct BindingKey(u32);
```

- Created via `ChangeWriter::intern(key)` or internally by `BindingContext` typed accessors.
- Same string always returns the same `BindingKey`.
- Never exposed as raw `u32` to application code.
- Separate from `NodeId` — no widget tree coupling.

### 9.3 ChangeWriter

Write-side handle to the change store. Cloneable. Given to widgets for emission.

```rust
#[derive(Clone)]
pub struct ChangeWriter {
    inner: Rc<RefCell<ChangeStoreInner>>,
}

impl ChangeWriter {
    /// Intern a string key into a BindingKey.
    pub fn intern(&self, key: &str) -> BindingKey;

    /// Write a bool change. Marks slot dirty. Final value wins per frame.
    pub fn set_bool(&self, key: BindingKey, value: bool);

    /// Write a selection change (Option<u32>). Marks slot dirty.
    pub fn set_selection(&self, key: BindingKey, value: Option<u32>);

    /// Write a text change. Marks slot dirty.
    pub fn set_text(&self, key: BindingKey, value: String);
}
```

- `Rc<RefCell<_>>` — single-threaded, no Send/Sync required.
- Multiple writes per frame: final value wins, slot remains dirty.
- Writing during `bind()` closure will panic (RefCell borrow conflict). This is correct — writes and reads must not interleave.

### 9.4 FormBinder

Application-layer binding facade. Owns the shared change store.

```rust
pub struct FormBinder {
    inner: Rc<RefCell<ChangeStoreInner>>,
}

impl FormBinder {
    /// Create a new empty FormBinder.
    pub fn new() -> Self;

    /// Create a ChangeWriter handle for widget emission.
    pub fn writer(&self) -> ChangeWriter;

    /// Execute a binding pass. All sync/take operations occur inside the closure.
    ///
    /// `_cx` serves as a phase marker — proves caller has ScreenContext access.
    pub fn bind<F>(&mut self, _cx: &ScreenContext<'_>, f: F)
    where
        F: FnOnce(&mut BindingContext<'_>);

    /// Manual write: set a bool value by string key. For testing and stubbing.
    pub fn set_bool(&mut self, key: &str, value: bool);

    /// Manual write: set a selection value by string key.
    pub fn set_selection(&mut self, key: &str, value: Option<u32>);

    /// Manual write: set a text value by string key.
    pub fn set_text(&mut self, key: &str, value: String);
}
```

- Owned by `Screen` implementation as a struct field.
- `bind()` borrows the `RefCell` mutably for the closure duration, preventing concurrent writes.
- Manual `set_*` methods intern the key and write in one step. Used before widget retrofits are complete.

### 9.5 BindingContext

Scoped context passed into `bind()` closure. Lifetime prevents escape.

```rust
pub struct BindingContext<'a> {
    store: &'a mut ChangeStoreInner,
}

impl<'a> BindingContext<'a> {
    /// Access a bool binding by string key.
    pub fn bool(&mut self, key: &str) -> BoolBinding<'_>;

    /// Access a selection binding by string key.
    pub fn selection(&mut self, key: &str) -> SelectionBinding<'_>;

    /// Access a text binding by string key.
    pub fn text(&mut self, key: &str) -> TextBinding<'_>;
}
```

- `'a` is the lifetime of the `RefCell` borrow inside `bind()`.
- Typed accessors intern the key if not yet interned, then return a handle to the corresponding slot.
- Each type has its own key namespace. `b.bool("x")` and `b.text("x")` address separate slots.

### 9.6 Typed Binding Handles

Lifetime-tied to `BindingContext`. Cannot escape the `bind()` closure.

```rust
pub struct BoolBinding<'a> { /* &'a mut BoolSlot or None */ }
pub struct SelectionBinding<'a> { /* &'a mut SelectionSlot or None */ }
pub struct TextBinding<'a> { /* &'a mut TextSlot or None */ }

impl<'a> BoolBinding<'a> {
    /// If changed since last sync, copy value into target. Clears dirty flag.
    /// No-op if unchanged or key never written.
    pub fn sync(&mut self, target: &mut bool);

    /// If changed since last sync, return value and clear dirty flag.
    /// Returns None if unchanged or key never written.
    pub fn take(&mut self) -> Option<bool>;
}

impl<'a> SelectionBinding<'a> {
    pub fn sync(&mut self, target: &mut Option<u32>);
    pub fn take(&mut self) -> Option<Option<u32>>;
}

impl<'a> TextBinding<'a> {
    pub fn sync(&mut self, target: &mut String);
    pub fn take(&mut self) -> Option<String>;
}
```

### 9.7 .sync() Contract (Normative)

Given a typed binding handle `h` for key `k`:

| Condition | `.sync(&mut target)` | `.take()` |
|-----------|---------------------|-----------|
| Key never written | No-op (target unchanged) | `None` |
| Key written, slot clean (already synced) | No-op (target unchanged) | `None` |
| Key written, slot dirty | `*target = slot.value`; clear dirty | `Some(slot.value)`; clear dirty |

Additional rules:

- **Exactly-once per sync pass**: After `sync()` or `take()` clears the dirty flag, subsequent calls in the same `bind()` for the same key return no-op/`None`.
- **Multiple writes before sync**: Final value wins. Dirty flag set on every write, value overwritten.
- **Multiple changes in one frame**: Coalesced — only the final value is visible to the binder.
- **Text sync**: `target.clone_from(&slot.value)`. Text take: `Some(slot.value.clone())`.
- **Duplicate key in same bind pass**: Second accessor for same key and type returns a handle to the same slot (already clean if first handle synced).

### 9.8 Error / Invalid-Key Behavior

| Scenario | Behavior |
|----------|----------|
| Key never written to | `sync()` is no-op, `take()` returns `None` |
| Key exists in different type namespace | No conflict — separate namespaces |
| `bind()` called outside `flush_pending_actions` | Compiles only if `&ScreenContext` is available (soft phase guard) |
| Widget writes during `bind()` closure | Runtime panic (RefCell borrow conflict) — correct by design |
| Same key interned twice | Returns same `BindingKey` — idempotent |

### 9.9 Widget Integration Surface

Widgets emit into the change store via `ChangeWriter`:

```rust
// Widget configuration (application code in Screen::build):
let key = form.writer().intern("accept_terms");
checkbox.set_binding(key, form.writer());

// Widget internal emission (on state change):
if let Some((key, writer)) = &self.binding {
    writer.set_bool(*key, new_checked);
}
```

### 9.10 Integration Point

The binder is polled in `Screen::flush_pending_actions`:

```rust
fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
    self.form.bind(cx, |b| {
        b.bool("accept_terms").sync(&mut self.model.accepted);
        b.selection("color").sync(&mut self.model.selected_color);
        b.text("email").sync(&mut self.model.email);
    });
}
```

This runs after event routing, before scene build. Changes applied here are visible in the same frame's paint.

### 9.11 Compile-Time Enforcement

The following patterns must not compile:

**Storing a binding handle outside the closure:**

```rust
// MUST NOT COMPILE
let mut stolen = None;
binder.bind(cx, |b| {
    stolen = Some(b.bool("x")); // lifetime error
});
```

**Storing BindingContext beyond the closure:**

```rust
// MUST NOT COMPILE
let mut ctx_ref = None;
binder.bind(cx, |b| {
    ctx_ref = Some(b); // lifetime error
});
```

**No lock guards in public API:**

- `FormBinder` never returns `RefMut`, `MutexGuard`, or any guard type.
- `ChangeWriter` never returns a guard.
- All interior mutability is hidden behind value-copying methods.

---

## 10. Authority Rebinding (Post-Navigation v2)

Every value-binding example in this SPEC binds to exactly one authority.

| Example | Authority | Relationship |
|---|---|---|
| `b.text("email").sync(&mut model.email)` | FormBinder | Application layer **consumes** widget-emitted text value |
| `b.bool("accept_terms").sync(&mut model.accepted)` | FormBinder | Application layer **consumes** widget-emitted bool value |
| `b.selection("color").sync(&mut model.selected_color)` | FormBinder | Application layer **consumes** widget-emitted selection value |
| `checkbox.take_changed() -> Option<bool>` | Widget | Widget **owns** emission; caller **consumes** the delta |
| `writer.set_bool(key, new_checked)` | ChangeWriter | Widget **derives** key from FormBinder; **owns** emission timing |
| `form.bind(cx, \|b\| { ... })` | FormBinder | Application layer **owns** the binding pass; **consumes** all dirty slots |

No binding in this SPEC crosses an authority boundary. FormBinder is the sole intermediary between widget emission and application state consumption.

---

## 11. Binding Legality Matrix (Normative)

| Binding Pattern | Authority | Legal | Reason |
|---|---|---|---|
| Widget emits value via ChangeWriter | FormBinder | Legal | Single authority; edge-triggered |
| Application consumes value via .sync() | FormBinder | Legal | Single authority; snapshot semantics |
| Application consumes value via .take() | FormBinder | Legal | Single authority; exactly-once |
| Widget reads navigation path | NavigationHost | **Illegal** | Violates INV-207-B1; navigation state owned by NavigationHost (SPEC-HAL-247) |
| Widget reads focused surface | Focus Resolver / `InteractionDomainState::focus_manager` | **Illegal** | Violates INV-207-B1; focus state is interaction-domain authority (SPEC-HAL-235/247) |
| Widget reads compositor surface identity | Compositor | **Illegal** | Violates INV-207-B1; surface identity owned by Compositor (SPEC-HAL-247) |
| Widget reads overlay stack | OverlayDomainCoordinator plus admitted owner | **Illegal** | Violates INV-207-B1; active-stack admission and contents have explicit non-widget authorities (SPEC-HAL-236/247) |
| Binding spans two surfaces | None | **Illegal** | No single authority; violates root isolation (SPEC-HAL-237) |
| FormBinder projects navigation state | NavigationHost | **Illegal** | FormBinder owns value binding only; navigation control and runtime projections use their explicit non-FormBinder seams (SPEC-HAL-228/246/248) |
| FormBinder consumes NavigationProjection | NavigationSurfaceOrchestrator | **Illegal** | Per-context projection is consumed only by SPEC-HAL-248 runtime composition, not FormBinder |

---

## 12. Forbidden Bindings (Post-Navigation v2)

The following bindings were previously unaddressed. They are now explicitly forbidden.

- **Navigation path as a bindable value.** Navigation path is owned by NavigationHost. It is not a widget-emitted value. FormBinder must not consume it.
- **Focus state as a bindable value.** Focus-domain/target state is owned by the Focus Resolver over the interaction domain's authoritative `FocusManager`. Widgets must not observe it through FormBinder. Runtime glue reads only its opaque `FocusProjection` under SPEC-HAL-248.
- **Surface identity as a bindable value.** `CompositorSurfaceId` is allocated and owned by Compositor; lifecycle authorities may reference it without acquiring identity ownership. It is not application state. FormBinder must not intern, store, or transfer it.
- **Cross-surface value binding.** A FormBinder instance operates within a single surface context. Binding a widget in surface A to application state via a FormBinder in surface B is forbidden. Each surface owns its own binding scope.
- **Overlay state as a bindable value.** Domain-wide active-stack admission is owned by `OverlayDomainCoordinator`; stack records and surface identities remain with the admitted owner. They are not widget-emitted values.
- **Projection fields as bindable values.** `NavigationProjection`, `OverlayProjection`, `FocusProjection`, and `NavigationFrameProjection` are consumed only by SPEC-HAL-248 runtime composition. Their fields must not be re-routed through FormBinder.

---

## 13. Summary (Non-Normative)

- Widgets emit values
- Application layer consumes widget-emitted values via FormBinder
- UI execution is sacred
- Locks and UI never overlap
- Binding is explicit, external, deterministic
- Navigation, focus, overlay, and surface state are not bindable values
- Each binding names exactly one authority

This is not optional.
This is how Halcyon stays sane at scale.

## Scoped semantic command exposure — 2026-12-01

**Status: Adopted / Binding; implementation under HAL-020A/B/D.**

An explicitly enrolled command presentation is not a primitive value
binding. Its action request and target policy are declared outside the
widget by the existing application/engine owner. The framework may
retain immutable derived presentation values and an opaque local
activation identity tied to the concrete mount, and consume the normal
activation intent at the qualified action boundary. This does not grant
the widget references to model values, providers, peers, domain state,
or a new mutable binding authority. HAL-020A owns derived operation
availability publication; HAL-020B/D own admission and execution.

This narrow addition qualifies the literal prohibition on storing
binding metadata in INV-207-D1 only for such an opaque command
activation identity and derived presentation facts. The external
enrollment owns the actual command relationship. INV-207-B1/B2, all
FormBinder ownership and primitive value rules, current editor policy,
cross-domain exclusions and lock/phase rules remain unchanged. No
generalized enabled/value-binding graph is introduced by this clause.

## Composed application binding lifetime - 2026-12-03

**Status: Binding; composition qualification under HAL-409.**

[SPEC-HAL-409](SPEC-HAL-409-Application-State-and-Communication.md) defines
application state ownership, delayed-result admission and the relationship
between primitive values, actions and cross-window transport. Its section 3.1
qualifies sections 9.4 and 9.10 here: an application composition object may
own its FormBinder within the host Screen's single-surface scope and consume
it from that Screen's existing lawful settlement boundary.

BindingKey/string equality is store-local, not a global component identity.
Retired writers and pending changes cannot enter a successor component or
editing session through key reuse. A fresh binder for a fresh instance is
an ordinary sufficient isolation pattern; shared storage needs an explicit
supported lifetime policy. No automatic baseline unregister/generation API
is claimed. Primitive final-value transfer, model isolation, lock boundaries
and all navigation/focus/overlay/cross-surface exclusions remain unchanged.

This addition does not turn FormBinder into a command bus, async executor,
model store or cross-window synchronization owner.

## Typed owned value slots - 2026-12-04

**Status: Binding additive API contract; implementation and release availability
require separate qualification.**

### Consumer need and existing owner

A form may edit an integer, date, color or collection of selected identifiers.
Its author must not convert those values to text or `f32`, capture a model in
a widget callback, or introduce a second binding store merely because the
original named accessors cover a smaller set of Rust types.

FormBinder remains the sole value-transfer owner. This addition extends
sections 4.1, 7 and 9 with explicitly allocated typed slots alongside the
existing named API. String keys remain supported; they are not required for
these slots. A slot identifies one application's pending value, not a Widget,
NodeId, domain object, command, focus owner or surface. It has no tree lookup.

The public additions belong to `halcyon::model::form_binder`. The following
table declares the adopted API, not an already compiled usage example:

| Containing type | Public declaration |
| --- | --- |
| `FormBinder` | `pub fn slot<T: 'static>(&self) -> ValueSlot<T>` |
| `ValueSlot<T: 'static>` | `pub fn writer(&self) -> ValueWriter<T>` |
| `ValueWriter<T: 'static>` | `pub fn set(&self, value: T)` |
| `BindingContext<'_>` | `pub fn take<T: 'static>(&mut self, slot: &ValueSlot<T>) -> Result<Option<T>, ValueBindingError>` |

`ValueSlot<T>` and `ValueWriter<T>` have private representation and no public
constructor independent of FormBinder. `ValueWriter<T>` implements `Clone`
without requiring `T: Clone`. Cloning a writer shares precisely the original
slot; it does not allocate another slot, copy a pending value or retarget an
owner. A slot is an application-held receive capability, not a borrowed
BindingContext handle. It can therefore live in a composition struct.
No `Clone` implementation for ValueSlot is required by this contract.

`ValueBindingError` is a public enum with the single variant `WrongForm`.
It implements `Debug`, `Display`, `std::error::Error`, `PartialEq` and
`Eq`. The diagnostic identifies a binder-owner mismatch without formatting
the user's value. The generic API imposes no `Clone`, `Copy`, `Default`,
`PartialEq`, serialization, `Send` or `Sync` bound on T. Its handles remain
single-threaded like the existing binder; this is not an async ingress API.

### Transfer, isolation and cost

**INV-207-TYPED-OWNER.** Each slot is allocated in exactly one concrete
FormBinder lifetime. The application cannot forge or change that association.
A bind context validates the association before accessing pending data.
Taking another form's slot returns `Err(ValueBindingError::WrongForm)` and
changes neither form nor slot. This error is distinct from an empty slot.
The same Rust value type in two forms does not establish a shared identity.

**INV-207-TYPED-TAKE.** A new slot is empty. A write moves one owned T into it.
Several writes before consumption replace that pending value; only the last
value transfers. An owning bind context returns `Ok(Some(value))` by moving
T out and leaving the slot empty. Repeated take without another write returns
`Ok(None)`, including within the same binding pass. No value clone, replay,
equality comparison or implicit default is introduced. Setting an equal value
still constitutes an emission; equality and model validation remain with the
application. For an optional field, `Some(None)` is a real emitted clearing
and the outer `None` means no emission.

**INV-207-TYPED-PHASE.** All typed consumption occurs through the existing
`FormBinder::bind` / BindingContext boundary. The original bind signature and
legacy accessors remain available. No pending-value reference, mutable slot
guard or BindingContext reference escapes it. Writes to any slot of a form
while that form is binding retain the existing runtime-panic refusal from
section 9.3, even if a different slot is being read. The refusal occurs
before pending data is changed. Typed and named slots obey the same form
boundary. Normal unwinding releases the guard; a caught refusal must not
permanently poison later lawful use.

**INV-207-TYPED-LIFETIME.** A writer cannot migrate to a successor form.
Dropping the reader or FormBinder does not turn an outstanding writer into
an alias for a new allocation. An old writer may keep its old local storage
alive; no automatic closed-writer error or cancellation protocol is claimed.
A fresh binder and fresh slots isolate a new component/session. Once their
last owning capabilities are dropped, the old storage is reclaimable.
No global registry retains retired slots.

**INV-207-TYPED-COST.** Pending storage is bounded to one value per allocated
slot, with no emission history or unbounded queue. Allocation belongs to
slot construction and owned payload creation; overwriting and taking do not
allocate binding keys, clone T or grow a registry. Dropping/replacing T has
the ordinary cost of that type. No type-erased value map, runtime downcast,
string encoding or numeric narrowing is needed to consume a typed slot.

The opaque writer is the same limited emission capability admitted by section
9.9. Its storage in a callback does not permit a model pointer, widget-tree
reference, ScreenContext, lock guard, navigation capability or application
effect to cross the widget boundary. A payload is owned value data; a Rust
`'static` bound alone is not proof of that semantic property. Application
code copies borrowed callback input into its own value before returning.

### Application integration and qualification

The application allocates one slot per independently coalesced field and
hands only its writer to the corresponding callback. A form may use named
and typed slots together. A single last-value slot carrying an enum of edits
to unrelated fields is not equivalent: it would lose earlier fields.
Activation counts and semantic commands keep their existing non-value owners.

At settlement, take values into owned local data, leave the bind closure,
validate/apply them at the application owner, release model borrows, then
project UI. Neither the bind closure nor its emission callback may re-enter
the UI or hold application-state borrow/lock guards. The existing surface,
navigation, focus and overlay exclusions remain unchanged.

Qualification must cover a non-Clone owned payload, two fields changed before
one bind, last-value coalescing, repeated empty take, optional clearing, two
independent forms, wrong-form refusal without consumption, an old writer
after successor construction, coexistence with named accessors, and the
same-form write-during-bind refusal plus subsequent lawful use. The public
documentation must include a compiled external consumer with complete
imports, ownership and settlement context; a declaration table alone is
not that consumer.
