---
doc-id: halcyon-guide-local-commands
class: first-class
authority: explanatory-non-binding
halcyon-revision: c336447e305656531bd3a5cd0d537ba1a3960822
verified-at: 2026-12-26
governing-specs:
  - SPEC-HAL-407
  - SPEC-HAL-409
  - SPEC-HAL-410
  - SPEC-HAL-425F
---

# Local commands in an ordinary application

This guide covers the **0.292.0-beta checkout candidate**. It adds
`LocalCommands::settle_with` to the source at the revision above. Use the
matching checkout. The base revision alone lacks the adapter and the guide
makes no registry publication claim.

Run these three programs from the checkout root in order.

| Step | Example | What it adds |
| --- | --- | --- |
| 1 | [Hello World](../../examples/hello_world.rs) | One weak callback, explicit counter state and checked retained output |
| 2 | [Command order](../../examples/command_order.rs) | Distinct commands whose accepted order changes the result |
| 3 | [Local commands](../../examples/local_commands.rs) | Two independent component scopes and an editor's values-before-command protocol |

~~~sh
cargo run --locked --example hello_world
cargo run --locked --example command_order
cargo run --locked --example local_commands
~~~

For a separate Cargo application, start with [Getting started](getting-started.md#current-source-your-first-native-application).
That source recipe copies the actual Hello World file. Its published 0.280 recipe
has a separate API and qualification scope.

## 1. Connect a click to a counter

Each click means “add one”, so the command can be the unit value `()`.
Hello World stores its application `Counter`, its `LocalCommands<()>` receiver
and the handle of its count Label. In `mount`, bind the receiver to the screen
and pass a weak emitter to the Button.

~~~rust
let increment = cx.bind_local_commands(&mut self.commands).expect("Hello World construction owner");
let button = Button::with_text("Click me").on_click(increment.callback(()));
~~~

The callback asks to enqueue a command. It needs no access to the counter,
the widget tree or a live screen context. Admission leaves the actual increment
to the screen.

In `flush_pending_actions`, Hello World first checks that the status Label has
mounted. Then it passes explicit state and two operations to `settle_with`.

~~~rust
let result = self
    .commands
    .settle_with(cx, &mut self.counter, Counter::increment, |counter, cx| counter.project(cx, status));
~~~

For each delivered command, `Counter::increment` applies checked addition and
`Counter::project` publishes the resulting text with `WidgetTree::set_label_text`.
An overflow keeps the last count and shows **Count limit reached**. The error
message can be fully displayed even though the increment failed.

The two callbacks solve a practical problem. If the count changes but the
Label cannot yet be updated, a later retry must show that same count without
adding one again. On recovery the receiver calls only `project`. An empty
checkpoint calls neither operation.

The screen checks `result` for new receipt failures and access errors. It uses
the same checked projection for a new failure message when the view is
available. An old message alone triggers no work. Equal captions add no
retained work and the original Label stays mounted.

## 2. Try Add1, Double and Reset in different orders

The [command_order source](../../examples/command_order.rs) uses an explicit
`Copy` enum and the same `settle_with` pattern. Start each sequence with Reset.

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

The two Counter instances in [local_commands](../../examples/local_commands.rs)
each own their count, receiver and retained output. Each binds with
`bind_local_commands_to` to its own checked container and forwards settlement
once. Increment and Reset remain ordered within that receiver. One counter
cannot drain the other's commands.

Each `Counter` keeps its receiver and widget handles alongside one `CounterState`.
The state holds the count and any failure message. Both callbacks use that
same state during settlement.

~~~rust
let result = self
    .commands
    .settle_with(cx, &mut self.state, CounterState::reduce, |state, cx| project_counter(cx, output, title, state));
~~~

`CounterState::reduce` increments the count or resets both fields.
`project_counter` reads the result and updates that counter's Label. The
adapter borrows the state only for this call and requires no framework trait,
`'static`, `Clone`, `Debug` or `Default` bound.

## 4. Editor values and the full projection-only protocol

The same example keeps Editor on the lower-level `settle` API to show
`Command` versus `ProjectOnly` explicitly. First it takes preceding FormBinder
output, finishes that storage borrow and applies the owned draft. Then it
settles Submit and Clear.

~~~rust
let result = commands.settle(cx, |work, cx| {
    match work {
        LocalCommandWork::Command(EditorCommand::Submit) => submitted.clone_from(draft),
        LocalCommandWork::Command(EditorCommand::Clear) => {
            draft.clear();
            *replace_field = true;
        }
        LocalCommandWork::ProjectOnly => {}
    }

    project_editor(cx, field.as_ref(), output.as_ref(), draft, submitted, replace_field, *failure)
});
~~~

Clear publishes the required TextField replacement before later input is
interpreted. Submit sees the current draft. Typing `ab`, clicking Clear and
then typing `x` leaves `x` in both the model and the editor. A registered composite
editor instead needs `ScreenContext::with_composite_editors` and its owning
transaction. An internal child handle does not grant that authority.

| Operation | When to use it |
| --- | --- |
| `settle_with(cx, state, reduce, project)` | Pass explicit state and let the adapter call only the projector on recovery |
| `settle(cx, callback)` | Inspect the complete `LocalCommandWork` protocol explicitly, as Editor does |

Both forms use the same receiver and settlement loop. They return the same
result and report and preserve the same ownership checks and budgets.

## Failure, retry and bounded work

Inspect the returned report even if the scope is blocked. `has_failures()`
covers refused emissions, notification failures and missed forwarding.
Suspension preserves the original receiver's eligibility rules. Retirement
ends that scope. A settlement access error remains an explicit error.

Return `Complete` only when the required projection is current. If the view
cannot be updated, return `Refused`. A delivered command stays delivered.
The affected scope blocks dependent input and refuses new emissions with
`CheckpointBlocked`. A later eligible input, recovery or reconstruction
checkpoint may offer `ProjectOnly`. Idle, repaint and animation alone do not
retry the projection.

The framework checks the receiving window, screen entry and mount. It fixes
the eligible set of commands at the start of the checkpoint. Default limits
are 256 queued commands, 65,536 charged bytes per payload and 262,144 aggregate
queued bytes. A receiver can settle up to 64 commands within the window's
shared budget of 64 per attempt. When that budget runs out, ordinary pacing
continues the backlog and preserves valid dependent input. A refused projection
instead cancels the affected remainder of the current input.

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

## Source and qualification boundary

On 2026-12-26 all three checkout examples passed `cargo check --locked`.
The [application tests](../../src/tests/app/local_commands_tests.rs) routed
clicks through the ordinary input path and checked the retained counts,
the two command orders and Clear followed by typing and Submit. They also
verified that a blocked projection can recover without a second reduction.

The [public module](../../src/model/local_commands.rs) owns intake, limits and
receipts. The governing contract is [HAL425F](../specs/SPEC-HAL-425F-Ordinary-Application-Local-Command-Intake.md).
These checks cover the source and routed application behavior. Platform input
and physical display were outside their scope. Managed actions retain their
existing provider, request and subject checks.
