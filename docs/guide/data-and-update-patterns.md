---
doc-id: halcyon-guide-data
class: first-class
authority: explanatory-non-binding
halcyon-revision: b3be05fcbd6bbb11d6750520991a1bacd3c1ccde
verified-at: 2026-07-24
governing-specs:
  - SPEC-HAL-002
  - SPEC-HAL-007
  - SPEC-HAL-031
  - SPEC-HAL-161
  - SPEC-HAL-162
  - SPEC-HAL-188
  - SPEC-HAL-263B
  - SPEC-HAL-354
  - SPEC-HAL-407
  - SPEC-HAL-408
  - SPEC-HAL-409
  - SPEC-HAL-410
  - SPEC-HAL-411
  - SPEC-HAL-414
  - SPEC-HAL-416
  - SPEC-HAL-425F
  - SPEC-HAL-427
---

# Data and Update Patterns

The numbered reference uses revision
`b3be05fcbd6bbb11d6750520991a1bacd3c1ccde`. The exercises identify their
own source revisions. The governing chain is SPEC-HAL-354's authority decision: "Data
producers own data publication. Halcyon exclusively owns when a frame is
admitted and which layout, scene, and renderer work that frame performs"
(INV-354-AUTH-1) [authority: binding — SPEC-HAL-354:54-55]. No async
mutation of UI state, ever [authority: binding — SPEC-HAL-002 §3.3].

## Do I need a message enum or a signal for every change?

No. Start by asking what would be lost if the next value replaced the
previous one. Two increments need two deliveries. Two temperatures
sampled before the next layout may need only the latest reading. A Save
command needs the latest editor contents **and** the fact that Save ran.

The following readout examples use the native `0.298.0-beta` checkout with
default features. The editable-form and shared-summary sections identify their
newer source scopes.
The earlier comparison at `b6945ecbf40837cd08723d8a7588f087657851c2`
was checked with `0.292.0-beta`.

Run each program from the checkout root and close its window before
starting the next one.

~~~sh
cargo run --locked --example hello_world
cargo run --locked --example signals
~~~

In [Hello World](../../examples/hello_world.rs), a View declares a button
handler and a label source. Each delivered activation retains its identity in the
receiving scope. Try [Add1 followed by Double](local-commands.md#2-try-add1-double-and-reset-in-different-orders)
to see why the order of distinct operations matters.

### Where does a label source get its value?

The state passed to `View::new` or `View::required` is the input to each
source. In Hello World that input is an ordinary `Counter`. The View gives
`Counter::increment` a mutable reference when it delivers a click. It gives
`Counter::text` a shared reference when it needs the caption.

Choose `View::new` for independent readouts. Use `View::required` when
later input depends on the displayed output, as in the
[three-step review](application-structure.md#keep-one-screen-while-the-user-moves-through-steps).

A source is an ordinary `Fn(&M) -> T`. It can read a field, call a method
or compute a result from several values. It can also read explicitly
captured application data. The source is stored during construction and
reads current state when called. Its initial result supplies the widget's
first property. Later calls use the same source and mounted control.

For Label text, the result has one fixed `T: Display + 'static` type.
A number, an owned `String` or a static string works. For text borrowed
from the particular model call, return an owned result through cloning or
formatting. The adapter retains no result borrowed from that model call.
See the actual [source signatures](../../src/core/composition/view.rs).

### When does the source run?

These are eligible opportunities for the receiving View and its live mount.
Queued work can be retired before delivery.

| Opportunity | Handler | Dynamic sources |
| --- | --- | --- |
| First mount | No click to handle | Once each, for initial properties |
| Delivered button activation | Once for that activation | After that handler |
| Delivered form Submit or captured Enter | Once, after pending field edits | After that handler |
| Admitted form value-only transfer | Apply each pending field edit once | Once after transfer if no command or recovery pass already covers it |
| Accepted explicit refresh, when delivered | No click handler | Read the latest state |
| Offered recovery after a refused output | No replay of the earlier handler | Read current state again |
| New command failure with configured model feedback | The command failure callback can update state | May show that feedback through the same sources |
| An idle frame, an unrelated view's command, layout or paint alone | No handler for this View | No source calls |

One pass can read every dynamic source in the receiving View. A handler
can leave a value unchanged and still cause its source to run. The checked
setter compares the result afterward. Equal text avoids replacement and
new layout work. Any formatting in the source has already happened, and
an equal write leaves previously requested work intact.

Keep display sources repeatable. Application operations, requests and state
changes belong to handlers or the application owner. If a computation is
expensive, keep an application-owned cached result beside all of its actual
inputs. View supplies neither field dependency discovery nor implicit
memoization. [The cost of an equal write](#is-an-equal-write-free) includes
the computations that precede the setter.

### Share a computed presentation value

Use the optional `halcyon::core::composition::Memoized` when several
outputs need the same expensive calculation and the application can supply
a complete, inexpensive key. Direct sources remain useful for simple reads
or calculations whose dependencies cannot be expressed safely.

The complete [Shared Summary example](../../examples/view_summary.rs) uses
the `0.301.0-beta` source checkout. Run
`cargo run --locked --example view_summary`. This is source guidance,
not a registry availability claim. `Batch` owns four immutable job sizes,
a completed prefix and an independent details choice. Inside its View
description, one helper supplies both outputs.

~~~rust
let summary = Memoized::new(|batch: &Batch| batch.completed, Batch::summarize);
view.label(summary.map(|summary| format!("{} of {} work units complete", summary.done, summary.total)));
view.progress(summary.map(Summary::progress));
~~~

The sizes are fixed for this model's lifetime, so the bounded completed
prefix covers every varying summary input. **Complete next** changes that
key. Its first activation displays 3 of 29 work units and progress 3/29.
**Toggle details** changes another label with the same key. Both summary
selectors still run, and the same snapshot supplies their values.

`new` evaluates nothing. Each `get` or mapped-source call extracts an
owned key and compares it with the one retained key. A miss computes once.
A hit returns the same `Rc` snapshot. `map` owns its source and runs
its selector on every request, including formatting. Old snapshots survive
if ordinary application code retains their `Rc`. A, B, A computes three
times. No Clone bound on the model, key or result is required.

Equal keys must mean interchangeable results for this entire instance.
Include source identity, data revisions, filter, date, locale and configuration
when they affect the calculation. A tuple can combine independent inputs.
Omitting one can display stale data. Construct inside the View description
for a fresh cache per installation. There is no dependency discovery,
implicit observation or promised speedup.

The [TODO Mounted summary](../../examples/todo/screens/home.rs#L868-L870) uses
`Planner::order_input_revision` for its own surviving Planner. That revision
covers committed data, filters and calendar changes. Selection, status and
unapplied drafts do not affect its counts. Its ordinary projection still
updates live selection and status captions.

A reused calculation says which inputs produced a number. It says nothing
about which mount received the complete projection. Every eligible pass
still calls the checked setters. A refused write can recover from the same
snapshot without repeating the command or calculation. Memoization sends no
refresh and certifies no display completion.

The 2026-12-29 native default-feature checks for this `0.301.0-beta`
candidate cover calculation counts, routed controls, temporary checked
refusal and recovery, fresh installation and TODO footer state. Use
`cargo test --locked -p halcyon-rs view_summary`,
`cargo test --locked --example view_summary` and
`cargo test --locked --example todo`. These are workload and state checks
on macOS arm64, not latency measurements or physical presentation evidence.
Earlier form and readout records below keep their own source scopes.

### Refresh a reading shared by two views

Run the complete [Independent Views example](../../examples/independent_views.rs)
from the checkout root.

~~~sh
cargo run --locked --example independent_views
~~~

The host `IndependentViews` keeps `View<Publisher>` and `View<Readout>`.
`Publisher` advances application data. `Readout` keeps a shared reading
and its own `show_remaining` choice. `TOTAL` is four. Its declaration
uses the same reading in a detail caption, a second label and a fraction.
This excerpt is inside the Readout construction's `|view|` closure.

~~~rust
view.label(Readout::detail);
view.label(|model| format!("Steps: {} / {TOTAL}", model.reading.get()));
view.progress(|model| model.reading.get() as f32 / TOTAL as f32);
~~~

`Readout::detail` chooses Completed or Remaining. The local **Toggle details**
handler changes only `show_remaining`. The progress source returns `f32`
through `Fn(&M) -> f32`, using the ordinary determinate ProgressBar clamp.
On **Toggle details**, the Steps string and fraction can remain equal.
Those sources still run in that View's pass. A peer refresh requested by
another view's handler is its own delivery to the receiving View.

The example's application shares its reading through `Rc<Cell<u32>>`.
Its `receiver` is an `Rc<RefCell<Option<ViewNotifier>>>` slot where the
UI owner keeps the Readout's current notifier. These wrappers are choices
for this sample's shared data. A simple model such as Counter needs none
of them. `View` is in the prelude. The notifier's public path is
`halcyon::core::composition::ViewNotifier`.

Following the Readout's `View::new` call, `on_mount` publishes a fresh
notifier after successful construction.

~~~rust
.on_mount({
    let receiver = receiver.clone();

    move |notifier| *receiver.borrow_mut() = Some(notifier)
});
~~~

`Publisher::advance` publishes the reading before asking that view to read
it. The cloned notifier leaves the slot's borrow before `refresh` runs.
Here is the complete method in `impl Publisher`.

~~~rust
fn advance(&mut self) {
    self.reading.set((self.reading.get() + 1).min(TOTAL));

    // Publish the current reading to the application's UI-local owner
    // before explicitly requesting work from the other view.
    let receiver = self.receiver.borrow().clone();
    self.failure = match receiver {
        Some(receiver) if receiver.refresh().is_ok() => None,
        _ => Some("Readout refresh unavailable"),
    };
}
~~~

`refresh()` is UI-thread local and queues bounded work for that original
mount. It returns `Result<LocalCommandAdmission, LocalCommandRefusal>`.
Both `Queued` and `QueuedNotificationUnavailable` mean the intake accepted
the refresh. In the latter case the owner notification failed, the work
is still queued and the receipt exposes the failure. Resending it would
add another refresh. Neither success value certifies completed output.

A notifier retires with its mount and never follows a replacement.
Successful reconstruction publishes a fresh notifier through `on_mount`.
A delivered refresh and display recovery run no click handler. A newly
failing receipt can still call configured `on_command_failure` once at
lawful live settlement. That callback can update model feedback. A refused
output alone does not call it or permit an immediate repeat of the failed
write. [Local commands](local-commands.md#failure-retry-and-bounded-work)
explains the existing eligibility and recovery rules.

The containing Screen forwards the ordinary flush once to each mounted
View. This method is in `impl Screen for IndependentViews` in the same
example.

~~~rust
fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
    self.publisher.flush_pending_actions(cx);
    self.readout.flush_pending_actions(cx);
}
~~~

For worker results, [validate the application result before requesting a
readout refresh](background-jobs.md#update-a-declarative-readout).

### What about a field the user edits?

Use `View::form` for an ordinary editable draft. The complete
[Message form](../../examples/view_form.rs) uses the source checkout's
`0.300.0-beta` API. Its 2026-12-29 checks used native default features on
macOS arm64 (`aarch64-apple-darwin`); the Inspector witness separately enabled
`inspector`. Run
`cargo run --locked --example view_form` from the checkout root.
This is source guidance, not a claim that this version is on the registry.

`Message` owns the draft, last submitted text and status. Inside its
`message_view` description, the field source borrows the current draft;
the edit handler receives an owned replacement. Submit and captured Enter
use the same application method:

~~~rust
view.text_field(|m| &m.draft, |m, text| m.draft = text).on_submit(Message::submit);
view.button("Submit").on_click(Message::submit);
view.button("Clear").on_click(|m| m.draft.clear());
~~~

The field is declared immediately; omitting `on_submit` keeps ordinary
TextField behavior. The form also supports layout, literal text, buttons,
dynamic labels and determinate progress. Its borrowed field source has
the shape `for<'a> Fn(&'a M) -> &'a str`; unlike a Label's fixed Display
result, it can borrow text directly from that model call. No model clone
or widget-held model reference is needed.

At eligible settlement, the form takes the last pending owned value from
each field, ends the binding borrow, then applies edits in field order
before delivering commands. Several edits to one field can coalesce;
different fields have separate slots. An empty string is a value. A
value-only edit projects once without inventing a command. An empty
checkpoint or unrelated view's work runs no sources. The model stays the
source if other code independently changes the mounted field.

Try typing `ab`, then Submit. Both readouts show `ab`. Clear empties only
the draft. Submit now shows **Enter a message before submitting** and keeps
the last accepted message. Type a repaired draft and press Enter while
the field has keyboard capture: submission accepts it. This validation is
`Message::submit`'s application policy, distinct from input admission or
successful presentation.

`View::form` always selects Required projection. Its checked field write
preserves caret and selection when document bytes are equal; changed text
uses the ordinary silent replacement. A refused write still attempts peer
outputs, retains the required input fence and reports the original cause.
Recovery projects the current model without repeating an edit, Submit or
Clear. Idle frames do not retry. `on_field_error` on the form description
observes a `ViewFieldError` with the field index and original access error;
`View::on_error` retains other failures, including a missing tree. Without
an observer, the ordinary diagnostic is visible without tracing setup.
See [the form's failure path](local-commands.md#editable-drafts-with-viewform).

For custom field chrome, feedback attached to a `FormField`, other widget
types or explicit editor transactions, keep the complete
[Form Field example](../../examples/form_field.rs) and its
[validation walkthrough](#current-source-show-validation-beside-a-retained-field).
Its Screen owns a `FormBinder`, takes preceding values, ends that borrow
and then handles Save. The [explicit editor](../../examples/local_commands.rs)
also remains available; this form API does not replace those owners.

The editable path is governed by [HAL-427 §8](../specs/SPEC-HAL-427-Declarative-View-Composition-and-State-Projection.md#8-editable-forms-in-a-view-2026-12-29).
Its current-source checks are `cargo test --locked --example view_form`
and the mounted `view_form` tests in
[the existing application owner](../../src/tests/app/local_commands_tests/view_form_tests.rs).
These native default-feature tests cover routed edits, ordering, retained
identity, refusal and recovery. Feature-enabled Inspector checks separately
observe actual properties and work. These are owner tests, not physical
keyboard, window or browser qualification.

The earlier readout walkthrough was source-reviewed on 2026-12-28 at
`f8d64fbfb774ea5434137f65146556d3c946545f` (`0.298.0-beta`). The HAL-427
qualification at `4d81d69586ac587a6b1146673e68d9837a30dc71` includes
`view_effects_follow_checked_setters_with_no_idle_or_peer_work`,
`view_recovers_checked_lease_refusal_before_the_next_routed_click` and
`view_notifiers_retire_with_their_own_roots_and_remount_fresh` in the
[owner tests](../../src/tests/app/local_commands_tests/view_tests.rs).
The [Inspector tests](../../src/core/app/inspector_tests.rs) and
[offscreen GPU test](../../src/core/app/inspector_tests/gpu.rs) retain that
same qualification scope. This prose update checks source, excerpts and
links. The earlier signal, form and numbered-reference evidence keeps
its original dates and revisions.

### What does the signal example add?

In [Signals](../../examples/signals.rs), press Up, Up, Down. Expect the
count to end at 1, the parity at Odd and the bar at 1/20. Find the
three places where the work happens.

1. [The screen](../../examples/signals.rs#L141-L154) computes **three**
   strings from one count and calls `set` on three separate handles.
   It creates those handles in `on_enter`. The store never derives
   evenness from the counter on its own.
2. [The custom label](../../examples/signals.rs#L77-L96) calls
   `cx.watch(self.signal)` during layout. It caches the returned string,
   measures it and later paints that same string. An ordinary
   `SignalStore::get` only clones the current value. It records no dependency.
3. [The store](../../src/model/signal_store.rs#L113-L186) compares
   values. A change queues its subscribers' node IDs. The
   [native frame loop](../../src/core/app/run.rs#L2385-L2390) drains
   them and marks layout dirty. The store itself never wakes a window
   or executes a computation in response to a read.

**Try a change.** In `SignalsDemoScreen::handle_input` change only
the Up branch from `model.count += 1` to `model.count += 2`. Start at
zero and press Up once. Count and bar should show 2. Parity is still
Even. Its string was computed and compared, yet that equal write added
no dirty node. A parent layout or another change can still visit the
label. This distinction matters when the expensive part is formatting
or scanning a dataset before the setter runs.

### Is an equal write free?

Start with a [progress bar](../../src/core/widget_tree/typed_access.rs) at
`0.75`. Apply the first two writes in order. Then replace the bar in
the same tree and try the old handle once more.

| Requested | Effective value | Result of this write |
| ---: | ---: | --- |
| 1.25 | 1.0 | `Ok(true)` and paint invalidation |
| 2.0 | 1.0 | `Ok(false)` with no additional invalidation |
| 1.0 after the bar has been replaced | No write through the old handle | `Err(WidgetAccessError::RetiredMount)` |

The bar clamps before comparison. The tree validates access before
either operation. In particular, two inputs outside the range can be
equivalent, while a stale handle cannot be made valid by supplying
the same number. Reject invalid readings in the application if needed.
A floating-point NaN compares unequal even to itself.

Now inspect `Mounted::project` in the [task summary](../../examples/todo/screens/home.rs#L213-L238).
In the `0.301.0-beta` source it obtains counts and matches through
the [explicit shared calculation](#share-a-computed-presentation-value).
The [planner's scans](../../examples/todo/model/mod.rs#L360-L373) run on a
key miss. An equal setter cannot recover work already spent on a miss,
key extraction or formatting in a selector.

A selection alone changes the footer while leaving both counts intact.
A filter can change the matching count without changing the total.
A different day can change the overdue count with no task edit.
Distinguish “which inputs produced this number?” from “which mount
received the complete projection?”. For the latter, record the
revision only [after all required writes succeed](#extract-a-reusable-readout).
Invalidate that record when replacing the view. A single flag set
before either operation can suppress a necessary retry.

~~~sh
cargo test --locked --lib hal407_progress_projection_
cargo test --locked --test typed_widget_access_tests
~~~

The first command checks clamping and paint. The second includes
independent readouts and progress bars, same-type replacement and
retirement. The two counter examples compiled, including the edited
Up branch in a separate consumer. The keyboard walkthrough is manual.

### Choose the smallest connection that preserves the information

| What crosses the boundary | Use | Watch for |
| --- | --- | --- |
| A View's state and repeatable display output | [`View::new` or `View::required` with sources](#where-does-a-label-source-get-its-value) | Sources can compute again even when the checked result is equal. |
| Application data published at the UI owner | [A mounted View's explicit notifier](#refresh-a-reading-shared-by-two-views) | Publish first, then request bounded refresh. Keep admission distinct from completion. |
| An ordinary text draft, Submit and derived output | [`View::form`](#what-about-a-field-the-user-edits) | Pending owned edits apply before commands; required recovery does not repeat either. |
| A known label or fill fraction | [A typed handle and a checked setter](#follow-one-write) | Capture a new handle when its mount changes. |
| Ordered user operations | [Local commands](local-commands.md) | Check delivery separately from the business outcome. |
| Custom fields or explicit editor transactions | [Form values](#current-source-receive-owned-form-values) | Consume the field values before the dependent action. |
| A custom widget measuring a shared value | [`LayoutContext::watch`](../../src/core/widget/mod.rs#L230-L247) | Keep a `SignalHandle` with its creating store. Its numeric ID and type alone cannot detect another store with the same slot. |
| A worker's reply | [Owned results and a wake](background-jobs.md) | Scope, request identity and cancellation still belong to the application. |
| A cross-window notification | [Window communication](multi-window-editors.md) | `Screen::handle_signal` receives a routed envelope. It is separate from watching a value. |
| Many changing rows | [A virtualized view](tabular-and-hierarchical-views.md#what-if-one-cell-changes-in-a-hundred-thousand-rows) | Determine whether membership or ordering changed. |

The signal example also uses a `FormBinder` for the buttons. The keyboard
path above isolates the read and invalidation mechanism. A subscription
cannot replace an ordered command log. The store may queue the same node
more than once and supplies no meaningful delivery order for those IDs.

Run `cargo test --locked --lib signal_store::tests` to check equality,
multiple subscribers and removal. This is implemented behavior.
[HAL-031](../specs/SPEC-HAL-031-Reactive-Signals.md) is a draft.
The later numbered reference in this chapter retains its earlier pin.

## Current source: native asynchronous analysis

**Availability: unreleased native source example, added on 2026-12-05.** The
complete [Async Analysis application](../../examples/async_analysis/README.md)
runs with `cargo run --locked --example async_analysis`. It uses the current
native `UiWakeHandle` and retained-window APIs, which are not claimed for the
published `0.274.0-beta` package or for a browser entry. The revision-pinned
historical sections below keep their original evidence scope.

The UI-thread application owns the committed document and two independent
job results. Each native view has its own preview lifetime. TextArea
emits owned text through FormBinder. Two fixed workers analyze immutable snapshots, publish
fixed-size completions through a bounded private ingress, then request the
ordinary wake-only notification. Post-route settlement checks request, owner,
revision, cancellation and retirement before retained typed projection. A wake
or SignalBus enqueue is not result admission. Closing/reopening a view retires
its preview without discarding document-owned jobs. The README documents the
limits on outstanding work and the exact UTF-8 counting rules. The example tests exercise refusals, races and actual public
lifecycle-checked signal delivery.

At `5f1c38f78852888c7eea8f768f7defa51c2b7fe0`, Async Analysis passes its
chosen readout strings to `set_label_text`. The application still decides
which completion to accept. Equal text leaves the mounted readout alone.
A retired readout refuses the update without undoing admission or preventing
later live readouts from updating in the same pass.

[Trace a late result and a canceled request](background-jobs.md) in the current native example.

A request lease remains occupied until both model admission and worker terminal
publication have completed. Model registration marks command acceptance. A later
dispatch failure belongs to that accepted ticket. An independently submitted
job keeps its own outcome.

## Current source: update a mounted widget

Start with the complete [Hello World counter](../../examples/hello_world.rs)
in the [`0.298.0-beta` checkout for Learn by building](index.md#learn-by-building).
Run the example from the checkout root. The [form exercise](#current-source-show-validation-beside-a-retained-field)
uses the same checkout.
Earlier TextField and editor material retains its own
`3b3af11f4ccee84d1b92a55609d9801162b5c64d` scope. The historical
`0.274.0-beta` package predates these checked updates. For a published
dependency, follow the [separate registry recipe](getting-started.md#published-package-native-and-web).

~~~sh
cargo run --locked --example hello_world
~~~

Click **Click me** in the [counter source](../../examples/hello_world.rs).
Its View declares the Button's handler and the Label's source.

~~~rust
view.button("Click me").on_click(Counter::increment);
view.label(Counter::text);
~~~

The tree owns the controls. View keeps the checked identity of each dynamic
output from construction and uses that identity at the ordinary checkpoint.

### Follow one write

A delivered click runs `Counter::increment` once. The View reads
`Counter::text` and calls `WidgetTree::set_label_text` for the mounted
Label. The same checked owner handles a manually captured Label in a custom
Screen. Inspect the write in the [Inspector walkthrough](inspector.md).

| Result of `set_label_text` | Effect | Projection outcome |
| --- | --- | --- |
| `Ok(true)` | Text changed. Local layout and paint become dirty. | `Complete` |
| `Ok(false)` | The label already has the text. | `Complete` |
| `Err(error)` | The checked write was refused. | Preserve the original access error and return `Refused`. |

For a custom Screen that chooses explicit callbacks, use the
[checked projection adapter](../../src/model/local_commands.rs). It borrows
the tree for one write and reports the original error to the caller.
An independent refusal preserves the latest state for a later recovery.
Use required settlement for a write that affects later input, such as
clearing an editor before the next character. [Local commands](local-commands.md#trace-a-failed-projection)
traces that recovery.

The setter accepts a borrowed `&str` or an owned `String`. It copies
borrowed text only on change. An owned string can move into the label.
Equal text preserves an active selection. Changed text follows the
label's normal selection reset. Invalidation records work for the
existing frame path. The setter itself requests no frame.

Choose an operation by what the property changes. In the
[TODO footer](../../examples/todo/views/footer.rs#L88-L109), four numeric
readouts use `set_readout_value` because new text can change measured width.
`set_progress_value` updates the fill inside the bar. A changed effective
fraction needs paint only. The footer keeps its eight handles between updates.

The following operations are **implemented**. Their contracts are **binding**.

- [HAL-407](../specs/SPEC-HAL-407-Typed-Widget-Access-and-Mutation.md) covers the
  [checked setters](../../src/core/widget_tree/typed_access.rs) named
  `set_label_text`, `set_readout_label`, `set_readout_value` and `set_progress_value`.
- [HAL-425F](../specs/SPEC-HAL-425F-Ordinary-Application-Local-Command-Intake.md) covers
  [independent readout settlement](../../src/model/local_commands.rs#L958) and
  [required settlement](../../src/model/local_commands.rs#L824).

### Choose the right update for an editor

For a mounted ordinary TextField, use `set_text_field_text` with the value the
application has already chosen. It compares the bytes the field can hold.
For example, a field with a three-byte UTF-8 limit that already holds `é`
keeps its text and selection if asked to show `éλ`. Only `é` fits, so the call
returns `Ok(false)`. A changed effective value returns `Ok(true)`, uses the
normal programmatic replacement, and invalidates layout. It does not fire a
user edit callback. The direct `TextField::set_text` setter retains its
existing reset behavior even for identical text.

In [Experiment Editors](multi-window-editors.md#three-different-kinds-of-state),
the Screen passes its own draft name to the field. The operation does not choose
between the local draft and the shared committed record. An internal TextField
owned by a composite editor still requires that editor's qualified owner
operation.

For other properties or a custom Widget, use `update_widget` and explicitly
report the effects. Use `invalidate_paint` for a known paint-only change.
Use `invalidate_paint_subtree` or `invalidate_layout_subtree` when descendants
inherit the affected property. The collector starts empty and applies the
reported effects after the widget borrow ends, even if the application
returns an inner `Err` or unwinds. It supplies no rollback and does not infer
a setter's effects.

Read owned observations with `tree.read_widget(&handle, |label| label.text.clone())`.
Neither a read nor an update can return a reference into the widget. Read/no-op
operations preserve existing clean output and hit-test caches. Public item
contracts live beside [WidgetTree's typed access implementation](../../src/core/widget_tree/typed_access.rs).

`WidgetHandle<dyn Widget>` supports heterogeneous storage through `handle.erase()`;
`typed_widget_handle::<Label>` performs checked recovery. Handles retain the exact
tree lifetime and concrete installation. They can travel with owned worker
results, but workers acquire no tree access. The recipient must still check its
request, document and editing-session relevance before projecting a result.

For dynamic views, `RetiredMount` is an expected outcome after removal or true
replacement, including replacement by the same widget type. Discard work for
that retired view; never look up its successor by the old slot or label type.
WrongTree, TypeMismatch and OwnerContextRequired instead identify integration
errors. A temporary engine lease is TemporarilyUnavailable. Resolve a handle to
a NodeId only for immediate use at the same lawful owner boundary, and retain
the handle across intervening work.

### Extract a reusable readout

If a title and a value always travel together, give them a name.
In [the component library](../../examples/composition/components/src/lib.rs#L62-L107),
`Summary` keeps three handles for the installed column and its two
labels. The tree owns all three widgets. The host chooses the parent
and the two strings. The component chooses the spacing and alignment.

[`Summary::mount_in`](../../examples/composition/host/src/lib.rs#L232)
builds the component in the host's mount scope. During
[`Screen::update`](../../examples/composition/host/src/lib.rs#L887-L896)
the host reads its snapshot and calls this method from `impl Summary`.

~~~rust
pub fn project(&mut self, tree: &mut WidgetTree, title: &str, value: &str) -> Result<(), WidgetAccessError> {
    tree.resolve_widget(&self.root)?;
    tree.set_label_text(&self.title, title)?;
    tree.set_label_text(&self.value, value)?;
    Ok(())
}
~~~

The two writes can succeed independently. If the second fails, the
first may already have changed the title. The [host](../../examples/composition/host/src/lib.rs#L514-L529)
records the displayed revision only after the method returns `Ok(())`.
On a later attempt the first setter can cheaply accept equal text.
Recording the revision before both writes succeed could hide an
unfinished update.

Try the [independent consumer tests](../../examples/composition/host/tests/consumer.rs)
from the Halcyon checkout root. The [Composition workspace](../../examples/composition/README.md)
has its own manifest and lockfile.

~~~sh
cargo test --locked --manifest-path examples/composition/Cargo.toml -p halcyon-composition-host --test consumer
~~~

One test tries to mount an editor when its document is unavailable.
The tree stays the same size, and removing the existing editor leaves
the neighboring readout usable. The second test tries to remove a
readout through the wrong tree. It gets `WrongTree`, successfully
projects through the original tree and then removes the readout.
Only now does the original handle report `RetiredMount`.

### Diagnose a stale handle

Suppose an inspector closes while a read is in flight. You reopen it for
the same task. The new inspector might even get the same numeric slot.
Does the old result now belong to this field? Check the request identity
first. Then use the handle captured by the intended view.

~~~sh
cargo test --locked --test typed_widget_access_tests
~~~

Follow the [two-inspector test](../../tests/typed_widget_access_tests.rs#L247-L275).
One inspector stays alive while another is recreated. The old handle
cannot address the newly installed control. The [progress test](../../tests/typed_widget_access_tests.rs#L304-L351)
checks a different case. Writing `2.0` to a bar at `0.25` changes its
effective value to `1.0`. Writing `2.0` again returns `Ok(false)`. An
unchanged value is a successful projection. A retired mount is a failed
target check, even for equal text.

These eight public consumer tests passed on macOS arm64 at the earlier
`0.292.0-beta` revision `29388647dd6dc9e5bbea177c94b09425194b16c4`.
For delayed results, use the [ticket checks](background-jobs.md#decide-which-result-still-counts)
before choosing a view to update.

Typed access grants state/property access only. It cannot replace a widget Box,
rewire sealed roles, mutate Layout/Paint, or bypass a composite host's qualified
editor operations. Internal editor snapshots and changes continue through
`ScreenContext::with_composite_editors` and `CompositeEditorOwnerContext`.

## Current source: show validation beside a retained field

Start with the complete [Form Field example](../../examples/form_field.rs).
Run it from the [shared native checkout](index.md#learn-by-building) root.

```sh
cargo run --locked --example form_field
```

### Try two inputs that look almost identical

1. Type `ab` and choose **Save**. Click the title field again and add
   `c` at the end. The title is now `abc`. **Enter at least 3 characters.** still shows
   the decision for `ab`. Choose **Save** again to clear it.
2. Put two spaces on each side of `ab` so the title is `"  ab  "` and
   choose **Save**. The field keeps the spaces and shows the same diagnostic. Choose
   **Save** again without editing to keep the same message.
3. Insert `c` before the trailing spaces so the title is `"  abc  "`.
   The message stays visible while you edit. Choose **Save** to accept
   the padded title and clear the message in the same mounted field.

Type the text inside the quotes, including its spaces. Typing supplies the latest title
through the value slot. Save requests a check of that title. The screen
[takes the pending text before processing Save](../../examples/form_field.rs#L90-L116).
[The validation rule](../../examples/form_field.rs#L32-L39)
uses `trim().chars().count()` to count Unicode scalar values after trimming
the ends. The stored title keeps its original bytes. Save only validates
in memory.

Try a five-character minimum in the [separate project](getting-started.md#create-a-separate-cargo-application).
From `halcyon-counter`, copy the example only if the destination is missing.

```sh
mkdir -p src/bin
if [ ! -e src/bin/form_field.rs ] && [ ! -L src/bin/form_field.rs ]; then
    cp ../examples/form_field.rs src/bin/form_field.rs
fi
```

In the copy, change only [`MIN_TITLE_CHARS`](../../examples/form_field.rs#L17)
to `5`. Run these commands in `halcyon-counter`.

```sh
cargo test --locked --bin form_field
cargo run --locked --bin form_field
```

The help reads **Use at least 5 characters.** Save `"  abcd  "` to see
**Enter at least 5 characters.** Insert a fifth letter before the trailing
spaces and Save again to clear it. Both example tests passed with the
changed minimum in a separate native project at the earlier `0.294.0-beta` pin.

The [one-batch test](../../src/tests/app/local_commands_tests.rs#L2606)
routes `ab`, Save and the later `c` before one frame. The
[padded-title test](../../src/tests/app/local_commands_tests.rs#L2637)
checks both strings, equal feedback and retained identities. Run those
tests from the checkout root on the original example with its default of `3`.

```sh
cargo test --locked -p halcyon-rs --lib core::app::local_commands_tests::form_field_save
```

To check the field's lifetime and layout, run the four [composition tests](../../tests/composition_tests.rs#L594-L802)
with `cargo test --locked --test composition_tests form_field`. They cover
preserving control state, refused feedback, failed construction and wrapping.

The earlier `0.292.0-beta` example at `29388647dd6dc9e5bbea177c94b09425194b16c4`
used a submit flag. The form recipe and feedback were qualified at
`7792d8cb619a8dc32694c872299d05838dd8052e`
under [HAL-414 section 7](../specs/SPEC-HAL-414-Form-Field-Composition.md#7-adopted-first-profile---todo-field-composition-2026-12-09).
That earlier check included an independent Rust application using the
public library dependency.

For a form inside a larger editor, follow [the last edit before switching
documents](document-workspace.md#process-the-old-editor-before-switching).

### Attach feedback to the field

The [field composition](../../examples/form_field.rs#L67-L88) uses the same
minimum for help.

```rust
form_field("Title", widget(input))
    .with_help(format!("Use at least {MIN_TITLE_CHARS} characters."))
    .with_spacing(4.0)
    .with_align_items(Alignment::Stretch)
    .with_feedback(&self.draft.message)
```

The recipe uses the input you supply. Without `with_feedback`, it returns
the input recipe's own output and mounts no error block. With feedback,
the output is a pair containing that same control output and a
`FormFieldFeedback`. In the standalone example the control output is
unit because the app already receives typed values from the input. If
you supply `widget(input).capture()` instead, the control output is
the usual checked `WidgetHandle<TextField>`. The
[TODO New Task dialog](../../examples/todo/screens/overlays.rs) uses
that capture, and the [TODO inspector](../../examples/todo/views/inspector.rs)
uses plain fields around existing choice and date controls.

The [Save callback](../../examples/form_field.rs#L83) only sends a request.
At settlement, `settle_with` runs `TitleDraft::validate` and the checked
projection writes `form.feedback.set_error(tree, draft.message.as_str())`.
The widget's checked write handles any layout effect. An empty string
clears the error, and an equal message preserves the retained state.
A projection-only retry can write the same decision without running
validation again.

The feedback handle addresses the mounted message, not the current
application draft. If validation is asynchronous, check that the answer
still belongs to the field and value revision before calling `set_error`.
Checked widget access then independently refuses a retired message or wrong
tree. Neither check supplies the other.

## Current source: receive owned form values

**Availability: unreleased source API under HAL-207 / HAL-409, added on
2026-12-04; not present in published `0.274.0-beta`.** See the complete
[compiled FormBinder consumer](../../src/model/form_binder.rs),
[TODO inspector](../../examples/todo/views/inspector.rs) and
[Screen settlement](../../examples/todo/screens/home.rs).

Allocate a typed slot once for each independent input. Give its writer to the
widget callback, leaving the receive slot with the component. A writer moves an
owned value into its slot; another write replaces that pending value. Cloning a
writer does not require the payload to implement `Clone`. No string/numeric
encoding or type registry is involved. Optional payloads distinguish no input
(`None` from `take`) from an explicit clear (`Some(None)`).

```rust
let mut binder = FormBinder::new();
let name = binder.slot::<String>();
let writer = name.writer();
input.set_on_change(move |text| writer.set(text.to_owned()));

// In flush_pending_actions, with the current ScreenContext:
let mut pending_name = None;
binder.bind(cx, |values| {
    pending_name = values.take(&name).expect("this form's name slot");
});
// The bind guard is gone. Application mutation may now consume pending_name.
```

Import `FormBinder` from `halcyon::model::form_binder`; `input` above is the
component's configured TextField. The complete item example supplies the Screen,
mount, settlement and retained Label projection. The callback owns only an
emission sink. Do not capture a model, tree, ScreenContext or mutable subject ID,
including by wrapping such capabilities in a `'static` payload.

All slots and legacy named accessors in one binder share its existing binding
exclusion. Writing any same-form slot during `bind` panics on the RefCell borrow
conflict before changing pending data. This misuse is distinct from the returned
`WrongForm` error. `take` moves a value once without cloning/comparing it. A foreign
slot returns `ValueBindingError::WrongForm` before consumption; that is an
integration error, not empty input. Dropping all slot/writer capabilities
reclaims the payload, and an old writer cannot bind itself to a successor form.
Notification does no idle document copying; an application that copies borrowed
text into a String chooses that explicit input-event cost.

TODO uses nine slots: Name, Project, Priority, Completed, Color, Due date,
Estimate, Tags and Notes. Date, RGB bytes, tag IDs and integer estimates remain
their domain types. Search has its own mount-local binder. TextArea emits once
when an accepted editing operation changes committed text; no-op edits stay
silent. TextField's new IME rule likewise emits only for a changed commit.
Programmatic projection, preedit/cancel and navigation do not emit change
notifications in either editor. Other TextField edit notifications retain their
existing behavior: an admitted nonempty paste can still notify when it replaces
a selection with identical text.

The form attaches continuously to one immutable TaskId. Post-route settlement
drains an owned subject-qualified batch, releases the form boundary, then edits
Planner. Non-Completed fields settle before Completed can lock them. Apply,
Cancel and retarget drain first; failed Apply keeps its draft/session. A consumed
batch cannot recreate a canceled draft, while later accepted input on the same
attachment can start another draft.

Retargeting A to B keeps the outer form, ScrollArea content, GroupBox root and
task table, but retires the inner field descendants and A's receiver. B receives
fresh fields and a fresh binder. Old A writers remain isolated; returning to A
mounts its retained unapplied draft. Ordinary edits and completion changes on
the same task keep unaffected field mounts. Projection compares current values
and reports narrow paint/layout effects; qualified ComboBox synchronization
still uses `with_composite_editors`. Structural form/action-row changes happen
at settlement, never in `Screen::update`, and neither input path polls widgets
to obtain application values.

## Current source: show a still image and a thumbnail

**Availability.** Unreleased source API from `673dc699995ab4c9bd8ae02bd70bcfebb14ca768`.
The exact example compiles as an independent public-library consumer. The
ordinary window workflow ran on macOS, and geometry was checked by Metal
readback at 1× and 2×. These checks do not certify a published package or
browser runtime.

Run the complete
[Still Image View example](../../examples/image_view.rs) on a native desktop.

```sh
cargo run --locked --example image_view
```

The example has one full image and two thumbnails of the same pixels. The
detail view uses `Contain`, which shows the complete image without stretching.
The thumbnails use `Cover`, which fills the allocated slot and crops the
source. `ImageAlign::Start` and `ImageAlign::End` pick which end to keep.
Use the parent layout to reserve each slot. There is no separate thumbnail
widget or thumbnail renderer.

1. Supply decoded straight-sRGB RGBA8 bytes from the application and queue
   them with `GpuResources::queue_image_rgba8_srgb`. An accepted queue
   operation does not mean the pixels are ready to sample.
2. Resolve the exact `ImageBindingRequest` and build
   `ImageContent::new(binding, logical_size)` from the accepted binding and
   positive finite logical dimensions. The upload dimensions describe the
   pixels. The logical dimensions define the preferred size and aspect in
   layout. The application supplies both.
3. Mount `widget(ImageView::new())` once and capture its typed handle. To
   show a different admitted asset, project its content with
   `WidgetTree::set_image_view_content` inside the normal Screen update.
   To show nothing in the reserved slot, project `None`. Ordinary label
   text can tell the user why the slot is empty.

Projecting equal content does no layout or paint work. A different binding
with the same logical dimensions invalidates paint only. Changed dimensions
or a transition to or from empty invalidates layout. These operations do
not replace the view or switch its parent's input or focus behavior.

The application decides which request is still current. When an earlier
selection is no longer wanted, do not apply its late result. Clearing the
view does not unregister an asset, and holding a content value is not a GPU
lease.

If an upload reuses the same registration number, it issues a new binding
and revokes the old one. The mounted ImageView does not follow the number.
It stops drawing the old binding. Resolve the new request and project that
binding from a later normal Screen update. Keep the slot sized and show an
ordinary pending message if the image is not ready yet.

For a replacement that keeps the previous picture visible during upload,
keep the old registration live, admit the new asset under a distinct number
and then select the new binding. This is the path used by the example.
[HAL-263B §7](../specs/SPEC-HAL-263B-Image-Registration-Lifetime-Correction.md#7-app-frame-image-publication-cutoff-2026-12-09)
defines when the canonical App services the existing publication queue.

The example keeps its two fixed assets app-owned and reuses their exact
admissions. The implementation and proof scope are in
[HAL-416 §7](../specs/SPEC-HAL-416-Image-View-and-Animated-Image-Presentation.md#7-adopted-first-still-image-profile--2026-12-09).
ImageView is a display control. It does not open files, decode GIFs, pull
network data, play media, or supply an accessible description on its own.
Compose the text that explains what an informative image represents.

## 1. The Consumer Contract

```text
data changed
    -> update model/widget/data source     (inside Halcyon's update authority)
    -> classify effect
    -> mark paint-only, or layout+paint
    -> return control to Halcyon
```

[authority: binding — SPEC-HAL-354:283-296]. Never call the renderer,
never request one frame per data event, never use layout invalidation as a
"show new values" signal.

## 2. Where Consumer Update Code Runs

- **`Screen::update(&mut WidgetTree)`** — every frame, rebuild or not;
  data-driven value updates on retained widgets; no structural mutation
  [implementation: implemented — trait doc `src/core/app.rs:4785-4909`,
  call site `:5680-5681`].
- **`Widget::update(dt, cx)` + `needs_update()`** — widget-side polling.
  An attached receiver returns `needs_update() == true`;
  `needs_animation()` stays reserved for actually-unsettled visual effects
  [authority: binding — SPEC-HAL-354:195-200 |
  implementation: implemented — `src/core/widget/mod.rs:2105-2114`,
  `:2345`]. `needs_update` keeps the engine admitting frames at bounded
  cadence (~120 Hz active target) without spinning the loop
  (`runtime-and-frame-lifecycle.md` §3).
- **Invalidation API** — inside `update`, report the narrowest true class:
  `cx.invalidate_paint()`, `cx.invalidate_paint_subtree()`,
  `cx.invalidate_layout()`; the engine drains them per widget and marks
  the tree [implementation: implemented —
  `src/core/widget/mod.rs:1980-2005`, `src/core/app.rs:1261-1276`].
- **`Screen::flush_pending_actions(cx)`** — once per frame, after routing,
  before scene build: poll widget action sinks here so discrete actions
  apply same-frame. Polling sinks from per-event `handle_input` misses
  same-frame writes [implementation: implemented — trait doc,
  `src/core/app.rs:4785-4909`].

Cross-thread ingress goes through synchronized queues consumed during the
update phase — bounded and coalesced; repeated equivalent invalidations
before one admitted frame coalesce idempotently (INV-354-AUTH-3)
[authority: binding — SPEC-HAL-354:195-198, :59].

## 3. Reactive Signals (SPEC-HAL-031)

Small deterministic layer, no global FRP
[authority: draft-intent — SPEC-HAL-031:5 (`Status: Draft`) |
implementation: implemented — `src/model/signal_store.rs:40-123`]:

- `SignalStore::create(initial) -> SignalHandle<T>`; `get`, `set` (equality-
  gated), `watch(handle, node_id)` subscribes a widget node and returns the
  value.
- `set` records subscribed nodes into `pending_dirty`; the frame loop
  drains them and applies `mark_layout_dirty` before layout
  [implementation: implemented — `src/model/signal_store.rs:111`,
  `src/core/app.rs:10728-10732`].
- Node removal cleans subscriptions (`remove_subscribers`; loop call at
  `src/core/app.rs:10668-10672`).

Signals mark *layout* dirty at the loop today — for pure value repaints
prefer the §2 invalidation API's paint-only path. Cross-window signal
*delivery* (SPEC-HAL-161/162) is a separate mechanism: envelopes arrive in
the Signal Delivery Phase via `Screen::handle_signal`, never during
layout/scene/paint (`FrameCriticalSectionGuard`,
`src/core/app.rs:2000`, `:11109-11111`).

## 4. The Tabular Data Boundary (SPEC-HAL-188/188A)

For substrate consumers the data seam is the `DataSource` trait
[authority: SPEC-HAL-188:3 (`Draft (Binding upon adoption)`, amended by
SPEC-HAL-353) | implementation: implemented —
`src/widgets/tabular_view/data_adapter.rs:460-549`]:

- Identity/order: `row_ids()`, `order_access()`, `order_revision()`,
  `order_window(request) -> ValueState<OrderWindow>` (bounded RowId
  windows), `locate_row(revision, row_id)` — provider-authoritative
  ordering with explicit revisions (the SPEC-HAL-353 amendment shape).
- Sorting: `sort_key_for_column`, `sort_capability`, `applied_sort`,
  `request_sort(request) -> SortRequestOutcome`.
- Mutation: `commit_cell(row, column, value) -> bool`.

Presentation snapshots belong to the presentation layer, not the adapter
(SPEC-HAL-188A) [authority: SPEC-HAL-188A:3 (`Draft (Binding upon
adoption)`)]. Row/cell reuse and dirty discipline for all consumers is
SPEC-HAL-189 [authority: binding — SPEC-HAL-189:3 (`Status: Binding`)].

Reference implementations: the `oracles` module provides canonical
SPEC-HAL-188 oracles as ground truth for tests/examples/simple apps —
production applications implement their own sources
[implementation: implemented — `src/oracles/mod.rs:1-15`]. A live
in-tree provider: `EventLogDataSource`
(`src/widgets/event_log/data_source.rs:43-54` — entries + `row_ids` +
`RowId→index` map + per-column bindings + `pending_events`), whose
`DataSource` impl (`:144`) answers `extent()` with `Extent::Exact`,
`mode()` with `UniverseMode::Live`, and `read_cell` through the row
index; a shared-handle variant `SharedEventLogSource` follows at
`:214`/`:229` [implementation: implemented].

## 5. Worked Owner Examples (from the binding spec)

SPEC-HAL-354 §6 names the live owners [authority: binding —
SPEC-HAL-354:298-308]:

- `StatusGrid::set_readout` — height/flex change ⇒ layout+paint; same
  structure ⇒ paint-only.
- `ListView` — visible cell replacement ⇒ paint-only; topology/extent/
  viewport change ⇒ layout+paint.
- Plot / aligned-order-book channels — final coalesced visible state ⇒
  paint-only; idle receivers and identical snapshots invalidate nothing.
- Standalone `OrderBook` — same-topology values invalidate the shared-state
  row paint subtree; row-count/extent changes ⇒ layout+paint.
- Internal GPU texture/render generations do not dirty surrounding layout.

## 6. Anti-Patterns (all constitutionally or spec-forbidden)

- Mutating UI state from another thread or from callbacks directly
  [authority: binding — SPEC-HAL-002 §3.3, §3.7].
- Using `invalidate_layout` as a value-refresh signal
  [authority: binding — SPEC-HAL-026:8, SPEC-HAL-354:34-36].
- Returning `needs_animation() == true` from an idle receiver
  [authority: binding — SPEC-HAL-354:198-200].
- Polling action sinks in `handle_input` instead of
  `flush_pending_actions` (§2).
- Calling platform/renderer APIs from data code
  [authority: binding — SPEC-HAL-354:295-296].

## 7. Status Notes

SPEC-HAL-007 (state model) is Draft — its view-model discipline is intent;
the enforceable machinery is what §1-§6 cite. The SPEC-HAL-354 status
section records the implemented scope at 0.187.1-beta, the 0.189.3-beta
closure of the retained ListView selection dependency, and its named
remaining gap (draw-plan-granular reuse) [authority: binding —
SPEC-HAL-354:364-380]; see `runtime-and-frame-lifecycle.md` §7.
