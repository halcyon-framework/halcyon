# TODO

TODO is a complete in-memory reference application: a project tree, a provider-sorted task list, contextual task drafts, and ordinary command menus and modals. It starts in Light at 1080 × 660 logical pixels. The sun/moon Theme menu offers Light, Dark and System; theme changes preserve current data and drafts. It uses the current Halcyon checkout; it is separate from the minimal [registry-first starter](../../docs/guide/getting-started.md).

From the repository root, run the native application:

```sh
cargo run --locked --example todo
```

The normal Rust toolchain and platform build prerequisites are required. No browser tools are needed for native use. The application model and provider tests run with:

```sh
cargo test --locked --example todo
```

For the same application in a desktop WebGPU browser, follow the [Web build and serving instructions](../web_todo/README.md). Both entries compile the source in this directory; there is no second Web UI.

## Source ownership

```text
todo/
├── main.rs
├── app.rs
├── model/
│   ├── mod.rs
│   └── fixtures.rs
├── screens/
│   ├── mod.rs
│   ├── home.rs
│   └── overlays.rs
└── views/
    ├── mod.rs
    ├── toolbar.rs
    ├── footer.rs
    ├── projects.rs
    ├── tasks.rs
    └── inspector.rs
```

`app.rs` creates the standalone App and theme. `TodoScreen::mount` composes the retained UI; the Screen has no dummy Widget or legacy `build` override. The [toolbar](views/toolbar.rs) owns Search and its binder, and the [footer](views/footer.rs) owns its eight typed output handles and local projection. Projects, the task table and the inspector remain separate view owners. Ordinary Widget/Flex subtrees, the project TreeView and the inspector's ScrollArea/explicit GroupBox use standard consumed recipes. The inspector recipes bind its direct content row and body before layout; other specialized owners retain their existing Panel, SplitPane and scroll wiring.

The model owns stable TaskId/ProjectId identities, civil dates, filters, drafts and commands. The task adapter is the sole confirmed row-order authority. The custom cell painter consumes prepared presentation facts; real Checkbox, Choice and DateTimePicker controls own cell input. Completed table dates show a read-only Completed caption. The form retains the actual date and disables its date picker while the displayed task or draft is completed; reopening restores date editing. The ordinary task form edits a per-task draft; Apply publishes valid changes, Cancel restores committed values. Data is discarded on exit.

Double-click a task or press Enter on the focused row to open its inspector. The form stays on that task while selection and focus move. Actions follows the focused task, and a row context menu uses its captured selection. Ordinary row Escape closes the inspector after editor and popup handling. Filtering out its task also closes it. Both paths preserve unapplied drafts, which return when that task is explicitly opened again.

The inspector also keeps its settled SplitPane proportions across close/reopen
within one `Mounted` bundle. The live split owns settled input choices. Just
before replacing it with Flex and removing the form, the Screen reads that
current checked mount's `SplitPaneRatios`. Reopening applies the saved pair
after the independent authored `0.634` reset. Unfinished and cancelled drags
are excluded; current panel minima can still constrain visible widths.
Full Screen reconstruction starts from the authored defaults, and no process
storage or session restoration is added.

To try this with no editor or popup active, release the divider drag, click
the task's name in the **Task** column and press plain row Escape. Double-click
that name to reopen, then double-click the inspector divider to reset.
Divider focus alone does not close the inspector; completion, Priority and
Due date have separate control paths from the painted task name.

This proportion flow was verified on 2026-12-10 at source
`4fa7be0b28ab6784e0bbcfe09456e909e7ddbbbd`; it is absent from the published
`0.274.0-beta` archive. The
[complete guide flow](../../docs/guide/application-structure.md#keep-proportions-when-an-inspector-is-recreated)
connects the actual close/reopen source and independent reset to the public API.
Its evidence is controlled owner/router/layout tests and WASM compilation,
without a new desktop-input or browser-runtime qualification.

In current source, each inspector attachment owns a FormBinder with nine typed
owned-value slots, and Search owns a separate mount-local binder. Field callbacks
retain only their writer. Name and multiline Notes emit changes through the real
text editors; Project, Priority, completion, RGB color, civil date, minute estimate
and tag IDs retain their domain types. Settlement drains a subject-qualified batch,
then mutates Planner outside the binding guard, with completion last. Apply,
Cancel and retarget drain first. Failed Apply retains the draft; Cancel consumes
prior input without replay, and subsequent accepted input can start a new draft.

Retargeting by explicit task activation preserves the outer inspector, its sealed
ScrollArea, direct content row, GroupBox and body placement, while recreating only
the inner fields with B's fresh binder and immutable TaskId.
Old A writers cannot affect B. The same-task form retains unaffected field mounts
across ordinary edits and completion toggles. Structural reconciliation occurs in
post-route settlement; retained `Screen::update` neither polls fields nor changes
the tree structure. Views retain `WidgetHandle<W>` values and use checked scoped
reads/updates with explicit paint or layout effects. A genuine Notes/Tags or
layout-owner replacement captures its new concrete mount; an old handle does not
bind to its successor. Node IDs are resolved only for immediate structural,
focus, availability, action or qualified composite-editor interoperation.

New task also owns a fresh binder for its Name/Project inputs. It drains both
before Create or Cancel, validates through Planner, then releases the model
borrow before emitting a result or changing the UI. A deliberate modal rebuild
still clears Name without recapturing focus; ordinary edits retain the form.
See the [inspector source](views/inspector.rs),
[settlement owner](screens/home.rs) and
[owned-value guide](../../docs/guide/data-and-update-patterns.md#current-source-receive-owned-form-values).
The [retained-inspector guide](../../docs/guide/application-structure.md#keep-an-inspector-mounted-while-switching-records)
connects activation, recipes and application-owned draft/validation policy.
Closing and reopening creates a new form; switching records while it stays open
retains its shell and retires only the prior fields and writers. Same-task Name
projection updates its existing TextField through `set_text_field_text`.

The GroupBox/ScrollArea recipes, horizontal option, `form_field`, `FormBinder`
and checked TextField projection used here are available in published
`0.280.0-beta`. This exact consolidated TODO source is a later current-checkout
example, not the release archive's demo. Its scoped 2026-12-10 qualification
at `eba89b4fa9013a51998b9c4ea2ad0077920a5272` is recorded in the guide;
earlier dated source and registry qualifications keep their original scope.

## Mounting under an existing App

Import `main.rs` as a Rust module, following the same source-sharing convention as Showcase. Construct `todo::TodoScreen::new()` as an ordinary Screen. Importing the module does not start an App; call `todo::run()` only for the standalone entry. `todo::todo_theme(false)` constructs the example's initial theme.

A complete runnable [Hosted TODO](../hosted_todo/README.md) demonstrates a parent
with its own Workspace header and allocated child frame. The parent reborrows
the same App/tree into `ScreenFrameContext`, then calls the child's unit-returning
`Screen::mount` once. TODO and its NewTask modal both implement this mount-only
path directly; it is not an API of published `0.274.0-beta`.

Forward `on_enter`, `on_leave`, the consuming result of `handle_input`,
`flush_pending_actions`, `update`, `mark_rebuild` and `take_rebuild_flag` once.
Also forward all six action hooks: `action_definitions`, `default_action_request`,
`evaluate_action`, `execute_action`, `evaluate_action_confirmation` and
`complete_action`. AppRoot indexes the registered parent, so construction alone
does not enroll the child's commands. The [complete source](../hosted_todo.rs)
preserves TODO's actual owner and arguments through these delegates.

The current App remains the sole route/modal/input owner; New task and Delete
use its ordinary modal stack. A deliberate rebuild replaces the whole parent
and child root; ordinary retained edits do not. Leaving delivers the child's
normal lifecycle, and returning creates fresh mounts. This bounded one-child
host does not supply independent nested navigation, multiple action namespaces,
signals or retained child-window attachment.

See the [application structure guide](../../docs/guide/application-structure.md) for the model/provider and draft boundaries. This example demonstrates one screen and local data; it does not demonstrate persistence, accounts, asynchronous services or multi-page navigation.

## Qualification boundary

The current source is a local reference candidate, pending maintainer visual acceptance. Historical registry-template and earlier Task Planner receipts are scoped separately in the structure guide. They do not qualify this source as a published registry starter. Physical input, mobile and other unobserved platforms are not implied by native compilation or desktop WebGPU observations.
