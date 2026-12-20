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
  - SPEC-HAL-188
  - SPEC-HAL-263B
  - SPEC-HAL-354
  - SPEC-HAL-407
  - SPEC-HAL-414
  - SPEC-HAL-416
---

# Data and Update Patterns

How external data becomes pixels without owning the frame. Revision
`b3be05fcbd6bbb11d6750520991a1bacd3c1ccde`; two-axis tags per SPEC-HAL-309
§7. The governing chain is SPEC-HAL-354's authority decision: "Data
producers own data publication. Halcyon exclusively owns when a frame is
admitted and which layout, scene, and renderer work that frame performs"
(INV-354-AUTH-1) [authority: binding — SPEC-HAL-354:54-55]. No async
mutation of UI state, ever [authority: binding — SPEC-HAL-002 §3.3].

## Current source: native asynchronous analysis

**Availability: unreleased native source example, added on 2026-12-05.** The
complete [Async Analysis application](../../examples/async_analysis/README.md)
runs with `cargo run --locked --example async_analysis`. It uses the current
native `UiWakeHandle` and retained-window APIs, which are not claimed for the
published `0.274.0-beta` package or for a browser entry. The revision-pinned
historical sections below keep their original evidence scope.

The primary Screen owns the committed document and two independent job results;
each native view owns its replaceable preview lifetime. TextArea emits owned
text through FormBinder. Two fixed workers analyze immutable snapshots, publish
fixed-size completions through a bounded private ingress, then request the
ordinary wake-only notification. Post-route settlement checks request, owner,
revision, cancellation and retirement before retained typed projection. A wake
or SignalBus enqueue is not result admission. Closing/reopening a view retires
its preview without discarding document-owned jobs. The README documents the
eight-request/sixteen-envelope/four-drain bounds and the exact UTF-8/counting
semantics; the example-local tests exercise refusals, races and actual public
lifecycle-checked signal delivery.

At `5f1c38f78852888c7eea8f768f7defa51c2b7fe0`, Async Analysis passes its
chosen readout strings to `set_label_text`. The application still decides
which completion to accept. Equal text leaves the mounted readout alone.
A retired readout refuses the update without undoing admission or preventing
later live readouts from updating in the same pass.

A request lease remains occupied until both model admission and worker terminal
publication have completed. Model registration is command acceptance; later
dispatch failure belongs to that accepted ticket, rather than a false rejected
command or a rollback of an independently submitted job.

## Current source: update a mounted widget

This section describes the unreleased source at `3b3af11f4ccee84d1b92a55609d9801162b5c64d`.
The typed access and checked Label and TextField operations are not part of
the published `0.274.0-beta` crate. The revision-pinned historical sections
below retain their original scope. The
[published-package starter](getting-started.md#published-package-native-and-web)
remains a separate recipe.

Start with the complete [Hello World counter](../../examples/hello_world.rs):

```sh
cargo run --locked -p halcyon-rs --example hello_world
```

Click **Click me** to change the displayed count. The Screen owns that count.
The Button callback records pending activations in an instance-local sink.
`flush_pending_actions` consumes the pending count once and passes the resulting
caption to the mounted Label through the supplied live tree. With no pending
clicks it returns before formatting.

The Screen stores `Option<WidgetHandle<Label>>`, not a Label reference. WidgetTree
owns the Label. Construction captures its handle immediately after installing
the widget, and a later mount captures a new handle. The complete source uses
unit-returning `Screen::mount` and returns `false` from `take_rebuild_flag` for
its static structure, with no rebuild flag or placeholder widget. The
current-source mount hook also retains the legacy
`build` bridge; neither addition is attributed to the published crate.

The current-source HAL-408 construction API makes that capture part of the
consumed recipe. The complete example configures its existing Button callback
first, then builds its actual column with `cx.mount(flex(layout, children))`.
Here is the construction excerpt (`button` and `self.clicks` come
from that same Screen):

```rust
self.status = Some(cx.mount(flex(
    Flex::column()
        .with_padding(EdgeInsets::all(20.0))
        .with_spacing(12.0),
    build(|scope| {
        scope.mount(widget(Label::new("Hello, world!")))?;
        scope.mount(widget(button))?;
        scope.mount(widget(Label::new(format!("Clicks: {}", self.clicks))).capture())
    }),
)).expect("Hello World composition"));
```

Import `build`, `flex` and `widget` from `halcyon::core::composition`. This additive
unreleased API is also absent from the published `0.274.0-beta` crate. Existing
constructors and `mount_child` still work. Construction itself introduces no
automatic property observation. The [TODO footer](../../examples/todo/views/footer.rs)
similarly captures just eight handles for later updates. It uses
`set_label_text` for its three plain Labels. The four `LabelValueReadout`
values still report layout on change, while the ProgressBar still reports
only paint on change. These controls all stay mounted.

For plain text on an existing Label, pass the desired value through the
checked property operation. At the counter's `flush_pending_actions` boundary it
looks like this.

```rust
let status = self.status.as_ref().expect("mounted HelloWorld status");
let tree = cx.tree.as_deref_mut().expect("HelloWorld post-route tree");
tree.set_label_text(status, format!("Clicks: {}", self.clicks))
    .expect("current HelloWorld status mount");
```

`status` identifies this particular mounted Label. The caller explicitly
formats the caption from its application state. The operation accepts
borrowed text such as `"Ready"` or an owned `String` such as the caption above.
Equal text returns `Ok(false)` without replacing the value or invalidating
layout or paint. Changed text returns `Ok(true)` and records local layout
invalidation, which includes paint. The helper passes an owned `String` to the
existing Label setter without a second copy. The call does not request a frame.

The Screen still chooses the caption. If a second action changes the count,
it updates the same application state and projects the resulting text at
the established settlement boundary.

The helper uses the same phase, role and lifetime checks as `update_widget`.
Even an equal caption is refused if the handle is from the wrong tree or an
old mount. Selectable Labels keep their selection for equal source bytes.
Changed source follows the existing Label setter's selection rules.

In the [Composition example](../../examples/composition/components/src/lib.rs),
`Summary::project` receives its title and detail as `&str`. It projects each
into its existing Label without keeping an extra copy just for comparison.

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

The counter's `expect` asserts its fixed mounted-Label invariant; it is not the
error policy for a removable inspector. The
[public consumer regressions](../../tests/typed_widget_access_tests.rs) exercise
two independent inspectors, a nested instance, explicit retirement/recreation
and refusal of a delayed old target. This bounded example uses ordinary Rust
composition and does not require the hypothetical full workbench application.

Typed access grants state/property access only. It cannot replace a widget Box,
rewire sealed roles, mutate Layout/Paint, or bypass a composite host's qualified
editor operations. Internal editor snapshots and changes continue through
`ScreenContext::with_composite_editors` and `CompositeEditorOwnerContext`.

## Current source: show validation beside a retained field

Start with the complete [Form Field example](../../examples/form_field.rs).
Enter fewer than three characters, press Save, then edit the same input and
press Save again. The error appears beside the title field and clears when
the application accepts the corrected value. The field stays mounted between
submissions.

**Availability.** Unreleased source API from `7792d8cb619a8dc32694c872299d05838dd8052e`
under [HAL-414 section 7](../specs/SPEC-HAL-414-Form-Field-Composition.md#7-adopted-first-profile---todo-field-composition-2026-12-09).
The exact example was checked in the source checkout and compiled as an
independent Rust application using the public library dependency. This does
not add the API to the published `0.274.0-beta` package.

```sh
cargo run --locked --example form_field
```

This is the field expression in that example's ordinary Flex composition:

```rust
form_field("Title", widget(input))
    .with_help("Use at least three characters.")
    .with_spacing(4.0)
    .with_align_items(Alignment::Stretch)
    .with_feedback(&self.error)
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

The Save callback only records a request. The Screen handles that request
alongside its current owned values, decides whether the title is valid and
puts the result in its error text. Its ordinary update then calls
`feedback.set_error(tree, self.error.as_str())`. No direct control
mutation or layout invalidation call is required for the message. An empty
string clears it. A changed message follows normal wrapping and layout.
An equal message leaves the retained state and effects untouched.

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
