---
doc-id: halcyon-guide-inspector
class: first-class
authority: explanatory-non-binding
halcyon-revision: f04af7f3f550f0f93dc31d3978cb20e5d761dec9
verified-at: 2026-12-27
governing-specs:
  - SPEC-HAL-328
  - SPEC-HAL-354
  - SPEC-HAL-407
  - SPEC-HAL-425F
  - SPEC-HAL-426
  - SPEC-HAL-427
---

# Follow one widget update

You pressed **Click me**. The count looks wrong. Start with the question
you can answer from the UI. Did the screen write a new caption to the
label, and did Halcyon paint it?

The application owns the counter and chooses its caption. Halcyon owns
the mounted label. The Inspector observes that label as the screen
updates it. You can try this with the [existing counter](../../examples/hello_world.rs)
without editing it.

## Watch a click

Use the native `0.298.0-beta` source checkout for the View-based counter.
The Inspector is optional. The earlier `0.297.0-beta` proof remains
bound to the revision above. Run from the repository root.

~~~sh
cargo run --locked --example hello_world --features inspector
~~~

1. Move the pointer over **Click me**. Press **Control + Shift + I**.
   The panel opens on the button. Without a hovered widget it tries
   the focused widget and then the root.
2. Press **Control + Shift + J** to advance to the label below the button.
   **Control + Shift + K** moves back. The greeting is a different label.
3. Press **Control + Shift + P**. Check that the display reads `Clicks: 0`.
   Moving the pointer leaves the selection on the label.
4. Click **Click me** once. Look for `Clicks: 1`, a changed label text,
   and a completed readout command. Click again to see `Clicks: 2`.
5. Press **Control + Shift + I** to close the panel.

Use **Control + Shift + U** to select the widget under the pointer.
A label that never receives pointer input is still reachable through
J and K. Changing the selection turns the preview off. The panel shows
a widget ID and, when available, a parent ID and geometry. An unrecognized
type appears as `Widget`. The Inspector omits the outline when it cannot
establish a safe position for it.

The chords use Control even on macOS. Leave keyboard capture and
dismiss open menus or modal editors before using the panel.
An application binding or a shortcut intercepted by the host can take
precedence.

## What did the click do?

The panel keeps the most recent observation in each row. An unchanged
write can sit next to the last invalidation from an earlier change.
Read the rows independently. Use a receiver for the order of events.

| Question | What the counter demonstrates |
| --- | --- |
| Did the application deliver work? | The button enqueues a command. The View runs the counter's handler on delivery. The panel shows whether the write came from command delivery or a retry. |
| Did the output change? | The View reads its source and calls the existing checked `set_label_text`. A changed caption replaces the stored text. An equal caption keeps the existing value. |
| What did the change request? | Changing label text requests layout, which also requires paint. A changed progress value only requests paint. |
| Did the projection finish? | Both an equal write and a changed write can yield `Complete`. That result describes the callback's view update. |
| What actually ran? | Layout reports and fresh local paint have separate observations. Several writes can share a single layout or paint. A retained fragment can be reused. |

A refused projection can be retried. In the counter, `ProjectOnly` calls
the projection with the current number and skips the increment. Seeing two
projection attempts therefore does not imply two clicks. Follow the
[failed projection walkthrough](local-commands.md#trace-a-failed-projection)
to see how the two delivery policies differ.

Compare the [task planner footer](../../examples/todo/views/footer.rs).
When the completion fraction changes, `set_progress_value` can request
paint alone. A change to the caption beside it can also request layout.
Watching the bar tells you nothing about the caption's setter. Each
subscription follows one mounted widget.

The [editor example](../../examples/local_commands.rs) can write its
draft summary during a flush even when no command ran. A receiver can
then see `Unchanged` with `work: None`. The setter ran. The text was
already current. No invalidation was requested by that write.

A widget watch has no evidence about application operations that never
reach the widget. If the panel reports local paint and the screen still
looks wrong, continue with [frame diagnosis](diagnosing-a-frame.md).
Local paint alone cannot establish that the GPU presented a frame.

## Read observations without the panel

The `halcyon::core::inspector` module lets a worker read observations
for your own terminal log. This focused excerpt comes from the
[complete runnable Rustdoc example](../../src/core/inspector/mod.rs).
Run that example from the source checkout.

~~~sh
cargo test --locked -p halcyon-rs --features inspector --doc inspector
~~~

`label` is a typed handle to the label already mounted in `tree`. The
handle identifies that installation. The tree keeps the widget. Register
once where you have the handle and mutable access to the tree, and keep
the returned receiver.

~~~rust
let mut inspector = tree.inspector();
let watch = inspector.watch(&label)?;
inspector.set_enabled(true);
~~~

The example propagates registration errors with `?`. In a screen,
handle the error at the registration site and keep ordinary input
working. The control borrow ends after its last use. The receiver can move to
another thread. Application updates continue through the usual setters.
There is no need to open a panel for this watch.

- `watch.try_recv()` returns the oldest pending `InspectorEvent`.
  Handle `WatchReceiveError::Empty` by returning to your other work.
  Avoid spinning on an empty queue.
- `WatchReceiveError::Disconnected` means the stream has ended and its
  queue is drained. Replacing a widget ends the old subscription even if
  the new widget has the same ID. Register with its new handle deliberately.
- Each tree admits up to 32 live external watches. The 33rd returns
  `WatchError::Capacity`. Drop a receiver before registering another.
  `WatchError::Access` exposes the underlying handle error.
- Each watch holds 128 events. A full queue discards new arrivals for
  that reader. Check `watch.dropped()` for the cumulative loss. Sequence
  numbers also cover other observations in the tree, so gaps alone
  cannot establish loss.

Match `event.observation` to distinguish the checked property outcome,
invalidation, work completion, layout and local paint. Match
`event.work` by its ID to connect a write to its callback's return.
Writes outside a local command callback have no work ID.
Use `event.target` within the originating tree.

An ordinary watch receives metadata. Choose `watch_values` explicitly
for a second receiver that also needs stored display output on successful
checked writes. It can see ordinary label, badge or readout text and
the stored progress value. Text previews preserve at most 96 UTF-8 bytes.
Use `DisplayText::is_truncated` before displaying a prefix as a complete
value. Text fields, images and refused inputs never contribute their
contents. Protect exported display values as you would the original data.

Calling `tree.inspector().set_enabled(false)` pauses recording for the
whole tree and closes its panel. Closing the panel with the keyboard
also pauses external watches. Records already queued are still available.
Resume with `set_enabled(true)` or by opening the panel. Dropping one
receiver leaves the others alone.

## Check a build

The Cargo feature decides whether Inspector code, state and controls
exist. A build that includes them starts with recording paused. You
can use an optimized build to investigate release behavior.

| Profile | Without `inspector` | With `inspector` |
| --- | --- | --- |
| Debug | Absent | Available, initially paused |
| Release | Absent | Available, initially paused |

For a native checkout, run either of these from the repository root.
The second command includes the Inspector.

~~~sh
cargo run --locked --example hello_world --release
cargo run --locked --example hello_world --release --features inspector
~~~

For a compiled check, use a POSIX shell, Python 3.8 or later and `nm`.
Keep the executables unstripped. The following commands assume Cargo's
default target directory and a native target without a file extension.
Copy each binary before the next build replaces it.

~~~sh
(
set -eu
proof=$(mktemp -d)
cargo build --locked -p halcyon-rs --example hello_world
cp target/debug/examples/hello_world "$proof/debug-off"
cargo build --locked -p halcyon-rs --example hello_world --features inspector
cp target/debug/examples/hello_world "$proof/debug-on"
cargo build --locked -p halcyon-rs --example hello_world --release
cp target/release/examples/hello_world "$proof/release-off"
cargo build --locked -p halcyon-rs --example hello_world --release --features inspector
cp target/release/examples/hello_world "$proof/release-on"
python3 tools/check_inspector.py "$proof/debug-off" "$proof/debug-on" "$proof/release-off" "$proof/release-on"
)
~~~

The [checker](../../tools/check_inspector.py) searches executable symbols
and panel text. It requires positive evidence in both enabled builds
and absence of the same evidence in both ordinary builds. Swapping the
first two arguments should make it fail. Keep the build commands with
the results. The checker cannot infer the selected Cargo profile.

[The build contract](../specs/SPEC-HAL-426-Retained-UI-Inspector.md)
also requires a source review. Check that conditional compilation removes
the state fields, call sites, argument evaluation and dependencies.
Binary comparisons alone cannot prove all of those properties.
Pausing recording leaves the tool compiled in. Use the ordinary build
to measure a baseline without Inspector code.

## What was checked

On the pinned macOS source checkout, the counter built in all four
configurations. The [public watch tests](../../tests/inspector.rs)
and the Rustdoc example exercised the receiver. The
[routed tests](../../src/core/app/inspector_tests.rs) delivered input
to the counter and editor, checked refusal and recovery, and inspected
the retained scene. The [GPU test](../../src/core/app/inspector_tests/gpu.rs)
compared the open and closed panel in a 440 × 260 offscreen target and
checked that the button remained visible. Desktop interaction and
physical presentation remain manual checks.
