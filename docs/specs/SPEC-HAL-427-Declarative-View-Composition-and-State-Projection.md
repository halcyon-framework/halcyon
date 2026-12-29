# SPEC-HAL-427 — Declarative View Composition and State Projection

**Status** Adopted, additive public contract, 2026-12-28. Adoption defines the
design. Delivery requires the evidence in §7.

## 1. Consumer problem

A developer with a count knows what a click does and what the label shows.
Declaring that relationship once should suffice for initial display, later
changes and recovery. The same application must be able to compose independent
views, use computed properties and present non-text values.

At the source baseline `84278734`, Hello World and Command Order each bind
a receiver, capture an output, supply the initial text, repeat the source
of that text in a checked write and implement similar settlement and recovery.
The missing capability is the public expression of those relationships.
The underlying owners already exist.

## 2. Scope and compatibility

**INV-427-OWNER.** A View is an ordinary application composition object
implementing the existing Screen contract for its own content. It can also
be mounted as a component. It does not host, inspect or wrap arbitrary
Screens. The application supplies the state, meaning of operations, data
sources, validation, and consequences of errors. A view model can be any
ordinary owned Rust value. No framework trait, change graph, synchronization
wrapper, global store, required module layout or application-wide message
type is imposed on it.

This addition follows [HAL-406](SPEC-HAL-406-API-Design-and-Developer-Experience-Foundations.md)
§§4, 6–8 and 12 and [HAL-425](SPEC-HAL-425-Consumer-Extensibility-and-Infrastructure-Reuse.md).
It extends the composition choices under
[HAL-408](SPEC-HAL-408-Component-Composition-and-Lifecycle.md).
[HAL-409](SPEC-HAL-409-Application-State-and-Communication.md) owns application
state and [HAL-410](SPEC-HAL-410-Application-Screen-and-Window-Integration.md)
owns Screen integration. This is a concrete consumer of
[HAL-425F](SPEC-HAL-425F-Ordinary-Application-Local-Command-Intake.md)
§9. No change to its queue, budgets, scheduling, recovery or eligibility.
No change to the Constitution, existing Screen hooks, App entry, widget
methods, editable value transfer, managed action authority or frame phases.
All existing lower-level operations remain available.

## 3. Public expression

The following is a normative complete API fixture for the local workflow.
It is an implementation acceptance condition, independent of any released
package. The example's arithmetic is deliberately checked.

~~~rust
use halcyon::prelude::*;

#[derive(Default)]
struct Counter {
    clicks: u64,
    full:   bool,
}

impl Counter {
    fn increment(&mut self) {
        match self.clicks.checked_add(1) {
            Some(next) => self.clicks = next,
            None => self.full = true,
        }
    }

    fn text(&self) -> String {
        if self.full {
            return format!("Clicks: {} — Count limit reached", self.clicks);
        }

        format!("Clicks: {}", self.clicks)
    }
}

fn main() {
    let counter = View::new(Counter::default(), |view| {
        view.button("Click me").on_click(Counter::increment);
        view.label(Counter::text);
    });

    App::new(AppConfig::new("Counter").with_size(440.0, 260.0)).run(counter);
}
~~~

**REQ-427-EXPRESSION.** Export `View<M>` in ordinary composition and the
prelude. `View::new(model, describe)` declares independent output.
`View::required(model, describe)` selects required projection for the
entire view when correctness of later input depends on the output. This
choice is explicit in the constructor contract and stable for the instance.
A label can have either meaning. A mixed view uses required policy.

The construction description is a reusable `Fn(&mut ViewBuilder<M>)`.
It runs once per actual construction. Its public operations are:

| Operation | Meaning |
| --- | --- |
| `view.layout(flex)` | Supply this construction's real Flex root configuration. Default is Flex::column(). Last configuration wins. |
| `view.text(caption)` | Install a literal Label, with no recurring computation. |
| `view.button(caption).on_click(handler)` | Install a real Button with one local mapping. The pending button requires completion and is must-use. Dropping it installs nothing. |
| `view.label(source)` | Present a displayable value as ordinary Label text. |
| `view.progress(source)` | Present a determinate f32 via the ordinary ProgressBar. |

Captions accept strings by value or by conversion at construction. Handlers
accept `&mut M` and return unit. Sources take only `&M`. A text source may
return any fixed Display result type, including a number, static text or
owned String. `view.label(|vm| vm.clicks)`, `view.label(Counter::text)`
and `view.label(|vm| format!("Clicks: {}", vm.clicks))` all use the same
entry. A reference borrowed from the particular input for a varying lifetime
is not promised by this fixed result type. Use an owned result for such text.
Use normal Rust functions, methods or closures. Stored callables and state
must outlive construction as required by the existing static Screen entry.
No Clone, Copy, Default, Debug, Send or Sync bound on M is needed.

## 4. Construction and lifetime

**INV-427-MOUNT.** Assemble the declaration in order and install exactly
one ordinary Flex root and its real children. Use the existing construction,
checked capture, and candidate cleanup owners. Evaluate each source once
for the initial value and use that value in the widget constructor. No
initial dummy value followed by a second evaluation. Keep only the model,
reusable recipe, application callbacks and the current instance's ordinary
mount data. WidgetTree owns all installed widgets.

Use the same installation for a standalone Screen and a component.
`View::mount_under` accepts the current mutable ScreenFrameContext and a
checked Flex parent and returns the new typed Flex root or a typed error.
It is for the containing Screen's lawful construction. Validate the parent
before calling the description. Bind each receiving scope to its actual
root in the current entry and window. In particular a removable child may
not borrow the enclosing root's lifetime. Reject a second live mount of
one instance. A failed component installation removes only the candidate,
retires its intake and preserves its parent, peers and prior live instance.
Keep phase, access, binding and installation causes distinct. The standalone
Screen's guaranteed one-root construction retains HAL-410 §2.2's hard
invariant policy. No generic fallback UI or panic recovery.

A containing custom Screen forwards ordinary `flush_pending_actions` once
to each participating child. No object traversal or second Screen entry.
The standalone path supplies this integration itself. Cover suspends eligible
modal work under HAL-425F. Root retirement invalidates prior callbacks and
pending work even if the Rust object survives. A lawful remount constructs
fresh bindings and projects the surviving model. Reused slots or identical
data never transfer work, pending errors or recovery to another mount. Drop
of a handle or composition object grants no subtree removal authority.

## 5. Work and presentation

**INV-427-DELIVERY.** Each view uses one bounded LocalCommands receiver and
one stable policy for its declaration. Real Button callbacks capture only
a weak emission capability and immutable mapping identity. Keep user
handlers with the composition owner. The callback never borrows the model,
tree, another widget or context, and never invokes the handler. Preserve
[HAL-207](SPEC-HAL-207-Application-Layer-Value-Binding-and-UI-Boundary-Law.md)
§§3–5. Neither FormBinder nor the semantic action system is replaced.

Use the existing Screen settlement owner and HAL-425F adapters. Preserve
per-scope FIFO, multiplicity, frozen prefixes, bounded receipts and window
budgets. One delivered activation invokes its handler once and then
evaluates the view's dynamic outputs in declaration order. The handler
owns domain decisions. It does not certify publication or perform any
framework rollback. Application rejection may itself be displayed.

**INV-427-OUTPUT.** A source is a repeatable read. Formatting, derivation and
validation for display must not commit work, issue requests or send commands.
The framework passes no mutable model or UI capability to the source. Rust
interior mutability and side effects in captured values remain application
responsibilities. Do not retain borrowed UI or model state across phases.

Apply the computed values through
[HAL-407](SPEC-HAL-407-Typed-Widget-Access-and-Mutation.md)
§§13, 15 and 16. Use set_label_text and set_progress_value. Text uses
exact equality and its existing layout effect. Progress uses the owner's
documented clamp to 0..=1 and paint-only effect. Preserve equal writes,
pre-existing dirtiness, and original access refusals. Do not duplicate
comparison, normalization, or dirty decisions. No tree search, rebuild,
forced redraw or new frame phase follows a value change.

Work is scoped to the receiving view. An admitted pass can evaluate every
dynamic source in that view even if a handler assigned the old value.
There is no inference of fields read, automatic memoization or promise that
equal output avoids formatting. Construction storage is proportional to the
declared controls and mappings. A normal pass is linear in dynamic outputs
plus user computations and checked effects. Idle traversal, unrelated
views, layout, animation and paint alone run no sources or descriptions.

**INV-427-REFRESH.** A view may publish a cloneable UI-thread-only
`ViewNotifier` through a consuming `View::on_mount` configuration accepting
a callback invoked once after successful installation per mount. It holds
only an original-scope weak capability. After an application owner publishes
changed data, `notifier.refresh()` explicitly queues one read of the latest
state through that same intake. Return the original admission status or
typed refusal reason, including retirement. A notification failure after
acceptance is still admission. Refresh consumes normal queue and work
budget, runs no click handler and confers no model access. A queued refresh
is an ordinary delivery, distinct from a recovery attempt. No polling,
new thread transport, automatic observation or special wake. A worker
still transfers owned data to its existing application UI owner first.

## 6. Failure, recovery and observation

**INV-427-RECOVER.** Attempt each independently declared output once per
pass with a live tree. Preserve successes if a peer is refused. Report the
original access failure and affected output, or absence of the tree.
The overall result is refused if any output failed. Neither partial success
nor equal surviving outputs clear another refusal. A genuine recovery
opportunity projects the current state without executing an earlier handler,
including when another click is already queued. Preserve HAL-425F's readout
continuation and required input fence unchanged. No autonomous retry, lost
error, replay, rollback, forced frame or stale target substitution.

**INV-427-ERROR.** Surface structured failures through an optional
`View::on_error` observer and supply an ordinary diagnostic by default.
Distinguish the bounded command failure report, invalid settlement, missing
tree and individual checked output error. Preserve original categories and
causes. The observer has no mutable model or UI authority. No model contents
or command payloads in diagnostics. Do not turn normal suspension, retirement
or domain rejection into an infrastructure failure. Preserve owner-readable
refusals and never report a queued, suspended, refused or retired operation
as successful execution.

An application needing inline feedback about failed admission may configure
`View::on_command_failure` with a handler receiving `&mut M` and the
failing LocalCommandReport. Deliver a new failing receipt once at lawful
live settlement only. Reflect the updated state through the same declared
outputs. Do not run feedback on ordinary success, a projection error alone
or replay of a consumed receipt. If a separate feedback write is needed,
it obeys the same checked failure and recovery policy. Do not manufacture
a command, bypass a required fence, write after refusal in the same attempt,
or mutate application state from an invalid context. The lower-level owner
retains its original receipt and scheduling semantics.

All new recoverable operation errors preserve typed causes with Debug,
Display and Error where applicable. Existing [HAL-426](SPEC-HAL-426-Retained-UI-Inspector.md)
observations must see the actual checked writes and local work, with their
true outcome and policy. No application instrumentation, mandatory tool,
additional data capture or dependence on inspection for correctness.

## 7. Required qualification

1. Compile the public fixture and three text expressions. Exercise the
   actual Hello World and Command Order examples through ordinary routed
   activations. Preserve greeting, sizes, retained identities, checked
   overflow and Reset. Starting from zero, Add1 then Double yields two,
   Double then Add1 yields one. Introductory code owns no manual receiver,
   widget handle, dirty flags, projection or settlement implementation.
2. Mount two instances under a custom Screen. Check isolation, multiple
   outputs, actual equal and changed writes, text and progress effects,
   explicit refresh, idle silence, and remount with stale notification.
   Exercise returned construction failure without disturbing a live peer.
3. Starting at seven, refuse a real checked write after the first click.
   State reaches eight. Recover on an eligible opportunity, then deliver
   the next click. End at nine with exactly two handler calls. Verify
   partial success, no idle retry, required versus independent input, a
   bounded refusal with visible feedback and unchanged editor fences.
4. Verify the Inspector sees real work through the existing owner path.
   Keep current-source examples, rustdoc and the connected guides aligned
   under [HAL-309](SPEC-HAL-309-Documentation-System.md) §17. Qualify the
   public consumer separately from any native display or performance claim.

## 8. Editable forms in a View (2026-12-29)

**Status** Adopted, additive contract. Delivery requires §8.4. This extends
the declaration set in §3 and the work and error rules in §§5–6 for forms.
All existing View constructors and lower-level interfaces retain their
contracts. The value transfer and command owners identified in §2 are
unchanged.

### 8.1 Developer expression

An application author knows where a draft lives, how an edit changes it,
what submitting means and which outputs should follow. Compare the explicit
[local editor](../../examples/local_commands.rs). The following normative
consumer fixture expresses that workflow without application-managed slots,
command mappings, handles or retry state. It describes the adopted API
independently of package availability.

~~~rust
use halcyon::prelude::*;

#[derive(Default)]
struct Message {
    draft: String,
    sent:  String,
}

impl Message {
    fn submit(&mut self) {
        self.sent.clone_from(&self.draft);
    }
}

fn main() {
    let editor = View::form(Message::default(), |view| {
        view.layout(Flex::column().with_padding(EdgeInsets::all(20.0)).with_spacing(8.0));
        view.text("Message");
        view.text_field(|m| &m.draft, |m, text| m.draft = text).on_submit(Message::submit);
        view.button("Submit").on_click(Message::submit);
        view.button("Clear").on_click(|m| m.draft.clear());
        view.label(|m| format!("Draft: {}", m.draft));
        view.label(|m| format!("Submitted: {}", m.sent));
    });

    App::new(AppConfig::new("Message").with_size(440.0, 360.0)).run(editor);
}
~~~

**REQ-427-FORM.** `View::form(model, describe)` returns the same
`View<M>` and always selects Required for the whole instance. It uses
the existing Screen and component paths. The reusable description receives
a mutable `ViewFormBuilder` for M with the same layout, text, button, label
and progress operations. Only the form builder admits editable fields.
An ordinary readout declaration cannot acquire one, even by moving builder
contents. Preserve the existing signatures, model bounds and exhaustive
matches on existing public enums.

`text_field(source, edit)` declares one real ordinary single-line TextField
immediately. A borrowed source has the shape `for<'a> Fn(&'a M) -> &'a str`.
Read it once to initialize the document and borrow again for checked
projection. The edit function takes `&mut M` and an owned String and returns
unit. The returned `ViewTextField` permits an optional consuming
`on_submit(handler)` with the same application handler shape as a button.
Omitting it keeps ordinary TextField behavior. Callables follow §3.
Use ordinary Rust functions, methods or closures. No accessor trait,
mandatory Clone or borrowed mutable model during projection.

### 8.2 Value and command order

**INV-427-EDIT.** Each form installation has its own FormBinder and one
typed String slot per field under HAL-207's typed owned value contract.
Only the slot's emission capability crosses into the change callback.
Copy its borrowed logical value once to the owned payload. Use the existing
[TextField](../../src/widgets/text_field.rs) change and submit hooks.
Preedit, cancellation and silent projection supply no synthetic change.
Preserve [HAL-107](SPEC-HAL-107-TextField-Editing-Substrate-Wiring-Invariants.md)
committed IME emission and [HAL-328](SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md)
§11.4. A submit forwards only a weak local command with a mapping identity.
The callback argument is not a second value channel. No application
handler runs inside either widget callback.

Before consuming values, require the same eligible, live, first forwarding
of the original scope at the current settlement checkpoint as for commands.
An invalid context cannot drain a slot. Suspension retains pending values.
Retirement discards that installation's work. Fresh installation reads the
surviving application state and gets fresh slots and mappings. No writer
or pending value migrates. The application still owns editing-session
changes within a surviving subject under HAL-409 §§3 and 7.

At the ordinary checkpoint take each slot's last pending value, if present,
through its owning bind context. An empty string is a value. End the
binding borrow before calling application code. Apply each transferred
value once in field declaration order, then settle the frozen commands.
A slot paired with a foreign binder is an internal construction invariant
violation. Keep both private and inseparable. Never treat WrongForm as
an empty slot. Several changes to one field can coalesce. Distinct fields
do not displace one another. Each admitted activation retains its own
delivery and budget. The application chooses validation and the resulting
draft, including whether to keep or reject an edit.

**INV-427-FORM-PROJECTION.** On each §5 pass project all dynamic declarations
in order, including fields through `WidgetTree::set_text_field_text`
(HAL-407 §14). Preserve admission for equal values, caret and selection on
equal document bytes and ordinary silent replacement on change. Never read
a widget back as the application draft. A required pass reconciles the
current model, including successful peers of a previous refusal. The model
is the source even if outside code changed a field independently. Do not
grant other owners mutable access to the private binding.

A transfer without a command or recovery pass still projects the resulting
state once in the same checkpoint through the same required outcome owner.
If a normal pass already covers the transfer, avoid an extra pass.
Preserve §6's separate feedback rule for a newly failing receipt. Never use
an edit or feedback to bypass outstanding recovery or to repeat a refused
attempt. A pass without a local command does not create one, charge a
command permit or fabricate an Inspector work record.

### 8.3 Failure and cost

**INV-427-FORM-RECOVERY.** A refused field write or refused value-only
pass is a required refusal. Preserve the actual error, all other attempted
outputs, the input fence, qualified tail disposition and genuine recovery
opportunities of HAL-425F §9.4. Retry the current outputs without repeating
a transfer, validation handler, submit or clear. No idle retry. There is
no rollback of application effects. Keep entered values, validation
feedback and external effects under application control.

A form description may set `on_field_error` to an observer receiving
`&ViewFieldError` without model or UI authority. The last registration
wins. This new error exposes the zero-based field index in declaration
order and the original WidgetAccessError as its cause. Use the same
default diagnostic policy as §6 when no observer is supplied. Export all
new named public types in `core::composition`. Preserve `View::on_error`
for the existing view failures, including absent tree, and preserve the
indices of Label and Progress among those outputs. No payload in errors.

Storage is bounded by the declarations and one pending owned value per
field. At an eligible checkpoint the form may inspect its own slots.
No per-checkpoint payload cloning, edit history in the binding, additional
polling of widget values or tree search. Work for a pass is linear in
the view's dynamic declarations plus the actual source, edit and setter
costs. Empty checkpoints without work run no application sources, edits or
writes. Existing non-form Views acquire no binder, slots or scan of inputs.

### 8.4 Required qualification

1. Compile the fixture and a public example. Route text, button Submit,
   captured Enter and Clear through the actual owners. Verify a value-only
   update, retained identity, same-batch `ab → Clear → x` ending at `x`,
   checked equality and application validation. Preserve the explicit editor.
2. Exercise two fields and two independently mounted forms including
   coalescing, wrong-context protection, peer isolation, retirement and
   remount. Empty checkpoints and unrelated work run no sources. Check
   that existing exhaustive consumer matches still compile and a readout
   cannot declare an editor.
3. Refuse an actual checked field projection after delivery and a projection
   after a value-only change. Verify peer effects, typed error, required
   fence, no idle retry and recovery before further input without replay.
   Check feature-enabled Inspector behavior for real properties, commands
   and recovery. Preserve the existing IME and editor owner tests.
4. Connect the executable public path and lower-level alternative through
   the current-source guide and public item documentation under HAL-309.
   Distinguish application rejection, input admission, projection and
   physical presentation.

## 9. Sharing a derived value across outputs (2026-12-29)

**Status** Adopted, additive contract. Delivery requires §9.4. This
specializes the user computation in §5. It leaves the decision to
project, all checked writes, §§6 and 8 recovery and the application
ownership rules of [HAL-409](SPEC-HAL-409-Application-State-and-Communication.md)
§§2–3 unchanged.

### 9.1 Developer expression

One report may supply a count and a progress bar. Changing the selection
may change a third label without changing the report. In the
[TODO screen](../../examples/todo/screens/home.rs), the planner at
0.300.0-beta also counts tasks and matches on requests that only change
selection or status. Comparing each final label cannot save work already spent
traversing the collection.

**REQ-427-MEMO.** Offer an explicit, optional `Memoized<M, V>` in
`halcyon::core::composition`. Use ordinary Rust inputs, methods and
closures. A source may still compute directly on every request.
This complete consumer fixture expresses two uses of one computation.

~~~rust
use halcyon::{core::composition::Memoized, prelude::*};

struct Batch {
    revision: u64,
    jobs: Vec<bool>,
}

struct Summary {
    done: usize,
    total: usize,
}

impl Batch {
    fn summarize(&self) -> Summary {
        Summary {
            done: self.jobs.iter().filter(|done| **done).count(),
            total: self.jobs.len(),
        }
    }
}

impl Summary {
    fn progress(&self) -> f32 {
        if self.total == 0 { 0.0 } else { self.done as f32 / self.total as f32 }
    }
}

fn main() {
    let batch = Batch { revision: 1, jobs: vec![true, false] };
    let review = View::new(batch, |view| {
        let summary = Memoized::new(|batch: &Batch| batch.revision, Batch::summarize);
        view.label(summary.map(|s| format!("{} of {} complete", s.done, s.total)));
        view.progress(summary.map(Summary::progress));
    });

    App::new(AppConfig::new("Batch").with_size(440.0, 240.0)).run(review);
}
~~~

### 9.2 Key and lifetime

**INV-427-KEY.** `Memoized::new(key, compute)` starts empty and evaluates
neither function. Each read obtains an owned key from `&M`. For an empty
entry or a key unequal to the single retained key, evaluate
`compute(&M) -> V` once and install the new pair only after it returns.
For an equal key return the same snapshot. A, B, A computes three times.
Do not clone M, K or V. K requires Eq. Use no implicit hash, model address,
widget identity, frame number or change discovery.

The application must ensure that equal keys imply interchangeable
snapshots for the whole lifetime of this instance. Include all relevant
data, configuration, date, locale and source identity, as applicable.
A revision scoped to one document cannot distinguish two documents with
the same revision. Keep a separate instance per source or include its
identity. A tuple may combine independent revisions. Conservative extra
misses are lawful. Prefer a direct source if the dependencies cannot be
given a correct, inexpensive key. No wrapping revision, mutable key alias,
independent side effect, reentrant computation or dependency cycle is part
of this contract.

**INV-427-SNAPSHOT.** `get(&self, &M) -> Rc<V>` returns a shared snapshot
to ordinary application code. `map(&self, select)` returns a reusable
owned `Fn(&M) -> T` for existing output declarations. Each call reads
the same instance and invokes `select(&V) -> T`, including on a hit.
It retains the computation independently of the original variable.
Use fixed owned results and UI-local `'static` functions. No application
framework trait or extra model fields are required by the helper.

An instance owns at most its functions and one cached pair. Old values
may survive in explicitly retained snapshots. Distinct instances never
share entries implicitly. Construct inside a View description for a
fresh cache on every installation. Ordinary lifetime and last-owner
drop govern release. No global, model reference retained from a read,
widget target, command capability or registration. No storage or read
cost on the ordinary path that does not opt in.

### 9.3 Projection and cost

**INV-427-MEMO-PROJECTION.** An entry describes a computed value only.
It certifies no applied revision, widget access, validation result or
presentation. A hit still selects a value on each request. Preserve the
ordinary checked property operation on each §5 pass and the original
projection outcome owner, including partial refusal and recovery.
A failed write leaves a reusable computation and an outstanding write.
Retry against the current model. Never repeat an application edit or
command to refresh a value. Never skip a setter because a key matched.
The helper supplies no wake, observation, polling, scheduling, dirty flag,
effect, edit channel or additional Inspector event.

Key extraction, equality, shared ownership and each selector still cost
work. Formatting inside a selector still runs. A miss also pays for
computation and storage of a new snapshot. Document those boundaries.
Do not promise a speedup for simple reads or a bound on application data.

### 9.4 Required qualification

1. Compile the fixture. Use a public runnable example sharing one real
   summary between Label and ProgressBar. Exercise distinct changes to
   the data and to an independent presentation choice. Keep the existing
   plain counter and editor paths.
2. Count key, compute and selector calls. Cover cold and equal reads,
   separate tuple dependencies, A to B to A, independent instances,
   non-Clone inputs, keys and results, retained old snapshots, lifetime
   after the original variable drops and final release.
3. Exercise actual mounted outputs including a checked refusal, recovery
   with the same key, later changed input, idle and remount. Observe
   repaired content, peer writes and exactly-once handlers independently
   of computation counts.
4. Use the same abstraction in TODO for counts and matching tasks. Keep
   selection, status, order, availability and every checked footer write
   live. Prove reuse on unrelated changes and compare against fresh
   planner results on relevant changes including filters, date and
   committed data. Preserve existing TODO behavior and tests.
5. Link both consumer paths in the current-source guide under HAL-309.
   Explain how an incomplete key leads to stale data and how a direct
   source avoids that risk.
