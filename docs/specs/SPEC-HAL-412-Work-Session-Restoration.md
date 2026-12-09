# SPEC-HAL-412: Work Session Restoration

- **Date:** 2026-12-09
- **Authority status:** Draft - proposed session contract, not adopted.
- **Implementation status:** Not implemented as a Halcyon capability. Existing
  constituent widget operations are identified in section 2.
- **Layer:** Application startup, state ownership and composition. This is not a
  widget tier and does not depend on a docking system.
- **Scope:** Capture a committed working context, load it in a fresh process, and
  return to the deepest meaningful destination that the current application admits.

The requirements below define the proposed behavior and its acceptance boundary.
They do not authorize a runtime change, designate a storage format, or make
recovery an automatic behavior of existing Halcyon applications.

## 1. User outcome

A user closes an application while working on request 42. The Requests section
is open on its In Progress tab. Request 42 is shown in an inspector, the list
is filtered, and the user has resized the split. On the next launch the user
should be able to continue without reconstructing the whole screen by hand.

| Current facts at startup | Restored working context |
| --- | --- |
| The section, tab and request are still usable together. | Restore the same tab, request and compatible view settings. The restored inspector is a fresh mount. |
| Request 42 was removed, is inaccessible, or no longer belongs in the saved tab under its current rules. | Restore the tab, applicable filters, split and list context. Leave the inspector closed and no replacement request selected. |
| The tab was removed or cannot be opened in Requests. | Restore Requests at the section's declared default destination. Do not select a tab by its former index. |
| Requests is no longer available in the active workspace. | Use the workspace's declared landing destination. If that workspace is also unavailable, use the application's normal startup destination. |
| The request or its membership is not known yet because data is still loading. | Present the admitted parent with its ordinary loading state. Keep the saved candidate pending rather than treating it as deleted. |
| The inspector cannot use the saved width on the current viewport. | Keep an admissible route and let current layout constrain the split. A geometry difference is not a reason to discard the destination. |

Exact restoration is an outcome of validation, not a guarantee that yesterday's
UI or data still exists. Success includes starting in a useful surviving
context. A missing leaf must not erase unrelated valid state.

This is distinct from user customization. An app with a fixed set of panels
and no docking must be able to preserve its legitimate working context.

## 2. Source and authority boundary

| Surface | Effective contract or inspected baseline |
| --- | --- |
| [HAL-002](SPEC-HAL-002-Constitution-and-Architectural-Invariants.md) and [HAL-002A](SPEC-HAL-002A-Constitution-Amendment-Guidelines.md) | The existing tree, phase, intent and semantic owners are unchanged. This Draft is not a constitutional amendment. |
| [HAL-406](SPEC-HAL-406-API-Design-and-Developer-Experience-Foundations.md), [HAL-408](SPEC-HAL-408-Component-Composition-and-Lifecycle.md), [HAL-409](SPEC-HAL-409-Application-State-and-Communication.md) and [HAL-410](SPEC-HAL-410-Application-Screen-and-Window-Integration.md) | Existing scoped construction, application/view ownership, result admission and App/Screen navigation apply. None makes an on-disk description a live mount or navigation authority. |
| [HAL-082A section 9](SPEC-HAL-082A-Multi-Window-Architecture-Amendment.md#9-explicit-non-goals) and [HAL-411 section 9](SPEC-HAL-411-Retained-Window-View-Attachment.md#9-preserved-scope-and-constitutional-consistency) | Native placement and persistent window behavior are not supplied by the existing attachment contract. Restoring a saved window description must not recreate its old runtime identities or bypass normal opening and teardown. |
| [HAL-267 section 18](SPEC-HAL-267-SplitPane-Container-and-Resize-Invariants.md#18-retained-auxiliary-pane-placement-and-collapse) and [SplitPane source](../../src/widgets/split_pane.rs) | The live SplitPane owns placement and ratios. `on_ratio_changed` reports ratio changes, including preview and cancellation changes. `initial_ratio` seeds both axes and changes the reset baseline. These are not a complete committed-state capture or restore API. |
| [HAL-219](SPEC-HAL-219-TabBar-Control-Invariants.md) and [TabBar source](../../src/widgets/tab_bar.rs) | The host supplies the active `TabId`. The current bar also exposes scroll access and layout clamping. Neither capability supplies a stable across-process key or chooses a semantic fallback. |
| [HAL-022](SPEC-HAL-022-Settings-Persistence.md) and [HAL-016](SPEC-HAL-016-Docking-System.md) | Drafts for settings/storage and docking, respectively. Their sketches are not existing runtime APIs. A future settings adapter or docking consumer can use this proposal without becoming a second owner of session navigation. |

Constituent live operations were inspected on revision
`0df6f2ccea5f9b67b8ae877dcabb813564d52e08`. This specification is not a
runtime or compatibility qualification.

## 3. What survives and who owns it

The **work-session snapshot** is an owned, versioned description of selected
settled facts. It has no reference to a widget tree, engine phase or provider
object. A **continuation point** describes what the user was viewing or working
on by a path of application-meaningful keys. It does not describe an action to
perform. A **view checkpoint** describes restorable local presentation values
for one declared owner in that context.

| State class | Examples | Capture and restore responsibility |
| --- | --- | --- |
| User preferences | Theme choice, default columns, default split placement | The existing settings owner. A last-used value is not a change to an authored default. |
| Window and layout preferences for this session | Supported window size/mode, split placement, collapsed state, preferred ratio | The window or component owner supplies settled values. The session owner stores copies. The current window and layout owners apply current constraints. |
| Working destination | Workspace, section, tab and request identity | The application owns the meaning, availability and fallback. Existing navigation owns UI admission and activation. |
| View-local continuation | Filters, sort, disclosure, selection or scroll anchor | The declaring view owner selects values and validates them against its current data and scope. No generic introspection of all controls. |
| Domain content and drafts | Record contents, unsaved edits, base revision, undo or an in-flight export | Their existing application/editing/operation owners. The session stores neither these payloads nor a command to apply them. Any independent draft recovery keeps its own subject and revision checks. |
| Transient UI and in-flight work | Hover, live focus handles, capture, drag preview, popups, confirmations, IME composition, pending actions | Never restored by this profile. Fresh input and focus follow the ordinary live owners. |

A shared store may physically contain preferences and session records. Their
keys, writers, invalidation and recovery policy stay separate. A view
checkpoint is a sampled value, not another live writer for the widget. Frame
geometry, layout and renderer caches, scene nodes, callback closures, handles,
worker endpoints, request IDs, binder state and domain authorization proofs are
not session values.

**INV-412-OWNERS.** The application explicitly supplies one session authority
for each enabled session scope. That authority coordinates capture and loading.
It does not own mutable state already owned by a widget, view, window, focus,
navigation or domain. A component never opens the application's persistence
store or queries another component's private state to join the session.

## 4. Durable identity and input shape

A scope binds the snapshot to an application-defined profile or account and
working context where applicable. A profile-free application can declare one
local app scope. Neither filename discovery nor equivalent visible captions
establishes scope. An address or view value from another scope is never applied
as a fallback.

A snapshot records a schema version and its scope, a continuation point if one
is available, and separately keyed view/layout checkpoints. A key is stable
across a process restart for the same logical owner. A child address is
qualified by its parent. Two views of the same request, two occurrences of the
same control, or two windows of the same role require distinct keys when
independent recovery is intended. Reusing the visible label, row index,
position in a tab strip, build order, native handle, `NodeId`, `WindowId` or
a mount token is not durable identity.

For section 1 the logical path can be
`workspace:operations / section:requests / tab:in-progress / request:42`.
The split checkpoint belongs to the Requests view rather than to request 42.
The application may use structs, enums or any other explicit portable
representation. This example is not an exported route type or syntax.

An owner migrating a renamed destination or a prior schema must declare the
mapping in its own scope. The mapping must preserve the intended subject or
return an explicit incompatible outcome. A globally resolvable key is not
evidence that the subject still belongs under the saved parent. Ambiguous
mappings must not resolve by similarity, nearest row, remapped slot, or display
name.

**INV-412-FRESH.** A stable key describes a subject/owner to construct or
project. Admission creates or addresses ordinary current objects. No old
mount, native window/domain, action continuation or authoritative generation
becomes valid again.

## 5. Startup resolution

### 5.1 Entry and precedence

Session restore is an explicit application startup policy. An application
which does not use it starts exactly as it did before. The application
determines the current scope before applying any saved state.

An explicit current launch destination or explicit user navigation takes
precedence over the saved continuation point. For example, an Open request
for a specific document must not first open the last document as a side effect
of restoration. Compatible independent values for the same declared view or
window can still be applied if the application has admitted them. No current
launch or user choice is replaced by a late stored value.

A declared default is a route supplied by the responsible application owner.
It is not a second candidate inferred by a widget or the engine. With no
usable checkpoint, restoration uses the ordinary startup behavior. It never
requires a reset, dialog or repair step before normal use.

When the saved input and required current facts are ready naturally before the
ordinary first mount, construct the chosen view with those values in the
normal path. Otherwise startup presents the usable ordinary parent and allows
restore work to settle without adding a startup wait, bypassing input
admission or forcing a second first-frame lifecycle phase.

### 5.2 Candidate validation and fallback

Walk the saved continuation point from the admitted root towards the leaf.
The current owner tests each next child against the live parent, data,
permissions and current product rules. Owner-reported placement/admission
failure counts as a failure to open that child, not as success because its key
was recognized. The application may supply an explicit migration or a
declared default. Do not probe a different sibling as if the user selected it.

| Owner's outcome for the next child | Coordinator behavior |
| --- | --- |
| Admissible with an actual accepted mount/activation, where one is needed | Advance the admitted prefix. A prepared candidate or queued request alone does not advance it. |
| Pending data or normal owner admission | Stop here for now. Keep the last admitted context usable. Resume only through the current attempt and ordinary owner settlement. |
| Definitively unavailable, denied, incompatible or rejected | Do not apply this child or its descendants. Use the deepest admitted parent or its declared default entry if a leaf is required. |
| Temporary service failure, or owner could not establish the fact | Keep the usable parent, report the reason separately and retain the saved candidate for an owner-selected retry. Do not mark the subject deleted. |
| Superseded or destination owner retired | Cancel this attempt for that target. Ignore later completions. Never revive or retarget by matching the old key alone. |

If a declared fallback itself refuses, stay with the last admitted parent or
the startup default, using ordinary construction/retirement rules. An invalid
saved child does not require tearing down already admitted peers. Where a
candidate uses the existing checked composition API, its refusal remains a
normal checked construction outcome. This profile does not add a new
transaction mechanism or a parallel navigation stack. A saved path is a
logical validation path. Resolving three ancestors need not mount three
intermediate Screens or replay their original activation events. Only the
actual new mounts and transitions participate in the ordinary lifecycle.

Recovery can temporarily show a parent while waiting. Delayed application must
be qualified by the current scope, restore attempt, target owner and relevant
data/current choice. User navigation, changes to the target, view retirement,
or scope change invalidate the affected pending projections. The restorer must
not reinstall its route after the user moved elsewhere. Editing a local view
choice while its old checkpoint is pending prevents that checkpoint from
overwriting the new choice. Use the usual admission checks in
[HAL-409 sections 5 and 5.1](SPEC-HAL-409-Application-State-and-Communication.md#5-asynchronous-operations)
and [HAL-410 section 4.3](SPEC-HAL-410-Application-Screen-and-Window-Integration.md#43-navigation-and-domain-authority).

The host needs an observable outcome that distinguishes exact restoration,
fallback to an identified admitted context, still pending, and no application
because of supersession, storage failure or incompatibility. Independently
refused view values need local outcome detail. A fallback is useful but is not
an exact restore. The app decides what to show, if anything, about the reason.
A diagnostic does not disclose unavailable domain content or change admission.

**INV-412-PREFIX.** Resolve the same semantic path against current facts.
When a child no longer qualifies, preserve the last meaningful admitted
ancestor and compatible independent state. A fallback is not permission to
choose a new subject or replay an interaction.

## 6. Applying independent view and layout checkpoints

Apply applicable, validated values to their qualified owner as part of normal
construction or through its existing scoped update path. If current data or a
live owner is needed, defer just that value. A saved value cannot mutate the
owner before admission, manufacture a child mount, change unrelated state, or
force a frame. Unchanged projections use the same no-effect path as ordinary
values. Layout, focus, damage and drawing remain with their current authorities.

Restoration is not all-or-nothing. Drop or defer only the incompatible field
or branch. If the record is gone but its list still exists, preserve valid
list filters and split state. If the filter's referenced option is also gone,
the view owner may use its declared filter default without selecting an
unrelated record. If the parent does not exist, none of its child checkpoints
may be applied to an identically named substitute.

| Checkpoint | Validation and projection |
| --- | --- |
| Window role and optional placement/size/mode | Apply only to an admitted current logical window where the platform path supports it. Interpret using current display/scale, feasible size and placement constraints. If exact native placement is unavailable, use supported properties or ordinary placement. Do not restore old handles or claim a window is visible before presentation. |
| Split preferences | Give finite admissible ratios and the supported placement/collapsed state to the actual SplitPane owner. Preserve distinct X/Y ratios where the accepted profile supports them. Current space and minimum sizes determine actual extent. Temporary clamping is not a new preferred ratio. |
| Tab, pane, column, filter or sort key | Check current membership, role, availability and schema. Resolve keys to current values or indices only after validation. If absent, use that owner's declared default or empty state. |
| Selection or local position | Resolve to a current eligible subject in the admitted projection. Prefer a semantic anchor for mutable content. Validate any intra-anchor offset against current layout. A missing anchor uses the view's declared local default rather than an unrelated selected row or unbounded pixel position. |
| Unknown or malformed field | Preserve other admitted values. Use the owner's supported default for this field and distinguish a corrupt value from an unavailable destination. |

A persistent SplitPane seed is distinct from the widget's authored reset
configuration. Current `initial_ratio` alone cannot restore independently
remembered axis ratios while preserving a different authored reset value.
The first implementation must qualify the exact public capture and apply
boundary it uses or introduces. Do not label `on_ratio_changed` as a
persistence commit, redefine double-click reset, or expose private fields to
make the example work. A cancelled resize contributes no saved preview.
The owner supplies a coherent settled value after its existing resize
transaction. The normal live layout remains the only geometry authority.

## 7. Effects excluded from restoration

Opening a current view of the same object is not resuming the old interaction.
Do not restore hover, mouse capture, a held key, IME composition, a context
menu, an in-flight modal confirmation, pending widget actions, or previously
admitted async results. Use the current owner to assign ordinary initial focus.
Do not dispatch synthetic input, apply old editor changes, confirm deletion,
resubmit a network command or restart a job from a continuation point.

A data fetch ordinarily necessary to display the admitted current route is
allowed under the current application policy. It is not replay of the old
request. The fetch starts with a fresh owner and correlation and has the usual
current-result checks. A separate application draft or operation-recovery
feature must make its own decisions and can be qualified independently.
Losing a route does not authorize destroying its separate draft or undo state.

**INV-412-NOREPLAY.** The session describes a desired presentation and
context only. It grants no permissions and carries no executable commands or
continuations.

## 8. Capture and storage

### 8.1 Collect one settled description

Capture opted-in values after the relevant owners settle them. Observation
of a preview, a painted scene, a platform callback, a handle's temporary
state or an in-progress rebuild is not capture authority. A callback can emit
a change or wake the usual owner, not perform a write or navigate. Do not
copy ephemeral geometry or assemble a path from fields observed at conflicting
owner revisions. A checkpoint that combines choices must describe a coherent
settled working context.

The session owner may coalesce settled changes and checkpoint during normal
operation rather than relying solely on process exit. Changes in decoration,
pointer motion, a repeated equal projection and an uncommitted resize must
not cause repeated writes. A successful quiet restore does not recursively
reschedule the same checkpoint.

On normal close, the owner may checkpoint the last admitted user context
before teardown removes it. No snapshot is taken by rebuilding a retiring
view or waiting indefinitely in a close/paint callback. An interrupted exit
may lose uncheckpointed changes. It must leave the preceding successful
checkpoint readable.

### 8.2 Storage adapter obligations

The application chooses the adapter, scope isolation, serialization, record
size policy and location. The session layer needs a versioned owned input,
a load outcome, and publication of a complete replacement for that scope.
Filesystem, database and browser storage are not interchangeable proofs.
No new format, disk path, global SettingsManager, schema framework or
background runtime is selected here.

Storage reads, encoding, decoding and writes must not block existing input,
update, layout or paint phases. Report missing, corrupt, incompatible and
unavailable storage distinctly. An incomplete write must not become a
successful checkpoint or destroy the previous usable one. Serialize publication
within a scope or use equivalent stale-write protection so an older delayed
write cannot replace a newer acknowledged snapshot. Off-thread work returns
owned data via the existing qualified ingress. It never mutates UI.

Do not overwrite a saved continuation with a provisional parent simply
because the app opened while the child is pending or temporarily unavailable.
Retain still-applicable continuation data unless the owner settles a
replacement, definitively rejects the saved route, or applies explicit
retention/reset policy. Current independent layout changes can be saved
without claiming that provisional navigation was an intentional move. An
unreadable or unsupported record does not count as a successful write or an
implicit migration.

**INV-412-CHECKPOINT.** One explicit authority publishes coherent settled
snapshots per scope. The store is a persistence mechanism, not a producer of
live widget, navigation or domain state.

## 9. Adoption and implementation boundary

The first deliverable should use an ordinary, independently buildable
application with a single native window, a stock tab/list and a two-pane
inspector. It must demonstrate a saved working destination and committed split
state across actual process restart. It does not depend on Docking or native
window-persistence work deferred by HAL-082A. It needs no special test-only
widget access or product-specific settings store in the framework. Respect the
ordinary SplitPane behavior documented in section 6.

Prove the simple consumer path and the composed dynamic case. One small app
can supply the current domain facts and choose defaults with ordinary values
and calls. A reusable list/inspector composed by a host should not know the
host's storage location, profile scheme, data-provider internals or how other
components are restored. An added leaf can contribute its own qualified
checkpoint without becoming part of an engine-wide field registry.

The application supplies durable keys, current admission and defaults, and a
persistence adapter. Halcyon supplies capture/apply access for the stock states
admitted by the implemented profile, keeping widget validation, attachment and
frame effects in their established owners. Do not make each application
imitate split constraints or live mount checks just to persist an ordinary
split. This Draft specifies meanings and transitions, not an exported
coordinator type or a new main loop.

A future multi-window or docking adoption must preserve this distinction
between a saved description and current admission for each window and
component. It requires its own live placement, teardown and platform proof.
HAL-016 may consume the proposed layout boundary when implemented. No
automatic native-window reopening, off-screen window relocation mechanism,
desktop/browser parity, address-sharing protocol, crash-recovery journal,
history synchronization, document draft recovery, or shipped API is adopted
by this Draft.

## 10. Acceptance witnesses

The following are design and future implementation qualification requirements,
not tests run by this specification.

| Witness | Required observation |
| --- | --- |
| No checkpoint / restore disabled | Ordinary startup and all existing controls behave as before with no persistence setup. |
| Fresh-process exact resume | In the normal app change the split, activate a tab and open request 42. Complete a checkpoint, exit the actual process, and start again from the same scope. The current app opens the same admitted view and uses fresh runtime identities. |
| Missing or inaccessible record | Change actual data between the two runs. Keep the tab, valid filter, preferred split and any valid local anchor. No old record content, previous confirmation or replacement selection is shown or executed. |
| Removed or reordered tab and incompatible key | Restoring after order changes still finds the same key. If the saved tab is removed, restore the section's default without using its old array index. If the section is gone, take the declared root fallback. |
| Moved subject | A globally valid record under another workspace or tab is not assumed to be the old destination. A registered owner migration can select its equivalent when legitimately admitted. |
| Pending, delay and meaningful fallback | Delay data resolution and prove that the provisional parent is usable and not saved as final by accident. Verify both admitted child and definitive fallback, and separately verify temporary service failure. |
| Explicit startup and supersession | Open a specified different object at launch, or navigate to another destination while loading. A late prior result cannot redirect, reopen or steal focus. |
| Layout constraints and resize cancellation | Current viewport constraints limit the effective size without overwriting the user's saved preference. Committed resize survives. Drag preview/cancellation does not become a checkpoint. Reset retains its declared meaning. |
| Scope and multiple local instances | Two separately keyed views retain their own values. A stale completion and a record from another scope do not project even when labels or numeric IDs coincide. |
| Partial failure and retired owner | Refusal or retirement of a child preserves admitted ancestors and peers. A later mount of a similarly named view does not inherit the old operation or handle. |
| Invalid data and interrupted publication | Missing/unknown fields, nonfinite geometry, an unsupported schema and a failed replacement have the distinct specified outcomes. The last acknowledged complete checkpoint survives interrupted storage. |
| No replay / quiet state | No queued dialog, draft commit, operation, synthetic input, or already-consumed callback is revived. Settled equal captures create no new write or UI work. |

For a content change between processes, use the same persistent scope but
current authoritative domain data. A hide/show, tab switch, tree rebuild or
reopen inside one process is not proof of persistent restoration. Proof of a
storage read alone is not proof of the presented destination and layout.

## 11. Constitutional consistency

| Authority | Preservation |
| --- | --- |
| HAL-002 A and C | WidgetTree still owns every live widget. Durable keys identify semantic scope or configuration, never a resurrected live mount. |
| HAL-002 B and D | Owned data enters existing settlement and construction phases. Capture is explicit. No callbacks or workers bypass deferred mutations, typed access or action admission. |
| HAL-002 sections 3.9-3.11 and 4.11 | No retained ephemeral layout, hidden session singleton, inferred intent, or replayed irreversible command. The app supplies explicit route admission and defaults. |
| HAL-002 E and F | Paint consumes settled state. No OS, storage adapter, view snapshot or restoration resolver acquires engine geometry, routing, focus, modality, renderer or scheduling authority. |

This proposal changes no Constitution, existing adopted SPEC behavior,
shipping source, or release claim.
