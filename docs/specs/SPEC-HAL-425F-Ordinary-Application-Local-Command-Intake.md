# SPEC-HAL-425F: Ordinary Application Local Command Intake

- **Author:** JC
- **Date:** 2026-12-20
- **Revision:** 3
- **Revised:** 2026-12-21
- **Status:** DRAFT / INACTIVE - source-grounded architectural proposal. No public API, runtime behavior or implementation authority is adopted.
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

This draft records the verified gap, reuse decisions, candidate constraints and
acceptance scenarios. Section 9 identifies the technical decisions still needed
before adoption. Proposed requirements below are inactive with this document;
they must not be used to authorize implementation or claim delivered support.

## 2. Scope and canonical authority

HAL-425 owns infrastructure reuse and direct application development.
HAL-406 owns public API design and qualification. HAL-409 owns application
state, commands versus values, callback captures, ordering and load.
HAL-410 owns ordinary Screen construction, retained traversal and lifecycle.

This proposal concerns the missing public expression of local command intake
at those existing boundaries. It does not redefine their contracts. It adds
no universal application message enum, domain store, reactive graph, semantic
action provider, component runtime, cross-thread transport or frame loop.

Managed operation enrollment, availability, subject/request qualification and
execution remain with HAL-020/A-D, including the adopted HAL-425C participant.
A local callback or proposed command emitter cannot bypass that authority.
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

The candidate capability is an instance-local, typed, ordered command
receiver with a cloneable emission capability and explicit outcomes.
A command slot and emitter are conceptual roles here, not adopted Rust names.

First evaluate reuse of the existing value/emission ownership and the actual
settlement machinery. A FormBinder extension and a separate local public
type remain alternatives to resolve under section 9. Neither location alone
establishes mount qualification, pending-work visibility or causal ordering.

Context-free storage construction remains possible. Construction and connection
to an actual settlement owner are distinct decisions. A constructor alone does
not establish integrated App/Screen guarantees; section 9 must define binding
and pending-work visibility without application-written tracking.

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
Section 9 must identify the exact projection operations and checkpoint
completion/refusal contract; this disposition does not supply those APIs.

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

## 6. Candidate invariants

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
Section 9 must define the completion/refusal and input-tail policy; domain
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
Framework-issued identity, if selected, does not detect or decide TaskId(A) to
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

The actual limits, payload-cost expression and ordinary defaults remain
unselected in this draft and MUST be resolved before adoption. Do not assert
that arbitrary generic payload cost is mechanically known from size_of alone.

A fixed-size command with bounded retained resources may have a fixed admitted
cost. A simple counter must not require application-written generic payload
metering when the selected fixed-payload contract can enforce its bounds.
Variable-size or indirectly retained payloads still require a truthful bound.
Neither a mandatory cost trait nor a particular generic signature is selected.

### INV-425F-REFUSAL - Make rejection observable through ordinary use

A direct emitter MUST distinguish relevant capacity/resource refusal and
retired scope while preserving the original unadmitted payload where its
contract permits retry or disposal. The convenience callback path MUST have
an explicit bounded outcome policy; it MUST NOT discard a state-relevant
Result or conceal rejection behind optional tracing.

Expected stale emissions may terminate as an intentional no-op under a
documented lifecycle policy. That does not make capacity rejection a no-op.
A structured owner-readable outcome is a candidate expression; its exact
shape, consumption and counter-exhaustion behavior require section 9.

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
owner forwards settlement under HAL-410 sections 4.1-4.2. Section 9 must define
how each participating intake becomes visible through that owner without
application-authored pending flags, hidden object traversal or a second host.
Forwarding ordinary component reduction is not framework scheduling ownership.

Continuation must account for native UserEvent/Forced behavior and the existing
UI-thread throttle. Their existence does not justify a new polling side service
or a Forced notification per command. Section 9 must select owner-scoped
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

These are future acceptance requirements. The source inspection in section 3
does not satisfy them.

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

## 9. Architecture completion before adoption

The following are Primary-owned technical decisions. They are not executor
implementation choices or requests for a new product decision from JC.

| Identifier | Decision still required |
| --- | --- |
| OPEN-425F-PUBLIC | Select the ordinary public creation/binding/emission/drain expression and supported module. Decide whether construction is context-free or owner-bound; integrated guarantees require actual owner binding either way. Determine whether FormBinder extension reuses its real owner without conflating command and latest-value semantics. Publish complete signatures, result meanings and normal use. |
| OPEN-425F-SCOPE | Establish receiver identity and its actual settlement/eligibility binding. Separate framework mount retirement from application-owned subject retargeting without mount/on_leave. Decide identity issuance and the legitimate owner's settle/cancel, retire and fresh-scope operations, using existing owner evidence. No automatic domain inference, successor rebinding, type-name-only qualification or consumer assertion as proof. |
| OPEN-425F-INGRESS | Establish pending-work and causal-checkpoint integration in AppInputDelivery, AppRoot and the UI-thread route, including affected-window admission, budgets and ownership of unconsumed input. Account for native UserEvent/Forced behavior, wake coalescing, idle and budget resumption, and the existing UI-thread throttle. Review necessary scoped owner amendments. One extra hook or a wake per emission is not an established solution. |
| OPEN-425F-PROJECTION | Complete DEC-425F-PROJECTION with actual retained/editor operations used from settlement, checked/composite-editor admission, and the completion/refusal result governing later dependent input. Define budget-preserved tail resumption and retirement without a second Screen::update or silent stale-editor routing. |
| OPEN-425F-PARTICIPATION | Define discovery, eligibility, settlement and suspension/cancellation for intake owned by active base, top/covered modals, plain children and deliberately nested Screens. Name containing-owner binding/forwarding responsibilities and how pending visibility reaches ingress/continuation without application-written tracking. Preserve HAL-410 modality and exactly-once hook forwarding; no implicit arbitrary-object scan or command authority from update. |
| OPEN-425F-LIMITS | Decide default/configured item/resource limits, fixed/variable payload-cost expression, bounded drain and refusal receipt, including bookkeeping exhaustion and reentrant emission. Do not claim exact unbounded refusal counts. Preserve the simple fixed-payload counter path with enforced defaults and explicit refusal; do not predetermine a generic cost signature. |

Resolve these against the existing source and governing contracts before
adopting the proposal or commissioning implementation. Any required HAL-207,
HAL-409 or HAL-410 change belongs in an exact scoped companion amendment.
Do not update binding owners merely to make this inactive draft appear adopted.

Recording this proposal does not establish the capability. It remains
incomplete until section 9 is resolved, its technical contract is adopted
and section 8 is actually qualified.

## 10. Compatibility and exclusions

Preserve current callbacks, FormBinder value/bool bindings, managed actions,
Screen hooks and the legacy rebuild default. This draft authorizes no blanket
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
to a permanent invariant cannot be justified by this draft.
