---
doc-id: halcyon-guide-multi-window-editors
class: first-class
authority: explanatory-non-binding
halcyon-revision: 5f0c51ec7e4f1b13c97dfc5b46e67687e9cac0b7
verified-at: 2026-12-05
governing-specs:
  - SPEC-HAL-002
  - SPEC-HAL-020
  - SPEC-HAL-087
  - SPEC-HAL-101
  - SPEC-HAL-148
  - SPEC-HAL-151
  - SPEC-HAL-154
  - SPEC-HAL-161
  - SPEC-HAL-162
  - SPEC-HAL-163
  - SPEC-HAL-207
  - SPEC-HAL-248
  - SPEC-HAL-309
  - SPEC-HAL-328
  - SPEC-HAL-354
  - SPEC-HAL-406
  - SPEC-HAL-407
  - SPEC-HAL-408
  - SPEC-HAL-409
  - SPEC-HAL-410
  - SPEC-HAL-411
---

# Edit shared data in two native windows

The complete [Experiment Editors source](../../examples/window_editors.rs)
opens two instances of one `ExperimentEditor` Screen through ordinary
`App::run`. Each native window has its own retained draft, controls, action
route and modal stack. The committed experiment is explicitly shared.

From a current checkout:

```sh
cargo run --locked --example window_editors
cargo test --locked --example window_editors
```

These are **unreleased source APIs**, absent from published `0.274.0-beta`.
The header retains the adopted window contract base. The checked text
projection described below is binding under [HAL-407 §14](../specs/SPEC-HAL-407-Typed-Widget-Access-and-Mutation.md)
and implemented at `3b3af11f4ccee84d1b92a55609d9801162b5c64d`.
Native window lifecycle evidence from its implementation remains separate from
the checked projection's qualification below.

## The complete entry

`application()` creates one `Rc<RefCell<Experiment>>`, constructs editor A,
and returns its `AppConfig` and Screen. `main` passes both to `App::new(config)`
and `App::run(screen)`. There is one App, context, retained tree, common frame
and renderer. No startup occurs merely by importing the example module.

The initial experiment is **Optical survey**, mode **Survey**, revision **1**.
A starts at 700 × 500 OS-logical units. Its **Open second editor** operation
constructs another `ExperimentEditor`, sharing that one committed record, and
requests a 660 × 480 native window through its current `ScreenContext`.

The existing target owners derive each view's effective scale and logical
allocation from that window's physical extent, platform density and App UI
scale. Resizing B changes B's allocation. Controls and popups use the local
allocation; screens do not assign rectangles or choose a union viewport.

## Three different kinds of state

| Owner | Contents | Lifetime |
| --- | --- | --- |
| Shared `Experiment` | Pure name, acquisition mode and committed revision | Explicitly shared by A and B; survives closing B |
| Each `ExperimentEditor` | Draft/base revision, FormBinder and typed slots, local status and close decision | One Screen instance; a new B gets a fresh session |
| Each mounted view | Concrete typed TextField, ComboBox and Label handles; bound Buttons | Its actual retained mounts; retirement makes old handles invalid |

The shared record contains no widget, binder, context, native target or service.
Field callbacks hold only their local `ValueWriter`. The name callback moves an
owned String; the mode callback converts the committed option to the owned
`Mode` enum. It does not borrow the experiment or capture a mutable destination.

`flush_pending_actions` drains both slots through the same form boundary into
owned values, then changes this editor's draft outside that borrow. Apply,
Reload and the close decision drain first as well. Several pending field
values therefore reach the operation together without polling widgets.

`update` reads the pure committed record and releases its borrow. It passes
this Screen's draft name to `set_text_field_text`, then passes its three
finished readouts to `set_label_text` on the existing mounts.

```rust
tree.set_text_field_text(&mounted.name, &self.draft.name).expect("current editor name mount");
```

An equal effective field value leaves the caret and selection in place.
Changed text records layout invalidation without submitting a form value or
requesting a frame.

Reload decides what goes in the draft. Projection then shows that value on
this existing TextField. The sealed ComboBox still uses its separate qualified
owner operation at post-route settlement. B's commit still changes A's
committed readout without replacing A's draft.

## Open is an owned request

`open_window(options, screen)` consumes the supplied concrete Screen only on
successful request admission. `open_boxed_window` follows the same route for
an existing `Box<dyn Screen>`. Formatting the refusal does not require the
Screen to implement Debug. `WindowOpenError::into_parts` recovers the original
options and Screen, including a boxed Screen's object identity.

The calling context must belong to a live native attachment. Validation checks
runtime support, that explicit context/origin, nonzero size and checked identity
availability before enqueueing. An unbound context cannot guess a window from
OS focus. If its originating Screen retires before deferred admission, the
request fails as `ParentRetired`.

On success the engine owns the queued Screen. The `WindowViewHandle` owns only
an App-qualified identity and receipt. Cloning or dropping it neither owns nor
closes the window. A stores B's handle to display progress and decide when its
Open command becomes available again:

| Receipt | Meaning |
| --- | --- |
| `Queued` | The request was accepted; no mount or presentation is certified |
| `Mounted` | The attachment/Screen lifecycle was admitted; startup/pixels may still be pending |
| `Closing { failure }` | Ordered retirement is in progress; unfinished work/resources remain owned |
| `Closed` | Normal retirement and physical release completed |
| `Failed(reason)` | A typed failure with completed cleanup |

Platform creation, render-target creation, attachment admission, content startup
and teardown retain useful diagnostics. Incomplete cleanup stays Closing. A
changed receipt uses the existing wake so an ordinary subsequent update can
project it; unchanged receipts do not schedule idle frames. Once admitted, B is
independent of the origin's Screen stack, while primary application Quit retains
its App-wide policy.

## Local operations and shared revisions

Apply, Reload and Open are real typed semantic actions. Both editor instances
declare the same definitions, while the actual provider lifetime, subject and
attachment qualify each activation. The registered owner's implementation
performs the operation; a toolbar-local callback does not duplicate its policy.

Apply compares the draft's base revision with the shared committed revision.
If they differ, it preserves every draft field and reports a conflict. It does
not overwrite the committed record or silently reload. A successful changed
Apply copies the draft fields, increments the committed revision once and
updates that editor's base. Applying equal values does not advance revision.
Reload explicitly copies the current committed values into the local draft/base
without changing shared data.

Try the distinguishing sequence:

1. Edit A without Apply.
2. Open B, edit its Name and/or choose Detailed, then Apply.
3. A's committed readout changes while its draft stays intact.
4. A's Apply reports a conflict. Its Reload explicitly replaces that draft.

The same common frame updates both retained projections. Each host's preparation,
paint and compilation use that target's geometry and resources. A pending role
or unavailable secondary target does not certify or block another host's output.

## Local confirmation, closing and reopening

A dirty secondary close drains its form and opens one local confirmation,
returning `KeepOpen`. Repeated requests do not stack duplicate dialogs.
Dirty means local field changes since that editor's last load/Apply; a peer's
new revision does not manufacture an unsaved local edit.
**Keep editing** preserves the local draft. **Discard and close** authorizes
a subsequent close of this same view, without Apply. A clean secondary may
close directly. Engine Escape/Capture and modal ownership remain unchanged.
The modal shields B's base; A retains its own independent operation route.

`ExperimentEditor::window_close_requested` opens `CloseDraft` with
`ScreenContext::nav_open_modal`. `CloseDraft` forwards ordinary settlement to
its existing `Dialog`; an accepted dialog button queues
`ScreenContext::nav_close_modal` through that same context. These requests keep
their originating attachment and ScreenEntry lifetime until settlement, and
each is revalidated after preceding navigation mutations. If the originating
ScreenEntry retires first, its queued operation is discarded and any owned
Screen payload is dropped; it cannot act on the replacement entry. A later OS
focus change cannot retarget the request. Legacy unqualified `AppContext`
navigation still names primary application composition; it is not the local
route used by the editor's confirmation.

`request_window_close` is asynchronous and coalesces repeats. Wrong-App,
retired and primary-window requests refuse explicitly. The engine retires the
view's projection participation while its host is live, cancels actual input
and captured editing owners, quiesces its local overlay, calls required leave
and unmount hooks, drains removed owners, completes domain retirement and
releases the remaining physical resources. Refused cleanup retains its stage
and Closing diagnostic; completed callbacks are not replayed.

A enables Open again after B reaches Closed or Failed. It constructs a new
Screen with a fresh binder, controls, provider/subject lifetime and WindowId.
Old writers, activations, signals and continuations cannot attach to it. The
shared committed record survives because it has an independent ordinary owner.

## Supported scope and qualification

Retained opening is supported through **ordinary native `App::run`**. WASM and
the dedicated headless UI worker return `UnsupportedRuntime`; another canvas
or worker is not presented as a native window. Existing standalone native/Web
TODO and Hosted TODO remain their own bounded consumer paths.

On 2026-12-09, the checked projection passed the retained-field tests and the
Experiment Editors and Composition test suites. A separate controlled consumer
mounted both actual Experiment Editors and verified peer commit, conflict and
explicit Reload on the same field and readout mounts. The repeated equal
projection left those controls clean. This did not open native windows or
requalify desktop input, presentation or browser behavior.

The original native-window qualification separates engine-owner fixtures,
actual native output/input, and browser compatibility. Injected AppKit/CDP
events are not physical HID or scanout. Target-metric fixtures cover scale combinations that
were not observed on physical multi-monitor hardware. No Windows/Linux runtime,
OS IME automation, subjective visual acceptance or full Workbench claim follows
from this example. The native workflow and final source-bound receipts must be
reviewed with those limits before treating the implementation unit as qualified.

See [application structure](application-structure.md),
[owned form transfer](data-and-update-patterns.md), and the
[example README](../../examples/window_editors/README.md).
