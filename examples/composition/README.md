# Composition

A current-source, native example with two ordinary Rust packages:

- `halcyon-composition-components` owns reusable `DocumentEditor` and `Summary`
  composition objects and an explicit in-memory `Documents` service.
- `halcyon-composition-host` is a separate consumer. It owns the heterogeneous
  collection, Screen, semantic action provider and private bounded worker transport.

Both packages are local examples, version `0.1.0`, with `publish = false`.
They use the checked-out Halcyon source by path. This is not a claim that the
additive construction/typed-access APIs are in published `halcyon-rs 0.274.0-beta`.
Native `App::run` and its `UiWakeHandle` are required; there is no Web adapter.

From the repository root:

```sh
cargo test --manifest-path examples/composition/Cargo.toml --locked --offline --workspace --all-targets
cargo test --manifest-path examples/composition/Cargo.toml --locked --offline --workspace --doc
cargo build --manifest-path examples/composition/Cargo.toml --locked --offline -p halcyon-composition-host
cargo run --manifest-path examples/composition/Cargo.toml --locked --offline -p halcyon-composition-host

# Two retained native windows of the same application:
cargo build --manifest-path examples/composition/Cargo.toml --locked --offline -p halcyon-composition-host --example window_composition
cargo run --manifest-path examples/composition/Cargo.toml --locked --offline -p halcyon-composition-host --example window_composition
```

The local workspace has its own lockfile. It changes no root dependencies,
features, workspace membership or package versions. Offline commands require
the existing Halcyon dependencies in the local Cargo cache.

## Independent ordinary widget availability

The `widget_availability` example uses the components package's
`AvailabilityDrag`, an independent absolute Drag widget. Its implementation
in `examples/availability_support/availability_drag.rs` is shared with the
root mounted tests and is included in the Halcyon package. Each instance owns
one `WidgetEnabledState` by value, returns its reference through
`Widget::enabled_state` for the whole mount, and reads `is_enabled` for its
local input, focus eligibility and paint. The state has no public setter.

```sh
cargo build --manifest-path examples/composition/Cargo.toml --locked --offline -p halcyon-composition-host --example widget_availability
cargo run --manifest-path examples/composition/Cargo.toml --locked --offline -p halcyon-composition-host --example widget_availability
```

Drag an enabled surface to change its preview and release to settle its value.
Right-click a surface to request its own disable. The host buttons request
enabledness through the concrete `WidgetHandle`. Requests leave the old value
effective until ordinary engine settlement. A disable retires a tentative or
active drag and preserves the settled value; enabling again requires a fresh
press. Each instance maintains its own local interaction and consumes the
ordinary gesture/capture terminal callbacks. Halcyon retains ownership of
arbitration, capture, focus, deferred settlement and retained invalidation.

## Independent ordinary discrete activation

The separate `discrete_activation` example mounts two independent
`ActivationCounter` widgets from the shared, root-packaged
`examples/availability_support/discrete_activation.rs`. Each uses the
public `DiscreteActivationState`, owns only its count and presentation, and
uses the ordinary handle-based availability requests.

```sh
cargo run --manifest-path examples/composition/Cargo.toml --locked --offline -p halcyon-composition-host --example discrete_activation
```

Press and release inside a counter to increment it once. Leaving during a
press disarms it even if the pointer returns. With the default navigation
policy a focused counter also increments on the matching activation-key
release. Enable and disable each instance independently using the host
buttons.

## Independent ordinary managed action presentation

The same application also offers **Tint theme** and **Larger text**. These
author and select complete Themes through `AppContext::set_theme`, then
explicitly regenerate the control's owned prepared appearance. The custom
control declares its actual font-size/slot-spacing layout dependencies with
`Widget::theme_change_requires_layout`; its prepared padding is settled in
ordinary Update. Omitting that query keeps conservative layout invalidation.
Theme changes preserve the mounted control, its operation and interaction.

The `managed_action_presentation` example binds an independent painted
`ManagedActionControl` and an ordinary Button to the same current-record
credit operation. The root-packaged shared source is
`examples/availability_support/managed_action.rs`. Its widget owns the
ordinary enabled and discrete activation states, reads the current action
projection, reports changed measurement or paint dependencies, and lets the
common release operation settle managed delivery.

```sh
cargo run --manifest-path examples/composition/Cargo.toml --locked --offline -p halcyon-composition-host --example managed_action_presentation
```

Invoke either control, switch the current record, pause or hide the operation,
and set each presentation's gate independently. The application Screen owns the
credits, subject and availability. Collapse and expand the independent panel
using the ordinary split owner.

The same application also demonstrates application-owned component appearance.
Choose Solid style or Outlined style while using the managed operation. The
body and two repeated decorative marks use an exact Product declaration and
the common checked appearance preparation and resolver. The marks separately
show credited state and operation availability. Roomier style changes actual
padding through Update and Layout. Light and Dark explicitly derive a new
owned skin from the current theme. These replacements keep the mounted control,
its shared activation state and the actual operation provider.

## Try the ordinary application


The initial window has two independent editors for document A and one passive
summary for B. Editing uses the stock single-line `TextField` and its ordinary
editing/selection policy. The surrounding scroll area accommodates seven views.

1. Type different text in the two A editors. **Apply** in the first commits its
   draft. The second keeps its text and reports its base-revision conflict;
   its Apply action is refused. **Cancel** restores the current committed text.
2. Use **Add A**, **Add B** and **Add summary** to mix component types, up to seven.
   Existing neighbors keep their mounts and independent local state.
3. **Retarget** an editor. The screen settles its current draft, then prepares
   the other document's editor. If the open is refused, the same editor,
   draft and pending preview stay active. On success, the old document's
   draft is preserved and the other document opens with a fresh session in
   the same logical slot. The new editor appears at the end of the list.
4. **Remove** an editor, then try **Unavailable service**. That is the same
   production constructor using a genuinely unavailable service implementation.
   It refuses after candidate installation and removes only that candidate.
   **Reopen** restores the last removed component's durable draft with fresh
   form storage, mounted controls and request identity. Its slot must be free.
5. **Preview** analyzes that view's current committed document snapshot; Apply
   first to include draft edits. A newer preview supersedes only that view's
   prior preview. **Analyze document** starts a separate document-owned job.
   Both A and B may have their own job; removal of an initiating view does not
   cancel document work. Readouts label the exact request and source revision.
6. Toggle **Light / Dark** and scroll. All controls use the ordinary enclosing
   Theme; this example adds no widget skin or Escape policy.

Construction commands are accepted into a bounded owner queue, then installed
at post-route settlement. A handled construction request is not a claim that
opening succeeded: a real service refusal appears in the status. Transport
dispatch failure after request registration likewise becomes that exact accepted
ticket's terminal failure, rather than relabeling owner acceptance as rejection.

## Reusable public surface

The host calls only the library's documented public operations:

- `Summary::mount/project/remove` and `Summary::root`: a two-widget readout
  usable without documents, workers or the host's runtime enum.
- `DocumentEditor::mount_under` receives the live parent Flex handle, a
  `DocumentPort`, durable `DraftKey` and `DocumentId`. Its private `Summary`
  supplies the third composition level: host → editor → summary. The
  component defines the assembly. The widget tree owns the widgets. Use
  `DocumentEditor::mount` when you have the immediate parent node in the
  current structural context.
- `bind_actions` binds its real Buttons to the library's explicit semantic
  action definitions. The host supplies the ordinary Screen operation owner;
  no second business `on_click` handler is installed.
- `input` returns an owned `DraftInput` port for that exact form incarnation.
  The stock input callback uses this same port. External text adapters can emit
  owned values without widget handles, model access or synchronous UI callbacks.
- `drain` transfers one owned `DraftOutput` through the actual FormBinder.
  The host consumes all output before Apply, Cancel, retarget or removal.
- `project` accepts an owned `EditorProjection`. It updates private checked
  handles narrowly and advances `last_applied_revision` only after success.
  Partial success is retained; already successful fields/peers are not replayed.
- `root`, `session`, `document` and `draft_key` expose attachment/domain identity,
  not private topology. `remove(&mut self, tree)` checks and removes its actual UI
  subtree. A wrong-tree/type refusal retains the object and cleanup ownership for
  a correct-tree retry. Dropping an object alone does not remove its subtree.

The host owns explicit retirement order: drain accepted values; check/remove the
component's real root; then retire its document registration and view-preview
admission and drop the composition object. A non-retirement UI refusal retains
membership and registration. Already-retired UI permits logical retirement.
The host never downcasts a private descendant.
The scroll area's sealed content root, toolbar, Screen root and unrelated
components survive dynamic changes. All structural work occurs in `mount` or
`flush_pending_actions`; `Screen::update` only projects retained values.

Retarget uses the same construction, button binding and removal as ordinary
Add and Remove. It prepares the new editor using the document service without
publishing another live session. Only a ready replacement retires the previous
editor and takes its logical slot. No eighth live registration is needed.
See [replace an editor without losing the one that is open](../../docs/guide/application-structure.md#replace-an-editor-without-losing-the-one-that-is-open)
for the visible sequence and the focused refusal test.

AppRoot's ordinary Screen push/pop callbacks have no tree. On leave, the Screen
settles its emitted form values, retires all view sessions/previews and drops old
form bridges without touching UI. AppRoot removes the old subtree. The same
Screen retains its application runtime while covered. Return mounts fresh sessions,
handles and forms for the retained logical selection. The final runtime owner
closes/cancels its transport without a UI join. The example adds no navigation
product or hook.

## Document, draft and request policy

`Documents` is one explicitly passed owner. Its clones share that authority,
not widget editing state. Committed text and accepted drafts are limited to
16,384 UTF-8 bytes. Oversized input is refused visibly without truncating the
editor or silently analyzing different input. There are two fixed documents,
seven durable draft slots (at most fourteen document/draft pairs) and seven
live registrations. Session identities and revisions use checked increments;
exhaustion is an ordinary refusal. A stable draft key never serves as a session.

Apply accepts only the captured base revision. It preserves conflicting drafts
without merge or overwrite. Cancel restores current committed content for that
draft. A remount creates a new FormBinder and writer, so late emission into an
old store cannot change a successor with the same visible names or draft key.

Workers receive only immutable bounded text, exact tickets and cancellation/
publication capabilities. Analysis computes UTF-8 bytes (`len`), physical lines
(`str::lines`, including its LF/CRLF/trailing-terminator semantics) and Unicode
whitespace-separated words. Completion payloads contain fixed-size counts and
finite failures, never source strings.

The host has exactly two persistent worker threads, work capacity eight, at
most eight outstanding leases, sixteen terminal envelopes and a four-record
settlement budget shared with late terminal cleanup. Independent jobs are
document-owned, one in flight per document, with two bounded last-result slots.
Terminal history retains sixteen tickets. Latest-wins is local to view previews.

The UI never waits for a worker or queue lock: submission and drain use
`try_lock`, and public operations run after document/form borrows end. A busy
dispatch remains distinct from a closed route. Workers alone wait for capacity.
`park`/`unpark` retain wake permits across cancellation/closure races. Completion
and terminal publication precede notification; disarm/recheck closes the empty
queue race. Receipt and actual terminal readiness are separate lease gates.
Shutdown closes admission and unparks both workers without joining unfinished
threads on the UI path. Queue notification does not imply result application.

## Qualification scope

Tests exercise the production constructors, document owner, form ports, host
settlement, request ledger and transport. Private owner fixtures pause real
construction/publication stages; they add no public testing API or product flag.
They establish pending E1/E2/E3 timing, late writers/results, exact lease bounds,
at-most-once admission, candidate cleanup and partial projection progress. The
actual public AppRoot push/pop/rebuild path qualifies tree-less leave/return;
detailed production Screen tests cover old form/result refusal and pending jobs.
The separate consumer also exercises public wrong-tree removal and retry for
both reusable components. The established E1/E2/E3 neighbor keeps an actual
unsaved independent draft, its original root and registration.

Native observation uses the ordinary application entry and actual stock controls.
Short CPU jobs may finish before a human closes a view; that is not described as
pending-close proof. Controlled owner tests establish that exact interleaving.
There is no physical-HID/scanout, browser, performance or subjective usability
acceptance claim.

## Two retained native windows

`window_application()` uses the same production Screen and component ports as
`application()`, with an explicit primary/secondary presentation policy. The
original entry still has all seven slots. The new primary opens at 980×760 and
owns slots 0–3; its two A editors and B summary occupy 0, 1 and 2. **Open window**
requests one 820×640 secondary through the ordinary retained-window API. That
role owns slots 4–6, initially an A editor and B summary at 4 and 5.

Both Screens belong to one App and WidgetTree. They explicitly share one private
application runtime: Documents, the ledger, two workers, eight outstanding
leases/work capacity, sixteen terminal envelopes/history and a four-record budget
per shared-owner settlement invocation, including late cleanup. There is one
document job per document globally. Opening a window creates no pool or ledger.
Each Screen owns its own forms, mounts, action subjects and projection progress;
the independent component author needs only the public ports described above.

Try different unsaved A text in each window. Apply in one, then inspect the
other's retained draft and conflict; Cancel explicitly restores current committed
text. Add B in the primary and a summary in the secondary to reach seven global
components. Each role refuses additions beyond its own slots. Retarget, Remove,
Unavailable service and Reopen operate only in that window's role.

Preview remains latest-wins per concrete live view. Analyze document starts the
shared document-owned operation; another window cannot start a second job for a
busy document. Close the secondary with an unsaved draft, then reopen it. The
runtime retains its actual logical component selection and durable draft keys;
fresh sessions, forms, handles and preview owners replace the retired incarnation.
Old writers/results cannot target the successor. Primary neighbors and independent
document work remain alive. The same rules apply to tree-less Screen leave/return.

The primary displays actual secondary receipt changes: Queued, Mounted, Closing,
Closed or Failed. Duplicate open is unavailable until a terminal receipt; an
immediate typed refusal is reported without claiming attachment. **Close window**
requests the primary's exact secondary receipt, or the secondary's own receipt.
Normal native close follows the same lifecycle. No receipt timer or extra frame
pump is installed. The last Screen/runtime reference closes admission and unparks
the two workers without a UI join.

Switch Light / Dark, scroll, and resize the secondary to 600×500 or primary to
820×640. Input and actions stay local to their actual native attachment. Mounted
owner tests establish shared limits and controlled pending retirement/publication;
actual native observation establishes separate attachments and the interactive
flow. Fast CPU completion is not pending-close proof. This remains current-source,
native-only qualification, without physical input, scanout or browser claims.
