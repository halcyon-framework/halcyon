# SPEC-HAL-020D: Action Execution and Scope Lifecycle

**Status:** Design / Binding
**Layer:** Action execution (post-resolution)
**Scope:** Action invocation, scope ownership, lifecycle, cancellation, propagation
**Depends on:**

* SPEC-HAL-020A (Action System Core Model and Invariants)
* SPEC-HAL-020B (Contextual Action Resolution and Dispatch Contract)
* SPEC-HAL-020C (Action Binding and Input Mapping)
  **Constrains:** Event router, widget tree, overlay stack
  **Explicitly Excludes:** Input binding, action resolution logic

---

## SECTION A — Purpose

This SPEC defines **how an ActionId is executed** once it has been resolved.

It answers:

* Who executes an action
* Where execution happens
* How execution is scoped
* How cancellation, bubbling, and capture behave
* How lifecycle boundaries are enforced

This layer **assumes exactly one ActionId** has already been chosen.

---

## SECTION B — Execution Boundary

**INV-ACT-EXEC-BOUND-1**
Action execution MUST occur only after resolution is complete.

**INV-ACT-EXEC-BOUND-2**
Execution MUST NOT reselect a provider or consult binding tables. Revalidate the exact admitted provider, request and subject before handoff.

**INV-ACT-EXEC-BOUND-3**
Settle through the triggering legal event cycle or the explicit qualified continuation defined below.

---

## SECTION C — Execution Target

An action is executed by a **Scope Owner**.

Scope owners are actual widgets/components, overlays, screens, application roots, or existing engine subsystems within their lawful authority.

**INV-ACT-EXEC-TGT-1**
Exactly one Scope Owner executes an action.

**INV-ACT-EXEC-TGT-2**
Execution ownership MUST be explicit and deterministic.

---

## SECTION D — Scope Model

A **Scope** is a bounded execution domain.

Examples:

* Focused widget scope
* Overlay scope
* Modal scope
* Application scope

**INV-ACT-EXEC-SCOPE-1**
Scopes form a strict hierarchy.

**INV-ACT-EXEC-SCOPE-2**
An action executes in exactly one scope.

**INV-ACT-EXEC-SCOPE-3**
Scopes MUST NOT overlap ambiguously.

---

## SECTION E — Scope Lifecycle

Each scope has a lifecycle:

1. Created
2. Active
3. Suspended (optional)
4. Destroyed

**INV-ACT-EXEC-LIFE-1**
Actions MUST NOT execute in destroyed scopes.

**INV-ACT-EXEC-LIFE-2**
Suspended providers cannot execute ordinary managed commands outside their current admitted authority.

---

## SECTION F — Execution Semantics

An executed action produces one of:
* **Handled**
* **Rejected**
* **Cancelled**
* **Deferred**

**INV-ACT-EXEC-SEM-1**
Exactly one outcome MUST be produced per admitted invocation.

**INV-ACT-EXEC-SEM-2**
Deferred requires a single-use owner-qualified continuation under the dated execution contract.

---

## SECTION G — Cancellation

Actions MAY be cancellable.

**INV-ACT-EXEC-CANCEL-1**
Cancellation MUST be explicit.

**INV-ACT-EXEC-CANCEL-2**
Cancelled actions MUST NOT produce side effects.

**FORBID-ACT-EXEC-IMPLICIT-CANCEL**
Actions MUST NOT be implicitly cancelled by focus loss or redraw.

---

## SECTION H — Propagation Rules

**INV-ACT-EXEC-PROP-1**
Only pre-admission Absent permits contextual continuation under HAL-020B.

**INV-ACT-EXEC-PROP-2**
After admission, the outcome is terminal for resolution. A qualified Deferred continuation retains the same owner and subject.

**FORBID-ACT-EXEC-MULTI-HANDLED**
An invocation MUST NOT be handled more than once.

---

## SECTION I — Capture and Modal Enforcement

Modal scopes enforce capture.

**INV-ACT-EXEC-MODAL-1**
When a modal scope is active, execution MUST NOT escape it.

**INV-ACT-EXEC-MODAL-2**
Actions targeting outer scopes MUST be rejected, not deferred.

---

## SECTION J — Action Reentrancy

**INV-ACT-EXEC-REENT-1**
Actions MUST NOT re-enter the same scope concurrently.

**INV-ACT-EXEC-REENT-2**
No generic recursive dispatch. Subsequent owner requests use the ordinary admitted settlement route.

---

## SECTION K — Error Handling

**INV-ACT-EXEC-ERR-1**
Execution errors MUST be contained within the executing scope.

**INV-ACT-EXEC-ERR-2**
Errors MUST NOT crash the event loop.

---

## SECTION L — Observability

**INV-ACT-EXEC-OBS-1**
Execution MUST emit diagnostics hooks (action id, scope, outcome).

**INV-ACT-EXEC-OBS-2**
Observability MUST NOT affect execution order or timing.

---

## SECTION M — Performance Invariants

**INV-ACT-EXEC-PERF-1**
**INV-ACT-EXEC-PERF-1**
After admission and required live revalidation, steady-state handoff overhead is bounded independently of tree or document size.

**INV-ACT-EXEC-PERF-2**
No allocation in steady-state unit-request handoff overhead; actual owner work, authored variable-size parameters and explicit continuations retain their lawful allocation behavior.

---

## SECTION N — Forbidden Behaviors

**FORBID-ACT-EXEC-BIND**
Execution MUST NOT inspect input bindings.

**FORBID-ACT-EXEC-RESOLVE**
Execution MUST NOT reselect a different provider or subject; required exact-target revalidation is not contextual search.

**FORBID-ACT-EXEC-GLOBAL-LEAK**
Actions MUST NOT bypass scope hierarchy.

---

## SECTION O — Acceptance Criteria

SPEC-HAL-020D is satisfied when:

* [ ] Each action executes in exactly one scope
* [ ] Modal capture is enforced
* [ ] Cancellation is explicit and safe
* [ ] No action executes twice
* [ ] Execution is deterministic and bounded

---

## SECTION P — Relationship to Other SPECs

* 020A defines what actions are
* 020B decides which action fires
* 020C maps input to action intent
* 020D executes the action and enforces scope lifecycle

## Semantic completion: execution and real consumers — 2026-12-01

**Status: Adopted / Binding design; implementation open.**

### 1. Execution boundary

AppRoot, with the existing qualified input/router, screen and overlay
owners, settles managed action requests. Preserve their existing
mutation-legal phases. Reuse the ordinary post-route action flush for
presentation/host activations and application/screen effects; a
component operation requiring EventContext or an existing transactional
capability is executed only at that owner's admitted event/settlement
boundary. No executor stores a borrowed EventContext, tree, widget,
screen or layout structure for later use. The common action admission
and result law apply to all enrolled paths; different legal execution
contexts do not justify different command semantics.

An accepted activation emits one owned request, never a business effect
from a native callback or Paint/Layout. Use the actual control activation
boundary, existing delivery identity, mount/host-session qualification
and at-most-once retirement. Reuse the existing AppRoot drain and
navigation settlement; no general-purpose bus or background executor.
After normal owner-produced prerequisites for that operation have
settled (e.g. existing inspector edit capture), revalidate the exact
provider/subject/request and current domain/overlay/local-gate
eligibility. Evaluate availability afresh. A missing, disabled, hidden
or stale target cannot run. A previously enabled presentation is not
authority. Reject an armed interaction retired by any intervening
eligibility/target change, even if its final appearance is enabled again.
Consume the activation once before invoking the owner. Multiple
presentations of the same operation do not multiply effects; distinct
lawful user activations are not incorrectly coalesced by ActionId alone.

Do not re-resolve to a different provider after admission. The selected
owner performs the existing operation or emits its existing lawful
intent/transaction exactly once; there is no second generic executor
that reproduces the effect. Do not call another owner while retaining an
active mutable borrow to it. Reentrant execution within the same owner
is refused. An owner may request a subsequent operation only through
the ordinary explicit admission/settlement path, never recursive
dispatch through an active widget or screen borrow.

Report typed outcomes: Handled, Rejected(reason), Cancelled, or Deferred
with an owner-qualified continuation. Handled certifies acceptance by
the actual effect owner, not visual feedback or physical display.
Rejected and Cancelled produce no command effect. The historical
post-execution upward propagation in H is superseded: only HAL-020B
Absent continues search before an owner is selected. Deferred consumes
the invocation exactly once and delegates an explicit continuation to
the existing operation owner (e.g. a real confirmation dialog). It
retains immutable original subject/request, lifetime and a single-use
continuation identity. Resume only on the owner's admitted trigger and
current lawful phase after revalidation. Cancellation, retirement or
failure closes it; no hidden retry, implicit commit, focus-loss
cancellation of an already accepted transaction, or retargeting. The
Action System supplies no new generic transaction/async engine.

Legacy app handlers remain callable for genuine unit app operations
through the same execution primitive. Preserve existing legacy explicit
application-owned programmatic helper behavior for legacy Global
handlers; these contextless helpers are not a contextual UI admission
capability and cannot execute managed/contextual/engine-only definitions.
All enrolled UI, shortcut and host entry points, including legacy app
actions exposed there, pass through current admission. A new checked
programmatic managed invocation uses the ordinary AppRoot admission
boundary, not direct registry handler extraction. Retain compatible
legacy registration/query methods and document precisely any
compatibility restriction required by managed admission.

The no-allocation performance rule in original M concerns framework
admission/dispatch overhead for a steady-state unit action, not the
legitimate allocations of the actual operation (creating a task, opening
a dialog, editing a document) or authored variable-size parameters.
No locks across UI borrows; no query execution or layout/paint mutation.
Do not catch and continue after an arbitrary partially mutated Rust
panic; retain existing application fault handling. Typed refusals,
invalid requests and stale owners are ordinary non-panicking outcomes.

### 2. Actual presentation integration

Button: an application/engine-owned enrollment selects the managed
request and qualified target policy. The existing Button remains the
activation owner, with its normal pointer/keyboard press, release,
cancellation, visibility and disabled semantics. Use one activation
sink/intent path for the bound control. No simultaneously firing
business on_click handler. Retain ordinary on_click for unbound
Buttons and all existing material/focus/layout policies. Owner-state
publication uses HAL-020A and the actual atomic availability adapter;
do not directly set an enabled bit around the router.

The ordinary discrete presentation's arm-time qualification, single emission and existing owner delivery are shared under INV-425C-I1–I3.

Menus: retain MenuItemId, existing structure, ordinary popup/menu
routing, SelectionSink and host authority. Managed item binding names
the request and target policy, not a menu-local handler or business
availability predicate. The selected row emits its qualified request
through the existing activation result/drain. Live state, contextual
captions, check marks and shortcut hints are projections of the same
operation facts. Existing presentation-only caption overrides and
additional local gates remain lawful. For an enrolled row, owner
refusal is terminal even if a stale native or in-window activation
arrives. No separate context-menu command implementation, duplicate
dropdown handler or synthetic button click. Keep unbound selection
menus and transactional selection semantics unchanged.

ActionPalette: preserve existing opening, search, navigation and
dismissal, but search the eligible contextual exposure set. Display
only actual executable or explicitly disabled operations and their
effective binding hints; do not list engine placeholders or hidden
actions. On activation use the qualified row/request and HAL-020B
chooser continuation. A disabled or stale row cannot call a handler
or retarget after palette closure. Discovery is not execution.
Refresh the bounded live result projection when relevant context,
operation state or binding changes; no per-frame global registry scan.

Tool-oriented commands: selecting a mode or invoking a discrete view
operation calls its existing component or application owner. Mark
reflects its actual current mode; parameters and gestures remain in
their lawful owners. A future Toolbar will compose these same action
exposures with ordinary controls; no toolbar-owned command state.

### 3. Completion witnesses

Use the real existing native and WASM application routes; preserve
existing source-valid input, editor and lifecycle proofs. The following
are mandatory acceptance behaviors, not claims about the old runtime.

1. Stable identity, typed unit and non-unit requests, checked invalid
   payloads, duplicate/conflicting registration, idempotent discovery.
   Preserve legacy app registration and actual working non-action
   callbacks. Prove no placeholder execution or duplicate binding.
2. Actual qualified contextual resolution across two component
   instances, ancestor/screen/app fallback on Absent, terminal
   Disabled/Hidden/blocked/ambiguous refusal, explicit-target isolation,
   stale same-NodeId replacement and provider/screen/overlay retirement.
   Prove correct native domain/window admission.
3. One real operation through Button, menu, palette and shortcut.
   Demonstrate one owner-side availability change disables all enrolled
   exposures, no separate per-widget application enable pass, no
   execution by disabled shortcut or stale menu, re-enable requires a
   fresh activation, and exactly one effect per valid activation.
   Toggle/mode marks derive from the same real owner. Unchanged
   projections produce no unrelated dirty work or idle wake.
4. Actual menu and palette origin/target continuation with focus moving
   into chrome, modal chooser dismissal and invalidation during an open
   chooser. Prove no action crosses a surviving/new blocking modal.
   Exercise native menu activation and in-window fallback; prove
   native-equivalent/raw-path exactly-once after real binding changes,
   effective hint removal, precedence and typed physical/logical mapping.
5. TODO actual mounted application: current-task actions, context
   multi-target actions, stale target set, Delete confirmation and
   cancellation, draft Apply/Cancel, completed versus pending draft
   policy, real New task. Preserve every working target and transaction
   policy, validation, editor ownership, list selection, context-row
   presentation and draft retention. Actual App/session input and
   presented native result, not a synthetic command-count-only fixture.
6. Existing HAL-328/HAL-176 reserved Escape/Tab, Navigation/Capture,
   PointerDriven, captured modifier fallback, physical capture
   observation and text/IME behavior remain qualified. No raw key
   replay, modal leakage or fake focus to route a command. Exercise
   actual component commands, not no-op metadata.
7. Actual focused owner tests, ordinary locked native Showcase/TODO
   builds, and locked WASM checks for both existing examples; qualify
   a real local browser command route for changed host/palette/activation
   behavior. Distinguish compile-only from runtime proof where a target
   cannot be exercised. Preserve public consumers; explicitly report
   any compatibility migration and remaining unsupported host. Update
   the existing usage documentation with actual compiling examples.

Technical completion requires the real shared admission/publication and
owner execution in these consumers, including negative paths. A type
definition, standalone dispatcher test, compile success or mock toolbar
is not completion. No speculative new general-purpose input/undo/async
facility and no release, Website or sibling-repository mutation are
implied by this design.

### 4. Outcome and mark clarification

The dated completion contract qualifies the earlier synchronous execution,
suspended-scope, nested-execution and error wording in B/E/J/K. Admission
and owner handoff occur in the triggering ordinary legal settlement
cycle, except the explicit qualified continuations. No generic nested
dispatch or mutation against a suspended provider follows from old wording.

Rejected/Cancelled produce no requested business mutation. Validation
feedback, retirement of an interaction and a real confirmation surface
are not committed command effects. Deferred confirmation may open its
lawful dialog while retaining the original request, but cannot apply
the deferred business mutation before acceptance. A later loss of focus
does not undo an operation already committed by its actual owner.

Managed Buttons and palette rows project On through CHECK and Mixed
through MINUS in a bounded leading mark slot. Off reserves the slot
without a mark, None reserves none unless another row in the same
collection requires alignment. Preserve authored icons independently.
Use ordinary content measurement and existing icon primitives; do not
interpret check/mark as press, focus, selection of a palette row, or
an independent toggle. Disabled retains its truthful mark with disabled
foreground. No SDF material or generic toggle redesign is implied.

### Typed enrollment of retained action surfaces

AppContext supports managed action binding on an ordinary mounted Button and enrollment and managed-row publication on a mounted DropdownMenu using the family's concrete HAL-407 WidgetHandle. The app supplies the owning WidgetTree. The operation requires a mutation-legal UI phase and checks that phase, tree, concrete mount, temporary lease, role and widget type in HAL-407 order. The validated node is used immediately under the same tree borrow by the existing action-binding owner. The caller does not resolve or keep a recyclable slot.

In addition to the existing Button and DropdownMenu entries, ordinary managed discrete presentation participation and checked enrollment are admitted by SPEC-HAL-425C, INV-425C-E1–E3; DropdownMenu retains its separate session transport.

An access failure returns ActionBindingError::Access with the exact WidgetAccessError and does not change action enrollment, projections, widget state or managed rows. The access check precedes binding validation. A valid mount uses the existing node-based operation once and preserves its refusal as ActionBindingError::Refused. A replacement must be deliberately captured and bound anew. There is no fallback to another owner or repeated invocation.

This typed entry does not change earlier node-based compatibility, action ownership, routing, Button activation, chooser continuation, presentation or widget availability.
