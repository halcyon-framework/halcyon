---
doc-id: halcyon-guide-local-commands
class: first-class
authority: explanatory-non-binding
halcyon-revision: 29388647dd6dc9e5bbea177c94b09425194b16c4
verified-at: 2026-12-26
governing-specs:
  - SPEC-HAL-407
  - SPEC-HAL-409
  - SPEC-HAL-410
  - SPEC-HAL-425F
  - SPEC-HAL-427
---

# Local commands in an ordinary application

A click changes the count from 7 to 8. The label still says 7 because
the view could not accept an update. What should the next attempt do?
It should write **8**. Adding one again would invent a click.

This guide shows where to put those operations. The original counter and
readout evidence below retains its `0.298.0-beta` scope. The editable
`View::form` path was introduced and checked in `0.300.0-beta` with native
default features. The optional shared-summary path below uses the
`0.301.0-beta` source checkout, not a registry availability claim. Run the examples from
the checkout root; start with [Learn by building](index.md#learn-by-building).

| Step | Example | What it adds |
| --- | --- | --- |
| 1 | [Hello World](../../examples/hello_world.rs) | A View with a click handler and a label source |
| 2 | [Command order](../../examples/command_order.rs) | Distinct activations whose order changes the result |
| 3 | [Independent views](../../examples/independent_views.rs) | Two mounted views, explicit refresh and determinate progress |
| 4 | [Message form](../../examples/view_form.rs) | Editable draft, Submit, Clear and application validation through View |
| 4a | [Shared Summary](../../examples/view_summary.rs) | [Reuse a calculation](data-and-update-patterns.md#share-a-computed-presentation-value) without skipping checked writes or recovery |
| 5 | [Local commands](../../examples/local_commands.rs) | Explicit scopes and an editor's values-before-command protocol |

~~~sh
cargo run --locked --example hello_world
cargo run --locked --example command_order
cargo run --locked --example independent_views
cargo run --locked --example view_form
cargo run --locked --example view_summary
cargo run --locked --example local_commands
~~~

For a separate Cargo application, start with [Getting started](getting-started.md#current-source-your-first-native-application).
That source recipe copies the actual Hello World file. Its published 0.280 recipe
has a separate API and qualification scope.

In Shared Summary, a data activation changes the calculation key. Toggle
details changes independent presentation with the same key. Both are ordinary
deliveries. A failed output remains a failed checked write even when the
calculation succeeded. Recovery reuses the snapshot at an equal key and
projects again without repeating a handler. The current native source checks
exercise that refusal and recovery separately from calculation counts.

## 1. Connect a click to a counter

[Hello World](../../examples/hello_world.rs) uses a View over ordinary
counter state. Its description connects the button and label to that state.

~~~rust
view.button("Click me").on_click(Counter::increment);
view.label(Counter::text);
~~~

The button's callback holds the weak capability for this view's bounded
intake. Each delivered activation runs `increment` once. Retirement can
cancel work that remains queued. Checked addition keeps the count at its
limit on overflow and records
**Count limit reached**. `text` reads that same state for the first
caption and every later eligible projection.

`View::new` chooses independent readout. A refused write leaves the
view's output outstanding while later input can continue. A genuine
recovery reads the latest state before delivering further commands.
Use `View::required` when a later interaction depends on that output.

`on_command_failure` receives a new failing command receipt at live
settlement. It can record a message in the model and the same label source
presents it. A projection refusal has its own typed error through
`on_error`. Existing low-level consumers can use
`LocalCommandProjection::checked` for one checked write. A changed or
equal write returns `Complete`, and an access refusal returns `Refused`.

### Read the result at three levels

**Reduction** applies a command to your state. **Projection** writes values
from that state into the current widgets. **Settlement**
is the receiver's work for this opportunity to process commands. Halcyon
can offer another opportunity before a later input in the same frame.

A View exposes typed failures through `on_error`. Use the [Inspector](inspector.md)
to observe the existing checked write and command work. The raw projection
and settlement results in the table belong to the explicit local-command API.

| Question | Where to look | Example answer |
| --- | --- | --- |
| Did the application accept the operation? | Your state after `Counter::increment` | The count was already at `u64::MAX`. The counter recorded an error. |
| Is the view state current? | Explicit API: `LocalCommandProjection` from the projection callback | The label has the limit message, so projection is `Complete`. |
| What work remains for this receiver? | Explicit API: `LocalCommandSettlement.state` on `Ok` | With an empty queue and that message in place, settlement is also `Complete`. |

A delivery count of one means one transfer to application code. It says
nothing about arithmetic success, a remote acknowledgement or pixels on a
display. A receipt can contain earlier failures even when the queue is empty.
An `Err(LocalCommandSettleError::Suspended)` means this call could not
settle the scope. There is no settlement to unpack in that branch.

### What if application work fails?

The reducer in `settle_readout_with` returns `()`. If a business rule refuses a
change, leave state in a form the view can display and return normally.
Halcyon then calls the projector. A panic that unwinds out of the reducer
skips the projection and the ordinary settlement return. Halcyon cannot
undo a partial model update or a request already sent to a server.

For example, a Save command can hand an operation to your application and
record **Saving**. Project that state immediately. The application decides
what a later completion means for this document. Keep submission out of
the projector because recovery can invoke it again. See
[admitting background results](background-jobs.md#decide-which-result-still-counts).

## 2. Try Add1, Double and Reset in different orders

[Command Order](../../examples/command_order.rs) uses a View with three button
handlers and one count source. Start each sequence with Reset.

| Sequence | Current count |
| --- | --- |
| Reset → Add1 → Double | 2 |
| Reset → Double → Add1 | 1 |

Every accepted activation retains its per-scope order, including when ordinary
checkpoints run between activations. Addition and multiplication are checked.
Failure leaves the count unchanged and is visible in the Label. Reset clears
both the count and the application's arithmetic failure.

A single “changed” flag could not represent those two sequences. The example
uses the same receipt, suspension, retirement and retry policy as Hello World.

## 3. Two independent scopes

In [Independent Views](../../examples/independent_views.rs), a custom Screen
mounts both views under its Flex and forwards the ordinary action flush once
to each. **Advance reading** publishes app-owned state and uses the other
view's `ViewNotifier` to request a refresh. The refreshed view reads the
same value for two labels and a determinate progress bar. **Toggle details**
changes only that view's own presentation.

Follow the [source-call table and exact readout excerpts](data-and-update-patterns.md#when-does-the-source-run)
to see when each source runs and why an equal value can still cost a
computation. `on_mount` publishes the notifier at the UI owner. Refresh
queues work for its original mount and runs no click handler when delivered.
Both `Queued` and `QueuedNotificationUnavailable` mean admitted intake.
In the latter case the notification failed after enqueueing. Keep that
failure in the receipt while treating the refresh as already queued.
A newly failing receipt can still invoke configured model feedback once.
The ordinary diagnostic reports infrastructure failures without requiring
tracing configuration. `on_error` replaces it with the configured observer.

For a worker's result, [application ticket admission comes before View
refresh](background-jobs.md#update-a-declarative-readout). The notifier
stays on the UI thread, and its mount retirement ends that capability.
An ordinary editable View uses the [form path](#editable-drafts-with-viewform)
to transfer pending values before Submit. An explicit editor can still own
that FormBinder boundary itself. Application result admission remains separate.

The two Counter instances in [local_commands](../../examples/local_commands.rs)
each own their count, receiver and retained output. Each binds with
`bind_local_commands_to` to its own checked container and forwards settlement
once. Increment and Reset remain ordered within that receiver. One counter
cannot drain the other's commands.

Each `Counter` keeps its receiver and widget handles alongside one `CounterState`.
The state holds the count and any failure message. Both callbacks use that
same state during settlement.

~~~rust
let result = self.commands.settle_readout_with(cx, &mut self.state, CounterState::reduce, project);
~~~

`CounterState::reduce` increments the count or resets both fields.
`CounterState::text` derives that counter's caption. Each view's `project`
closure uses the same checked write pattern as Hello World with its own
handle and title. `settle_readout_with` borrows the state only for this call and
requires no framework trait, `'static`, `Clone`, `Debug` or `Default` bound.

### Editable drafts with View::form

In [Message](../../examples/view_form.rs), `View::form` connects an owned
draft to a real TextField, Submit and Clear. Type a message and Submit;
Clear empties the draft while the submitted label stays unchanged. A blank
Submit reports an application refusal. Repair the text and use captured
Enter or Submit to accept it. Escape keeps its existing framework behavior.
The [source and edit walkthrough](data-and-update-patterns.md#what-about-a-field-the-user-edits)
explains the declarations and links the complete runnable source.

The form always uses Required projection. It transfers pending owned field
values before delivered commands, then updates fields and readouts through
the checked setters. If `ab`, Clear and `x` arrive in one routed batch, Clear
is projected before the later input; the final draft is `x`. The ordinary
application supplies no slots, mappings, widget handles or retry state.

A checked field refusal is an infrastructure failure, distinct from the
application's blank-message rule. The form attempts the other outputs and
keeps the existing required fence. A later genuine recovery opportunity
reconciles all current outputs before more dependent input. It never repeats
the edit, Submit or Clear, rolls back application state or retries on idle.

Use `on_field_error` in the description to observe the zero-based field
index and original `WidgetAccessError`. It receives a shared error only.
`View::on_error` covers the existing View failures; `on_command_failure`
can update model feedback once for a new failing command receipt. A field
projection error alone does not invoke that callback. The default diagnostic
is visible even without a tracing subscriber. Accepted input, validation,
checked projection and physical presentation are separate results.

For this `0.300.0-beta` checkout, `cargo test --locked --example view_form`
checks the application's validation. The registered
[mounted form tests](../../src/tests/app/local_commands_tests/view_form_tests.rs)
exercise routed edits, commands, actual checked refusals and recovery;
`cargo test --locked --lib --features inspector view_form` observes property
and work records. Native owner tests do not establish physical display or
keyboard behavior. Earlier source pins below retain their original scope.

For a custom `FormField`, another editable widget or an explicit transaction,
continue with the existing lower-level editor below. It retains its own
handles, binding and settlement choices.

## 4. Editor values and the full projection-only protocol

The [Local Commands example](../../examples/local_commands.rs) keeps Editor on the lower-level `settle` API to show
`Command` versus `ProjectOnly` explicitly. First it takes preceding FormBinder
output, finishes that storage borrow and applies the owned draft. Then it
settles Submit and Clear.

~~~rust
let mut projected = false;
let result = commands.settle(cx, |work, cx| {
    match work {
        LocalCommandWork::Command(EditorCommand::Submit) => submitted.clone_from(draft),
        LocalCommandWork::Command(EditorCommand::Clear) => {
            draft.clear();
            *replace_field = true;
        }
        LocalCommandWork::ProjectOnly => {}
    }

    projected = true;
    project_editor(cx, field.as_ref(), output.as_ref(), draft, submitted, replace_field, *failure)
});
~~~

Try this in the lower editor. Begin with an empty draft.

| Action | Draft after settlement | Submitted after settlement |
| --- | --- | --- |
| Type `ab` and press Submit | `ab` | `ab` |
| Press Clear | empty | `ab` |
| Type `x` and press Submit | `x` | `x` |

`replace_field` records the unfinished TextField write. In
[`project_editor`](../../examples/local_commands.rs#L288), a refused field
write leaves that flag set. A successful write clears it before the checked
Label write. If only the readout fails, `ProjectOnly` finishes the readout
while keeping the field's completed effect. The flag `projected` is local to
this flush. It lets the caller skip an already completed readout and still
show value-only changes or a new receipt message.

Clear publishes the required TextField replacement before later input is
interpreted. Submit sees the current draft. Typing `ab`, clicking Clear and
then typing `x` leaves `x` in both the model and the editor. A registered composite
editor instead needs `ScreenContext::with_composite_editors` and its owning
transaction. An internal child handle does not grant that authority.

| Operation | When to use it |
| --- | --- |
| `settle_readout_with(cx, state, reduce, project)` | Report independent output, such as a count that does not guide input |
| `settle_with(cx, state, reduce, project)` | Project a decision or editor state that later input depends on |
| `settle(cx, callback)` | Handle `Command` and `ProjectOnly` explicitly under the required policy, as Editor does |

All three methods use the same receiver, ownership checks and delivery budget.
Choose one policy per receiving scope. A Label can also show a required decision.

## What if the reducer cannot finish?

Suppose a warehouse operator presses **Reserve 12**. Only eight units
remain. The application rejects the request and changes the visible
status to “Only 8 available”. Did the command succeed?

Three outcomes matter here. The application refused the reservation.
The view accepted the new status. The receiver finished its work. All
three statements can be true at the same time.

Try this decision with an editable quantity in [Shipment review](application-structure.md#review-and-reserve-a-shipment).

[Hello World](../../examples/hello_world.rs) connects `Counter::increment` to
each delivered click and reads `Counter::text` for the label. An eligible
recovery starts with the read. The word *reducer* names the function that
applies one command to the state so far. The counter handler takes `&mut Counter`
and returns unit. Its domain message lives in the model.

| Question | Where to look |
| --- | --- |
| Did the request enter this receiver? | The emission outcome. A queued command may still be waiting. |
| Did the application accept the operation? | Your state or application result. The counter keeps its checked overflow in `failure`. |
| Does the widget state agree with that decision? | Your `LocalCommandProjection`. `Complete` includes a successful equal-value write. |
| How far did this attempt get? | `Result<LocalCommandSettlement, LocalCommandSettleError>`. On `Ok` inspect `delivered`, `state` and `report`. |
| Has the person seen the result? | None of these answers that. Layout, rendering and presentation are separate work. |

### Predict the result before you run the test

Assume one eligible command, no other work or delivery failures, and a
live scope. Start at the maximum count. The first row describes one click in the
[overflow case](../../src/tests/app/local_commands_tests.rs#L376).
The remaining rows describe what changing the callbacks would mean.

| What the application does | Next call | What the caller can observe |
| --- | --- | --- |
| Keeps the count, records the limit and returns normally | Project the limit message | A successful write permits `Ok` with one delivery and state `Complete`. |
| Returns early after changing only part of its state | Project that state | Same protocol. Halcyon cannot infer that the application left a field inconsistent. |
| Updates state, then cannot write the independent count | Projector returns `Refused` | One delivery and state `ProjectionRefused`. Later input still routes and recovery writes the latest count. |
| Panics inside reduction | Control leaves the call | No normal projection or settlement result from this call. With panic abort the process terminates. |

Follow the path that visits the projector twice for one delivered
command. The dashed edge needs a later eligible recovery
opportunity. It never goes back through the reducer.

~~~mermaid
flowchart TD
    A["One delivery"] --> B["Apply the command"]
    B -->|"Normal return"| C["Write current view state"]
    B -->|"Panic"| D["No settlement returned"]
    C -->|"Complete"| E["Finish this command"]
    C -->|"Refused"| F["Outstanding projection"]
    F -.->|"ProjectOnly"| C
~~~

The [delivery loop](../../src/model/local_commands.rs#L832-L885)
removes the command and charges delivery **before** calling your code.
There is no transaction around it. Returning a domain error from a helper
is useful only if the reducer handles it. An unwind supplies no rollback
or automatic replay guarantee. Treat a panic as a program failure.

For a local decision, validate the inputs and compute the proposed state
before replacing the live values. For a remote operation, let the
application issue a request once and keep its identity and pending state.
Project “Reserving…” while it is outstanding. Later, accept a matching
reply and show the outcome. A timeout may leave the outcome unknown.
Resolve that through the application's protocol. Repainting a status
must never issue a second reservation. See [late results](background-jobs.md).

Use these checks to separate counter behavior from receiver recovery.

~~~sh
cargo test --locked --example hello_world
cargo test --locked --lib hello_world_routes_real_clicks_retains_output_and_shows_checked_overflow
cargo test --locked --lib independent_counter_readout_refusal_keeps_routed_input_and_recovers_the_latest_count
cargo test --locked --lib settle_with_keeps_call_scoped_state_fifo_receipts_guards_and_projection_only_retry
~~~

The example checks plain Rust state. The routed tests check the installed
labels and input delivery. The final test checks required recovery and receipts.

## Failure, retry and bounded work

Inspect the returned report even if the scope is blocked. `has_failures()`
covers refused emissions, notification failures and missed forwarding.
Suspension preserves the original receiver's eligibility rules. Retirement
ends that scope. A settlement access error remains an explicit error.

Return `Complete` when the projection is current. A failed write returns
`Refused` with the command still delivered. With required settlement, the
scope cancels the affected input tail, fences dependent input and refuses new
emissions with `CheckpointBlocked`. With independent readout settlement, the
output stays outstanding while input and FIFO delivery continue.

A genuine input, dependency recovery or reconstruction can offer
`ProjectOnly`. A refused readout requests no frame of its own. Idle, repaint
and animation alone do not retry either kind of projection.

The framework checks the receiving window, screen entry and mount. It fixes
the eligible set of commands at the start of the checkpoint. Default limits
are 256 queued commands, 65,536 charged bytes per payload and 262,144 aggregate
queued bytes. A receiver can settle up to 64 commands within the window's
shared budget of 64 per attempt. When that budget runs out, ordinary pacing
continues the backlog and preserves valid dependent input. An outstanding
readout still reports `ProjectionRefused` while that backlog continues.

Fixed `Copy` commands need no application metering. Owned resource-bearing
payloads use `with_payload_cost` and a truthful conservative additional charge.
`try_emit` returns the original unadmitted payload on refusal.
`QueuedNotificationUnavailable` still means admission, so sending it again
would duplicate accepted work. Callback emission records bounded outcomes for
the live receiver. Receipt counters distinguish `Exact` from `AtLeast`.
The example still uses checked arithmetic for its application count.

For a subject change, settle or intentionally cancel old work, retire the old
intake and subject-bound descendants, then bind fresh. Weak emitters name only
their original scope. Suspension is not destruction, and `on_leave` is not a
universal subject destructor.

### Trace a failed projection

The counter starts at 7 and has one accepted increment. The first label write
fails. Once the view can accept the write, the next eligible checkpoint
projects the same count.

| Opportunity | Count | Label | Reducer calls | Projector calls | `delivered` | Remaining state |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Increment runs, checked write is refused | 8 | 7 | 1 | 1 | 1 | `ProjectionRefused` |
| A later eligible retry writes 8 | 8 | 8 | 0 | 1 | 0 | `Complete` |

If another click runs before recovery, the next successful write shows 9.
The receiver has no saved copy of the old caption to replay.

`Pending` reports queued work when there is no outstanding refusal. A live
scope with an outstanding projection reports `ProjectionRefused` even when
no retry was offered. `Retired` takes precedence when the original scope ends.
Rebinding a replacement view cannot rescue a callback from the previous one.

Run the application-level checks from the same checkout.

~~~sh
cargo test --locked --lib local_commands_tests
~~~

The [adapter test](../../src/tests/app/local_commands_tests.rs#L409) covers
no tree, changed and equal writes, and the original wrong-tree error.
The [counter test](../../src/tests/app/local_commands_tests.rs#L849) removes
the first label. Both counters increment and both Escape edges reach the
normal input path in the same batch. Escape down dismisses the focused
button's navigation cue and Escape up reaches the Screen. A fresh click
works while the label is absent. Recovery shows the latest value without
another increment.
The [required editor test](../../src/tests/app/local_commands_tests.rs#L910)
refuses the field replacement itself and cancels the dependent input.
The [editor recovery test](../../src/tests/app/local_commands_tests.rs#L327)
lets the TextField replacement succeed and makes the Label write fail. After
recovery the Label updates and the already replaced field stays mounted and
keeps its current content. The same-batch Clear test verifies that the next
keystroke uses the cleared field.

## Source and qualification boundary

The earlier readout source-call, notifier and worker-handoff links were reviewed on
2026-12-28 at `f8d64fbfb774ea5434137f65146556d3c946545f` (`0.298.0-beta`).
The HAL-427 qualification at `4d81d69586ac587a6b1146673e68d9837a30dc71`
supplies the existing View routing, recovery and notifier-lifetime results.
That explanatory update verified source excerpts and links. The editable
form addition has its own `0.300.0-beta` source qualification on 2026-12-29,
described above; it is not included in those earlier receipts. The earlier
explicit-command results below keep their own revisions.

The examples use the **binding**
[HAL-425F checked projection contract](../specs/SPEC-HAL-425F-Ordinary-Application-Local-Command-Intake.md#912-dec-425f-checked---report-checked-widget-projection).
See [`LocalCommandProjection::checked`](../../src/model/local_commands.rs#L494)
for the adapter and [`settle_readout_with`](../../src/model/local_commands.rs#L958)
for independent readouts under [HAL-425F §9.1.3](../specs/SPEC-HAL-425F-Ordinary-Application-Local-Command-Intake.md#913-dec-425f-readout---independent-output-2026-12-27).
The counter's arithmetic policy belongs to the
[example](../../examples/hello_world.rs).

The `0.295.0-beta` source checkout was checked with default features on
2026-12-27. The three example targets and the routed independent-readout
and required-editor cases passed.

The checked projection examples were qualified at `0.293.0-beta` in
`ca6fa32e51f9cd53891c41c1d9ccb6d1631d3721`.

On 2026-12-26, the three earlier `0.292.0-beta` examples at the revision
in the header passed `cargo check --locked` and all 25 selected application
tests on macOS arm64. The failure and lifetime exercises at
`b6945ecbf40837cd08723d8a7588f087657851c2` also used `0.292.0-beta`.
The [application tests](../../src/tests/app/local_commands_tests.rs) routed
clicks through the ordinary input path and checked the retained counts,
the two command orders and Clear followed by typing and Submit. They also
verified that a blocked projection can recover without a second reduction.

The [public module](../../src/model/local_commands.rs) owns intake, limits and
receipts.
These checks cover the source and routed application behavior. Platform input
and physical display were outside their scope. Managed actions retain their
existing provider, request and subject checks.

Use required settlement to [move through a three-step review](application-structure.md#keep-one-screen-while-the-user-moves-through-steps)
or [switch documents while an edit is pending](document-workspace.md).
