# SPEC-HAL-409: Application State and Communication

- **Author:** JC
- **Date:** 2026-12-03
- **Status:** Binding - state ownership, communication and result-admission contract. Runtime conformance is not claimed.
- **Layer:** Application data and component communication at existing Halcyon boundaries.
- **Depends on:** HAL-002, HAL-020A/B/D, HAL-101's adopted editor contract, HAL-161, HAL-162, HAL-207, HAL-354, HAL-406, HAL-407 and HAL-408.
- **Extends:** HAL-207 for composition-instance binding lifetime; existing action, signal and update owners retain their authority.
- **Related work:** [Developer workflows (#9)](https://github.com/halcyon-framework/halcyon/issues/9) and [public API design (#10)](https://github.com/halcyon-framework/halcyon/issues/10).

## 1. Consumer problem

A small application has a count and a label. A research workbench may have a
shared document, several independent drafts, many projections, streaming input,
asynchronous analysis and several windows. The developer needs to know where a
change belongs, when it may be applied, which views it affects and what happens
when its original recipient no longer exists.

The same library must support both without requiring a global AppState, a
single reducer, a universal application message enum, a particular async
runtime or mandatory reactive storage.

This SPEC supplies ownership and admission rules. Domain storage, validation,
conflict resolution, durability and job policy remain application decisions.
It adds no general message bus, transaction manager, dependency graph or
background executor.

### 1.1 Inspected baseline and reuse

Source observations refer to revision
a557bd52bfb039ac04e51da06ff2316437654488.

| Source/contract | Existing responsibility |
| --- | --- |
| [form_binder.rs](../../src/model/form_binder.rs), FormBinder and ChangeWriter | Application-owned primitive change store; scoped snapshot consumption in bind, with a cloned write-side emission handle. |
| [app_root.rs](../../src/core/app/app_root.rs), flush_screen_action_reducers | Ordinary post-route Screen settlement and existing semantic-action settlement. |
| [app.rs](../../src/core/app.rs), Screen::update | Retained nonstructural application projection into the existing tree. |
| [signal_bus.rs](../../src/core/signal_bus.rs), SignalBus | Explicit Window/Domain/broadcast addressing, owned inspectable payloads and bounded FIFO with drop-oldest overflow. |
| [data-and-update-patterns.md](../guide/data-and-update-patterns.md) | Distinguishes local SignalStore, cross-window SignalBus, form binding and owned external data ingress. |
| [HAL-020A](SPEC-HAL-020A-Action-System-Core-Model-and-Invariants.md) and [HAL-020D](SPEC-HAL-020D-Action-Execution-and-Scope-Lifecycle.md) | Adopted qualified operation/provider/subject and at-most-once owner execution contracts. Their adoption is not runtime qualification. |
| [HAL-207](SPEC-HAL-207-Application-Layer-Value-Binding-and-UI-Boundary-Law.md) | Widgets emit values; application code consumes them without model locks or borrowed UI references. |
| HAL-354 and HAL-407 | Real semantic effects invalidate existing retained state; handles qualify concrete mounts, not domain requests. |

The historical HAL-007 state-model and HAL-031 reactive design retain their
declared Draft status. Existing implemented helpers are not upgraded into a
mandatory architecture by this document.

## 2. State owners and identities

**INV-409-OWNER.** Every mutable fact has one declared authority. Multiple views
may share that authority's data; they must not independently claim to commit
the same fact.

| Fact | Legitimate owner |
| --- | --- |
| Committed document/domain value and revision | Application domain/service owner. |
| An editing draft and its base revision | Explicit application editing/session owner. |
| View-local expansion, filters or a temporary selection projection | The declared view/component owner, subject to existing control semantics. |
| Widget's actual selection/caret/interaction state | Its existing widget and interaction owners, not a copied application reconstruction. |
| Mounted widget identity and concrete lifetime | WidgetTree under HAL-087/HAL-148/HAL-407. |
| Focus, capture, modality, navigation and surface relations | Their existing engine/domain owners. |
| Request identity, relevance and cancellation policy | The application operation/job owner. |
| Action admission, target and execution | HAL-020's existing qualified owners. |
| Cross-window delivery eligibility | HAL-161/HAL-162 and the actual window/domain lifetime owners. |

A document ID, row position, component instance, editing session, mount handle,
request generation, WindowId and InteractionDomainId are not interchangeable.
Use only the qualifications required by the actual operation; a simple label
does not need a record containing every possible identity.

Shared data does not imply shared editing state. Two editors for one document
may have distinct drafts and conflict policies. Conversely, an explicitly
shared draft is lawful when both views name the same draft authority.

Derived snapshots and projection caches may be copied or shared immutably.
They record which source revision they represent and do not become new writers.
A view may lag a source while processing bounded work, but must not claim to
display a newer revision than it actually applied.

## 3. Ordinary local flow

The application consumes admitted owned input, validates it, changes its
actual model, computes the affected public component inputs and projects those
values through the lawful owner boundary. This is a causal relationship, not
a requirement for one reducer function or one pass over every component.

No application lock, RefCell borrow into mutable model storage or UI reference
may cross a widget, layout, paint or framework re-entry boundary. Extract owned
values or an immutable snapshot, release the storage guard, then enter the UI.
A synchronized ingress uses a bounded nonblocking handoff to the UI owner;
it must not wait for a worker or blocked lock while holding a UI borrow.

A component output is owned data or an existing qualified intent. The
recipient invokes another component only after the emitting borrow ends.
Ordinary direct calls between application composition objects are legal when
their owners and borrows permit them. Routing every local call through a
global bus is not required.

### 3.1 Primitive values and FormBinder

HAL-207 remains the primitive value-binding owner. Widget changes enter its
ChangeWriter; application code consumes the snapshot through the existing
bind/take/sync contract at the ordinary Screen settlement boundary.

Final-value coalescing for a primitive slot is exactly HAL-207's existing
behavior. It is not a rule that several independent Delete, Apply or Increment
actions collapse into one action. A command sink must preserve the operation's
actual delivery identity or lossless count where that operation permits it.

BindingKey is scoped by its actual store and type namespace. A string such as
"title" is not a globally unique component address. Reusable components may
own separate FormBinders as application composition state, consumed from their
host Screen's lawful settlement. This qualifies the illustrative direct
Screen-field ownership in HAL-207; the binding does not move inside a Widget.

**INV-409-BINDING-LIFETIME.** A retired writer or pending primitive change must
never write into a successor component/session merely because a key is reused.

A fresh FormBinder for a fresh component lifetime is a sufficient ordinary
pattern: old ChangeWriters still address the old store, not the successor.
A shared binder requires an equally explicit qualified key/retirement policy
supported by its real API; merely prefixing keys with a reusable row index
is insufficient. This SPEC does not claim that the baseline binder offers
an automatic unregister or generation facility.

The application must also distinguish a new editing session within a surviving
component. Pending changes captured for draft A cannot be consumed into draft B
after retargeting. Settle or retire the old emission scope before publishing
the new target under the operation's explicit editing policy.

A FormBinder stays within one surface context. It cannot bind navigation,
focus, overlays, compositor identities or another surface's widgets. Shared
domain data crosses those boundaries through application owners and explicit
transport, not through a shared binder.

### 3.2 Projection and invalidation

Publish only actual changes. Use HAL-407 for ordinary typed widget access and
HAL-101's qualified context for composite-editor transactions. Correct typed
access does not grant internal-editor mutation or automatically infer the
effect of arbitrary setter code.

Property projection classifies its real effect under HAL-354/PM-018: none,
paint-only or geometry/structure as appropriate. No forced frame per message,
whole-Screen rebuild for an ordinary value change or layout dirtying merely
to make an update appear.

Several views of one committed snapshot may be updated sequentially under the
same admitted application boundary. Preserve per-view progress and failure.
A successful domain commit is not rolled back because one view is retired;
a failed view projection is not falsely marked current.

If a domain operation needs atomic validation/commit, its domain owner defines
that transaction. HAL-407's closure and FormBinder's transfer semantics do not
provide rollback of arbitrary application effects or multi-widget mutation.

## 4. Actions, callbacks and component ports

Use HAL-020 for an exposed semantic command with shared availability, target
resolution and several presentation surfaces. A Button, menu, palette and
shortcut presenting the same operation must not implement four separate
business handlers or four independent enabled authorities.

The qualified provider, immutable subject/request, current eligibility and
single-use continuation remain with the existing Action System. A typed
component port does not bypass those requirements when it represents an
enrolled command.

Unbound callbacks retain their existing use. They emit a local intent or
owned value and return. A callback may hold an emission sink; it must not
retain application model access, the tree, another widget or a live context.
The revised complete counter in HAL-407 distinguishes pending activations from
the Screen-owned count for precisely this reason.

Application-specific ports need no global registration when communication
is local and explicit. A child may emit SelectionChanged with an owned domain
key; its parent may update a sibling's public input after settlement.
The payload does not contain a borrowed widget or a mutable pointer to the
destination.

Receiving an event is not evidence that the requested effect succeeded.
Report the actual owner's result. Preserve HAL-020's Handled, Rejected,
Cancelled and Deferred meanings for actions; ordinary application operations
may define their own result types without fabricating a framework outcome.

## 5. Asynchronous operations

**INV-409-CURRENT.** A delayed result must pass both semantic relevance checks
and destination lifetime/admission checks at the moment it is applied.

Before starting work, the application operation owner defines:

- Its subject and relevant input revision or immutable input snapshot.
- Its lifetime owner: view, editing session, document or application.
- Its correlation identity and replacement/cancellation policy.
- Its queue capacity, ordering/coalescing policy and overflow behavior.
- Its success, failure and cancellation outcomes.
- The lawful recipient and settlement boundary.

A worker receives owned data, immutable snapshots and explicit non-UI service
handles. It never mutates WidgetTree, navigation or UI-owned application state.
It publishes owned results to synchronized ingress consumed by the lawful UI
or domain owner. No particular runtime, thread pool or channel library is
required.

A mount handle transported with a result identifies its original UI mount.
It does not prove that the document revision, selected dataset, editing
session, request or destination window remains current.

### 5.1 Admission at use

Admission checks the qualifications required by that operation:

1. The declared lifetime owner is still live and accepts this kind of result.
2. The result belongs to that owner's request/subject and relevant revision.
3. Its request has not been consumed, cancelled or superseded.
4. Any addressed window/domain remains delivery-eligible under HAL-162.
5. Any UI projection target still names the intended current mount and legal
   operation context.

An irrelevant completion is an explicit stale/cancelled outcome, not a
successful UI update. Wrong owner, wrong tree and malformed data remain
diagnosable integration/input failures; do not silently relabel every error
as harmless staleness.

There is no universal latest-wins policy. Search-preview replacement may
accept only the newest request; independent export jobs must retain all their
independent results. A document analysis may remain useful after its initiating
view disappears, while an editor suggestion may end with its session.

Cancellation is not proof that a worker stopped or that no message is queued.
Retirement/relevance checks still run when late results arrive. No request
generation wraps or is reused while an older result can still be presented.

### 5.2 Complete application-side admission example

This self-contained Rust module illustrates one explicitly selected policy:
a view-owned analysis accepts only its current request for the current
document revision. It uses no Halcyon-internal type and is not a mandatory
framework request API. It specifies admission logic; it is not a claim that
a worker, channel or UI integration was executed.

```rust
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DocumentId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Revision(pub u64);

#[derive(Clone, Debug)]
pub struct Ticket {
    owner: Arc<()>,
    serial: u64,
    document: DocumentId,
    revision: Revision,
}

#[derive(Debug)]
pub struct Completion {
    pub ticket: Ticket,
    pub result: Result<String, String>,
}

#[derive(Debug)]
pub enum Admission {
    Accepted(Result<String, String>),
    WrongOwner,
    Retired,
    Stale,
}

pub struct AnalysisSlot {
    owner: Arc<()>,
    live: bool,
    serial: u64,
    selected: Option<(DocumentId, Revision)>,
    pending: Option<Ticket>,
}

impl AnalysisSlot {
    pub fn new() -> Self {
        Self {
            owner: Arc::new(()),
            live: true,
            serial: 0,
            selected: None,
            pending: None,
        }
    }

    pub fn select(&mut self, document: DocumentId, revision: Revision) {
        if self.live {
            self.selected = Some((document, revision));
            self.pending = None;
        }
    }

    pub fn request(&mut self) -> Option<Ticket> {
        if !self.live {
            return None;
        }
        let (document, revision) = self.selected?;
        self.serial = self.serial.checked_add(1)
            .expect("analysis request identity exhausted");
        let ticket = Ticket {
            owner: Arc::clone(&self.owner),
            serial: self.serial,
            document,
            revision,
        };
        self.pending = Some(ticket.clone());
        Some(ticket)
    }

    pub fn cancel(&mut self) {
        self.pending = None;
    }

    pub fn retire(&mut self) {
        self.live = false;
        self.pending = None;
        self.selected = None;
    }

    pub fn accept(&mut self, completion: Completion) -> Admission {
        if !Arc::ptr_eq(&self.owner, &completion.ticket.owner) {
            return Admission::WrongOwner;
        }
        if !self.live {
            return Admission::Retired;
        }
        let Some(pending) = self.pending.as_ref() else {
            return Admission::Stale;
        };
        let matches = pending.serial == completion.ticket.serial
            && pending.document == completion.ticket.document
            && pending.revision == completion.ticket.revision
            && self.selected == Some((
                completion.ticket.document,
                completion.ticket.revision,
            ));
        if !matches {
            return Admission::Stale;
        }
        self.pending = None;
        Admission::Accepted(completion.result)
    }
}

impl Default for AnalysisSlot {
    fn default() -> Self {
        Self::new()
    }
}
```

The Arc contains identity metadata only, not a UI object or model. Pointer
identity is compared explicitly; comparing the contained unit value would
incorrectly make all owners equal. A retained Ticket keeps that identity
record distinct from a new slot but does not keep a view mounted.

A select call deliberately ends the previous pending request even if it
selects the same document again. A new request supersedes the previous one.
An accepted success or failure consumes that request once. A duplicate
completion is Stale. A fresh slot for a remounted view has a different owner;
it never accepts the old view's Ticket.

The actual application takes Accepted data, applies its domain policy and
projects through the current component at its legal update boundary. A
document-owned job uses its document operation owner instead of making
AnalysisSlot's view lifetime global. Window eligibility and HAL-407 mount
validation still belong to their actual integration boundaries.

## 6. Bounded ingress, ordering and load

**INV-409-BOUNDED.** High input rate must not force unbounded UI queue growth,
unbounded work per admitted update or producer-owned rendering cadence.

Bound both message count and payload/resource cost where variable-size data
makes a count alone insufficient. Define the maximum admitted work and how
remaining pending work remains visible to the existing scheduling owner.
An empty queue is not an animation. Do not invent a timer or repeatedly
request frames to compensate for an undocumented ingress contract.

Coalesce only when the operation permits it. Latest sensor snapshot and
progress percentage may replace older observations of the same subject.
Independent edits, command activations and audit-relevant results cannot be
silently discarded as though they were repaint requests.

Never retain a model/UI lock while awaiting capacity or worker completion.
A full queue must return or enact its declared overflow/backpressure policy.
The UI must remain able to process cancellation, teardown and ordinary input.
An application that needs reliable execution records retains them in its
actual operation owner and acknowledges consumption; enqueue success alone
does not certify execution.

### 6.1 SignalBus is a separate transport

HAL-161's SignalBus already has explicit window/domain/broadcast addressing,
owned payloads and drop-oldest overflow. Preserve that contract. It is not
the FormBinder, local reactive SignalStore or a generic reliable job queue.

SignalPayload::Custom carries its existing numeric ID and byte payload.
An application may use a checked typed codec at that explicit transport
boundary, with its own stable schema/size/version policy. Local ordinary Rust
component calls do not need serialization. No Any payload, hidden downcast
protocol or framework-global application enum is added.

SignalKind::Request/Response does not supply correlation, retries, timeout,
acknowledgment or exactly-once effect semantics. A request/response application
protocol supplies those facts explicitly where it needs them. Overflow may
drop an earlier envelope; an application requiring a reliable business
operation cannot treat this queue's boolean enqueue result as proof of
delivery or commit.

Signals are delivered at the existing admitted step, with HAL-162 checking
destination eligibility at delivery. No synchronous recursion into routing,
layout, painting or a closed/replacement window. A live window alone does not
make its retired component/session an eligible recipient.

### 6.2 Ordinary local commands - binding scoped amendment (2026-12-21)

[HAL-425F](SPEC-HAL-425F-Ordinary-Application-Local-Command-Intake.md)
adopts the ordinary local command receiver/emitter expression at the existing
Screen settlement boundary. Its concrete mount/owner binding, bounded charge,
work budget, refusal receipts and continuation are canonical there.
FormBinder retains latest-value transfer, while SignalBus retains its distinct
transport and overflow policy. Neither is silently converted into this intake.

Preceding owned editor values settle before a dependent local command. Required
checked/editor projection settles before later dependent input; domain
application alone is insufficient. Preserve actual composite-editor admission,
and never repeat a delivered domain command to retry projection.

## 7. Drafts, schema change and shared views

A draft retains its subject, base revision, relevant schema and explicit owner.
Applying a draft is a domain operation. The component may present validation
errors, but neither a widget setter nor a binding transfer decides conflict
resolution or commits another editor's draft.

When a schema or committed revision changes during editing, the application
chooses an explicit domain response: validate under the new schema, retain a
conflict, migrate through a specified transformation or reject the operation.
Halcyon must expose the necessary current values, lifetime outcomes and
diagnostics; it must not silently overwrite or merge domain state.

The UI owner settles actual editor output through its existing editing contract
before an admitted Apply operation that depends on that output. Composite
editor/IME/focus/capture semantics retain their existing authorities. Reading
a stale rendered caption is not a replacement for settling the editor.

Several views may observe one new committed revision. Selection, scroll,
local draft and Undo state remain with their declared owners. Unrelated
views are not rebuilt merely because they share a document service.

Undo/redo is not inferred from arbitrary setter calls or signal envelopes.
The operation owner defines what a command records, which scope it affects
and whether a later inverse is legal. No universal transactional store or
cross-window Undo engine is adopted here.

## 8. Qualification

| Witness | Required result |
| --- | --- |
| Complete counter | Callback emits pending activations; Screen changes the count once per activation at settlement; retained Label updates without rebuilding the tree. |
| Two primitive forms | Identical field names in distinct component stores do not collide. |
| Remount with late writer | An old ChangeWriter cannot change a newly mounted form using the same visible names. |
| Retargeted draft | Pending A edits do not enter B after selection changes; the declared draft retention policy holds. |
| Three overlapping requests | Completions arrive C/B/A; the selected latest-wins preview applies only C and reports older results as stale. |
| Independent jobs | Two independent document jobs both complete; latest-wins is not applied globally. |
| Duplicate completion | Exactly one owner-side acceptance; no duplicate model commit or action effect. |
| Retired view, live document | View-owned work retires; explicitly document-owned work survives and can later produce a fresh projection. |
| Seven views | One committed model revision; independent local view state; narrow changed projections, no global rebuild. |
| Overload | Declared queue/payload bounds and drain budget; responsive teardown; no blocking UI lock or frame per producer message. |
| Cross-window delivery | Closing target rejects queued delivery under HAL-162; no redirection to a replacement window or component. |
| Action integration | The same qualified operation via existing presentations retains one provider/subject/availability authority and at-most-once execution. |
| Composite editor | Draft settlement and Apply use the qualified owning transaction; no direct private editor mutation. |

For the SRW terminal sequence, the old view's result, a live document job,
a preserved draft, a changed schema and a closing destination are distinct
cases. Qualifying only "the handle is still live" fails this contract.

## 9. Authority, compatibility and delivery

The Constitution's phase, data, identity and engine-sovereignty pillars are
unchanged. HAL-207 owns primitive transfer; HAL-020 owns actions; HAL-161/162
own cross-window delivery; HAL-354 owns update/invalidation; HAL-407 owns
mounted widget access; HAL-408 owns composition lifetime.

This document binds their application integration and adds explicit binding
lifetime qualification. It does not redefine existing queue overflow, action
admission, editor semantics or Draft state/reactivity proposals. Existing
working public APIs remain available.

The source is not declared fully conformant by adoption. Qualification needs
actual owner settlement, stale/retired/overload paths and complete public
consumers. No implementation, release or issue closure follows from this
normative document alone.

## 10. Retained form value transfer and subject changes - 2026-12-04

**Status: Binding scoped integration contract; implementation, runtime
qualification and human usability acceptance are separate.**

### 10.1 Concrete consumer and binding scope

The TODO inspector is the first complete consumer for this scope: Name,
Project, Priority, Completed, Color, Due, Estimate, Tags and Notes edit the
already existing Planner draft. Apply, Cancel, task selection, table editing,
filtering, inspector pinning and the current layout retain their meanings.
The technical contract also applies to a neutral document/dataset inspector;
it does not impose TODO's domain rules on other applications.

Use HAL-207's typed owned value slots where its named primitive accessors
cannot express a field faithfully. Each independently changed field has its
own slot. Callbacks hold only the emission capability and immutable local
mapping data needed to convert an admitted widget value. They do not capture
Planner or a mutable TaskId cell. The form's output identifies its immutable
subject independently of the current list focus.

A mounted form session here means one continuous attachment of the field
controls to one inspected TaskId. First attachment, retargeting to a different
TaskId, and remount after retirement establish new sessions. An ordinary
editor revision, completion toggle, successful Apply or Cancel does not by
itself establish a different subject session. Failed Apply retains the draft
and the same session. This definition does not redefine application draft
identity or create a framework-wide session manager.

### 10.2 Drain, apply, project

The existing Screen post-route / semantic-action settlement boundary owns
this sequence:

1. Consume emitted values into an owned batch with its original subject.
   No Planner borrow, widget reference or tree access crosses the bind closure.
2. After leaving bind, apply/validate that batch at the existing Planner
   owner and release the model borrow.
3. Settle the already admitted application intent/action against its existing
   provider and subject. Apply sees accepted preceding editor output. Cancel
   consumes the preceding output and discards the resulting draft; that
   consumed batch cannot later recreate it.
4. Obtain an owned projection snapshot, release model borrows, then update
   the current retained UI through its lawful owners.

For TODO, pending non-Completed fields are applied before a pending Completed
value, preserving accepted text/Notes before the draft becomes read-only.
The existing Planner validation and denial of non-Completed edits to a
completed draft remain authoritative. A failed Apply preserves its current
draft and truthful validation feedback. No new direct Button business handler
may bypass the existing qualified Apply/Cancel actions.

Later genuinely accepted input in the same live session may create a new
draft after Apply/Cancel. Replaying a previously consumed value may not.
This guarantee relies on ordinary synchronous widget emission and complete
settlement, not a claim that arbitrary delayed producers belong to the form.
Asynchronous domain work retains section 5's separate admission requirements.

The Screen's search TextField follows the same value-emission boundary in
its own lifetime. Tree/list focus and selection remain with their current
owners; snapshot any required projection facts before borrowing Planner.
Do not reroute focus/navigation state through FormBinder.

### 10.3 Retarget and retirement

Before switching A to B, settle A's accepted pending output against A while
its original session is still known. Preserve A's draft under the existing
Planner policy. Retire A's field callbacks and active editor capabilities
through the ordinary widget-removal/lifecycle owners. Construct B with a
fresh binder, fresh slots and immutable B identity. Late A writes can remain
only in A's retired storage; they cannot be consumed as B changes.

The existing outer TaskForm container, scroll host/content role and table
mounts survive an ordinary inspector retarget. Replace only the form's
ordinary field descendants at the existing deferred structural boundary;
do not replace a sealed required ScrollArea content role. This change is
deliberate retirement of the old subject's field editing state, not reuse
of old focus/capture/IME/popup state for a new subject. Normal lifecycle
owners must perform their cleanup; do not synthesize a parallel cleanup path.

For the same subject, ordinary field changes and Completed toggles retain
existing unaffected field identities, focus/caret state, scroll and table
state. Required programmatic projection uses actual current values and the
qualified composite-editor transaction. No model borrow spans that UI call.
Where an existing programmatic replacement is necessary, bind the replacement
to the current session and capture its new concrete widget identity.

Retirement also covers hiding/closing the inspector, removed subjects and
Screen teardown. Reopening the same TaskId creates fresh binding storage.
The host's list focus may change while the inspector stays pinned; this
does not retarget the form or its pending values.

When that form owns a HAL-425F command intake, explicitly retire the old
subject's scope and bind a fresh one under section 9.2 of that SPEC. Existing
outer mount survival does not redirect an old emitter. Intake retirement does
not replace the actual field/editor removal and cleanup required above.

### 10.4 Phase, invalidation and qualification

Structural inspector creation/removal, field replacement and conditional
Apply/Cancel row changes run at construction or the existing deferred
Screen settlement boundary. `Screen::update` remains nonstructural under
HAL-408/410 and does not poll widget values. Calendar/date refresh may move
to the existing ordinary settlement pass without adding a scheduler or
changing application date semantics.

Projection revisions advance only after the relevant projection succeeds.
Changed values request the existing narrow invalidation; equal projection
does no new work. No whole-Screen rebuild, per-frame form reconstruction,
polling wake or redundant layout/paint request is a substitute.

Qualification combines the real routed TODO inspector with focused owner
checks: several different field values before one bind; two independent
forms with the same visible field names; A edits followed by A-to-B retarget;
retained old writers after retarget/remount; same-subject Apply, failed Apply
and Cancel without replay; multiline Notes and native/browser IME emission;
completion locking with unchanged field mounts; pinned inspector versus list
focus; and the existing narrow/scroll/action-row workflow.

The connected public explanation identifies who owns the model, binder,
pending values and tree-owned fields, where the component drains, and why
its writers cannot target another session. Current-source APIs are explicitly
distinguished from the published crate. This scoped consumer is not proof of
all SRW scenarios, cross-window form binding, retained child-window attachment
or human comprehension.
