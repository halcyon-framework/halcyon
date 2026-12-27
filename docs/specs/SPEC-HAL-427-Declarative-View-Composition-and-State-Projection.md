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
