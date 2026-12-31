---
doc-id: halcyon-guide-background-jobs
class: first-class
authority: explanatory-non-binding
halcyon-revision: 29388647dd6dc9e5bbea177c94b09425194b16c4
verified-at: 2026-12-26
governing-specs:
  - SPEC-HAL-407
  - SPEC-HAL-409
  - SPEC-HAL-410
  - SPEC-HAL-411
  - SPEC-HAL-427
---

# Handle a result that arrives after the user moves on

An editor sends a snapshot for analysis. The user keeps typing, closes a
second window and opens it again. A result arrives. Should the application
keep it? Try two operations on the same text that need different answers.

Run [Async Analysis](../../examples/async_analysis.rs) from the
[shared native checkout](index.md#learn-by-building) root.
This exercise runs entirely on your machine.

~~~sh
cargo run --locked --example async_analysis
~~~

## Observe two kinds of result

1. Replace the entire editor contents with the following two lines. Use
   one LF between them, no trailing newline and the single character `é`.

   ~~~text
   café λ
   x
   ~~~

2. Choose **Analyze latest**. Note the revision next to the preview.
   Expect `10 bytes · 2 lines · 3 words`. The accented letter and the
   Greek letter use two UTF-8 bytes each.
3. Choose **Start two document jobs**. Wait for both results and note
   their revision. Open a second window with **Open analysis view**.
   It sees the document jobs. Give it its own preview with **Analyze latest**.
4. Append `y` to the last line in the primary window. Both current previews
   disappear. The two job results still name the previous revision.
5. Analyze again in the second window. Its preview now counts 11 bytes.
   Close that window and open another. The new view starts without a
   preview. The document jobs are still there.

The preview answers “What am I looking at now?” A document job answers
“What happened to the work I requested on that snapshot?” An export
receipt is another example of the second kind. Label it with its own
revision so people can tell what they exported.

## Decide which result still counts

Start with the exact types in [the model](../../examples/async_analysis/model.rs#L24-L42).
These definitions belong to the example. They are useful even if the
actual work happens on another computer.

~~~rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestOwner {
    Preview(ViewLifetime),
    DocumentJob(JobId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RequestTicket {
    pub document: DocumentId,
    pub revision: Revision,
    pub request:  RequestId,
    pub owner:    RequestOwner,
}

#[derive(Clone)]
pub struct Work {
    pub ticket: RequestTicket,
    pub input:  Arc<str>,
}
~~~

A revision identifies the input. It cannot distinguish two requests for
the same input. A window title cannot distinguish a closed preview owner
from its replacement. The ticket gives each decision its own field.

Follow [`Model::admit`](../../examples/async_analysis/model.rs#L356-L407).
Admission means deciding whether an arriving message can change the
application's state.

| Incoming result | Decision | Effect |
| --- | --- | --- |
| Known request ID with the wrong document, owner or revision | `WrongDocument`, `WrongOwner` or `WrongRevision` | Leave the real request outstanding. |
| Correct preview ticket, document edited since dispatch | `StaleRevision` | Finish the obsolete request without displaying its counts. |
| A later preview was requested by the same live view | `Superseded` | Leave the newer request alone, even at the same revision. |
| Preview belonged to a closed view | `RetiredOwner` | Never transfer it to a new view. |
| The current preview was canceled before settlement | `Canceled` | Consume its reply and leave the preview empty if an edit has cleared it. |
| Correct, successful job for an earlier document revision | `Accepted` | Update that job's slot with its own revision. |
| Exact repeat of a recently finished ticket | `Duplicate` | Leave the result unchanged. |

Each row isolates one condition. After ticket validation, the
[preview disposition](../../examples/async_analysis/model.rs#L331-L347)
checks retirement, supersession, recorded cancellation, then revision.
The model remembers 16 finished tickets. Once an ID falls out of
that history a late repeat is unknown, which still leaves the data alone.

### Reproduce the race without racing the mouse

Read [this test](../../examples/async_analysis/tests.rs#L35-L53). It
issues A, B and C in one view and a fourth request in a peer. All four
use the **same revision**. Here are the decisive lines.

~~~rust
assert_eq!(model.admit(complete(&c)), Admission::Accepted);
let current = model.view(view).unwrap().preview;
assert_eq!(model.admit(complete(&b)), Admission::Superseded);
assert_eq!(model.admit(complete(&a)), Admission::Superseded);
assert_eq!(model.view(view).unwrap().preview, current);
assert_eq!(current.unwrap().ticket, c.ticket);
assert_eq!(model.admit(complete(&other)), Admission::Accepted);
assert_eq!(model.view(peer).unwrap().preview.unwrap().ticket, other.ticket);
~~~

~~~sh
cargo test --locked --example async_analysis out_of_order_previews
cargo test --locked --example async_analysis document_jobs_survive_retirement
~~~

In a working copy, move the assertion for B just above the assertion for C.
Add the following check immediately after admitting B and run the first
test again.

~~~rust
assert_eq!(model.view(view).unwrap().pending, Some(c.ticket));
~~~

C must still be pending. Look for the check
[`view.pending == Some(ticket)`](../../examples/async_analysis/model.rs#L378-L391).
Clearing a spinner on *any* completion would make this test fail even if
the final text looked right. The second test closes a view with three
requests outstanding and delivers their results in a controlled order.

To check cancellation, follow the [canceled and stale cases](../../examples/async_analysis/tests.rs#L125-L143).
The test cancels a preview, then delivers a successful result for it.
Admission still returns `Canceled`. Signaling the worker saves work when
possible. Checking the ticket protects the view even if the worker has
already finished.

### Repair an edit without reviving an old preview

Run these tests from the checkout root to control when the reply is
delivered.

~~~sh
cargo test --locked --example async_analysis rejected_edit_keeps_pending_previews_canceled_after_identical_repair
cargo test --locked --example async_analysis published_preview_stays_canceled_through_mounted_source_repair
~~~

The [two-view test](../../examples/async_analysis/tests.rs#L174) rejects a
65,537-byte draft, clears both previews and then restores the original
bytes. The revision stays the same and each canceled request's successful
reply is consumed as `Canceled`. New work is refused while the draft is
invalid. The two document jobs already admitted still finish for their
original snapshot, and a fresh preview succeeds after repair.

The [mounted test](../../examples/async_analysis/tests.rs#L353) waits for
the worker to publish one successful reply before rejecting and repairing
the edit through the source form. The primary view's retained label still
reads **Preview: no current result** after settlement. Its admission
readout shows **Canceled**, and the queue, lease and outstanding request
are cleared.

## Connect a worker to the screen

Trace one request through these five places in the example.

1. [Read the editor](../../examples/async_analysis.rs#L268-L281).
   A form writer receives owned text. The screen drains it before
   [checking the action again](../../examples/async_analysis.rs#L547-L568).
   Unchanged bytes keep the revision. Input above 65,536 bytes stays in the
   editor with an error. The last valid snapshot is preserved and new
   analysis is refused until the input is valid. [Rejecting the edit](../../examples/async_analysis/model.rs#L206-L242)
   clears the views' previews and cancels pending preview tickets. Restoring
   the previous bytes clears the edit error while those tickets remain canceled.
2. [Register the request](../../examples/async_analysis.rs#L85-L150).
   Check capacity, allocate the ticket and record the pending owner.
   Clone the `Arc<str>` so a later edit cannot change the worker's input.
   The worker receives no widget handle, UI borrow or mutable model.
3. [Publish a completion](../../examples/async_analysis/ingress.rs#L88-L106).
   The worker sends the ticket and counts or a failure, records how
   publication ended and signals the UI. The primary screen obtains its
   wake handle in [`on_enter`](../../examples/async_analysis.rs#L434-L446).
   A successful wake only says that a notification was queued.
4. [Drain and decide](../../examples/async_analysis.rs#L312-L328).
   The primary screen takes a bounded batch during `flush_pending_actions`.
   The application admits results on the UI thread, ends the mutable
   borrow, then checks whether it needs another wake.
5. [Update each view](../../examples/async_analysis.rs#L600-L628).
   Each screen reads the shared state and writes its own labels with
   `set_label_text`. A retired label can refuse the write. A subsequent
   view can read the accepted result without sending the job twice.

### Update a declarative readout

The worker and request policy in [Async Analysis](../../examples/async_analysis.rs)
also supply the application side of a View handoff. Its existing screens
keep their explicit label writes. The complete [Independent Views example](../../examples/independent_views.rs)
shows the UI-local publication and refresh portion, including
`Publisher::advance` and `Readout::detail`.

To show an admitted result through a View, keep this order.

1. The worker publishes an owned completion and requests a normal native
   wake through `UiWakeHandle`. It has no model or widget mutation authority.
2. The UI application checks the exact request ticket, document, revision,
   owner, cancellation and retirement. `Model::admit` decides which result
   may enter application state. Publishing to a queue or waking the loop
   cannot make an old result current.
3. Publish the accepted state for the readout and end the application borrow.
   At the UI owner, call the live target's `ViewNotifier::refresh()`.
4. On eligible delivery, that View reads its latest state through the same
   sources and applies checked property writes. It runs no click handler.
   A refused display write can recover without repeating the worker request.

| Operation | What its result establishes |
| --- | --- |
| [`UiWakeHandle::wake`](../../src/core/app.rs#L8428-L8442) returns `Ok(())` | A native loop notification was queued. |
| [`Model::admit`](../../examples/async_analysis/model.rs#L356-L407) accepts a completion | The application accepted that ticket's result under its own relevance rules. |
| [`ViewNotifier::refresh`](../../src/core/composition/view.rs#L476-L478) returns `Ok(Queued)` or `Ok(QueuedNotificationUnavailable)` | The original View's bounded intake accepted a refresh. |
| A checked source write completes | The mounted widget accepted that property value, including equality. |

`QueuedNotificationUnavailable` means notification failed after the refresh
was queued. That failure does not withdraw it. The receipt exposes the
failure, so treat it as admitted work when deciding whether to resend.
Layout, painting and presentation still have their ordinary owners.
A rendered or presented result needs separate evidence from those owners.

If that View uses the `0.301.0-beta` source's optional
[`Memoized` calculation](data-and-update-patterns.md#share-a-computed-presentation-value),
publish accepted ticket data and its complete key before explicitly
refreshing at this same UI boundary. Reading or memoizing a result never
sends a refresh. A cache hit certifies neither application relevance nor a
completed checked write. This source-link connection adds no new worker or
native presentation qualification to the earlier Async Analysis records.

The notifier stays at the UI owner. Workers carry owned results and the
native wake capability. The `Rc<Cell<u32>>` in Independent Views is that
sample's UI-local data choice. Actual worker transport keeps its existing
thread-safety requirements. [The source walkthrough](data-and-update-patterns.md#refresh-a-reading-shared-by-two-views)
explains the notifier slot and its fresh publication through `on_mount`.

Keep request lifetime separate from a notifier's mount lifetime. In Async
Analysis, closing a view retires its preview request under that application's
policy. The application owner retains the lifetime decision.
View retires only its mounted UI capability, including its notifier.
A document-owned job can finish after the view closes, be admitted by the
application, and later be read by a new View with a fresh notifier. The old
notifier remains retired.

Preserve that application's existing
[bounded drain and recheck](#bound-work-without-losing-a-wake) protocol
while presenting accepted results.

### Distinguish refusal from failure

If capacity is exhausted **before** registration, the action is refused.
After registration, a failed dispatch finishes that particular accepted
request with an error. The action can report `Handled` and the job can
report `WorkQueueFull`. Read both. If the other job already went out,
it still has a result to account for.

For a remote write, keep the operation's identity and outcome in the
application. If a timeout leaves the outcome unknown, resolve it with the
remote system's own protocol. Retrying a label update cannot tell you
whether it is safe to send the write again.

## Bound work without losing a wake

Read the line with worker and queue counts while issuing previews.
Each counter answers a different question. The example sets these limits.

| Counter | Limit | What consumes it |
| --- | --- | --- |
| Workers | 2 | CPU operations running concurrently |
| Leases | 8 | Submitted requests awaiting full cleanup, including canceled work |
| Queue | 16 | Completion messages waiting for the UI |
| Work per drain | 4 | Completions and terminal cleanup charged to one pass |

A lease reserves capacity until both sides are finished. The UI can
receive the last queued result just before the worker records that it has
finished publishing. The result is valid now, but freeing the lease now
would let the application exceed its bound. The [lease cleanup
loop](../../examples/async_analysis.rs#L152-L190) can retire that lease
later without delivering the result again.

Now imagine the UI took four results and a fifth arrived while a wake
was already pending. No new wake was needed at the time of the send.
If the UI simply declared itself idle, the fifth result could sit there
until the next mouse movement. [`finish_drain`](../../examples/async_analysis/ingress.rs#L311-L323)
disarms notification and rechecks the queue, pending cleanup and the
producer's dirty flag. Work published after disarming can signal again.

~~~sh
cargo test --locked --example async_analysis regression_envelope_before_terminal
cargo test --locked --example async_analysis disarm_recheck
cargo test --locked --example async_analysis
~~~

When diagnosing a missing update, log the ticket at registration and
admission, then the live view lifetime and the setter result. If the
ticket was admitted and the setter failed, investigate the mount. If
the queue stays nonempty and nothing reaches admission, inspect the wake
and drain path. If an old ticket was rejected, inspect the newer one.

## Scope and further reading

The View handoff explanation was source-reviewed on 2026-12-28 against
`0.298.0-beta` at `f8d64fbfb774ea5434137f65146556d3c946545f`. Its UI-local
portion uses the unchanged Independent Views workflow qualified at
`4d81d69586ac587a6b1146673e68d9837a30dc71`, including
`view_example_routes_local_clicks_and_peer_refresh` in the
[View owner tests](../../src/tests/app/local_commands_tests/view_tests.rs).
This update verifies source and links. The following worker and lifecycle
results retain their earlier source scope.

The native `0.292.0-beta` example at
`29388647dd6dc9e5bbea177c94b09425194b16c4` compiled and its model, worker,
lifecycle and projection tests passed on macOS arm64. The input-repair
tests passed at `0.293.0-beta` in
`4ce67389b61b3cf04b0a1d1ab8ee04b458117c5f`. The desktop walkthrough
is a manual exercise. The worker pool, limits, ticket types and choice of
which results to retain are application code (authority **none**,
implementation **implemented**). These narrower framework contracts are
**binding** and **implemented** for the operations shown.

| Operation | Contract | Source |
| --- | --- | --- |
| Wake the UI and check results at use | [HAL-409 sections 5–6](../specs/SPEC-HAL-409-Application-State-and-Communication.md) | [`UiWakeHandle`](../../src/core/app.rs#L8331), [application admission](../../examples/async_analysis/model.rs#L356-L407) |
| Attach another screen and settle its local input | [HAL-410](../specs/SPEC-HAL-410-Application-Screen-and-Window-Integration.md), [HAL-411 section 3](../specs/SPEC-HAL-411-Retained-Window-View-Attachment.md) | [Opening the view](../../examples/async_analysis.rs#L283-L310) |
| Write through a current handle | [HAL-407](../specs/SPEC-HAL-407-Typed-Widget-Access-and-Mutation.md) | [Per-view projection test](../../examples/async_analysis/tests.rs#L432-L506) |

See [local command recovery](local-commands.md#trace-a-failed-projection)
and [switching a document editor](document-workspace.md) for the two
smaller problems used here.
