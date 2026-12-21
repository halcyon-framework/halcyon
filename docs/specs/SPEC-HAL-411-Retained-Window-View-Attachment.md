# SPEC-HAL-411: Retained Window View Attachment

- **Author:** JC
- **Date:** 2026-12-04
- **Status:** Binding contract. Implementation and consumer qualification are open.
- **Layer:** App integration of retained ownership, interaction domains and surface presentation.
- **Depends on:** HAL-002/002A, HAL-020A through 020D, HAL-024, HAL-082A, HAL-151, HAL-161/162/163, HAL-207, the adopted ownership and transaction clauses recorded in HAL-247/248, HAL-328, HAL-354/359 and HAL-406 through 410.
- **Resolves:** The retained child-view design obligations in HAL-410 §5.2. It does not certify their implementation.
- **Companion amendments:** HAL-024, HAL-151, HAL-162, HAL-163, HAL-247, HAL-248 and HAL-410 in this adoption unit.

## 1. Consumer outcome and inspected source

A developer must be able to open an ordinary independently developed `Screen`
in another native window, edit shared application data through independent local
drafts, use ordinary controls and local modals, resize either window, and close
and reopen a view without affecting another view's mounted ownership.

The qualifying example is two editors of one scientific experiment. A pending
draft in editor A survives a commit in editor B. The application explicitly
decides how to resolve that conflict. Closing B retires B's UI delivery and
resources; it neither destroys the shared experiment nor gives a later B
instance the old endpoint or widget identities. This is the bounded window
composition requirement of the [Scientific Research Workbench](../scenarios/scientific-research-workbench.md),
especially its independent-editing and delayed-result scenarios.

The inspected source is `c58ddc21b60a56f5abfe2ee24702872988768ef3`.
Its existing native child-window route is scene-only. Its retained AppRoot,
geometry allocation, appearance traversal, hit-test publication and scene cache
assume one retained target. Its navigation projection system already has
explicit guarded bindings, including zero-source bindings and complete domain
retirement. These are distinct facts; a projection binding is not a physical
widget attachment.

| Existing source | Integration that must change |
| --- | --- |
| [app.rs](../../src/core/app.rs), `prepare_scene_paint` and `layout_tree` | Separate common Update/Layout from target-qualified preparation and scene extraction without duplicating the common phases. |
| [app_root.rs](../../src/core/app/app_root.rs) | Apply the existing Screen/modal lifecycle and action settlement to an explicitly selected attachment while retaining one AppContext. |
| [widget_tree.rs](../../src/core/widget_tree.rs) | Qualify allocation, modal declarations, input sidecars and custom-render preparation by actual mounted attachment. |
| [appearance.rs](../../src/core/appearance.rs) | Supply each owner with its own window/domain facts rather than a primary-window snapshot. |
| [run.rs](../../src/core/app/run.rs) | Bind a new ordinary Screen to an actual native target, and retire its real owners in the required order. |
| [frame_projection_binding_registry.rs](../../src/core/frame_projection_binding_registry.rs) | Preserve projection authority and add physical-attachment validation at the runtime access boundary. |
| [navigation_application.rs](../../src/core/navigation_application.rs) | Reuse its existing complete domain transaction after callback-bearing widget teardown has quiesced the attachment. |

This contract adds an App integration capability. It does not create a second
application framework, make navigation compulsory, or turn a native window
into a semantic owner.

## 2. One tree and explicit physical attachment

### 2.1 Ownership

An App retains exactly one persistent `WidgetTree`, owned by one engine topology
root. Each retained window view has one actual `ScreenHost` subtree beneath that
root. Primary and secondary hosts are disjoint: a live widget concrete mount
belongs to at most one attachment. An ordinary nested ScreenHost or component
does not become a window attachment merely because of its widget type.

The topology root is an internal ownership/allocation boundary. It paints
nothing, receives no input or actions, owns no navigation stack, and is not a
spatial ancestor supplying a common viewport. It does not replace ScreenHost's
screen/modal or projection-sink responsibilities. Applications do not construct
this root or manage the attachment collection.

App runtime installs its topology before the initial runtime content mount.
Opening another window must not replace the primary ScreenHost, remount its
content, or invalidate its existing handles. Existing direct single-root
WidgetTree/AppRoot consumers remain supported through the same singleton
allocation semantics; they need not adopt a new public application framework.

AppRoot remains the application integration owner and retains one AppContext.
It owns the explicit attachment records and the existing Screen/modal stacks
and lifecycle state belonging to each record. Shared services, action
definitions, SignalBus, theme and App UI scale retain their existing App owners.
There is no child AppContext, child App, child frame engine, or second owner of
the WidgetTree.

Each attachment record associates only its legitimate integration facts:

- the App lifetime, WindowId, InteractionDomainId and actual SurfaceId;
- the WidgetTree lifetime and exact concrete ScreenHost mount identity;
- the existing Screen/modal/lifecycle/action-route state for that host;
- the explicit target allocation and the state of attachment/retirement work.

The record is authoritative for physical attachment, not for lifecycle validity,
focus, navigation, surface ordering or signal delivery. LifecycleRegistry,
InteractionDomains, the existing navigation/overlay owners, SurfaceStack and
SignalBus retain those authorities. Target-dependent scene/cache storage stays
with its existing engine/surface owner, not inside the OS window.

An attachment to another existing window/domain/surface, moving a live subtree
between attachments, and simultaneous presentation of one mount in two windows
are not operations of this API. A new window mounts a new Screen instance.
Sharing pure application data remains unrestricted by that UI lifetime.

### 2.2 Identity and operation qualification

Attachment admission uses fresh, non-reused WindowId and InteractionDomainId
identities and one physical surface. Retained attachments do not share an
interaction domain. The existing Scene-only child route and the retained route
share the App's checked WindowId allocator; exhaustion never wraps or returns
an existing identity.

A NodeId plus WindowId is insufficient proof of attachment. Every runtime
operation that selects input, appearance, actions, allocation, extraction,
projection access or destruction must establish the App/tree lifetime, current
concrete host mount, matching domain/surface and actual subtree membership.
A removed and recreated NodeId cannot satisfy an old proof.

HAL-407 handles continue to identify mounts in the one tree. They are not
window references or operation authorization. This work does not reinterpret
`WrongTree`, add a competing widget registry, or claim Rust-level isolation
between application code that already holds mutable tree access. Framework
routing and owner-qualified operations must enforce the attachment boundary;
application components must continue to use their own lawful handles.

## 3. Public Screen integration

The following are normative API declarations, not a runnable program or a claim
that the inspected source contains these items. They belong in the ordinary
`halcyon::core::app` surface and its existing public re-exports.

### 3.1 Opening and observing a view

```rust
impl WindowOptions {
    pub fn new(title: impl Into<String>, width: u32, height: u32) -> Self;
}

impl<'a> ScreenContext<'a> {
    pub fn open_window<S: Screen + 'static>(
        &mut self,
        options: WindowOptions,
        screen: S,
    ) -> Result<WindowViewHandle, WindowOpenError<S>>;

    pub fn open_boxed_window(
        &mut self,
        options: WindowOptions,
        screen: Box<dyn Screen>,
    ) -> Result<WindowViewHandle, WindowOpenError<Box<dyn Screen>>>;

    pub fn window(&self) -> Option<WindowViewHandle>;

    pub fn request_window_close(
        &mut self,
        window: &WindowViewHandle,
    ) -> Result<(), WindowAccessError>;
}

impl WindowViewHandle {
    pub fn window_id(&self) -> WindowId;
    pub fn status(&self) -> WindowViewStatus;
}

impl<S> WindowOpenError<S> {
    pub fn kind(&self) -> WindowOpenErrorKind;
    pub fn into_parts(self) -> (WindowOptions, S);
}

pub enum WindowOpenErrorKind {
    UnsupportedRuntime,
    UnboundContext,
    ParentUnavailable,
    InvalidSize,
    IdentityExhausted,
}

pub enum WindowAccessError {
    WrongApp,
    Retired,
    PrimaryWindow,
}

pub enum WindowViewStatus {
    Queued,
    Mounted,
    Closing { failure: Option<WindowViewFailure> },
    Closed,
    Failed(WindowViewFailure),
}

pub struct WindowViewFailure {
    pub kind: WindowViewFailureKind,
    pub message: String,
}

pub enum WindowViewFailureKind {
    ParentRetired,
    PlatformCreation,
    RenderTargetCreation,
    AttachmentAdmission,
    ContentStartup,
    Teardown,
}
```

The generic and boxed operations enter the same request/admission path.
The boxed operation accepts the existing type-erased Screen directly, preserves
its object identity, and returns that exact Box on immediate rejection. A
dynamic Screen factory needs no wrapper forwarding the trait's hooks. Screen
remains object-safe; no blanket forwarding implementation or second runtime
path is introduced to accommodate erasure.

WindowOptions stores the title and requested nonzero initial client size in
the existing native host's OS-logical units. It does not add another DPI or App
scale policy: final content allocation still follows HAL-024. Retained native
windows are resizable through the ordinary host path.

WindowViewHandle is an opaque, cloneable App-lifetime-qualified identity and
receipt. It supports Debug, equality and hashing by identity, has no public
integer constructor or default identity, owns no widget/OS/GPU resource, and
does not close a window when dropped. A retained receipt may outlive closure
without keeping those resources alive. No Send/Sync promise is introduced;
background work uses the existing owned signal destination and request identity.

Status returns an owned snapshot of engine-published attachment progress.
LifecycleRegistry remains the authority consulted before any operation or
delivery; a previously read status is not a capability. Normal App shutdown
publishes final closure to outstanding receipts. Status is not a frame,
presentation, GPU or scanout witness.

Receipt transitions must be observable by the next ordinary consumer update.
If its current frame's consumer-projection point has already passed, the engine
arranges the existing App work/wake for that update. Creation failure and final
closure cannot wait for unrelated user input to make their status visible.
An unchanged receipt creates no recurring frame demand. No polling timer,
subscription framework or new application event type is introduced.

`Mounted` means the actual host and initial Screen root have been mounted and
the window/domain are admitted for their ordinary lifecycle. It does not mean
that `startup_ready` is true or a scene has been presented. Pending content may
receive lawful updates/signals needed to become ready. The existing startup
readiness owner gates that target's first usable presentation; a failure enters
the cleanup protocol and eventually publishes Failed.

Opening is a deferred structural request. It does not create an OS window,
invoke Screen callbacks, or mutate the tree inside the calling input/action
callback. Native App::run owns execution at its ordinary mutation boundary.
The dedicated headless UI loop and WASM return UnsupportedRuntime explicitly;
they do not launch another App or substitute an unrelated canvas.

Immediate validation precedes allocation and queue mutation: runtime support,
a live context bound to this App and origin attachment, valid size, then checked
identity availability. On rejection the original Screen and options are
recoverable through `into_parts`, without lifecycle callbacks. Error Debug and
Display must not require `S: Debug`, so an ordinary Screen can use Result
diagnostics. No error path fabricates successful admission.

Successful request acceptance transfers ownership of the Screen to one engine-owned
queued request. The returned handle is only its identity/receipt, not the owner
of the request or a displayed window. Immediate rejection returns the original
Screen; asynchronous failure or queued cancellation releases that engine-owned
Screen only after its required lifecycle/resource cleanup. It does not return
the Screen through the non-generic handle. Durable application data can remain
owned separately from the view.

If the origin retires before physical attachment admission, the request fails
as ParentRetired and releases only its own resources. Once the attachment is
admitted, the origin relation conveys neither navigation hierarchy nor automatic
lifetime inheritance. Closing a secondary
origin does not close an independently admitted child. Existing primary-window
application exit continues to shut down the App.

Platform, render-target, attachment-admission and content-startup failures
are reported with the typed reason and useful owner diagnostic. Failure or
pending startup in one secondary view does not abort or suspend other
established views. Acquired resources are unwound through their owners.
A terminal Failed result requires completed cleanup; incomplete cleanup remains
Closing with its failure available. No exception recovery,
panic rollback or recovery of an arbitrary partially executed Screen::mount is
promised. HAL-410's missing/multiple-root construction invariant remains an
explicit all-build failure.

`window()` reports the context's explicit attachment, including primary runtime
contexts; it never discovers a destination from OS focus. Manually constructed
or pre-runtime unbound contexts return None. Existing context constructors and
ScreenFrameContext's public construction shape remain usable.

### 3.2 Close policy

The Screen trait gains this defaulted hook and public decision:

```rust
pub enum WindowCloseDecision {
    Close,
    KeepOpen,
}

pub trait Screen {
    fn window_close_requested(
        &mut self,
        cx: &mut ScreenContext<'_>,
    ) -> WindowCloseDecision {
        WindowCloseDecision::Close
    }
}
```

This hook governs a retained secondary window. Its active base Screen receives
one call for an admitted OS/user close request at the ordinary settlement
boundary, after pending form/action effects have settled and before Closing.
KeepOpen may arrange an ordinary local confirmation; later application intent
can request close again. The engine does not infer dirty state, commit a draft,
or dismiss a modal to obtain permission.

`request_window_close` validates the handle's App lifetime. A foreign handle
returns WrongApp; a terminal handle returns Retired. PrimaryWindow rejects this
secondary-window operation: existing App exit remains explicit and unchanged.
A queued, not-yet-entered request can be cancelled without mounting its Screen.
Closing is idempotent. Ok acknowledges the request, not the later policy outcome
or resource destruction. Multiple requests pending for the same attachment
coalesce before policy evaluation.

Primary OS-close and explicit App-exit behavior remain governed by the existing
application policy; this hook does not silently install a new global quit veto.
A failed startup uses owner cleanup, not a user close veto.

### 3.3 Ordinary Screen semantics remain local and complete

The new window runs its Screen through the same HAL-410 mount/build bridge,
one-root check, update/rebuild decisions, input, lifecycle and action owners.
It is not a paint callback, nested primary Screen or automatic trait-forwarding
wrapper. Each mounted active base and modal receives one retained update per
ordinary traversal, base first and modals bottom to top after their individual
construction decisions. Covered modals do not acquire input/action eligibility.

ScreenContext's navigation and modal helpers bind their deferred requests to
the context's attachment when enqueued. That identity survives later OS focus
changes. Queued requests must revalidate their original lifetime at settlement.
The existing AppContext application-wide operations retain their declared
owners; the legacy unqualified AppContext navigation queue continues to name
primary application composition. It must not be implicitly redirected by a
mutable current-window global. New-window examples use the context-qualified
helpers for local composition and explain the distinction.

The same locality applies to `ScreenContext::request_screen_rebuild`,
`invalidate` and `request_modal_rebuild`. Pending invalidation retains the
originating attachment and the intended ScreenEntry lifetime even while that
entry is temporarily borrowed out for a callback. It must not mark a predecessor
or whichever host next consumes a shared flag. A modal rebuild with no eligible
modal remains a no-op. Direct legacy `AppContext::request_invalidate` retains
its primary-composition meaning and is consumed only by that owner. App-wide
theme/scale changes continue through their existing shared invalidation owners;
local rebuild is not a replacement for those effects. No new invalidation
subsystem or implicit current-window state is introduced.

All existing semantic-action hooks, chooser publication and confirmation
continuations execute against the selected attachment's real Screen/overlay
scope. Application action definitions remain shared; route snapshots, local
gates, pending activation tokens and continuation lifetimes must not be
overwritten by evaluating another domain. Publication does not grant execution.
Native menu/shortcut routing uses its actual originating/active domain under
the existing action contract and never falls back to primary.

Legacy build-only Screens, direct AppRoot consumers, deliberately nested
Screens and the existing scene-only child hook retain their behavior.
Nested Screens still require their explicit forwarding contract; this API
does not solve that separate abstraction by silently forwarding selected hooks.

## 4. One frame with multiple target allocations

### 4.1 Common phase ownership

The engine admits one ordinary App frame attempt, advances the existing
Timeline once, and executes one complete timed Update traversal before one
global Layout invocation. Each eligible widget is updated once. All producer
borrows end before the existing aggregate G1 transfer cutoff, executed once
after the complete traversal. There is no cutoff, Timeline advance, pass-counter
reset or frame-epoch restart per window.

The existing combined `prepare_scene_paint` path must be separated at its real
phase boundaries. Calling it or `build_scene` independently for each window is
not an implementation of this contract. Per-target paint/compile/execute remains
permitted after the common work, through existing surface owners.

Admission produces an explicit set of current attachment allocations, ordered
deterministically by their stable WindowId. No hash-map iteration order defines
semantic traversal. Each allocation contains the actual host mount, target
extent/metrics revision, effective scale, logical constraints and its existing
geometry readiness testimony. Newly arriving changes after the cutoff belong
to the next normal frame; no catch-up Layout is inserted.

Within that one Layout traversal, the topology root visits each eligible host
with its own allocation. A host begins at target-local logical origin (0, 0)
and its own final viewport. Descendant geometry, clipping, scroll and layout
algorithms retain their normal owners. The topology root supplies neither the
primary viewport nor a fabricated union rectangle.

### 4.2 Scale, geometry and clean reuse

HAL-024 owns the arithmetic and admission sequence: one App scalar S, each
target's own physical extent P and device factor D, effective factor E = D × S,
logical extent P / E, and one physical-to-logical input conversion.

Every attachment receives its own shaping/measurement basis during Layout and
the matching basis during preparation, rasterization and input qualification.
Equal logical constraints do not excuse stale scale-dependent descendants.
An auxiliary scene-only target does not change an attached subtree's shaping
basis. No widget multiplies its logical dimensions by DPI.

Allocation/geometry cancellation, ListView measurement, popup qualification,
absolute drag watches, clips and hit projections must use their owner's actual
attachment evidence. A single mutable "last target" allocation or a primary
scale installed across the tree cannot supply that evidence. Call-scoped
qualified context or explicit owner identity is required; no TLS or active-window
lookup supplies the missing association.

A resize/scale change in B must not retire A's gestures, dirty A's geometry,
or replace A's retained fragments solely because both share the topology root.
App-wide changes that genuinely affect both retain their normal invalidation.
Clean subtrees reuse their valid geometry; no O(tree) restamp is introduced to
pretend that the common Layout ran.

After Layout, existing scroll/list synchronization, anchor resolution, focus
reveal and input projection publication operate on the correct current
attachment and owner. They may run in one common traversal, but must retain
separate validity/readiness outcomes. A new-basis target without completed
geometry cannot accept coordinate input through old bounds. It also cannot
publish a fresh scene claiming that geometry is current.

Failure/unavailability is scoped at its existing owner. A pending widget role
does not block independent roles or unrelated widgets under HAL-354; attachment
qualification is not permission to widen that suspension to the whole window.
A genuinely unavailable allocation or target gates that target, while other
eligible targets continue. No global GPU/Present barrier is added.

### 4.3 Appearance, modal composition and input sidecars

FrameworkAppearanceSnapshot must be taken from the owning InteractionDomainState
and supplied only after attachment membership is established. Whole-tree
liveness alone cannot turn a widget in B into an owner in A's snapshot.

AppRoot's existing modal declarations coexist for each concrete attached
ScreenHost mount. Clearing or updating B's declaration must not replace A's.
HAL-359's actual base/modal membership and surface-local bands remain binding;
no second modal stack or cross-surface z-order authority is introduced.

Ordinary and accelerated hit testing, overlay hit publication, popup geometry,
menu projections, cell edges and focus-chain inputs must be qualified before
choosing an owner. Overlapping local coordinates in different windows are
normal. Both the acceleration grid and DFS route must exclude foreign
attachments. A local modal shields its own base only.

Scene extraction replaces only the matching attachment's input sidecars. An
unchanged host keeps its valid sidecars when another host paints. ComboBox and
other popup qualification includes that host's actual viewport, effective scale,
owner mount and publication basis; partitioning a vector without qualifying
those dependencies is insufficient.

### 4.4 Scene, resources and custom output

Each physical SurfaceId receives only its own retained host's scene contribution
and lawful same-surface overlays. SceneGraphs are distinct owned values, never
clones or primary-scene fallbacks. SurfaceStack remains the sole rendered
presence/order authority; frame projections remain testimony and are not
renderer input.

Retained scene/cache storage is per owning surface/attachment. Focus, appearance,
scale, target generation, SDF/Image dependencies, custom-render continuation and
paint fragments cannot be reused under another target's identity. A global
WidgetTree structure revision may remain a conservative validation fact, but
must not unconditionally clear another unchanged attachment's cache.

Custom-render participant selection must prove actual membership before
preparing under a target's metrics. The existing global publication cutoff and
surface resource lifetime still apply. The one currently admitted presentation
inbox retains its existing owner and capacity: only the cache for that owner's
attachment may consume it. Another window cannot consume it, supply foreign
appearance or suppress it through a foreign modal. This does not adopt proposed
presentation services or multiply an App-owned inbox implicitly.

Missing/empty surface output retains HAL-163's valid clear behavior. Pending
output and retained OS pixels are not evidence of fresh content or current
input geometry. The implementation must preserve existing renderer/resource
owners, not create a renderer or compositor per child.

### 4.5 Native redraw admission — accepted scoped correction (2026-12-21)

**INV-411-REDRAW-ORIGIN:** A native RedrawRequested for the primary or a live retained attachment may enter the same ordinary App frame owner. A retained attachment's callback must not require a future redraw callback from another window before its current allocation can be prepared and presented. The native source identifies an admitted attachment; it does not own another Timeline, Update traversal, G1 cutoff, Layout or renderer.

**INV-411-REDRAW-COALESCING:** Native redraw callbacks do not create independent per-window frame cadence. The App owner coalesces callbacks for work already consumed by the same native event batch and admission cutoff. A peer callback with no intervening admitted work must not advance Timeline, repeat common phases or manufacture Input demand merely because it names another window. Genuine input, lifecycle, geometry or dependency work after that cutoff remains eligible for the next ordinary frame, including work arriving within the same native batch. NewEvents identifies the existing native batch; this adds no timer, polling loop or scheduler.

**INV-411-REDRAW-CURRENT:** Before deciding that a native target's redraw is already satisfied, use the existing attachment identity and current native metrics observation. New resize/scale evidence cannot be dismissed because an earlier frame used an old allocation. Preserve HAL-024/HAL-411 allocation qualification and the existing zero-area, unavailable-target, startup and retirement rules. A hidden retained startup target is not rejected merely because its first qualifying presentation has not occurred.

The existing App-owned input/dependency/continuation demand and display-rate pacer remain authoritative. Consume only demand admitted at the current cutoff; later work is not lost when an earlier callback finishes. Preserve suspended-compile custody and resume its original attempt rather than reentering common phases. Closing or foreign targets cannot supply a fresh live attachment; their retirement/progress uses the existing lawful wake path. A coalesced redraw adds no primary wake and no artificial frame reason.

Qualification exercises a retained target as the native frame origin, redundant primary/peer redraws without new work, genuine new work after the cutoff, current changed metrics, hidden secondary startup and retirement, while retaining one common Timeline/Update/G1/Layout and independent target output. Native resize claims require the ordinary two-window consumer and observed output; structural tests do not establish physical input or scanout.

## 5. Interaction, projection and navigation boundaries

Each new retained window has its own existing InteractionDomainState, registered
before input admission. Raw input retains WindowId provenance and resolves
through InteractionDomains to the physical attachment before widget routing.
HAL-151's active-window gate, real focus-loss teardown and capture isolation
remain binding. A background window may update from data without receiving
another window's keyboard or pointer input.

Pointer capture, gestures, hover, keyboard focus/capture, scroll capture,
relative-pointer state and local overlays remain with their current domain
owners. Lifecycle cancellation uses the exact domain and concrete owner.
A WindowId or a global tree search cannot rescue a stale destination.

Existing committed-text/editor routes must reach the correct attachment without
changing edit/history/notification semantics. The inspected native ingress does
not provide full OS preedit/composition delivery. This SPEC preserves admitted
IME/text owners and does not claim OS-IME support, candidate-window behavior or
continuity that the platform path has not established. No IME disabling or
synthetic composition callback may mask that boundary.

### 5.1 Physical attachment is not projection ownership

FrameProjectionBindingRegistry retains only its HAL-247/248 projection
bindings, epochs, participation claims, reverse indexes and prepared mutations.
It does not become the physical attachment, layout or input registry.

The runtime supplies call-scoped projection access qualified by the exact
attached host and domain. The shared tree is borrowed for that bounded operation;
no competing mutable access is manufactured for each window. The key's WindowId
selects the admitted attachment, not a separately owned tree. Wrong-window,
wrong-domain, dead-host and replacement-mount access must fail before a view is
cleared or published. Standalone explicit projection consumers retain their
existing APIs; runtime integration cannot use an unqualified compatibility
access to bypass physical admission.

The basic new child binding has zero navigation sources. It still carries
lawful overlay/focus testimony. Neither opening a Screen nor closing its window
requires the application to construct a NavigationHost or register a root.

### 5.2 Existing authority records and retirement

One explicit App-owned NavigationApplicationCoordinator and its existing
NavigationDomainRouter/OverlayDomainCoordinator infrastructure serve the
attachments. A shared NavigationRootRegistry may remain empty. Each new physical
domain receives an explicitly registered empty router-domain record and the
required overlay-coordination record. Empty means no root, priming, delegation,
NavigationHost or application navigation policy.

This uses the existing prepared complete-domain retirement, whose zero-root
case is valid. It does not invent an absent-router fallback or put navigation
ownership inside InteractionDomainState. The current primary standalone
navigation source remains intact; it is not silently converted to zero sources.

If an application independently admits navigation sources through their
existing contracts, those owners retain their complete lifecycle and guards.
Removing a projection binding releases participation; it does not destroy a
standalone orchestrator or its NavigationHost. The attachment owner must retain
all authority-bearing storage until its owning retirement completes. No
automatic disposal of arbitrary application navigation is claimed.

## 6. Closing, failure and restoration

[HAL-162 §17](SPEC-HAL-162-Window-and-Domain-Lifecycle-and-Signal-Teardown.md#17-retained-attachment-teardown)
owns the complete staged teardown protocol. This SPEC supplies the attachment
identities and uses that protocol; it does not establish a competing lifecycle
state machine.

Once close is admitted, both Window and Domain are Closing. New destination
input, local commands, projection pulls, Update/Layout work, fresh extraction
and signal delivery stop. Callback-bearing cancellation and destruction still
run through their authorized owners. Closing does not mean the domain storage
has already been removed.

Projection bindings must be removed while the exact ScreenHost exists.
Application and widget callbacks run outside the domain transition token.
Destroyed widget IDs must then be drained through the matching still-existing
InteractionDomainState before its final prepared retirement. Retiring one
attachment may not route cleanup through whichever window happens to be active.

A failed stage retains truthful Closing and the precise resources required to
finish it. Already completed stages are not replayed. No Alive rollback,
fallback delivery, successor targeting or false terminal-success receipt is
allowed. A busy guarded operation resumes through existing ordinary wake/work
ownership; it must not busy-loop or hold a token while waiting for application
or platform work.

Normal close and partial-startup cleanup have the same owner ordering for every
resource that was actually acquired. Never invoke on_leave on a Screen that was
not entered, fabricate a predecessor on_enter while draining a closing stack,
or create a replacement mount merely to finish teardown.

A later open creates a fresh WindowId, domain, host mount and local binder.
Application-owned experiment data and jobs may survive closure. Their later
results must carry the original destination/request/session qualification;
delivery-time eligibility and consumer session checks both apply. A newly
opened editor does not inherit the old endpoint, pending writer or action
continuation merely because its title or subject is equal.

## 7. Shared data and local editing

The framework does not prescribe a store, reactive system, synchronization
library or conflict-resolution strategy. Shared data is ordinary application
data under HAL-002; callbacks and phase boundaries retain their existing rules.

Each independently mounted editor owns its own local draft and FormBinder.
HAL-207's single-surface exclusion remains absolute. Shared application state
does not authorize sharing a binder, writer session, WidgetHandle or modal
lifetime across windows. An obsolete owned writer cannot feed a replacement
binder even when the experiment identity is the same.

The consumer drains pending edits before Apply/Reload/close commands, releases
model borrows before tree access, and projects retained changes without
unnecessary remounts. The implementation must demonstrate these ordinary
contracts, not a second model or polling loop added to repair the example.

The qualifying experiment example chooses and documents a simple application
policy: Apply succeeds only when the draft's base revision still matches the
committed experiment revision; otherwise it keeps the draft and shows a
conflict. Reload is an explicit operation that replaces the draft from current
committed data. This is the example's policy, not a framework mandate.

## 8. Qualification from the consumer boundary

A complete ordinary native example must use two ExperimentEditor Screen
instances, one in the primary window and one opened through §3. It contains
the actual editor, committed-value/revision readout, Apply, Reload and a local
confirmation modal; it uses standard widgets and the existing owned form-value
path. It must be directly runnable through the normal Cargo example entry.

Its explanation must show the whole application, ownership of shared data,
local drafts/handles, request/receipt states, local modal/nav helpers, failure
handling and close/reopen behavior. A detached method snippet or scene-only
window is insufficient. Public availability distinguishes current source,
published crate and unsupported runtimes under HAL-309.

| Witness | Required result |
| --- | --- |
| Ordinary opening | One App, one WidgetTree and topology root; two genuine native targets and distinct actual ScreenHost mounts; no remount of A when B opens. |
| Typed and erased admission | Concrete Screens and an existing Box<dyn Screen> factory use the same API owner; immediate rejection preserves the exact original value/object without forwarding wrappers. |
| API errors | Unsupported/unbound/invalid requests return the exact original Screen/options without side effects; foreign/terminal/primary close requests report their typed refusal. |
| Progress without extra input | Mounted, failure and closure receipts reach an ordinary observing Screen update without auxiliary input or a polling loop; unchanged receipts settle. |
| Independent edit | A's pending text survives B's Apply; A observes the new committed revision, refuses conflicting Apply without losing the draft, then explicitly Reloads. |
| Complete routing | Actual buttons, keyboard editing and semantic actions reach their own Screen; equal local coordinates and both DFS/accelerated hits cannot cross domains. |
| Local rebuild | Base and modal rebuild/invalidate requests affect their original attachment/entry even when callbacks temporarily remove it from a stack; direct AppContext invalidation retains primary semantics. |
| Local modal/popup | B's modal shields B's base while A remains independently usable; popup open/select/dismiss uses B's allocation and current mount. |
| Global phases | One admitted frame gives one Timeline advance, one widget Update per eligible owner, one G1 cutoff and at most one global Layout invocation. |
| Independent geometry | Resize B while A retains owner/geometry/cache identity; distinct admitted target scales qualify shaping, hit and popup bases without primary fallback. |
| Availability/resources | Deferred/unavailable B output and a pending owner role do not suppress unrelated ready work; custom output is prepared only for its actual target. |
| Close during editing | Application veto leaves the draft and window intact; accepted close delivers existing cancellation/lifecycle hooks once and retires only B. |
| Overlay capture at close | The actual captured overlay editor receives cancellation/CaptureLeave/Blur before DomainLocal focus restoration; a different restored base target receives no fabricated capture lifecycle. |
| Pending and failed open | Cancelled queued work never mounts; failure after partial acquisition cleans actual resources; incomplete cleanup remains diagnosable Closing. |
| Delayed work and reopen | A queued destination result, old binder writer and old action continuation cannot affect a newly opened B; shared experiment data survives. |
| Navigation/projection teardown | Zero-source and actual admitted-source cases preserve exact epochs/participants/guards, clear views before host removal and avoid double surface destruction. |
| Regression | Hello World, TODO, Hosted TODO, Showcase and the existing scene-only native child continue through their ordinary entries; existing Web/shared owner behavior remains correct. |

Use focused owner tests for failure, scale, guard and identity cases that cannot
be truthfully exercised on the available host. Use the real public consumer
route for editing, actions, modal shielding, resize and closure. Instrumentation
may observe these owners but may not replace the Screen, inject model changes,
request auxiliary scheduling or use an alternate product execution path.

Native qualification must bind actual two-window output and ordinary routed
events to the tested source. State the input mechanism and platform honestly.
Injected AppKit/CDP events are not physical HID or scanout; source/owner IME
checks are not an OS-IME session. Existing unchanged proof is reusable with its
original source binding. Do not claim Windows/Linux runtime, Web multi-window,
subjective readability or full SRW acceptance from the bounded witness.

## 9. Preserved scope and constitutional consistency

The API supplies independent retained native views. It does not add docking,
cross-window live-widget migration, arbitrary existing-surface attachment,
OS-wide modality, cross-window drag and drop, persistence, a plugin system or a
new application state framework. Those Workbench requirements remain separate
and visible; this unit does not declare the overall DX program complete.

| Authority | Preservation or explicit extension |
| --- | --- |
| HAL-002 A | One persistent tree and sole widget owner; disjoint mounts under one root, no cross-widget references. |
| HAL-002 B | Existing deferred mutation and ordered frame phases; one common Update/G1/Layout, no async widget mutation. |
| HAL-002 C/D | Stable checked identities and pure shared application data; receipts do not own widgets. |
| HAL-002 E/F | Snapshot/surface rendering; OS is transport; focus, geometry, lifecycle and scheduling remain engine-owned. |
| HAL-024 | Explicitly extends the shaping/allocation boundary to each attached subtree while preserving scale arithmetic and input admission. |
| HAL-082A/151 | Explicit engine attachment resolves the former primary-only retained limit without per-window trees or OS semantic ownership. |
| HAL-161/162 | Existing signal transport, independent validity, Closing finality and delivery order; retained teardown is adopted in HAL-162. |
| HAL-163/354 | Independent owned scenes after one common frame; retained invalidation and owner-level readiness remain precise. |
| HAL-247/248 | Physical attachment is separate from navigation testimony; existing guarded transactions and source participation remain authoritative. |
| HAL-207/407/408/409/410 | Single-surface binders, exact mount handles, recipes, local sessions and ordinary Screen semantics remain intact. |

No constitutional invariant is weakened and no new frame phase or independent
global authority is introduced. This is an integration extension within the
existing owners, not an amendment of HAL-002. The companion amendments identify
the exact previous wording superseded.

Adoption establishes a complete contract for implementation. No source API,
runtime support, successful qualification, release, version change or remote
publication is established by adopting these documents.
