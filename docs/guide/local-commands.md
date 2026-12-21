---
doc-id: halcyon-guide-local-commands
class: first-class
authority: explanatory-non-binding
halcyon-revision: 560d403bc4d4ed264e66407becd82e273ad8bd2b
verified-at: 2026-12-21
governing-specs:
  - SPEC-HAL-407
  - SPEC-HAL-409
  - SPEC-HAL-410
  - SPEC-HAL-425F
---

# Local commands in an ordinary application

This page accompanies the **0.288.0-beta source candidate** based on the revision
above. The local-command API is added by this candidate; the base commit alone
and older published packages do not provide it. Use the complete source checkout
containing this module and its matching examples. No registry publication is
implied.

Start with [Hello World](../../examples/hello_world.rs) for a counter, or
[local_commands](../../examples/local_commands.rs) for two independent counters
and an editor with Submit and Clear. Both are complete ordinary App/Screen
programs using public imports. From that checkout's root:

```text
cargo run --locked --example hello_world
cargo run --locked --example local_commands
```

The examples own their application state and retained handles. They use the
ordinary Screen lifecycle, intrinsic layout, Button callbacks, FormBinder value
slots and checked widget setters. They require no application-written shared
pending queue, second Screen trait or registration mechanism.

## Connect a callback to its receiving component

Store `LocalCommands<C>` alongside the component's model. Fixed `Copy` commands
use `LocalCommands::new()`; a command needs no `Default` or `Debug` implementation.
During actual Screen construction, bind it with
`ScreenFrameContext::bind_local_commands`, or use `bind_local_commands_to` with
the component's checked mounted handle. The corresponding operations are also
available during ordinary `ScreenContext` settlement.

Binding returns a `LocalCommandEmitter<C>`. Give the Button
`emitter.callback(command)` for a fixed command, or map an immutable callback
input with `emitter.emit(owned_command)`. The callback captures emission authority
only; the model and tree stay with their existing owners.

The receiver and its weak, cloneable emitters are UI-local. An emitter names one
original receiving scope. Removing its anchor, retiring its entry or closing its
window does not redirect an old emitter to a successor. Manually assembled
contexts without the actual containing owner refuse binding. The ordinary
pre-mount flush has no binding yet; the examples use the absence of their
retained output to distinguish that initial state from a later access refusal.

## Reduce and project at ordinary settlement

Forward each participating component's settlement once from
`Screen::flush_pending_actions`. Call `commands.settle(cx, reducer)` there.
`LocalCommandWork::Command(C)` transfers one accepted command to application
code. The application applies its domain rule and projects required current
output through the supplied live context. Return `LocalCommandProjection::Complete`
only when that required projection is current.

Hello World uses checked addition and `WidgetTree::set_label_text`. The two
counters have separate intakes and retained labels. Equal Label text creates no
new retained work through the existing setter. Neither example reconstructs its
Screen to update a count.

For editor commands, first take preceding FormBinder values, finish that borrow,
and apply them to the model. Then settle commands. The editor example projects
Clear through `set_text_field_text` before later input is interpreted; Submit
reads the preceding current model value. A registered composite editor instead
uses `ScreenContext::with_composite_editors` and its qualified owner transaction.
An internal child handle does not grant that authority.

If required projection refuses after the domain operation changed state, return
`Refused`. The operation is not replayed. That scope blocks new emission and
dependent input until a genuine later checkpoint can retry
`LocalCommandWork::ProjectOnly`. Retry the outstanding projection there, without
reapplying the command. No extra `Screen::update` or periodic retry is required.
Budget exhaustion preserves valid pending input; projection refusal cancels the
dependent current tail. Independently eligible owners retain their input.

## Bound work and observe refusal

Default limits are 256 queued commands, 65,536 charged bytes per payload,
262,144 aggregate queued bytes and 64 items per settlement. The existing App
owner shares a 64-command budget across an actual window attempt. Eligible
backlog continues through the ordinary display-rate pacer, without manufacturing
Paint, Layout or one Forced render per message.

For owned payloads, `with_payload_cost` takes checked limits and a plain function
returning a conservative additional retained-resource charge. Include retained
capacity and attributable shared resources; `size_of` alone does not measure a
String or a resource graph. Unknown cost or overflow refuses admission.

`try_emit` returns the original unadmitted payload and a typed reason on refusal.
`QueuedNotificationUnavailable` still means the command was admitted.
`emit` and `callback` record their bounded outcomes for the owner. Observe the
receipt returned by settlement, `take_report`, or retirement; do not silently
discard capacity refusal. Exact counters become explicitly lower-bounded if
their precision is exhausted. No receipt is a domain-success acknowledgment.

For an explicit subject change, settle or cancel the old subject's work, call
`retire`, and retire the actual subject-bound field and callback descendants.
Bind fresh intakes and value slots for the new subject. The Screen, outer form
and scroll content may survive. `on_leave` is not a universal subject destructor,
and an old emitter or value writer must never become the new subject's producer.

## Source and qualification boundaries

The [public module](../../src/model/local_commands.rs) owns intake, limits and
receipts. [Application owner tests](../../src/tests/app/local_commands_tests.rs)
exercise the same public example through actual raw intake, checked projection,
retarget, modal participation, shared budgets and the real UI-thread loop.
The governing contract is [HAL-425F](../specs/SPEC-HAL-425F-Ordinary-Application-Local-Command-Intake.md).
Managed semantic operations keep their separate provider/request/subject owner;
a genuinely local command does not bypass that qualification.
