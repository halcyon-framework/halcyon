# SPEC-HAL-020: Action System and Contextual Command Routing

**Status:** Design / Binding
**Layer:** Engine input & command routing
**Scope:** All widgets, screens, overlays, and applications
**Depends on:** SPEC-HAL-018, SPEC-HAL-127, SPEC-HAL-128, SPEC-HAL-135, SPEC-HAL-136
**Constrains:** Semantic command definitions, admission, binding and execution. Existing input, value-editing, layout and rendering ownership remains independent.

---

## SECTION A — Problem Statement

Halcyon currently suffers from **implicit, fragile input behavior**:

* `ESC` exits demos/apps unexpectedly
* widgets hardcode key handling
* selection logic conflicts with navigation
* transactional workflows lack cancel/commit authority
* no unified notion of “who handles this input first”

These failures all stem from the same root cause:

> **Input is handled locally, but intent is global.**

We need a **first-class Action system** that:

* decouples *input* from *intent*
* supports **contextual routing**
* supports **priority and ownership**
* allows **explicit cancel / commit semantics**
* is zero-cost when idle

---

## SECTION B — Core Principle

**PRINCIPLE-1: Discrete command input requests semantic operations**
An enrolled command exposure requests an action. Primitive value editing,
continuous gestures and structural input remain with their current owners.

**PRINCIPLE-2: Actions are routed, not broadcast**
Exactly one qualified owner and subject execute an admitted invocation.

**PRINCIPLE-3: Context is explicit**
Providers expose their actual operations and subjects under HAL-020A/B.

**PRINCIPLE-4: Preserve keyboard authority**
HAL-328/HAL-176 admit input and retain structural Escape/Tab behavior;
the semantic resolver does not interpret raw keys.

---

## SECTION C — Action Identity

Actions use the explicitly allocated stable `ActionId(pub u64)` under HAL-020A. The identity belongs to the semantic definition, not a live provider.

**INV-ACT-ID-1**
Action identity MUST be stable across builds.

**INV-ACT-ID-2**
Action identity MUST NOT depend on strings, hashes, or user input.

**INV-ACT-ID-3**
Two distinct actions MUST NEVER share an `ActionId`.

---

## SECTION D — Action Ownership

**INV-ACT-OWN-1**
Each invocation has exactly one authoritative qualified operation owner.
The same immutable definition may be exposed by multiple live providers.

**INV-ACT-OWN-2**
The actual admitted scope and subject, not a global handler, determine
execution under HAL-020B/D.

---

## SECTION E — Action Context Stack

The ordered eligible provider path and its actual domain, focus,
capture, overlay and working-context qualifications are defined by
HAL-020B. There is no independent context stack in this parent SPEC.

**INV-ACT-CTX-1**
Resolve through the admitted ordered candidate path.

**INV-ACT-CTX-2**
The first present operation terminates contextual search, whether
admitted or refused. Only Absent permits continuation.

---

## SECTION F — Action Routing

Admission and execution have separate outcomes under HAL-020B/D.

**INV-ACT-ROUTE-1**
One admitted invocation reaches exactly one execution owner.

**INV-ACT-ROUTE-2**
Only Absent continues contextual resolution before admission.

**INV-ACT-ROUTE-3**
Disabled, Hidden and all other explicit refusals terminate resolution.
No execution refusal is a new fallthrough.

---

## SECTION G — Escape and keyboard authority

HAL-328 and HAL-176 govern Escape, structural navigation, capture,
overlay precedence and reserved input. A generic Cancel action must
not replace those contracts.

**INV-ACT-ESC-1**
Unhandled Escape does not implicitly exit the application.

**INV-ACT-ESC-2**
Existing structural and transactional handling retains its lawful
admission, order and mutation owner.

**INV-ACT-ESC-3**
No replay or extra semantic execution after the existing owner
consumes an Escape event.

---

## SECTION H — Relationship to Transactional Selection (SPEC-136)

**INV-ACT-TXN-1**
Existing transactional selection and local editing remain governed by
HAL-136 and their component contracts. Expose discrete operations
through managed actions where explicitly enrolled.

**INV-ACT-TXN-2**
An admitted action invokes the same existing transaction owner and
preserves the operation's actual commit/cancel semantics.

---

## SECTION I — Action Binding

Bindings map inputs to actions:

```rust
struct ActionBinding {
    input: InputChord,
    action: ActionId,
}
```

**INV-ACT-BIND-1**
Bindings MUST be declarative.

**INV-ACT-BIND-2**
Bindings MUST NOT embed behavior.

---

## SECTION J — Performance Guarantees

**INV-ACT-PERF-1**
No enrolled action work is scheduled when there is no relevant
registration, context or state change.

**INV-ACT-PERF-2**
Definition queries and admission do not trigger layout, paint or
tree rebuild. Actual changed state is published through existing
invalidation owners.

---

## SECTION K — Forbidden Patterns

**FORBID-ACT-DIRECT-KEY-HANDLING**
An enrolled command must not reproduce its semantic operation through
a second hardcoded key handler. Existing structural input, reservations,
text and primitive widget input remain lawful.

**FORBID-ACT-GLOBAL-ESC**
Do not bypass the existing Escape authority with an implicit global exit.

**FORBID-ACT-IMPLICIT-COMMIT**
Actions MUST NOT infer commit or cancel implicitly.

---

## SECTION L — Acceptance Criteria

The actual completion scope below and HAL-020D's dated completion criteria govern acceptance. No type-only or handler-only implementation satisfies the requested semantic action system.

---

## AUTHORITATIVE STATEMENTS

**AUTH-020-1:**
“Input requests intent. Context decides behavior.”

**AUTH-020-2:**
"Escape retains its existing admitted meaning; unhandled input never implies exit."

**AUTH-020-3:**
“Actions are the contract between user intent and system authority.”

## Semantic action completion — 2026-12-01

**Status: Adopted / Binding design; implementation open.**

The maintainer authorizes completion of HAL-020 as the shared semantic
command layer of Halcyon, including actual consumers and shared operation
availability. The existing HAL-020A/B/C/D decomposition remains authoritative.
Their dated completion clauses supersede conflicting historical proposals in
this document; they do not establish another action system.

### 1. Authority and scope

An action is a named semantic operation that may be requested through
different presentations or input bindings. It is not a widget, shortcut,
current selection, callback identity, value binding, gesture recognizer or
execution receipt.

| Concern | Owner |
|---|---|
| Identity and immutable request signature | HAL-020A definition |
| Current execution scope and qualified subject | HAL-020B, current authority and operation owner |
| Availability and latched semantic state | Actual operation owner, HAL-020A |
| Command exposure and presentation | HAL-020A and existing presentation owner |
| Input mapping | HAL-020C and BindingRegistry |
| Execution and continuation | HAL-020D and actual qualified operation owner |

The same definition can have multiple live providers. Exactly one qualified
owner and subject execute an invocation. A shared definition is not shared
mutable document state. Equal ActionIds alone establish neither equal
subjects nor equal operation availability.

A Button, menu, palette, toolbar or shortcut exposing the same operation on
the same qualified subject with the same arguments uses the same semantic
admission and execution. Presentation can select caption, icon, arrangement
and local exposure restrictions. It cannot grant operation authority.

Preserve HAL-207 application value ownership, HAL-328/HAL-176 keyboard
authority, HAL-235/236/247 domain/focus/overlay/navigation ownership,
HAL-108 editor availability and transaction law, HAL-101 composite editor
transactions, HAL-151 window isolation, and HAL-333 menu transport and
standard native roles. HAL-404 governs composition and visible context.
The dated companion amendments in HAL-207, HAL-328, HAL-333 and HAL-404
specify the exact affected boundaries.

The dated HAL-020A/B/C/D completion clauses provide the detailed
current contract; no earlier illustrative representation or blanket
input-conversion proposal overrides them.
Keep physical input, text/IME, navigation, focus, capture,
continuous gestures, primitive value editing and selection under their
lawful owners. Discrete commands may request their existing operations.
Do not convert every event or field value into a registered action.
The existing engine IDs 100..200 remain router-owned. No menu, palette or
application handler executes their metadata placeholders.

### 2. Completion scope

Complete the actual registered application-command path, native and
in-window MenuBar, ActionPalette, action-bound Button and existing
DropdownMenu/ContextMenu presentation. Use the same admission and
execution for their enrolled commands. Preserve ordinary unbound controls
and local input/intent mechanisms. No second registry, command bus,
global working-selection mirror, generic binding engine, undo manager,
gesture engine or application shell.

TODO is the principal application witness. Its typed TaskCommand,
TaskTargets, Planner and TodoScreen transaction owners remain authoritative.
Expose the existing New task, Duplicate, SetCompleted(bool), Delete,
Apply and Cancel operations as managed actions. Preserve focused-task
versus captured context-set semantics, complete-set delete confirmation
and revalidation, draft versus committed completion, draft retention,
filters, validation-on-Apply, and the draft-only inspector action row.
Do not silently expand the target set of the ordinary Actions dropdown.
The completed-field editing policy remains a value/editor policy, not an
action-global flag. Immediate row completion and pending inspector edits
remain different transactions.

Use Showcase's existing Push Toast and Toggle Push Toast Enabled
operations as the shared availability witness, retaining their IDs and
effects. Move the enabled policy to the actual Showcase operation owner,
not MenuModel. Expose Push Toast through an ordinary bound Button,
main menu, ActionPalette and an explicitly registered available shortcut.
Changing its policy once must update every enrolled exposure.

Use the existing NodeFlow command family as the contextual component
witness, including two live instances and independent subjects, under
HAL-294's dated integration clause. Actual owner-published document/session
facts and intent reducers remain sovereign. Preserve all working Plot
operations; metadata-only handlers are not executable discovery results.
No unimplemented Draft HAL-297 capability is adopted.
The TODO witness exercises current and captured targets as specified above.
The concrete Toolbar component is governed by SPEC-HAL-405. Do not
postpone semantic action completion until that widget exists, or add
toolbar-local action ownership.

### 3. Constitutional consistency

This is a scoped extension of existing action contracts, not an
amendment to HAL-002's permanent invariants.

| Pillar | Required preservation |
|---|---|
| A: retained ownership | WidgetTree retains concrete mounts; actual screen/component/model owners retain state |
| B: phase separation | Observational qualification; effects only at existing legal input/settlement boundaries |
| C: ID-based identity | Stable ActionId and checked live owner/subject identity, no persistent UI references |
| D: data and explicit intents | Owned typed request; one legitimate owner consumes it |
| E: GPU rendering | Only derived presentation changes reach existing layout/paint/dirty paths |
| F: sovereignty | No host bypass of input, domain, execution or lifecycle authority |

The integration companions are HAL-207, HAL-328, HAL-333, HAL-223,
HAL-294 and HAL-404. Preserve all permanent phase, borrowing, deferred
mutation, navigation, text-ephemerality, ownership-cycle and no-global
state prohibitions. No additional application or renderer authority
is established by this revision. The implementation and acceptance
remain governed by HAL-020A/B/C/D.
