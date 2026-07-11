# SPEC-HAL-347: ListView Focused-Row Observation

**Status:** Active / Binding
**Layer:** ListView Consumer API / Interaction Observation
**Scope:** ListView intent configuration, row-axis focus observation, activation delivery
**Depends on:** SPEC-HAL-002, SPEC-HAL-178, SPEC-HAL-179, SPEC-HAL-187, SPEC-HAL-192, SPEC-HAL-193, SPEC-HAL-200, SPEC-HAL-313
**Narrowly overturns:** SPEC-HAL-193 §2 and §3 only where they forbid the exact APIs admitted by §3 of this SPEC

---

## 1. Purpose

ListView owns no business meaning, but a consumer must be able to observe the committed `RowId` that currently carries ListView row-axis focus. This is required for identity-following inspector surfaces and other read-only projections that must follow pointer and keyboard navigation without treating activation as selection.

This SPEC admits the smallest public surface required for that integration while preserving ListView's closed-composite architecture and TabularSubstrate authority.

---

## 2. Semantic Separation

- **Selection** is the substrate-owned set of chosen `RowId` values.
- **Row-axis focus** is the single `OrderedSelectionState::focus_key` used by ListView navigation.
- **Activation** is an explicit open, run, invoke, or command semantic represented by `ActivationIntent`.

The focused-row callback observes row-axis focus only. It is not a selection callback and must never emit activation. The activation callback remains independent and fires only for `ActivationIntent::Activate`.

---

## 3. Admitted Public API

ListView may expose exactly these additional consumer APIs:

```rust
pub fn set_intent_policy(&mut self, policy: TabularIntentPolicy);
pub fn intent_policy(&self) -> TabularIntentPolicy;
pub fn focused_row(&self) -> Option<RowId>;
pub fn set_focused_row_callback<F>(&mut self, callback: F)
where
    F: Fn(Option<RowId>) + 'static;
```

`set_intent_policy` configures the one existing `TabularIntentPolicy` instance owned by ListView and synchronizes its selection mode and interaction model into the existing ordered-selection state. It does not create a widget-local shadow policy.

`focused_row` is a read-only identity query. It exposes no mutable authority and no index.

`set_focused_row_callback` installs one consumer callback. This is not a general listener registry, event source, intent interceptor, or observer graph.

All other callback, listener, extension, and intent-interception prohibitions in SPEC-HAL-193 remain binding.

---

## 4. Notification Contract

The focused-row callback:

1. receives `Option<RowId>` only;
2. fires after a committed ListView event changes row-axis focus;
3. covers pointer row interaction and ListView-owned keyboard navigation;
4. fires at most once for one routed event;
5. does not fire when the focused `RowId` is unchanged;
6. runs only after every internal `RefCell` borrow used for dispatch has been released;
7. may update consumer application state or enqueue lawful deferred work, subject to SPEC-HAL-002 callback restrictions.

The callback must not expose row indices, geometry, realization slots, widget references, mutable substrate access, or event reconstruction data.

---

## 5. Intent Policy and Activation

`TabularIntentPolicy::single()` remains the canonical single-selection/click-activation preset from SPEC-HAL-200.

When pointer interpretation produces `ActivationIntent::Activate` under `ActivationMode::OnClick`, ListView must invoke the existing activation callback after internal borrows are released. Enter and `OnDoubleClick` activation behavior must remain unchanged.

Focused-row notification and activation may both result from the same pointer event, but they remain separate callbacks with separate meanings.

---

## 6. Invariants

- **INV-347-IDENTITY-1:** Every focused-row notification is `Option<RowId>`. No index or coordinate API is admitted.
- **INV-347-AUTHORITY-1:** The callback observes the existing authoritative row-axis focus. ListView stores no duplicate focus or selection state for notification.
- **INV-347-BORROW-1:** Consumer callbacks run only after ListView's internal `RefCell` borrows are released.
- **INV-347-DISTINCTION-1:** Focused-row observation never implies activation, and activation never substitutes for focused-row observation.
- **INV-347-POLICY-1:** ListView owns exactly one `TabularIntentPolicy`; public configuration replaces that value and synchronizes the existing ordered-selection configuration.
- **INV-347-CLOSED-1:** ListView remains a closed composite under SPEC-HAL-192. No child extension point, pub/sub system, or authority projection is introduced.

---

## 7. Forbidden Behaviors

- Geometry or coordinate hit-testing outside ListView's existing owner event path.
- Visible-index inference or persisted row-index identity.
- Consumer reconstruction of pointer or keyboard events.
- A duplicate selection, focus, or activation state owned by the callback layer.
- Callback invocation while `ListViewCore` is mutably or immutably borrowed.
- Reusing the activation callback as the focused-row observer.
- Generic listener lists, intent interception, or consumer mutation of ListView authority.

---

## 8. Verification

Mechanical tests must prove:

1. one primary click under `TabularIntentPolicy::single()` selects/focuses the identity and immediately emits the focused `RowId`;
2. the same click delivers `OnClick` activation through the existing activation callback;
3. Up, Down, Home, End, PageUp, PageDown, and admitted capture-mode j/k navigation emit the resulting focused `RowId` without Enter;
4. a focused-row callback can re-enter ListView core reads without a borrow panic;
5. Enter and double-click activation behavior remains intact;
6. no callback is emitted for an unchanged focused `RowId`.
