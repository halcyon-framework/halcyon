# SPEC-HAL-020B: Contextual Action Resolution and Dispatch Contract

**Status:** Design / Binding
**Layer:** Engine coordination (input → intent → action resolution)
**Scope:** Action resolution order, priority, dispatch rules, rejection semantics
**Depends on:** SPEC-HAL-020A (Action System Core Model), SPEC-HAL-038 (focus & input routing), SPEC-HAL-127 / SPEC-HAL-137 (overlay boundaries)
**Constrains:** Event router, focus manager, overlay root, action resolver (NO bindings, NO execution logic)

---

## SECTION A — Problem Statement

Halcyon defines *what* an action is in SPEC-HAL-020A.
What is still missing is a **deterministic, context-aware mechanism** that answers:

* Which action should fire **right now**?
* Which scope wins when multiple scopes expose the same `ActionId`?
* How overlays, focus, modality, and capture affect action routing
* When an action is considered “handled” vs “unhandled”
* How ESC, Enter, Space, etc. are resolved *without fragile hard-coding*

This SPEC defines **resolution and dispatch**, not binding or execution.

---

## SECTION B — Design Principles

**PRINCIPLE-1: Eligible context beats global**
Only actual admitted providers participate in contextual precedence.

**PRINCIPLE-2: Deterministic order**
Resolution order is fixed, structural, and testable.

**PRINCIPLE-3: No hidden fallthrough**
If an action is rejected, the reason must be explicit.

**PRINCIPLE-4: Overlay boundaries are hard**
Actions do not “leak” across modal boundaries.

**PRINCIPLE-5: Keyless semantic resolution**
HAL-328/HAL-176 own special input admission and reservations.

---

## SECTION C — Action Resolution Stack

The dated contextual admission contract below defines the ordered
eligible path; this is not a second independently mutable scope stack.

**INV-ACT-RES-ORDER-1**
Resolution stops at the first present operation in the actual admitted
path: Enabled admits it, Disabled or Hidden refuses it.

**INV-ACT-RES-ORDER-2**
Only Absent permits continuation. Lower scopes cannot bypass refusal.

---

## SECTION D — Overlay Boundary Rules

**INV-ACT-OVL-1**
When a modal overlay is present, resolution MUST NOT proceed to scopes below the overlay boundary.

**INV-ACT-OVL-2**
Non-modal overlays MAY allow fallthrough if explicitly marked as non-blocking.

**INV-ACT-OVL-3**
Overlay dismissal actions (e.g. Escape) MUST be resolved in overlay scope first.

---

## SECTION E — Focus and Capture Interaction

**INV-ACT-FOCUS-1**
Focused widget scope MUST be evaluated before ancestor widgets.

**INV-ACT-FOCUS-2**
If no widget is focused, widget scopes are skipped entirely.

**INV-ACT-CAPTURE-1**
Pointer capture affects pointer events only; it MUST NOT affect action resolution for keyboard-driven actions.

**INV-ACT-CAPTURE-2**
Action resolution MUST NOT consult pointer capture state.

---

## SECTION F — Matching and Rejection Semantics

Each scope can return one of:

* **Handled** — action accepted for execution
* **Rejected** — action explicitly refused
* **Not Present** — scope does not expose the action

**INV-ACT-REJ-1**
If a scope returns *Rejected*, resolution MUST stop and report rejection.

**INV-ACT-REJ-2**
Rejection MUST include a reason code (for debugging / tooling).

**INV-ACT-REJ-3**
Disabled actions result in rejection, not “not present”.

---

## SECTION G — Dispatch Contract

Dispatch means *choosing* the action target — not executing it.

**INV-ACT-DISP-1**
Dispatch MUST produce exactly one `ActionInstance` or a terminal failure.

**INV-ACT-DISP-2**
Dispatch MUST be side-effect free.

**INV-ACT-DISP-3**
Dispatch MUST NOT mutate widget state, focus, overlays, or selection.

Execution happens later (SPEC-HAL-020D).

---

## SECTION H — ESC, Enter, Space (Key-Agnostic Rule)

Keys are irrelevant at this layer.

**INV-ACT-KEYLESS-1**
The resolver operates on `ActionId`, not key codes.

Examples:

* `ActionId::escape`
* `ActionId::confirm`
* `ActionId::toggle_selection`
* `ActionId::clear_selection`

**INV-ACT-KEYLESS-2**
If no scope handles an action, it is considered **unhandled**, not fatal.

---

## SECTION I — Unhandled Actions

**INV-ACT-UNH-1**
An absent action may continue only within the original eligible scope
path and its admitted input route.

**INV-ACT-UNH-2**
Terminal absence has no action effect; preserve the ordinary input
owner's consumption and unhandled-event contract.

**FORBID-ACT-UNH-EXIT**
The engine MUST NOT exit the application implicitly on unhandled actions (e.g. ESC).

(Application exit must be an explicit bound action.)

---

## SECTION J — Error and Debug Visibility

**INV-ACT-DBG-1**
Resolution MUST be observable in debug tooling (scope hit, rejection reason).

**INV-ACT-DBG-2**
Resolution order MUST be testable deterministically.

---

## SECTION K — Performance Invariants

**INV-ACT-PERF-RES-1**
Resolution MUST be O(d) where d is scope depth, not widget count.

**INV-ACT-PERF-RES-2**
No allocation per resolution step in steady state.

---

## SECTION L — Forbidden Behaviors

**FORBID-ACT-GLOBAL-FIRST**
Application scope MUST NOT be evaluated before widget/overlay scopes.

**FORBID-ACT-SPECIAL-KEYS**
No hard-coded key semantics in resolver.

**FORBID-ACT-CROSS-OVERLAY**
Actions MUST NOT cross modal overlay boundaries.

---

## SECTION M — Acceptance Criteria

SPEC-HAL-020B is satisfied when:

* [ ] Action resolution order is fixed and deterministic
* [ ] Overlay boundaries are enforced
* [ ] ESC does not implicitly exit the app
* [ ] Rejection vs absence is explicit
* [ ] Dispatch is side-effect free
* [ ] Unhandled actions are safely ignored

---

## SECTION N — Relationship to Other SPECs

* 020A defines *what* an action is
* 020B defines *where* it resolves
* 020C defines *how* inputs bind to actions
* 020D defines *what happens* when actions execute

## Semantic completion: contextual admission — 2026-12-01

**Status: Adopted / Binding design; implementation open.**

### 1. Context and qualification

Resolution consumes a checked request and a qualified current context
provided by the existing input/application owners, not raw key codes.
It returns one admitted candidate or a typed refusal. It does not execute.
Use the actual interaction domain, window, active screen/overlay, concrete
widget lineage and lawful current focus/capture facts. Never manufacture
a new scope graph, domain, focus state or last-focused-content heuristic.

Distinguish scope classification (app, screen, overlay, component) from
the runtime identity and lifetime of that provider. AppRoot/its existing
stack owner qualifies the app and ScreenEntry identity, not a screen type,
stack index or root NodeId. Reuse an existing non-reused lifetime identity
if it covers the actual entry, otherwise the existing stack owner assigns
an opaque non-reused entry token at creation and retires it at destruction.
Temporary pop/restore for borrowing and screen-root rebuild preserve the
entry identity. Screen suspension is distinct from destruction.
Use existing OverlayId and domain admission for overlay boundaries.
Widget provider/presentation qualification uses WidgetTreeLifetimeToken
and WidgetMountToken, including current generation and live membership.
TreeWidgetId alone does not qualify a replacement. No pointers to live
owners, unchecked indices, persistent mutable borrows or public fabricated
credentials.

### 2. Two explicit target policies

Every exposure declares one of these target-selection policies:

- Contextual: resolve the currently admitted semantic context when the
  invocation is qualified. A genuinely focus-relative command uses the
  eligible focused/captured component; a document/working-context command
  uses the application's explicitly owned current document/selection.
  These are not inferred from one another.
- Explicit: name an admitted provider and its owner-qualified subject
  (or an owner-defined current-subject selector). Resolve only that
  provider and subject through the same admission rules. No ancestor or
  app fallback to a different subject on refusal or disappearance.

For ordinary live command surfaces, the current projection exposes the
qualified subject. Once a user activation starts, bind its subject and
arguments at the established activation boundary, ordinarily press/arm
or keyboard activation start. Pin that exact qualification through
release and settlement. A context change may retire the pending activation
but must never transfer it to another subject. Direct programmatic or
shortcut invocations without an armed interval qualify at their admitted
request boundary. Context menus and other snapshot-target operations
retain their original owner-approved captured subject; they are not live
focus-relative operations behind unchanged captions.

The provider's exact subject token is immutable for one invocation.
Changing unrelated model data need not retire it. The provider defines
semantic lifetime, existence, membership and operation preconditions;
do not reject every legitimate operation solely because a broad model
revision advanced. Revalidate exact subject and arguments at execution.
Do not silently re-resolve to a replacement provider or a new selection.
A dead subject, retired provider, stale activation, changed required
context or changed request signature is terminal refusal.

### 3. Ordering and refusal

The eligible contextual candidate path is ordered, not broadcast.
Use the active blocking overlay boundary first when present: its
explicit overlay operation provider, then only its admitted focused/
captured widget path from most specific to ancestor, then its actual
screen/provider boundary. No underlying Screen/App fallback across that
boundary. Nonmodal pass-through is admitted only by the existing overlay
contract. Without a blocking overlay, traverse the eligible current
widget/provider path, its ancestors up to the active screen boundary,
then the active screen and application. The same concrete provider is
visited at most once. An explicit provider is admitted only when it is
reachable under the actual domain and overlay policy; explicit targeting
is not permission to reach through a modal or another window.

HAL-328/HAL-176 determine whether input is eligible to reach this
resolver and which widget path is eligible for that origin. Engine
navigation and physical Capture reservations retain their existing
owners. In Navigation, an incidental focused widget does not acquire
mutating key authority merely by exposing an action. PointerDriven
suppression, captured-widget-first modifier delivery, plain-key handling,
Escape/Tab structural transitions, text/IME and residual Escape behavior
retain their adopted contracts. Explicit command surfaces may request
their owner-authorized discrete actions without synthesizing a key or
transferring focus/capture. App-defined working context must be explicit.

Absent permits the next eligible provider. Present + Disabled or Hidden,
invalid signature/arguments, illegal scope, stale identity or explicit
refusal terminates resolution. Present + Enabled selects that one
provider and subject. There is no fallthrough after selection, even if
execution subsequently refuses. A provider with an ambiguous subject or
competing exposures for the same ID-only request must reject that request;
do not use insertion order, nearest geometry or guesswork to choose.
Expose explicitly parameterized alternatives as separate qualified
instances of the same definition, not new IDs merely for different
captions. Scope matching does not consult pointer capture as a substitute
for keyboard authority. Pointer origin must already be qualified by
its existing control/gesture owner.

Resolution and discovery use the same eligibility/order/refusal rules.
Discovery enumerates live exposed definitions and request instances,
not every globally indexed definition. Hidden or absent is not shown;
Disabled may be shown with its reason. Engine-only metadata and
unimplemented providers are not executable results. A disabled higher
claim cannot be bypassed by selecting a lower provider in the palette.

### 4. Chooser-origin continuation

Opening a command chooser must not destroy the very context it presents.
The existing ActionPalette, ContextMenu and DropdownMenu owners retain
an immutable qualification of their actual admitted origin and subject
policy before their own chooser takes focus/overlay authority. Palette
discovery uses that origin, not its search field as a substitute working
context. A chooser opened from a modal may expose only the actions
admitted from that modal. Changes which invalidate the origin or its
qualified request retire the row/session or make it unavailable.
Do not retarget an open snapshot row silently.

An accepted row selection is one intent for the captured request.
When the chooser itself blocks the origin, first complete its ordinary
owned dismissal through the existing overlay/navigation mechanism.
At the first mutation-legal settlement boundary after that dismissal,
revalidate the exact origin, provider, subject, arguments and current
overlay/domain authority; then execute or refuse once. This narrowly
admitted continuation may cross only its own completed chooser lifetime,
never a surviving or newly opened blocking overlay. It is not an
arbitrary deferred global action queue. A chooser whose existing policy
does not dismiss may not use this exception to invoke a blocked owner.
Cancel/outside dismissal produces no selection continuation. Host
transport buffering likewise retains the actual projection qualification.

### 5. Terminal result and costs

Return a typed admission/refusal distinguishing at least absent,
disabled, hidden, invalid request, blocked context, ambiguous subject,
obsolete lifetime and retired activation. Preserve the existing
input-consumption contract: an explicitly refused matched action
cannot fall through into another handler. A genuinely absent action
may continue only its original admitted route; no replay of a physical
key or synthesized text. Engine-reserved input remains consumed as its
existing owner requires. The resolver is observational and bounded by
eligible scope depth and the explicitly exposed request count, not the
widget-tree or document size. No per-step allocation in the steady-state
unit-request path, no owner mutation during query and no new frame demand.

This section qualifies the historical universal overlay/focus stack in
C/D/E and the Handled-as-resolution terminology in F/G. Resolution
selects a candidate, execution handles it; the outcomes are distinct.

### 6. Existing reservations

The blocking-overlay rule governs ordinary managed commands. Preserve
only already adopted standard native roles, lifecycle/shutdown actions
and explicitly admitted app-global shortcut paths of the actual input
owner. Global classification alone grants no exception. An exception
is qualified by that established input/lifecycle contract, never a new
provider priority, inferred label, arbitrary always-available flag or
independently stored modal permission. The completed chooser continuation
is the sole ordinary managed command crossing of its own dismissed
overlay. Existing unbound and reserved input paths retain their lawful
behavior without becoming bypasses for enrolled commands.
