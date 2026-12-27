# SPEC-HAL-425F: Ordinary Application Local Command Intake

- **Author:** JC
- **Date:** 2026-12-20
- **Revision:** 7
- **Revised:** 2026-12-27
- **Status:** ACCEPTED / ACTIVE - technical contract adopted for implementation. Delivery remains unqualified until section 8 is satisfied; adoption is not a claim that the capability is present.
- **Layer:** Ordinary application command emission and existing Screen settlement.
- **Depends on:** HAL-002/002A, HAL-406, HAL-407, HAL-408, HAL-409, HAL-410 and HAL-425.
- **Canonical neighboring owners:** HAL-207 for value transfer; HAL-020/A-D for managed semantic operations; HAL-354 for retained effects.
- **Inspected baseline:** ce89aa19c56e7161278ffa96bf9804e26f010acf, halcyon-rs 0.287.2-beta; accepted implementation without the held HAL-424 overlay.

## 1. Consumer problem

An ordinary application developer should be able to connect a control's local
activation to application-owned state and retained output without implementing
shared pending storage, dispatch scheduling or a second application framework.

The immediate workflows are a counter and a text editor with local Submit,
Clear and derived output. The same expression must preserve independent
component instances and distinguish repeated or differently ordered commands.
Application domain state, validation and command meaning remain explicit.

The inspected Hello World already uses ordinary Screen construction, intrinsic
children, one retained Label handle and checked projection. It still implements
the activation handoff with Rc<Cell<u64>>. Removing its earlier redundant
fields and hooks did not supply a reusable local command intake capability.

This contract records the verified gap, reuse decisions, invariants and
acceptance scenarios. Section 9 resolves the six architectural decisions and
authorizes their implementation at the existing owners. Section 8 remains the
delivery gate; specification adoption alone does not establish support.

## 2. Scope and canonical authority

HAL-425 owns infrastructure reuse and direct application development.
HAL-406 owns public API design and qualification. HAL-409 owns application
state, commands versus values, callback captures, ordering and load.
HAL-410 owns ordinary Screen construction, retained traversal and lifecycle.

This contract concerns the missing public expression of local command intake
at those existing boundaries. It does not redefine their contracts. It adds
no universal application message enum, domain store, reactive graph, semantic
action provider, component runtime, cross-thread transport or frame loop.

Managed operation enrollment, availability, subject/request qualification and
execution remain with HAL-020/A-D, including the adopted HAL-425C participant.
A local callback or local command emitter cannot bypass that authority.
FormBinder value slots retain their existing latest-value semantics.

## 3. Verified implementation and reuse boundary

The following observations refer to the inspected baseline. They are source
evidence, not runtime qualification of this proposal.

| Existing owner | Exact source reference | Established operation and remaining boundary |
| --- | --- | --- |
| Ordinary Screen | [screen.rs](../../src/core/app/screen.rs), Screen::mount, flush_pending_actions, update, on_enter, on_leave and take_rebuild_flag | Already exposes construction, settlement, retained projection and the complete Screen capabilities. The legacy rebuild default remains true. |
| Screen reducers | [app_root.rs](../../src/core/app/app_root.rs), flush_screen_action_reducers, lines 1079-1128 | Supplies the live tree to the top modal and active base at existing post-route settlement. It does not traverse covered modals or arbitrary child composition objects. No new host is needed to obtain that cut. |
| Local Button callback | [button.rs](../../src/widgets/button.rs), Button::on_click | Accepts a context-free callback. The ordinary counter supplies its own pending accumulator; the callback does not receive application model or tree authority. |
| Owned value slots | [form_binder.rs](../../src/model/form_binder.rs), ValueWriter::set, lines 232-235, FormBinder::slot and bind | Pending Option<T> is replaced by the latest value. This does not preserve several independent command activations. |
| Existing typed intents | [widget/mod.rs](../../src/core/widget/mod.rs), EventContext::emit_intent, lines 3121-3141; [app.rs](../../src/core/app.rs), run_deferred_mutation_phase_in_roots, lines 1535-1565 | Uses a live context to locate an ancestor Widget AuthorityOwner and drain that owner's buffer. It is not a Screen inbox or an emission capability supplied to Button's context-free callback. Requiring a new ancestor-widget hierarchy would change the ordinary application workflow. |
| Managed operations | [semantic_actions.rs](../../src/core/app/semantic_actions.rs), existing exposure publication and qualified activation delivery | Already provides the managed provider/request/subject path. Its enrollment and execution guarantees are preserved; a complete managed operation declaration is not the missing expression of a genuinely local typed command. |
| Checked projection | [typed_access.rs](../../src/core/widget_tree/typed_access.rs), WidgetTree::set_label_text, line 498 | Already compares text and reports the actual retained effect after checked access. Application code need not duplicate its equality or invalidation. |
| Qualified input intake | [app.rs](../../src/core/app.rs), AppInputDelivery::drain_ready, lines 2354-2403 | Checks pending semantic work before the next qualified envelope. It does not inspect a proposed application command slot. |
| UI-thread intake | [ui_loop.rs](../../src/core/app/ui_loop.rs), lines 270-285 and 515-527 | Has the corresponding semantic checkpoint and ordinary post-route settlement. |
| Native wake | [app.rs](../../src/core/app.rs), UiWakeHandle::wake, lines 8050-8058 and AppContext::ui_waker, lines 8178-8182; [run.rs](../../src/core/app/run.rs), lines 3460-3477 | A native wake enqueues UserEvent; its handler sets pending_render and notifies FrameReason::Forced. Success certifies enqueueing only, not effect-based continuation or settlement. Manually constructed AppContexts have no native sender. |
| UI-thread continuation | [ui_loop.rs](../../src/core/app/ui_loop.rs), lines 111-179, 517-527 and 646-658 | Settlement runs before the throttle check; throttled iterations sleep for 4 ms. This existing route is not a proposed polling side service. Neither periodic iteration nor the absence of a native waker proves integration of a new intake. |
| Navigation activation | [app_root.rs](../../src/core/app/app_root.rs), push_screen, lines 109-147; [screen.rs](../../src/core/app/screen.rs), lines 133-137 | on_leave can run while the old Screen object is retained in the stack. It is not a universal object destructor. |
| Current complete counter | [hello_world.rs](../../examples/hello_world.rs), lines 19-53 | Preserves accepted callback multiplicity through checked pending arithmetic and retained projection, but requires application-authored handoff storage. Its mutable-state expect calls are a separate unresolved error-handling defect, not an accepted pattern for the proposed API. |

The semantic checkpoint predicate also includes publication/revision work.
It is not proof that ordinary callbacks invariably receive exactly one flush
or that unrelated dirty facts can provide a contractual local-command barrier.

Neither a stub compilation nor an implementation inside a privileged test
establishes the promised ordinary application route. No new test, native
execution, scheduling failure or performance measurement is asserted here.

## 4. Design dispositions

### DEC-425F-SCREEN - Preserve the ordinary application boundary

Use the existing Screen directly. The identified gap does not justify a
RetainedScreen trait or generic Host wrapper. Such a wrapper would have to
mirror or restrict existing lifecycle, window-close, modal, input and
semantic-action hooks.

The retained handle, domain model and ordinary Screen hooks remain available.
This proposal does not change take_rebuild_flag's default or reinterpret
Screen::update as command execution authority.

### DEC-425F-INTAKE - Add only the missing local emission capability

Use the standalone LocalCommands<C> receiver and LocalCommandEmitter<C>
emission capability selected in section 9.1. Preserve FormBinder's independent
latest-value owner. Reuse the existing Screen settlement, concrete mount,
qualified input, retained mutation and execution owners; a separate command
storage type is not a separate application runtime.

Storage construction is context-free. Explicit framework binding connects it
to an actual receiving owner before an emission capability is supplied.
Construction alone grants neither execution nor UI authority. Section 9 defines
binding and direct pending-work visibility without application-written tracking.

An implementation may compact repeated commands only when the operation
permits a lossless count and preserves their relevant order. A FIFO collection
is a possible implementation, not a requirement to duplicate an existing owner.

### DEC-425F-PROJECTION - Publish causal effects during existing settlement

The containing Screen/component reducer owns command application and the
projection needed before later dependent input. Use the existing
flush_pending_actions boundary, its live tree and qualified editor operations
after emitting and model borrows end, as in HAL-409 section 10.2. Tree access
does not bypass editor/IME, interaction, phase or checked-mutation admission.

Screen::update retains HAL-410's once-per-ordinary-traversal role. It may project
other retained output, but it is not called again inside input draining and
cannot be the sole publisher of an effect needed before the next input.
Sections 9.3-9.4 define the projection operations and checkpoint
completion/refusal contract. Screen::update is not a substitute checkpoint.

## 5. Definitions

- **Intake scope:** one explicitly identified receiving component/session
  within an existing application owner. It is distinct from domain-object,
  Screen-object, concrete widget-mount and window lifetimes.
- **Owner binding:** the explicit connection between an intake scope and its
  actual settlement/eligibility owner. Issuing an opaque identity does not
  transfer application domain-subject or retargeting decisions.
- **Accepted command:** an owned command admitted to that scope's pending work.
  Admission is not execution, domain success or presentation.
- **Causal checkpoint:** an existing lawful settlement opportunity at which a
  preceding command's required model and editor effects become current before
  later dependent input is interpreted.
- **Refused emission:** a command not admitted. It remains distinct from an
  accepted command later cancelled by its legitimate owner.
- **Continuation:** pending eligible work made visible to the existing execution
  and scheduling owners; it is not animation or a request for one GPU frame per
  command.

These definitions introduce no second lifecycle or scheduling authority.

## 6. Invariants

### INV-425F-OWNER - Application state and emission remain separate

Callbacks retain only an emission capability and immutable mapping data as
per HAL-409 section 4. They MUST NOT capture mutable application model access,
a tree, another widget or a live context. The existing Screen/component
settlement owner consumes owned input after the emitting borrow ends, applies
application rules and projects through the existing checked effects.

No new local command path grants managed action, editor, navigation, focus,
capture, layout, renderer or cross-window authority.

### INV-425F-ORDER - Preserve accepted command meaning and multiplicity

Within one declared intake stream, accepted independent commands MUST retain
their multiplicity and order. Identical Increment, Apply or Delete emissions
MUST NOT become one primitive dirty bit. Independent scopes MUST remain
independent; no framework-global ordering or application message enum follows.

The contract MUST distinguish admitted, refused, executed and cancelled work.
It MUST NOT promise durable or exactly-once domain effects from enqueue success.
HAL-409 section 6 remains canonical for reliable operation ownership.

### INV-425F-CAUSAL - Preserve editor state at command boundaries

For the supported ordinary editor/command workflow, preceding accepted editor
output MUST settle before a dependent command. Any accepted command effect
required to interpret later editor input MUST become current through that
editor's lawful owner before that later input is interpreted.

A fixed order of two drained collections is insufficient to provide this.
For type ab, Clear, then type x, the required result is x when Clear succeeded
and the same editor remains eligible. If the editor first forms abx, replaying
Set(ab), Clear, Set(abx) in a single FIFO still produces abx. An ordered stream
of absolute snapshots alone does not repair that stale editor basis.

Use existing qualified routing and settlement boundaries. Do not execute
application reducers inside a widget callback, recursively route input, mutate
during Layout/Paint or introduce a new frame phase. If a necessary checkpoint
cannot complete within its admitted work budget, preserve the unconsumed
qualified tail under its existing owner. Cancellation, retirement and teardown
retain their existing admission.

Publish causally required editor effects during settlement under
DEC-425F-PROJECTION. A refused required projection is not a completed checkpoint
and must not let later dependent input use the superseded editor basis.
Section 9.4 defines completion/refusal and the input-tail policy; domain
success alone does not establish successful editor projection.

This guarantee concerns the declared synchronous ordinary input workflow.
It does not impose total ordering on arbitrary asynchronous producers or
replace composite editor/IME settlement contracts.

### INV-425F-LIFETIME - Qualify the actual receiver

The creation, use and retirement contract MUST identify the exact intake
scope and its legitimate owner. A stale emission MUST NOT enter a successor
because a key, NodeId, type, screen position or domain subject is reused.

Weak ownership can prevent retention after receiver destruction. It does not
by itself retire a still-owned receiver on remount or retargeting. on_leave
can indicate loss of an active role; it MUST NOT be treated as a universal
Screen, document or job destructor. The contract must define whether local
intake retires there and how a newly eligible attachment receives a fresh scope.

Previously admitted work MUST be settled or explicitly cancelled under its
original scope before replacement where required by HAL-409. No hidden replay,
retargeting or successor reconstruction is permitted.

Application subject retargeting remains an explicit application-owner operation,
including when the Screen object, outer mount and window remain unchanged.
Framework-issued identity does not detect or decide TaskId(A) to
TaskId(B). The binding contract must expose the legitimate owner's retirement
and fresh-scope operation without requiring Screen remount or on_leave.
Mount retirement is a separate cause; intake retirement does not replace
HAL-409's actual field/widget cleanup. Old emitters cannot be rebound to a
successor receiver.

### INV-425F-BOUNDED - Bound storage and settlement work

Apply INV-409-BOUNDED. The concrete public contract MUST establish item and
payload/resource bounds, bounded work per admitted settlement and the
disposition of remaining work. An item limit alone does not bound arbitrary
owned Strings, Vecs or indirectly retained resources.

No command payload may acquire cross-thread/UI authority from its type.
No model/UI borrow may remain live while waiting for capacity. Queue fullness
uses one ordinary nonblocking refusal path; no panic-on-full runtime option,
silent drop-oldest path or hidden diagnostic mode is introduced.

Section 9.6 selects the limits, payload-cost expression and ordinary defaults.
Arbitrary generic retained payload cost is not mechanically known from size_of
alone.

A fixed-size command with bounded retained resources may have a fixed admitted
cost. A simple counter must not require application-written generic payload
metering when the selected fixed-payload contract can enforce its bounds.
Variable-size or indirectly retained payloads still require a truthful bound.
The fixed Copy constructor and metered owned-payload constructor in section
9.1 share one queue and settlement contract; no mandatory cost trait is added.

### INV-425F-REFUSAL - Make rejection observable through ordinary use

A direct emitter MUST distinguish relevant capacity/resource refusal and
retired scope while preserving the original unadmitted payload where its
contract permits retry or disposal. The convenience callback path MUST have
an explicit bounded outcome policy; it MUST NOT discard a state-relevant
Result or conceal rejection behind optional tracing.

Expected stale emissions may terminate as an intentional no-op under a
documented lifecycle policy. That does not make capacity rejection a no-op.
Section 9 defines structured owner-readable outcomes, their consumption and
explicit counter-exhaustion behavior.

Bounded refusal bookkeeping need not promise an exact unbounded count. If the
selected receipt counts refusals, it must distinguish an exact count from a
documented lower bound or exhausted-precision state. Exhaustion cannot panic,
wrap, silently lose a refusal category or report a saturated value as exact.
Such explicit bounded reporting does not authorize saturating application
results or treating refused commands as accepted.

Recording a refusal does not restore an operation or establish lossless
delivery. Recovery/retry remains explicit and MUST NOT duplicate admitted work.
No second logger or mandatory generic error UI is introduced.

### INV-425F-CONTINUATION - Existing owners continue pending work

Eligible backlog and commands emitted while reducing MUST remain visible to
the actual settlement owner and existing execution routes until consumed or
retired. A bounded drain MUST NOT recursively consume reentrant emissions.
A scheduling wake is a notification, not ownership or execution evidence.

Qualify continuation through the native App route and UI-thread route,
including their actual idle/throttle behavior. Manually driven AppRoot tests
must explicitly drive the owner; absence of a native sender is not itself a
runtime defect. No timer, polling side service, producer-controlled cadence,
new loop, or forced render per message is admitted.

Any continuation signal must be scoped to its actual receiving owner/window.
It cannot keep retired or unrelated scopes active or redirect work after
navigation. An empty intake must quiesce through existing owners.

Pending storage, execution eligibility and a scheduling wake are distinct.
Covered-modal update under HAL-410 is not local-command execution permission.
The actual owner must retain discoverability of suspended work or explicitly
cancel it under the selected lifecycle policy. Ineligible backlog must not
cause a busy continuation loop, block unrelated eligible input or migrate to
the top modal. Eligibility recovery must recheck retained pending work.

For a plain child component or deliberately nested Screen, the containing
owner forwards settlement under HAL-410 sections 4.1-4.2. Section 9.5 defines
how each participating intake becomes visible through that owner without
application-authored pending flags, hidden object traversal or a second host.
Forwarding ordinary component reduction is not framework scheduling ownership.

Continuation must account for native UserEvent/Forced behavior and the existing
UI-thread throttle. Their existence does not justify a new polling side service
or a Forced notification per command. Section 9.3 selects owner-scoped
notification/coalescing and budget resumption; neither enqueueing nor eventual
periodic iteration proves continuing settlement.

### INV-425F-EFFECT - Reuse retained publication and truthful failure

Use HAL-409 section 3.2 and HAL-407/HAL-354 for model-to-widget projection.
Equal output causes no new retained work. Genuine geometry changes invalidate
layout through the existing owner; paint changes retain their actual class.
Ordinary commands do not require whole-Screen reconstruction.

Domain acceptance and successful view projection remain separate facts.
A retired projection does not roll back an already committed domain operation
or certify the view as current. Expected refusal uses the owning typed result.
Mutable-state overflow and ordinary access failure must not be hidden with
expect, unwrap, unreported saturation, fabricated success or unconditional
log-and-continue. Explicit bounded refusal reporting follows INV-425F-REFUSAL;
it is not successful command execution or an exact count after loss of precision.
Existing hard construction/identity invariants retain their lawful disposition.

## 7. Required consumer expression

### INV-425F-APPLICATION - Direct ordinary application use

The normal application path must express domain state, its command mappings,
ordinary composition and the actual reduction/projection. It must not require
application-authored Rc/Cell/RefCell queue plumbing, framework pending-work
tracking, raw native wakes, private topology, a second Screen trait or a
compulsory semantic-action declaration for a genuinely local operation.

A custom component may own the intake alongside other ordinary composition
state. Independent components do not need a common enum or global registration.
Ordinary value-slot workflows remain valid. Latest-value coalescing is suitable
where its declared meaning permits it; it does not confer causal interleaving
with commands or a constant total memory cost for a variable-size value.

The public expression must preserve access to all existing Screen hooks.
New examples must show the complete application setup and failure behavior.
No line-count target, mandatory independent library or packaging topology is
introduced.

## 8. Qualification required before delivery

These are required delivery checks. The source inspection in section 3 and
adoption of section 9 do not satisfy them.

| Identifier | Actual witness and required result |
| --- | --- |
| REQ-425F-COUNTER | An ordinary public-API App/Screen counter processes several genuine routed activations; every accepted activation changes the count once, whether lawful checkpoints settle between inputs or process an admitted batch. Preserve retained Label projection and no application-written shared pending storage. Do not suppress legal checkpoints to manufacture batching. |
| REQ-425F-COMMANDS | Repeated and distinct commands, including Increment and Reset, preserve the declared per-scope order. Two independently mounted instances cannot consume each other's work. Where the selected production intake admits batching, also prove multiple accepted pending commands at its actual receiver/settlement boundary. That owner-level batch witness supplements, and does not replace, the ordinary App/Screen route. |
| REQ-425F-EDITOR | Actual routed editor input and local Submit settle the preceding value; ab, Clear, x in one admitted input batch ends at x in both model and actual editor after successful Clear. Establish required editor projection before x is interpreted, without an extra Screen::update. Verify genuine editor state, projection refusal and budget-preserved dependent input, not only a reducer fed idealized values. |
| REQ-425F-LIFETIME | Remount, subject retargeting and genuine retirement refuse old emissions without successor contamination. Retarget while the Screen object, outer mount and window survive, without relying on mount/on_leave. Cover loss/recovery of active role distinctly from receiver destruction; retain unrelated application state and mounts. |
| REQ-425F-OVERLOAD | Reach the declared item and payload/resource boundaries through ordinary emission. Observe refusal through direct and convenience paths, including refusal-bookkeeping exhaustion without panic, wrap or fabricated exactness. Prove bounded admitted work and responsive cancellation/teardown. Enqueue success is not reported as domain completion. |
| REQ-425F-CONTINUE | Leave genuine backlog and emit during reduction; demonstrate continuing owner settlement on native and UI-thread routes, affected-window isolation, no lost idle/budget continuation and final quiescence. Include a participating plain child and covered-modal pending work under the selected suspension/cancellation policy: no blocked execution or busy wake loop, and correct recovery or retirement. A manually drained queue test is insufficient. |
| REQ-425F-RETAINED | Retain actual editor draft/caret and unrelated peer identities during normal commands where the command does not intentionally replace them. Prove real no-op, paint and layout effects at their changed owners. |
| REQ-425F-PUBLIC | Compile a complete ordinary application through public imports and preserve existing Screen implementations, hooks and current value/semantic-action paths. Document supported source/package revision and actual evidence limits. |

Use the existing owner-correct tests and real App/Screen input fixtures.
Add only distinct changed-boundary coverage. A native demonstration is needed
only for a claim depending on native behavior; no human-input, physical-display,
Windows, throughput or performance result is implied by these requirements.

## 9. Adopted local command contract

The six revision-3 review decisions are resolved here. These are technical
decisions under the ordinary application owners, not new product choices.

| Former review identifier | Adopted disposition |
| --- | --- |
| OPEN-425F-PUBLIC | DEC-425F-PUBLIC, section 9.1: standalone LocalCommands<C>, explicit context binding and ordinary prelude exports. |
| OPEN-425F-SCOPE | DEC-425F-SCOPE, section 9.2: exact entry/window/concrete-mount qualification; explicit subject retirement, never successor rebinding. |
| OPEN-425F-INGRESS | DEC-425F-INGRESS, section 9.3: framework-visible participation at existing input/settlement/continuation owners. |
| OPEN-425F-PROJECTION | DEC-425F-CHECKPOINT, section 9.4: application reduction and checked projection, with explicit blocked checkpoint and input disposition. |
| OPEN-425F-PARTICIPATION | DEC-425F-PARTICIPATION, section 9.5: containing-entry participation, covered-modal suspension and ordinary explicit forwarding. |
| OPEN-425F-LIMITS | DEC-425F-LIMITS, section 9.6: bounded FIFO, fixed or declared retained-resource charge, per-window work budget and truthful bounded receipts. |

### 9.1 DEC-425F-PUBLIC - Ordinary public operations

The supported module is model::local_commands, with the types used by the
normal flow also exported through the ordinary prelude. LocalCommands<C> is a
non-Clone, UI-local receiver. LocalCommandEmitter<C> is cloneable without
requiring C: Clone and holds weak scope ownership. Neither type is Send or
Sync. C: 'static does not confer domain, widget, managed-action or thread
authority. Do not require C: Debug, Default or a framework command trait.

The following tables specify public signatures and result shapes; they are
contract declarations, not a standalone program.

| Receiver operation | Signature and meaning |
| --- | --- |
| Fixed-payload construction | LocalCommands::<C>::new() -> Self and with_limits(limits: LocalCommandLimits) -> Self, available for C: Copy + 'static. Default delegates to new. Construction does not bind or schedule. |
| Owned-payload construction | LocalCommands::<C>::with_payload_cost(limits: LocalCommandLimits, cost: fn(&C) -> Option<usize>) -> Self for C: 'static. The function supplies the conservative additional retained-resource charge defined in section 9.6; no closure-captured application state. |
| Settlement | settle(&mut self, cx: &mut ScreenContext<'_>, reduce: impl FnMut(LocalCommandWork<C>, &mut ScreenContext<'_>) -> LocalCommandProjection) -> Result<LocalCommandSettlement, LocalCommandSettleError>. This is called by the containing ordinary flush_pending_actions implementation. |
| State/reduce/project settlement | settle_with<S>(&mut self, cx: &mut ScreenContext<'_>, state: &mut S, reduce: impl FnMut(&mut S, C), project: impl FnMut(&mut S, &mut ScreenContext<'_>) -> LocalCommandProjection) -> Result<LocalCommandSettlement, LocalCommandSettleError>. This uses the same settlement owner as settle under section 9.1.1. |
| Independent readout | settle_readout_with has the signature and checkpoint rules in section 9.1.3. |
| Outcome observation | take_report(&mut self) -> LocalCommandReport consumes the accumulated bounded receipt without consuming commands, granting execution or changing model/UI state. |
| Explicit retirement | retire(&mut self) -> LocalCommandRetirement marks the current scope retired before releasing queued payloads, cancels remaining accepted work under that scope and returns its report. It is idempotent and does not mutate widgets or navigation. |

Both ScreenFrameContext and ScreenContext expose
bind_local_commands<C: 'static>(&mut self, receiver: &mut LocalCommands<C>)
-> Result<LocalCommandEmitter<C>, LocalCommandBindError>, and
bind_local_commands_to<C: 'static, W: Widget + 'static>(&mut self,
receiver: &mut LocalCommands<C>, anchor: &WidgetHandle<W>)
-> Result<LocalCommandEmitter<C>, LocalCommandBindError>.

The first binds to the actual containing Screen mount; the second binds to a
checked component mount within that same actual entry. These operations are
valid during actual framework-owned construction or settlement. An existing
receiver with a live binding is not silently rebound. A replaced/retired
mount permits a fresh binding after old work is cancelled and recorded.
Explicit retire followed by binding creates a new scope even when the outer
mount and subject presentation survive. The old emitter always names its
original scope.

A component may construct its ordinary container first, capture its checked
handle, bind to it, and mount its controls beneath it. No special component
host, private node path or new Screen trait is required. Binding failure is a
typed result, not a reason to guess a root or manufacture a window handle.

| Emitter operation | Signature and meaning |
| --- | --- |
| Direct admission | try_emit(&self, command: C) -> Result<LocalCommandAdmission, LocalCommandSendError<C>>. Success moves C into this scope only; refusal returns the original C. |
| Callback admission | emit(&self, command: C) -> (). The ordinary outcome is recorded for the receiver; a refused payload is released after internal borrows end. No ignored Result or optional diagnostic mode. |
| Fixed command callback | callback(&self, command: C) -> impl FnMut() + 'static for C: Copy. It delegates to emit. Callback captures remain restricted by INV-425F-OWNER. |

LocalCommandAdmission has Queued and QueuedNotificationUnavailable variants.
The latter is still admission: notification failure cannot be reported as if C
were returned or never queued. Both are distinct from execution and domain
success. A normal UI-thread route without a native sender is not itself a
notification failure.

LocalCommandSendError<C> contains public command: C and reason:
LocalCommandRefusal. Refusal variants are Retired, Suspended,
CheckpointBlocked, ItemLimit, PayloadLimit, QueuedResourceLimit,
PayloadCostUnavailable and PayloadCostOverflow. Retired callback emission is
an intentional no-op when its original receiver is no longer available;
capacity/resource refusal while the receiver exists is always owner-readable.

LocalCommandWork<C> is Command(C) or ProjectOnly. The latter asks the same
application callback to retry its outstanding projection without
reapplying any previously delivered command. LocalCommandProjection is
Complete or Refused. Complete certifies the application's projection
for that checkpoint, not successful domain validation or physical display.

LocalCommandSettlement has public delivered: usize, state:
LocalCommandSettlementState and report: LocalCommandReport. Its state is
Complete, Pending, ProjectionRefused or Retired. delivered counts calls with
Command(C), not domain commits. ProjectOnly does not increment it.
LocalCommandRetirement has public cancelled: usize and report:
LocalCommandReport.

LocalCommandBindError distinguishes NoOwner, WrongPhase, MountUnavailable,
AlreadyBound, WrongOwner and Anchor(WidgetAccessError).
LocalCommandSettleError distinguishes NoSettlementOwner, WrongPhase,
WrongOwner, MountPending and Suspended. A legitimately retired bound receiver
settles to Retired with cancellation reporting; an unbound receiver has no
settlement owner. Checked anchor failures preserve their owning cause.
All recoverable error types implement Debug, Display and std::error::Error.
Diagnostics do not print C, model text or raw pointers. SendError's diagnostic
implementation must not impose C: Debug.

LocalCommandReport is a fixed-size receipt. Its public observations are
accepted(), delivered(), cancelled(), notification_failures(),
settlement_not_forwarded() and refused(reason: LocalCommandRefusal), each
returning LocalCommandCount; is_empty() and has_failures() return bool.
LocalCommandCount is Exact(u64) or AtLeast(u64). Counts are observations, not
acknowledgments of successful domain effects. A take, settlement or retirement
report consumes the included receipt prefix once. New later observations
remain available; observation does not schedule another frame.

is_empty is true only when every counter is Exact(0). has_failures is true
for any nonzero refusal, notification-failure or settlement-not-forwarded
counter. Ordinary accepted/delivered counts and explicit cancellation alone
are not failures. Precision remains explicit in each LocalCommandCount.

### 9.1.1 DEC-425F-SETTLE-WITH - Separate command reduction from projection

LocalCommands<C> additionally exposes:

```rust
pub fn settle_with<S>(
    &mut self,
    cx: &mut ScreenContext<'_>,
    state: &mut S,
    reduce: impl FnMut(&mut S, C),
    project: impl FnMut(&mut S, &mut ScreenContext<'_>) -> LocalCommandProjection,
) -> Result<LocalCommandSettlement, LocalCommandSettleError>
```

This is an ergonomic adapter over the existing settle operation, not a second drain or execution owner. For each delivered Command(C), call reduce(state, command) once, then project(state, cx). For ProjectOnly, call project alone. An empty, ineligible or already-forwarded checkpoint does not gain an extra reducer or projection call. Preserve the underlying receiver/window budgets, frozen prefixes, original owner checks, refusal/input disposition and consumed report unchanged.

The explicit state reference is call-scoped and need not be static or implement any framework trait, Clone, Debug or Default. Application state, command meaning and required projection remain application-owned. Domain refusal is represented by that application's state; Complete certifies required projection only. project may update application-owned projection bookkeeping; it does not gain any widget/editor authority absent from the supplied lawful context.

The full settlement Result and report are returned unchanged. The caller still observes failure, suspension and retirement under its declared policy; the adapter cannot discard receipts, invent success, replay a reduced command, retry autonomously or certify rendering.

### 9.1.2 DEC-425F-CHECKED - Report checked widget projection

LocalCommandProjection additionally exposes this associated function:

```rust
pub fn checked(
    cx: &mut ScreenContext<'_>,
    write: impl FnOnce(&mut WidgetTree) -> Result<bool, WidgetAccessError>,
    on_error: impl FnOnce(WidgetAccessError),
) -> Self
```

This function translates an ordinary HAL-407 checked property write into the
existing projection outcome. It borrows only the supplied context for
the call. Without a tree it returns Refused and invokes neither callback.
With a tree it invokes write once. Both Ok(false) and Ok(true) mean Complete.
The boolean describes change, and equal output is already current. On Err,
end the tree reborrow, pass the original WidgetAccessError to on_error once,
then return Refused. The application owns the error disposition.

For several writes the caller must propagate each required failure and keep
any necessary progress. Earlier successful effects survive a later refusal.
The adapter performs no validation of its own, grants no editor or mutation
authority, retains nothing and does not invalidate, log, schedule, retry or
settle work. Returning the outcome through settle or settle_with applies
the required projection rules in section 9.4. Returning it through
settle_readout_with applies section 9.1.3. Application success, rendering
and presentation remain separate facts.

### 9.1.3 DEC-425F-READOUT - Independent output (2026-12-27)

A receiver whose entire projection only reports state may use this method
on LocalCommands<C>. The application owns that classification. A Label can
carry a required decision just as easily as an independent count.

```rust
pub fn settle_readout_with<S>(
    &mut self,
    cx: &mut ScreenContext<'_>,
    state: &mut S,
    reduce: impl FnMut(&mut S, C),
    project: impl FnMut(&mut S, &mut ScreenContext<'_>) -> LocalCommandProjection,
) -> Result<LocalCommandSettlement, LocalCommandSettleError>
```

**INV-425F-READOUT.** This adapter uses the same settlement owner and
delivery rules as settle_with. Each delivered command runs reduce once
and then project. A readout refusal records outstanding output on this
scope. It cannot cancel an input tail, reject an emission, stop FIFO
delivery or request its own frame. Subsequent projections write the latest
state. Only the outstanding output can be superseded, never a command.

A genuine eligible recovery opportunity offers ProjectOnly once before
further delivery. A failed retry leaves the readout outstanding. An equal
or changed successful projection clears it. Ordinary idle traversal, paint
and animation alone do not retry. Suspension and retirement retain §9.5.
There is no new queue, retained callback or transfer to a successor.

A live scope with outstanding output reports ProjectionRefused, including
when no retry was offered. The delivery count and receipts remain exact
under their existing rules. Any queued work still participates in normal
budget continuation and input preservation. Retirement takes precedence.

Use settle or settle_with for any projection needed to interpret input or
preserve an interaction, including editor replacement, focus, availability,
selection and mixed transactions. Keep the same policy for a receiving
scope. A required failure or missing settlement forwarding retains the full
§9.4 fence. The readout adapter cannot demote an outstanding required
refusal. Verify independent same-batch and fresh input, same-scope FIFO,
recovery without replay, truthful refusal, no idle retry, and the required
editor and forwarding fences.

### 9.2 DEC-425F-SCOPE - Actual owner and fresh receiving scope

Bind from actual App-owned construction/settlement evidence: the exact
ScreenEntry lifetime, composition WindowId and existing concrete mount
witness. Reuse WidgetMountToken's tree lifetime, installation generation and
immediate liveness; do not introduce another widget identity system.
Default binding made while constructing the Screen is pending until the
existing one-root insertion result supplies its actual mount. Accepted work
cannot execute while that mount is pending; failed construction retires and
cancels it. Finalization exposes pending work to the existing owner.

The App supplies explicit call-scoped entry/window evidence while it invokes
construction or settlement, including while the exact entry is temporarily
popped from its stack. This evidence belongs to that AppContext, is restored
on return, and is not a global, thread-local, current-focus guess or
application assertion. Preserve public ScreenFrameContext struct-literal
compatibility and existing ScreenContext construction. A manually constructed
context without an actual owner returns the declared absence/error. Do not
require a NativeWindowViewHandle for UI-thread or headless ownership.

The registry and scheduling metadata hold weak participation; producers
cannot prolong a receiving component or its App. A scope also retains only
weak connection to its App registry and containing entry; loss of that owner
retires emission even if a receiver object or mount metadata is still held.
Actual anchor retirement immediately
refuses old emission, independently of a later sweep. Screen root removal,
window Closing and receiver destruction retire that scope. An old historical
Screen object retained in a stack does not preserve its removed mount.

Domain-subject retargeting is explicit application work under HAL-409 section
10.3: settle or intentionally cancel A's admitted work against A, retire A's
intake, remove/replace the actual affected field widgets under their existing
owners, then bind a fresh intake for B. Outer Screen/form/scroll mounts may
survive. This is not inferred from TaskId equality, on_leave or mount.
A retired emitter cannot become an emitter for B. Retiring the intake is not
a substitute for actual editor/callback cleanup.

### 9.3 DEC-425F-INGRESS - Existing checkpoint and continuation owners

Maintain one private per-App weak participation registry. It carries exact
entry/window/mount eligibility and pending observations, not application
models or reducer closures. AppRoot and the existing per-window input owners
query that state directly. Consumers do not maintain pending flags, register
a second global store or expose arbitrary object fields.

Before interpreting a later qualified envelope, include eligible local
commands or an outstanding required projection in the existing settlement
checkpoint predicate for that envelope's actual containing entry/window.
The causal fence conservatively covers that entry's input; it does not turn
another base/modal entry or another window into a dependent input stream.
In particular, a blocked base projection cannot prevent eligible top-modal
input merely because both share a native window. Invoke the ordinary containing Screen
flush_pending_actions with its live tree and existing composite-editor
resources, then apply its normal deferred navigation/retirement. Do not call
Screen::update in input draining. Both native AppInputDelivery and the
UI-thread route implement the same semantic checkpoint.

Freeze each participating stream's eligible prefix at checkpoint entry.
The kernel releases queue/registry borrows before calling application code,
and delivers at most one owned Command(C) at a time through settle.
Commands emitted during reduction, including into another intake, are not
recursively added to that frozen checkpoint. Remaining work is visible to
the next admitted owner checkpoint. Genuine later input may create another
checkpoint within the same App attempt only within the shared window budget.

Use a private typed App wake event to distinguish a local scope notice from
the existing external/resource wake. Preserve the public opaque
UiWakeHandle::wake API and its existing external semantics. A local notice
carries only a private scope identity, never C or UI access. Coalesce each
pending burst and retain the outstanding-notice state until that notice is
actually consumed, even if a checkpoint emptied the queue meanwhile. While
the existing ordinary owner is already executing and will observe the work,
record pending work for that owner instead of posting another notice for
each callback. Do not emit one native event per command. Stale, empty,
retired or ineligible notices do not create Input/Forced demand or dirty
paint. A notification never certifies settlement.

An eligible backlog reopens the existing ordinary App admission. A real
settlement permits that attempt's one normal retained Update even if the
previous ticker/tree were idle. It does not mark Paint/Layout dirty or force
a GPU output. Evaluate the actual receiving window; primary dirtiness alone
cannot discard a secondary's logical work. Preserve precise HAL-354 effects,
common App phases and independent target output.

After the shared window budget is spent, preserve that window's unconsumed
dependent qualified input with its existing intake owner and resume pending command
work through the existing stable engine pacer. Local continuation is logical
work, not Animation, a new frame reason per message, a new timer or a polling
service. New input does not overtake the preserved tail. Other windows keep
their independent progress. Existing cancellation, focus-loss, retirement and
teardown admission remains available.

The UI-thread loop must use the same explicit pending/eligible/budget facts
in its ordinary continuation and throttle decisions. Its existing 4 ms sleep
is not a command discovery service or sufficient proof of continuation.
A manually driven AppRoot still requires its caller to drive ordinary
attempts; no runtime sender is fabricated for it.

Preserve late local work while a compiled attempt is suspended: record its
pending identity before an early return, resume the original attempt without
reentering its phases, and admit later work through the next normal attempt.
A stale notice cannot cancel, reopen or reattribute another attempt.

A receipt-only refusal notification offers one ordinary eligible owner
checkpoint without becoming a causal barrier or Paint/Layout demand.
Discharge that notification after the checkpoint opportunity; the report
remains readable until consumed. An unread report does not cause a wake loop.

### 9.4 DEC-425F-CHECKPOINT - Required projection and input disposition

The application owns both command meaning and required projection inside
the ordinary settlement callback. First take preceding owned FormBinder
values, end its storage borrow, and apply them to the application model.
Then settle local commands. Reducer code may use checked retained setters
such as set_label_text and the actual TextField setter when eligible.
A registered composite editor uses ScreenContext::with_composite_editors and
its qualified transaction; direct tree access is not a substitute.

Each Command(C) is delivered at most once to its reducer. Its required
projection must report Complete before the checkpoint lets later dependent
input proceed. Application domain refusal may still be a completed checkpoint
when it is handled and the required current view is projected. It must not be
misreported as successful domain execution.

For a required projection, Refused retains the following input fence.
The model may already have changed. Latch ProjectionRefused,
stop that stream and report actual delivered work. Never requeue or repeat
those domain commands to repair the view. Preserve other accepted pending
commands under their original scope, but do not execute them past the blocked
checkpoint. New emission is refused as CheckpointBlocked.

Explicitly cancel the current affected entry/window's dependent qualified input
tail through its existing session/cancellation owner; do not route it on a
superseded editor basis or accumulate an unbounded refusal tail. Future
dependent input cannot cross that checkpoint while it remains blocked.
Cancellation, focus-loss, teardown and unrelated windows are not blocked.

At the next genuinely occurring eligible owner checkpoint, offer ProjectOnly
before any new command or dependent input. A successful required projection
clears the block; a refusal leaves it blocked without a self-wake, animation
request or periodic retry. Actual dependency recovery, owner reconstruction,
new input or explicit scope retirement can supply that next opportunity.
A new input triggers a projection opportunity, not permission to route stale
data when that opportunity fails.

For independent readouts under §9.1.3, the same genuine opportunities
permit projection-only recovery without an input fence. The queue retains
its ordinary budget and ordering constraints in either case.

Budget exhaustion is different from projection refusal: preserve the
unconsumed qualified tail and resume normally, rather than cancelling valid
input. A retired receiving mount cancels only its original pending work and
removes its barrier; no work or failed projection migrates to a successor.

### 9.5 DEC-425F-PARTICIPATION - Eligible containing owners

The active base and top modal retain their existing settlement eligibility.
Covered modal intakes remain discoverable but suspended. Already accepted
work remains bounded in its original scope; new emission is refused as
Suspended. Suspended work neither executes from covered-modal update nor
drives continuation or blocks an eligible peer. Revealing the modal rechecks
its actual mount and pending work at the existing owner.

A plain child or deliberately nested Screen binds its own intake under the
containing exact entry, preferably to its actual checked component anchor
when that subtree has an independent removal lifetime. Its containing owner
explicitly forwards ordinary settlement and the other supported hooks once,
as required by HAL-410. The App registry supplies pending visibility, not
automatic arbitrary-object traversal or an independent child Screen entry.

At a checkpoint with an eligible admitted prefix, a participating receiver
must actually receive its ordinary settle call. If its containing hook fails
to forward settlement while a usable budget remains, record a
settlement_not_forwarded integration failure and existing ordinary diagnostic.
Do not spin the pacer, silently declare the queue drained, consume domain
commands automatically or route dependent input through that incomplete
checkpoint. Treat this as a blocked checkpoint with the section 9.4
cancellation/recovery policy. This is an integration error, not a requirement
for application-written framework pending tracking.

Inactivity caused by actual Screen root removal retires the scope even if
the Screen object remains stored. Covered-modal suspension is distinct from
root retirement and from explicit application subject retargeting.

### 9.6 DEC-425F-LIMITS - Storage, cost, work and refusal receipts

LocalCommandLimits is immutable after construction. Default is 256 queued
items, 65,536 charged bytes per command, 262,144 aggregate queued charged
bytes and 64 items per settlement. Its checked constructor is
new(queue_items: usize, payload_bytes: usize, queued_bytes: usize,
settlement_items: usize) -> Result<Self, LocalCommandLimitsError>.
All four values are nonzero, payload_bytes must not exceed queued_bytes,
and settlement_items must be at most 64. LocalCommandLimitsError distinguishes
ZeroQueueItems, ZeroPayloadBytes, ZeroQueuedBytes,
InvalidSettlementItems { requested: usize } for zero or greater than 64,
and PayloadExceedsQueue { payload_bytes: usize, queued_bytes: usize }.
Corresponding read-only accessors
have those same four field names and return usize. Invalid limits identify
the offending field/relationship and values through the owning typed error;
there is no panic constructor or hidden unbounded default.

Every ordinary App attempt has one 64-command budget per receiving window,
shared across all its participating intakes and causal checkpoints. The
configured per-settlement cap may lower it, never reset or exceed it.
Starting a new native callback, changing queues or forwarding through another
component does not reset that attempt's window budget.

Allocate a frozen checkpoint's permits in one-command round-robin order over
its eligible pending scopes, retaining a per-window rotating cursor across
attempts and respecting each scope's configured cap. A lone scope may use the
remaining budget; a continuously replenished scope cannot monopolize it while
eligible peers remain. This is bounded work allocation inside the existing
owner, not another cadence or an inter-stream domain-order promise. Count
actual deliveries against the attempt budget and reclaim unused permits when
a scope retires or becomes blocked.

Fixed Copy commands are charged size_of::<C>(). The metered constructor adds
cost(&C)'s conservative retained dynamic resource charge with checked
arithmetic. None refuses as PayloadCostUnavailable; overflow refuses as
PayloadCostOverflow. Then enforce per-payload, item and aggregate queue
bounds before admission. Rejected C remains the original direct-call payload.

The cost is an upper bound valid throughout the pending lifetime, including
retained allocations/capacity or shared ownership attributable to that
payload. A mutable alias cannot grow beyond the declared bound while queued.
This is an explicit payload contract, not universal memory introspection or
a claim that process RSS equals the charge. Inline queue/identity bookkeeping
has separately bounded storage proportional to its configured item capacity.
The fixed path requires no application metering for a normal Copy command.

A drain holds at most one delivered payload outside the queue while calling
application code. Release its queue charge before that call and keep the
in-flight charge bounded by the admitted per-command maximum. Thus reentrant
queueing is bounded by the queue budget plus that one in-flight payload;
do not materialize an additional full batch. No internal queue/model/tree
borrow is held while invoking application code or dropping a payload.
Retirement marks the old scope before draining/dropping its queue.

Receipts allocate a fixed set of counters, not a log of rejected commands.
Use checked increment. If an Exact counter cannot advance, change it to
AtLeast(u64::MAX), retaining the refusal category and explicit precision loss.
Never panic, wrap or report a saturated value as exact. Domain arithmetic
does not inherit this reporting policy. Reading a receipt or reaching its
precision limit cannot cause retry, success or another frame by itself.

No reliable-delivery, domain transaction or infinite capacity promise follows.
A new pending accepted prefix continues through the existing owner until
settled, suspended, blocked or retired under the selected policy.

## 10. Compatibility and exclusions

Preserve current callbacks, FormBinder value/bool bindings, managed actions,
Screen hooks and the rebuild policy defined by HAL-410 §3.1. This contract authorizes no blanket
migration, panic purge, dependency-policy change, feature gating or new
platform/window capability. Existing APIs are not deprecated by observation
of their ergonomic cost.

HAL-424's held candidate is not the inspected supported baseline and must
remain untouched. The independent-library exercise, cell/row extension work,
visual corrections and doctrine restructuring are outside this unit.

## 11. Constitutional consistency

| Principle | Required disposition |
| --- | --- |
| Retained ownership and IDs | Existing WidgetTree and concrete identity owners remain canonical. No persistent cross-widget references or second tree. |
| Phase separation | Owned input is emitted during routing and applied only after the emitting borrow ends at an existing lawful settlement boundary. No new phase or mutation during Layout/Paint. |
| Pure data and explicit operations | Application meaning and model stay application-owned; callbacks carry bounded owned commands rather than mutable model access. |
| Deferred navigation and lifetime | Existing navigation, active-role, mount and window owners determine eligibility. Local intake does not mutate their state directly. |
| Snapshot rendering and sovereignty | Existing layout, scene, renderer and scheduling owners publish actual effects. A producer neither owns rendering cadence nor supplies semantic authority. |

No constitutional amendment is proposed. An implementation requiring a change
to a permanent invariant cannot be justified by this contract.
