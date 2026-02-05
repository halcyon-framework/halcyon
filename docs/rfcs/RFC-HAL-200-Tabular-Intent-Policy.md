# RFC-HAL-200: Tabular Intent Policy

**Status:** Draft (Binding upon adoption)
**Layer:** Interaction Semantics / Intent Interpretation
**Scope:** TabularSubstrate and all tabular consumers
**Applies To:** ListView, List2, TreeView, Grid, Dropdown (ComboBox popup), PropertyEditor
**Related:** RFC-HAL-164, RFC-HAL-179, RFC-HAL-187, RFC-HAL-188
**Supersedes:** ListInteractionPolicy (widget-scoped, deprecated upon adoption)

---

## 1. Purpose

This RFC defines a **stateless, declarative intent interpretation layer** for tabular UI components.

Tabular widgets must interpret user input (pointer, keyboard, modifiers) into **semantic intents**, without:

- owning state,
- mutating data,
- depending on geometry,
- depending on widget-specific behavior.

This RFC establishes **TabularIntentPolicy** as the single, reusable mechanism for interpreting interaction intent across all tabular widgets.

---

## 2. Problem Statement

Current state:

- `TextEditingPolicy` exists and is correctly reused by TextField and TextArea.
- `ListInteractionPolicy` exists but is:
    - widget-scoped,
    - unused by List2 and ListView,
    - semantically narrow,
    - non-integrated with TabularSubstrate.

This causes:

- duplicated interaction logic,
- inconsistent behavior across widgets,
- no shared semantic language for "what the user meant".

---

## 3. Core Principle (Binding)

**Interaction interpretation must be centralized, stateless, and semantic.**

> Widgets own state.
> Substrate owns structure.
> Policy interprets intent.

---

## 4. Definitions (Normative)

### 4.1 Intent

An **intent** is a semantic meaning derived from input, independent of execution.

Examples:

- "select this row"
- "toggle selection"
- "activate item"
- "begin edit"
- "expand node"
- "commit selection"

An intent is **not**:

- a command,
- a mutation,
- a state change.

---

## 5. Invariants (Binding)

### INV-INTENT-STATELESS-1 — No Runtime State

Policy stores no runtime state.

### INV-INTENT-PURE-1 — No Mutations

Policy performs no mutations.

### INV-INTENT-SEMANTIC-1 — Semantic Context Only

Policy operates only on semantic context, never geometry.

### INV-INTENT-OWNERSHIP-1 — External State Ownership

All interaction state (selection, focus, anchor, hover) is owned by TabularSubstrate or widget.

### INV-INTENT-INDEX-FREE-1 — Identity-Based Only

Policy never reasons about indices. Only `RowId` / `ColumnId` / `CellId`.

---

## 6. TabularIntentPolicy (Normative)

```rust
pub struct TabularIntentPolicy {
    pub selection: SelectionIntentPolicy,
    pub activation: ActivationIntentPolicy,
    pub navigation: NavigationIntentPolicy,
    pub editing: EditingIntentPolicy,
    pub disclosure: DisclosureIntentPolicy,
}
```

Policy fields are configuration, not state.

---

## 7. Intent Categories

### 7.1 Selection Intents

```rust
enum SelectionIntent {
    Set,
    Toggle,
    ExtendRange,
    Clear,
}
```

Policy controls:

- single vs multi,
- modifier behavior (Shift, Ctrl),
- drag semantics.

### 7.2 Activation Intents

```rust
enum ActivationIntent {
    Activate,
    ExplicitOnly,
}
```

Policy controls:

- click vs double-click,
- keyboard-only activation.

### 7.3 Navigation Intents

```rust
enum NavigationIntent {
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    PageUp,
    PageDown,
    Home,
    End,
}
```

Policy defines allowed navigation, not execution.

### 7.4 Editing Intents

```rust
enum EditingIntent {
    BeginEdit,
    CommitEdit,
    CancelEdit,
}
```

Policy determines:

- whether editing may start,
- which gestures trigger edit.

### 7.5 Disclosure / Structure Intents

```rust
enum DisclosureIntent {
    Expand,
    Collapse,
    Toggle,
}
```

Used by TreeView and hierarchical consumers.

---

## 8. Intent Resolution Contract

```rust
trait TabularIntentResolver {
    fn interpret(
        &self,
        event: &InputEvent,
        context: IntentContext,
    ) -> Option<TabularIntent>;
}
```

### 8.1 IntentContext (Normative)

```rust
struct IntentContext {
    focused: bool,
    selection_mode: SelectionMode,
    is_editing: bool,
    target: IntentTarget,
}

enum IntentTarget {
    Row(RowId),
    Cell(RowId, ColumnId),
    Header(ColumnId),
    Empty,
}
```

---

## 9. Authority Boundary (Binding)

| Layer | Responsibility |
|-------|---------------|
| Policy | Interpret input into intent |
| TabularSubstrate | Execute intent |
| Widget | Visual feedback |
| Data Layer | Accept / reject mutations |

Policy never:

- changes selection,
- moves focus,
- edits data,
- queries geometry.

---

## 10. Relationship to TabularSubstrate

TabularSubstrate:

- owns selection model,
- owns focus & anchor,
- executes intents.

Policy:

- tells what the user meant,
- substrate decides what happens.

---

## 11. Widget Consumption

**ListView / List2** — Consume full intent set.

**TreeView** — Uses `DisclosureIntent` + `SelectionIntent`.

**Grid** — Uses Navigation + Editing + Selection.

**Dropdown (ComboBox popup)** — Uses restricted subset:

- `SelectionIntent::Set`
- `ActivationIntent::Activate`
- `NavigationIntent`
- No disclosure.
- No multi-selection (by default).

---

## 12. Deprecation: ListInteractionPolicy

Upon adoption:

- `ListInteractionPolicy` is deprecated.
- Its semantics are subsumed by `TabularIntentPolicy`.
- No widget-specific interaction policies remain.

---

## 13. Forbidden Patterns (Binding)

- Widget-scoped interaction policies.
- Policy storing selection state.
- Geometry-based intent inference.
- Index-based logic.
- Executing mutations inside policy.

---

## 14. Test Oracle Requirement

A reference oracle must exist that:

- feeds synthetic input events,
- validates resolved intents,
- is independent of widget implementation.

Intent resolution must be testable without rendering.

---

## 15. Acceptance Criteria

This RFC is accepted when:

- Intent categories are explicit and complete.
- Authority boundaries are enforced.
- `ListInteractionPolicy` is formally deprecated.
- Dropdown, ListView, TreeView can share the same policy.
- No widget contains hardcoded interaction semantics.

---

## 16. Strategic Note (Non-Normative)

This RFC defines the language of interaction.

Without it, every widget invents its own dialect. With it, behavior becomes predictable, composable, and testable.

This is a foundation. Not optional.
