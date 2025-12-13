# RFC-HAL-108: Text Editing Policy Layer

**Status:** Draft
**Author:** Daedalus
**Scope:** TextField, TextArea
**Layer:** Widget-level policy (NOT substrate)

---

## 1. Motivation

Text editing widgets require **behavioral constraints** that must not be hardcoded into:

* the editing substrate (`editing.rs`)
* the document storage (`TextDocument`)
* layout or shaping layers

Examples include:

* read-only fields
* disabled widgets
* optional maximum input length
* future constraints (numeric-only, masked input, validation hooks)

Historically, ad-hoc checks lead to:

* duplicated logic
* silent truncation
* broken undo semantics
* inconsistent widget behavior

This RFC introduces a **Text Editing Policy Layer** — a declarative, widget-owned rule set that governs *whether* edits are allowed, without changing *how* edits work.

---

## 2. Design Goals

* **Opt-in**: no default restrictions
* **Widget-scoped**: policy is owned by `TextField` / `TextArea`
* **Non-invasive**: no changes to editing substrate APIs
* **Explicit semantics**: no silent mutation or truncation
* **Testable**: behavior must be unit-testable at widget level
* **Extensible**: future policies added without breaking ABI

Non-goals:

* validation UI
* formatting or transformation
* semantic parsing (numbers, dates, etc.)
* IME visual rendering

---

## 3. Policy Model

### 3.1 TextEditPolicy (conceptual)

```rust
pub struct TextEditPolicy {
    pub enabled: bool,
    pub read_only: bool,
    pub max_len: Option<usize>,
}
```

This structure is **pure policy**:

* no behavior
* no side effects
* no implicit defaults beyond `enabled = true`

Each widget owns an instance.

---

## 4. Policy Semantics

### 4.1 Enabled

When `enabled == false`:

Allowed:

* nothing

Forbidden:

* focus
* pointer interaction
* keyboard input
* caret blinking
* scrolling
* selection
* clipboard operations

This is a **hard off switch**.

---

### 4.2 Read-Only

When `read_only == true` and `enabled == true`:

Allowed:

* focus
* caret movement
* selection
* scrolling
* copy
* undo/redo navigation (no-op if no history)

Forbidden:

* insert
* delete
* backspace
* cut
* paste
* IME commit
* undo history mutation

Read-only **never mutates document state**.

---

### 4.3 Maximum Length (Optional)

When `max_len == Some(N)`:

* Policy is enforced **before** calling `apply_insert_op()`
* Two acceptable strategies (chosen by widget):

    * reject insertion entirely
    * clip insertion explicitly

Constraints:

* No silent truncation
* No partial UTF-8 cluster corruption
* No undo entry created for rejected edits

If `None`, behavior is unbounded.

---

## 5. Enforcement Rules

### 5.1 Enforcement Layer

Policy enforcement occurs:

* **only in widget event handling**
* **before** any mutation
* **before** undo snapshot capture

The editing substrate remains policy-agnostic.

---

### 5.2 Single Choke Point Rule

Each widget must have **one logical gate** guarding all mutation paths:

* keyboard edits
* text events
* paste
* cut
* IME commit

No scattered checks.

---

## 6. Undo / Redo Interaction

* Rejected edits → no undo entry
* Clipped edits → undo reflects clipped result
* Read-only → undo stack unchanged
* Disabled → undo stack inaccessible

UndoHistory remains unmodified.

---

## 7. Testing Requirements

For any widget adopting this policy:

Required tests:

* enabled = false

    * no focus
    * no edits
* read_only = true

    * selection works
    * copy works
    * paste does nothing
    * cut does nothing
* max_len

    * boundary behavior explicit
    * undo consistency

Tests must be widget-level, not substrate-level.

---

## 8. Migration Plan

* Stage 1: Define policy struct (this RFC)
* Stage 2: Wire `enabled` and `read_only`
* Stage 3: Add `max_len`
* Stage 4: Extend with future policies (validation hooks, filters)

No breaking changes required.

---

## 9. Summary

This RFC establishes a **clear separation** between:

* *editing mechanics* (substrate)
* *behavioral constraints* (policy)
* *user interaction* (widget)

It prevents future regressions and allows TextField and TextArea to evolve independently without architectural debt.
