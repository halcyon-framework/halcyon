---
doc-id: halcyon-guide-tabular
class: first-class
authority: explanatory-non-binding
halcyon-revision: b3be05fcbd6bbb11d6750520991a1bacd3c1ccde
verified-at: 2026-07-24
governing-specs:
  - SPEC-HAL-164
  - SPEC-HAL-179
  - SPEC-HAL-188
  - SPEC-HAL-189
  - SPEC-HAL-259
  - SPEC-HAL-262
  - SPEC-HAL-335
  - SPEC-HAL-336
  - SPEC-HAL-337
  - SPEC-HAL-353
  - SPEC-HAL-354
  - SPEC-HAL-382
  - SPEC-HAL-407
  - SPEC-HAL-408
---

# Tabular and Hierarchical Views

## Row height, headers and values

Stock Dark ListView, TreeView and PropertyEditor measure inherited rows at
20, 24 and 28 logical pixels in Compact, Regular and Comfortable. Before
layout these views use a 24-pixel pitch. The visible header follows the
control height at 22, 26 and 30 pixels. Hiding a TreeView or ListView
header leaves the body at the top. Showing it restores the current height.

A row height set through the shared substrate remains explicit, even at
24 pixels. An application that supplies a TreeView or PropertyEditor
substrate also owns its row heights. ListView retains provider heights and
detail expansion as the inherited pitch changes. Typed numeric captions
use the trailing inset in stock Dark. Text supplied as text keeps its
leading alignment. TreeView guides and disclosures follow the same
18-pixel depth step.

## Find the same record after a sort

An inspector is editing the second row in a list. A sort moves it to the
top. What should the next edit change? Give the inspector a record ID.
Ask the provider for its position when you need to reveal it.

Use the native examples from the `0.292.0-beta` source checkout at
`29388647dd6dc9e5bbea177c94b09425194b16c4`. This walkthrough was
checked on 2026-12-26. Run the commands from the checkout root and close
each window before starting the next.

~~~sh
cargo run --locked --example listview_basic
cargo run --locked --example treeview_basic
cargo run --locked --example todo
~~~

### Ask for a window of rows

In [the file list](../../examples/listview_basic.rs#L28-L112), narrow
the window until you can scroll horizontally. Name, Kind and Size move
together with their cells. The columns have sorting turned off.

A *window* here is a slice of the order. The provider returns IDs for the
slice and answers questions about cells separately. Positions start at
zero. Read `FILES` and predict the answers before trying the test.

| Question at order revision 1 | Answer |
| --- | --- |
| Which IDs start at position 1, length 2? | `[204, 132]` for `notes.txt` and `outline.md` |
| Where is ID 132 in the whole order? | Position 2, even though its offset in the returned slice is 1 |
| What is the Size cell for that ID? | `8 KB` |
| What if the request starts at 10 with length 5? | Only IDs 195 and 321 remain |
| What if the requested revision is 0? | This provider returns `ValueState::Error` |

Append this test to a working copy of
[`examples/listview_basic.rs`](../../examples/listview_basic.rs).
It uses the imports and private `FileSource` in that file.

~~~rust
#[test]
fn locate_a_file_after_reading_a_window() {
    let source = FileSource;
    let request = OrderWindowRequest {
        revision: source.order_revision(),
        start:    1,
        length:   2,
    };
    let window = source.order_window(request).unwrap();
    let outline = RowId::from_raw(132);

    assert_eq!(window.row_ids, [RowId::from_raw(204), outline]);
    assert_eq!(source.locate_row(window.revision, outline), ValueState::Ready(Some(2)));
    assert_eq!(source.read_cell(outline, SIZE), ValueState::Ready(CellValue::String("8 KB".into())));

    let stale = OrderWindowRequest { revision: OrderRevision(0), ..request };
    assert!(matches!(source.order_window(stale), ValueState::Error { .. }));
}
~~~

~~~sh
cargo test --locked --example listview_basic locate_a_file
~~~

The test can unwrap a known ready window. In application code, match
[`ValueState`](../../src/widgets/tabular_view/data_adapter.rs#L18-L39).
For this provider an unknown ID in `locate_row` gives `Ready(None)`.
An unknown cell gives `Missing`. A stale request fails. An asynchronous
provider can also report `Pending`, which by itself schedules no retry.
A provider can return `Denied` to refuse access.

Limiting the response bounds how many IDs are copied. The example still
scans all files to find a position in the worst case. For a large
in-memory dataset, keep an ID-to-position index with the same revision
as the order. If a server owns sorting, have it locate the ID in that
same ordering. Sorting one downloaded page cannot establish global rank.

### Mount the list once

[The file list](../../examples/listview_basic.rs#L126-L160) shows the
parts assembled by hand, including the scroll area and the footer.
For a standard assembly follow [the task list](../../examples/todo/views/tasks.rs#L672-L724).
It sets callbacks and columns and ends with these lines.

~~~rust
list.finalize_config();

mount(tree, parent, list_view(list).with_horizontal_scrollbar(true).with_flex(FlexParams::flexible(1.0)).capture()).expect("TODO task ListView assembly")
~~~

Call `finalize_config` yourself. Give [`list_view`](../../src/core/composition.rs#L429-L506)
the intact list before extracting a body or connecting a scroll link.
It wires one horizontal offset and freeze flag across the assembly.
Keep the returned `ListViewMount`. Use `handle()` for checked host access.
If you need the body's node for geometry, resolve `body_node(tree)` at
the point of use. An old node slot can be reused.

### Follow a sort and an edit

In TODO, pick a task and remember its name. Sort by Priority, find the
same task, then change which rows match the filter. For precise results
independent of today's data, use the fixed-date provider tests.

~~~sh
cargo test --locked --example todo confirmed_windows_and_cell_edits_share_one_provider
cargo test --locked --example todo confirmed_deletion_of_known_hidden_task
~~~

The [first test](../../examples/todo/views/tasks.rs#L1115-L1170) starts
with IDs 9 and 1. It asks for Priority descending. Follow the
[provider's response](../../examples/todo/views/tasks.rs#L497-L561).

1. `request_sort` resolves the operation. On success it returns `Applied`
   with the confirmed snapshot. On rejection it returns the current
   snapshot and a reason. Keep the last confirmed ordering until you
   have its successor.
2. The old revision now fails in this test. `locate_row` on the new
   revision finds ID 1 at position 0. Keeping position 1 would silently
   switch subjects. The source reports `BaseOrderReplaced`.
3. The test marks ID 11 complete. With this sort, the order revision
   stays the same. The source invalidates that row's cells and its
   Priority and Due editing policies. The user's unsaved notes survive.

The [second test](../../examples/todo/views/tasks.rs#L733-L757) filters
out every task. ID 1 is hidden and still exists. Deleting it while hidden
emits `RowsRemoved` once. If filtering destroys your drafts, check which
of these events your provider sends and where the drafts are keyed.

### Read a tree without confusing parents and IDs

Open [the project tree](../../examples/treeview_basic.rs#L20-L73) and
expand **assets**. Its ID is 300. Its position in the preorder vector is
4. The child `logo.svg` has ID 301, depth 2 and `parent_index: Some(4)`.
Even with **src** collapsed, `main.rs` and `app.rs` still occupy entries
in that vector. Counting the visible lines gives the wrong parent.

Try inserting the following tuple immediately after `logo.svg` in
`project_nodes`.

~~~rust
(302, Some(4), 2, false, "banner.svg"),
~~~

The entry for **tests** moves from index 6 to 7, so change the parent
of `app_test.rs` from `Some(6)` to `Some(7)`. Run `treeview_basic` again.
Expanding **assets** should reveal both images. Expanding **tests**
should reveal only `app_test.rs`. The existing node IDs stay the same.

### Evidence for this walkthrough

The original and edited native examples compiled on macOS arm64.
The added window test and the 13 TODO task-view tests passed. The
desktop steps are manual.
The files and IDs are example choices (authority **none**, implementation
**implemented**). These are the narrower contracts behind the exercises.

| Scope | Authority | Implementation |
| --- | --- | --- |
| Provider order and windows | [HAL-353 sections 2–3 and 7](../specs/SPEC-HAL-353-Provider-Authoritative-ListView-Sorting-and-Order-Projection.md), binding | Implemented [window types](../../src/widgets/tabular_view/data_adapter.rs#L357-L380) and TODO provider above |
| Standard list assembly | [HAL-408 section 13](../specs/SPEC-HAL-408-Component-Composition-and-Lifecycle.md), binding | Implemented [`list_view` assembly](../../src/core/composition.rs#L2345-L2371) |
| Broader data and tree contracts | [HAL-188](../specs/SPEC-HAL-188-Data-Source-and-Mutation-Contracts.md) and [HAL-262](../specs/SPEC-HAL-262-TreeView-Widget-Surface-Semantics-and-Parity-Law.md), draft-intent | Implemented [provider operations](../../src/widgets/tabular_view/data_adapter.rs#L572) and [tree setup](https://github.com/halcyon-framework/halcyon/blob/29388647dd6dc9e5bbea177c94b09425194b16c4/src/widgets/tree_view/tree_view.rs#L389-L446) used here |

Continue with [an editor that survives switching documents](document-workspace.md)
or [results that arrive out of order](background-jobs.md).

## What if one cell changes in a hundred thousand rows?

Use the native `0.292.0-beta` checkout at
`b6945ecbf40837cd08723d8a7588f087657851c2` with default features.

A supplier changes a note on order 81,421. That row is outside the
viewport. Should you find its widget and write the new text? Start by
updating the source. There might be no such widget. Conversely, an
editor can still be resident outside the visible window. The row ID
survives both cases.

### Choose the work by what changed

| Change | Question for the source | Consequence for the view |
| --- | --- | --- |
| A note gets new text | Is it only a displayed value, with unchanged size, order, filter and editability? | Report the affected value. Refresh realized cells and invalidate affected paint. Future realizations read the new value. |
| A priority changes on a sorted list | Did the order change, even if the row was offscreen? | Publish the confirmed order and revision. The row may enter the visible window. Locate selection by ID. |
| A status changes while filtering | Is a record hidden, or did it cease to exist? | Reconcile membership. Removing a record can end an editor's lifetime. Hiding it need not destroy a draft. |
| A wrapped note takes an extra line | Does a row need a new height? | Recompute affected geometry before relying on subsequent positions or hit targets. A paint-only update cannot move the next row. |

These cases can overlap. A row outside the viewport can move into first
place. A fixed-size label can still be a sort key. A subscription per
cell supplies none of those answers. If you already receive a revision
through a signal, use it to decide when to inspect the provider's
changes. Let the view determine which rows it actually needs.

### Trace the refresh all the way to paint

~~~sh
cargo run --locked --example showcase
~~~

Choose **HF Data**, find **High-Frequency Data** and follow
[`refresh_live_data_table`](../../examples/showcase/tab_live_data.rs#L461-L502).
The screen owns handles for both composites. It updates the list's
source, calls `refresh_visible_cells` inside `update_widget`, then
resolves the **body** and marks it paint dirty. It checks the result
of each operation. Compare `Mounted::project` in [TODO](../../examples/todo/screens/home.rs#L188-L196),
which first compares its input revision and records it after the refresh.

Why both calls? [ListView](../../src/widgets/list_view/list_view.rs#L414-L445)
synchronizes the source and refreshes the realized window, which can
include overscan. It can return early if column layout is unresolved.
The call does not itself tell the widget tree to paint that body.
A failed lookup is a lifetime or access issue to investigate. A changed
order, column width or row height also needs its own normal processing.
Copying just the paint mark cannot stand in for any of those steps.

### Can two views scroll together without sharing widgets?

~~~sh
cargo run --locked --example timeline_bound
~~~

Scroll until the top row is partly hidden. Drag the divider and select
a bar in the right pane. Compare its row in the tree. Click empty space
to clear the selection.

The [screen](../../examples/timeline_bound.rs#L38-L53) drives a
[composition](../../examples/temporal_demos/bound.rs#L458-L479)
before layout. The shared hierarchical tabular substrate (HTS) owns
the row topology. The composition queries `hts_rows`, compares the
result with the previously supplied rows and calls
`TimelineCanvas::set_row_geometry` only when that geometry differs.
The canvas receives values. It needs no reference back into the tree.
In the other direction, the [composition drains intents](../../examples/temporal_demos/bound.rs#L513-L544)
and maps an interval's identity to a row for selection.

Work out one position by hand. With rows 24 units tall, the third row
starts at 48. Scroll by 50. Its viewport Y is now **−2** and the next
row starts at **22**. Clamping that first value to zero would make the
two panes disagree. The [adapter](../../src/engines/temporal/hts_rows.rs)
uses a uniform row height. Variable-height binding needs geometry this
adapter does not provide.

### Is a smooth scroll entirely on the GPU?

A smooth movement can reuse rows and still require paint. Separate
the questions “did the realized set change?”, “did layout run?” and
“was the body painted again?”. Run the debug checks.

~~~sh
cargo test --locked --lib temporal_hts_rows
cargo test --locked --example timeline_bound
cargo test --locked --lib treeview_retained_scroll_reuses_realized_window
~~~

The first two check the coordinate conversion and the shared viewport.
The [third test](../../src/tests/treeview_smoke.rs#L849-L962) moves a
fixed window by fractional amounts, then reverses direction. For those
three frames it checks **zero** body layout changes, **zero** extra
realization passes and **three** body paints. It also checks hover,
click, keyboard activation and crossing a row boundary. These are counts
for one fixture, not a timing prediction for your table.

HAL-189 and HAL-353 govern reuse and provider order. The timeline
example demonstrates implemented behavior described by the
[HAL-337 draft](../specs/SPEC-HAL-337-Shared-Topology-Substrate.md).
[Compositor-driven scrolling](../specs/SPEC-HAL-382-Compositor-Driven-Virtualized-Scroll-Presentation.md)
is a proposal. This test establishes a narrower reuse optimization.

## Earlier architecture reference

Sections 1–7 describe the following historical revision.

The substrate/engine/widget stack behind ListView, TreeView, and every
cell-addressed surface. Revision
`b3be05fcbd6bbb11d6750520991a1bacd3c1ccde`; two-axis tags per SPEC-HAL-309
§7. Nothing here was taken from the legacy `docs/WIDGET-CATALOG.md`; every
claim below is independently sourced. The dirty working-tree files
(including `src/widgets/mod.rs` and `src/widgets/aligned_order_book.rs`)
are not cited.

## 1. Governing SPEC Family

Statuses as declared at this revision:

- SPEC-HAL-164 (TabularSubstrate root abstraction): `Implemented / Closed`,
  extended by SPEC-HAL-353 (:3, :10). Family 165-178 covers columns,
  header/body domains, horizontal geometry, resize, separators, sort,
  tree projection, cell content, inline editing (174/174A), cell focus
  (175), keyboard authority (176), deferred intents (177 —
  `Implemented / Closed`), selection (178 — `Implemented / Closed`,
  amended by SPEC-HAL-347).
- SPEC-HAL-179/179A (canonical ListView): `Draft (Foundational)` (:3).
  180-187: column system, binding model, reorder, row height, focus
  entry/exit, persistence scope, header/body/footer scroll partition,
  lock-in laws (Draft-class; 186 `Draft (Binding upon adoption)`).
- SPEC-HAL-188/188A (data boundary): `Draft (Binding upon adoption)`,
  amended/extended by SPEC-HAL-353. SPEC-HAL-189 (reuse & dirty law):
  **`Binding`** (:3).
- SPEC-HAL-259 (HierarchicalTabularSubstrate): `Draft (Binding upon
  adoption)`, amended by SPEC-HAL-337 for topology ownership (§4.1) and
  consumer mutation law (§8) (:3-4).
- SPEC-HAL-262 (TreeView surface semantics & parity): `Draft (Binding upon
  adoption)`, peer of ListView, last synced 2026-07-12 owner correction
  (:5-9).

## 2. The Extracted Engines (SPEC-HAL-255 family)

`src/engines/` — "Engines own invariants and resolve logic; they have no
widget, layout, or rendering dependencies"
[implementation: implemented — `src/engines/mod.rs:1-17`].

| Engine | Owns | Forbidden | Evidence |
|---|---|---|---|
| `column_geometry` (SPEC-HAL-255/168) | Exclusive horizontal geometry resolution; epoch-versioned, once per layout pass; stale reads panic in debug | Domains resolving geometry; scroll influencing geometry | `src/engines/column_geometry/mod.rs:8-17` (INVARIANT-1..7) |
| `row_topology` (SPEC-HAL-256) | Row identity ordering, logical index resolution, sorted index storage/versioning, topology dirty gating | Column geometry; mutating other engines | `src/engines/row_topology/mod.rs:1-25` |
| `virtualization` (SPEC-HAL-257) | Visible row windowing, viewport→row mapping, realization windows | Geometry, selection, scroll ownership, ordering decisions | `src/engines/virtualization/mod.rs:1-25` |
| `hierarchical` (HTS, SPEC-HAL-259) | Orchestration only, phase order **Topology → Geometry → Virtualization → Realization**; collapsed subtree = one visible block | Any engine mutating another (INV-HTS-001) | `src/engines/hierarchical/mod.rs:1-25` (INV-HTS-001..005) |
| `cell_mechanics` (CMS) | Cell layer atop HTS: realized-cell cache, cell-paint dispatch, editor reconciliation, edit lifecycle, cell hit-test/focus, permissions, validation, width measurement — "composition over subsumption: CMS owns an HTS field" | — | `src/engines/cell_mechanics/mod.rs:1-20` |
| `cell_source` | Universal cell access: Column = schema, Row = identity+structure (widget-specific), Cell = value+editable (universal); `row_archetype` distinguishes Data vs Band rows | — | `src/engines/cell_source/mod.rs:1-20` |
| `route_geometry`, `temporal` | Route/temporal substrates (SPEC-HAL-338, 334-336 lineage) | — | `src/engines/mod.rs:10-17` |

## 3. TabularSubstrate — the Orchestrator

`src/widgets/tabular_view/mod.rs:346-475`
[implementation: implemented; 151 members total, first 40 verified]:

- Structure: `column_model`, `geometry_table`, `header: HeaderDomain`,
  `body: BodyDomain`, `row_expansion`.
- Interaction state: `sort_state` (+ `comparator` and deferred
  `pending_comparator` — the SPEC-HAL-174A shape), `focus_state`,
  `edit_state`, `selection_state`, `ordered_selection_state`.
- Enforcement: `evaluation_guard`, `column_guard`, `row_guard`,
  `sort_guard` (`EvaluationPhaseGuard` etc. — guard types live in
  `src/widgets/tabular_view/guards.rs`).
- Intents: `pending_intents: Vec<TabularIntent>`, `on_intent` observer
  (SPEC-HAL-177).
- Engines are plugged in as trait objects:
  `row_topology: Box<dyn TopologyEngine>`,
  `virtualization: Box<dyn VirtualizationStrategy>`, with
  `engine_invalidation`, `visible_range: Option<VisibleRangeToken>`,
  `scroll_epoch`, `evaluation_mode`, and an `is_listview_embedded` flag.
- Consumer construction: `TabularSubstrate::new()` /
  `with_columns(...)`, `with_header_height`, `with_row_model`,
  `with_on_intent`, `with_comparator`; column management
  (`add_column`, `set_column_visible`, `set_column_width`,
  `mark_geometry_dirty`, …) [implementation: implemented —
  `src/widgets/tabular_view/mod.rs:480-641`].

Supporting files: `data_adapter.rs` (the SPEC-HAL-188 `DataSource` trait —
see `data-and-update-patterns.md` §4), `geometry.rs`, `header.rs`,
`body.rs`, `sort.rs`, `intents.rs`, `intent_policy.rs`, `dirty.rs`,
`guards.rs`, `cell_content.rs`, `cell_lifecycle.rs`, `separators.rs`,
`tree_paint.rs`, `view_config.rs`, `column_config.rs`,
`expandable_row_host.rs` (file inventory, `src/widgets/tabular_view/`).

## 4. ListView — the Row-Centric Composite

Identity: SPEC-HAL-179 defines ListView as row-centric with TabularSubstrate
as semantic authority [authority: draft-foundational — SPEC-HAL-179:3-8].

Live composition (`src/widgets/list_view/`): `list_view.rs` (the widget),
`core.rs` (`ListViewCore` shared state), `body.rs` (cell painting inside
the scroll viewport), `footer.rs`, `cell_host.rs`, `row_host.rs`,
`cell_painter.rs` (pluggable `CellPainter`), `actions.rs`,
`column_config_overlay.rs` [implementation: implemented — file inventory].

`ListViewCore` (`src/widgets/list_view/core.rs:111-220`, 116 members at
this revision, `inspect ListViewCore facets members` complete with zero
omissions) is the composite's single shared state:

- Substrate/data: `cms: CellMechanicsSubstrate` (the §2 CMS engine),
  `adapter: DataAdapter<S>`, `row_ids`, `row_count`, `row_heights`,
  `realized_cell_values` cache keyed `(row_id, ColumnId)`.
- Selection: `selection: OrderedSelectionState<RowId>` — exactly the
  SPEC-HAL-347 amendment recorded in SPEC-HAL-178: one selection state, in
  `ListViewCore`, mutated only through the shared reducer
  [authority: SPEC-HAL-178:10 (amendment note) |
  implementation: implemented — `:135`].
- Scroll partition: `body_widget_id`,
  `horizontal_scroll_link: Option<HorizontalScrollLink>`,
  `horizontal_scroll_freeze: Option<Rc<Cell<bool>>>`,
  `requested_scroll_y`, `viewport_height` — header and footer are outside
  the ScrollArea, the body is inside; the link carries the horizontal
  offset to header/footer each frame, and the freeze flag suspends
  horizontal scroll during column resize (SPEC-HAL-186's partition law,
  `Draft (Binding upon adoption)`) [implementation: implemented —
  `:144-165`].
- Interaction: `focused_column`, `focused`, `selection_mode`,
  `hovered_separator`, `active_resize_separator`, `dragged_column_id` +
  `drag_visual_offsets` + `ghost_occlude_range` (column reorder,
  SPEC-HAL-182 family), `intent_policy: TabularIntentPolicy`.
- Persistence: `view_id`, `app_namespace`,
  `config_store: Option<Box<dyn ViewConfigStore>>`,
  `default_column_config` (SPEC-HAL-185 persistence scope).

Selection presentation invalidation (0.189.3-beta): a routed selection or
focused-row change must repaint the exact retained `ListViewBody` paint
fragment in the same event boundary, and unchanged geometry does not
authorize layout invalidation — INV-347-PRESENTATION-1
[authority: binding (`Active / Binding`, SPEC-HAL-347:3) —
SPEC-HAL-347:93; SPEC-HAL-354:354-356]. Live mechanism: intent dispatch
reports whether selection changed
(`dispatch_intents_and_focus` returns `ListViewDispatchCallbacks` with
`presentation_changed`, `src/widgets/list_view/core.rs:1002-1051`,
`:1268-1279`); pointer paths repaint via `cx.invalidate_paint()` and the
keyboard path via `invalidate_paint_by_id(body_widget_id)`
(`src/widgets/list_view/body.rs:1202-1206` hover;
`src/widgets/list_view/list_view.rs:822-826`)
[implementation: implemented]. Executable evidence:
`retained_listview_pointer_and_keyboard_selection_repaint_body_without_layout`
(`src/tests/listview_dynamic_invalidation.rs:809`) — PASS in the
clean-checkout run at this revision recorded in
`audits/implementation-status.md` §3; that file also carries two
pre-existing failures on an unrelated paint-phase path, recorded there.

Cell-read hot path (traced 2026-07-24): `DataSource::read_cell` runs
once per visible row × body-slot column per **layout** evaluation —
`ListViewBody::layout` resolves geometry, computes the visible window,
and calls `realize_visible_cells`, which clears and refills the
`realized_cell_values` cache and the CMS cell store
(`src/widgets/list_view/body.rs:391-397`,
`src/widgets/list_view/core.rs:961-985`). **Paint performs zero
`read_cell` calls** — it consumes the caches only
(`body.rs:739-751` via `cms.realized_cell_value` /
`core.realized_cell_value_state`, `core.rs:987-996`). Consequence:
paint-only invalidation (selection, hover, focus) never touches the
provider; a viewport-changing scroll re-runs layout and therefore
re-reads exactly the visible window (SPEC-HAL-354 §6: ListView
viewport change ⇒ layout+paint) [implementation: implemented].

## 5. TreeView and the Hierarchical Stack

TreeView is a peer of ListView composed over HTS + column geometry +
selection engines [authority: SPEC-HAL-262:5-8 (`Draft (Binding upon
adoption)`)]. Live shape: `src/widgets/tree_view/{tree_view,body,footer,mod}.rs`
[implementation: implemented — file inventory]. Topology mutations funnel
as intents (SPEC-HAL-337 amendment to 259 §4.1/§8: consumers do not mutate
topology directly; the shared topology substrate owns it)
[authority: SPEC-HAL-259:3-4]. Tree-over-table projection semantics are
SPEC-HAL-172; hierarchical row math lives in `engines/hierarchical`
(collapsed subtree = exactly one visible block, INV-HTS-003).

## 6. Distinctions That Must Not Blur

- **Geometry vs presentation vs data vs intent.** Column geometry: engine-
  owned, epoch-versioned (§2). Presentation state (hover, resize handles,
  drag ghosts): composite core state (§4). Consumer data: behind
  `DataSource`, provider-authoritative order revisions (§3 supporting
  files; `data-and-update-patterns.md` §4). Interaction intent: typed
  `TabularIntent` queue, drained at the deferred-mutation boundary
  (SPEC-HAL-177, `input-events-focus-and-actions.md` §7).
- **Interaction policy is per-widget.** Policies are declared by each
  widget's governing SPEC (Display/Input/Interactive); nothing here
  generalizes a policy across widgets (PRE-FLIGHT.md §B2 discipline).
- **Reuse law.** Row/cell identity, reuse, and dirty discipline for every
  substrate consumer is SPEC-HAL-189 (`Binding`); cache-eviction specifics
  are explicitly out of its scope (SPEC-HAL-189:3-8).

## 7. Related Catalog Provenance

The complete per-widget catalog exists (`widget-catalog.md`, including
`aligned_order_book` and the other market-detail composites) but is
verified against the working tree — its base commit plus the four
still-uncommitted market-detail files, on owner order; it re-pins to a
clean revision when that unit commits (see `index.md` registry). Nothing
in this guide depends on those files.
