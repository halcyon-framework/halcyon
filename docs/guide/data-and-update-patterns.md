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
  - SPEC-HAL-354
---

# Data and Update Patterns

How external data becomes pixels without owning the frame. Revision
`b3be05fcbd6bbb11d6750520991a1bacd3c1ccde`; two-axis tags per SPEC-HAL-309
§7. The governing chain is SPEC-HAL-354's authority decision: "Data
producers own data publication. Halcyon exclusively owns when a frame is
admitted and which layout, scene, and renderer work that frame performs"
(INV-354-AUTH-1) [authority: binding — SPEC-HAL-354:54-55]. No async
mutation of UI state, ever [authority: binding — SPEC-HAL-002 §3.3].

## Current source: update a mounted widget

**Availability: unreleased source API, added under HAL-407 on 2026-12-04.**
`WidgetHandle` and the operations below are not in the published
`0.274.0-beta` crate. This section describes the current source implementation;
the revision-pinned historical sections below retain their original scope.
The [published-package starter](getting-started.md) remains a separate recipe.

Start with the complete [Hello World counter](../../examples/hello_world.rs):

```sh
cargo run --locked -p halcyon-rs --example hello_world
```

Click **Click me** to change the displayed count. The Screen owns that count.
The Button callback records pending activations in an instance-local sink;
`flush_pending_actions` consumes the exact pending count once. `Screen::update`
then projects a changed count onto the mounted Label. Equal counts do no work.

The Screen stores `Option<WidgetHandle<Label>>`, not a Label reference. WidgetTree
owns the Label. Construction captures its handle immediately after installing
the widget, and a deliberate rebuild captures a new handle. The complete source
contains the existing `Screen::build` placeholder and rebuild flag; no additional
Screen integration API is required.

The current-source HAL-408 construction API makes that capture part of the
consumed recipe. The complete example configures its existing Button callback
first, then builds its actual column with `cx.mount(flex(layout, children))`.
Here is the construction excerpt (`button` and `self.displayed_clicks` come
from that same Screen):

```rust
let ((), (), status) = cx.mount(flex(
    Flex::column()
        .with_padding(EdgeInsets::all(20.0))
        .with_spacing(12.0),
    (
        widget(Label::new("Hello, world!"))
            .with_flex(FlexParams::fixed(24.0)),
        widget(button).with_flex(FlexParams::fixed(42.0)),
        widget(Label::new(format!("Clicks: {}", self.displayed_clicks)))
            .with_flex(FlexParams::fixed(23.0))
            .capture(),
    ),
)).expect("Hello World composition");
self.status = Some(status);
```

Import `flex` and `widget` from `halcyon::core::composition`. This additive
unreleased API is also absent from the published `0.274.0-beta` crate. Existing
constructors and `mount_child` still work. Construction itself introduces no
automatic property observation: the counter's update and settlement below
are unchanged. [TODO's complete footer](../../examples/todo/screens/home.rs)
likewise uses recipes to return only its eight actual mutable handles. It
compares each caption/readout before reporting layout, and progress before
reporting paint. Equal values report no effect; the mounts stay installed.

The projection in that example is a focused usage excerpt at the retained
`Screen::update` boundary:

```rust
tree.update_widget(status, |label, effects| {
    effects.invalidate_layout();
    label.set_text(text);
}).expect("current HelloWorld status mount");
```

Here `status` borrows the stored handle and `text` is the owned changed caption.
Text can change intrinsic measurement, so this operation reports layout, which
includes paint. A known paint-only property change uses `invalidate_paint`.
Inherited dependencies may use `invalidate_paint_subtree` or
`invalidate_layout_subtree`; they are not a reason to dirty an unrelated view.
The helper does not infer a setter's effects or schedule a frame. Its collector
starts empty and applies reported effects after the widget borrow ends, even if
the application returns an inner `Err` or unwinds. It supplies no rollback.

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
