# Async Analysis

A complete native application using the current source APIs. This example is
not part of the published `0.274.0-beta` package and has no browser entry.

```sh
cargo run --locked --example async_analysis
cargo test --locked --example async_analysis
cargo build --locked --example async_analysis
```

Edit the primary window's ordinary TextArea, then choose **Analyze latest**.
Edits transfer owned text through that mounted form's FormBinder before a
command runs. The Screen commits valid changed bytes and advances the document
revision; unchanged bytes keep their revision. A source over 65,536 UTF-8 bytes
is visibly refused without truncating or rewriting the editor. The previous
committed snapshot stays intact, and analysis is unavailable until input is
valid again.

**Cancel preview** ends admission for that view's pending request and signals
its cancellation endpoint. **Start two document jobs** captures two independent
requests for the committed snapshot. Both results have their own job identity;
a newer preview never supersedes a document job. A second batch is unavailable
while either job is pending. A later explicit batch gets fresh identities and
replaces the two last-result slots as it completes.

**Open analysis view** opens an ordinary retained native Screen through the same
App. It shows the document revision/results and a labelled snapshot excerpt.
Its Analyze/Cancel controls own a separate preview slot. Close it using its
ordinary close button or **Close analysis view**, then reopen: the new Screen
has a fresh view lifetime. Closing a view retires its preview admission before
replacement, while document jobs remain owned by the primary application.
**Toggle Light / Dark** uses the existing App theme owner. No custom Escape
binding or alternate Button/input policy is installed.

## The small owners

- [async_analysis.rs](../async_analysis.rs) owns UI-thread application state,
  semantic actions, form settlement, retained windows and typed projection.
- [model.rs](model.rs) owns document revisions, per-view latest-preview policy,
  the two independent job slots and checked completion admission.
- [ingress.rs](ingress.rs) owns this application's two persistent CPU workers,
  bounded work/result queues, cancellation and notification handshake.
- [tests.rs](tests.rs) exercises the actual model, transport and Screen owners,
  including refusals and public lifecycle-checked signal delivery.

Workers receive only immutable owned input, an immutable ticket, cancellation
and a bounded publication route. No worker captures a model RefCell, Screen,
WidgetTree, UI context or mounted handle. The document/model remains on the UI
thread. Settlement admits owned results after routing; `Screen::update` compares
readouts and updates only changed Labels through their current typed handles.
Retired projection does not roll back an accepted result or replay its peers.

The semantic definitions are shared by both views. Preview subjects name their
own view lifetimes; document-job subjects name the document. Bound Buttons have
no second business callback. Busy, invalid input, a running batch, retired
subjects and unavailable routes are refusals, rather than successful commands.
Changed command facts are published at settlement to the affected providers.
Validation/capacity refusal happens before model registration. Registration is
owner acceptance, so subsequent dispatch failure remains a terminal failure for
that exact accepted request and the command returns Handled. A live full work
queue reports WorkQueueFull; a closed route reports DeliveryClosed. Neither is
reported as successful analysis, and a submitted peer job is never rolled back.

## Exact illustrative analysis

The CPU operation returns fixed-size counts:

```rust
bytes = input.len();
lines = input.lines().count();
words = input.split_whitespace().count();
```

Bytes count UTF-8 bytes. Lines follow Rust `str::lines`: LF/CRLF terminate lines,
empty input has zero lines, and a trailing terminator adds no extra line. A bare
CR is not a separate line separator. Words are nonempty runs separated by
Unicode whitespace. The input bound keeps all three counts within `u32`.
Completions contain the immutable ticket and counts or a finite failure, never
the source string.

## Bounds and closure

There are exactly two worker threads for the primary transport's lifetime.
Opening a window and requesting work do not spawn threads. The work queue holds
at most eight packets. At most eight request leases may be outstanding across
queued, running, superseded and canceled requests, until owner-side terminal
settlement. A received envelope alone does not release its lease: the worker's
terminal publication must also be visible. Late terminal cleanup consumes the
same four-record settlement budget without replaying model admission. There
are at most two document jobs, two live view owners, two last
job results and sixteen diagnostic tickets. Identities and revisions use checked
increments; exhaustion is an ordinary refusal.

The completion queue holds sixteen fixed-size envelopes. UI settlement consumes
at most four records, including canceled/closed worker terminal records, and
never waits for capacity, work or unfinished threads. Workers may wait for result
capacity; cancellation or route closure releases them. A stopped queue also
retires packets that never started. Teardown takes transport resources out of
the application borrow before closing/disposal. Endpoint disposal uses
`try_lock`; an active disposer owns completion of that same close.

Publication precedes a coalesced `UiWakeHandle` notification. The empty/disarm/
recheck handshake re-arms residual work, without an idle polling loop. A failed
wake closes producer admission and stops the pool. A successful wake means only
that a notification was enqueued, not that any result was accepted or displayed.
Preview results are checked again for document, owner, revision, request,
supersession, cancellation and retirement. Duplicate and malformed results
remain distinct outcomes. Old view work never transfers to a successor.

Both retained views share the UI-owned application through the ordinary native
App/window frame path. No cross-window result message is needed here; SignalBus
is not the reliable job ledger. The negative lifecycle test nevertheless invokes
the real public `deliver_signals` with `LifecycleRegistry`, verifying that an
enqueued message to a closing window is not delivered or redirected.

Controlled tests establish pending-close and out-of-order races without slowing
the production CPU operation. Native observation of this short analysis may see
a job already completed before a human closes its window; that observation is
not evidence of closing with work pending. Native synthetic input/captures are
distinct from physical keyboard, HID or scanout qualification.
