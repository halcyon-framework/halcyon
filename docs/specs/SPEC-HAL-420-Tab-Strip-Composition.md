# SPEC-HAL-420: Tab Strip Composition

**Author:** JC
**Date:** 2026-12-11
**Revision:** 3; scoped adoption 2026-12-12 (revision 2 registered unchanged)

**Status** Binding — the tab-strip presentation and composition contract in
sections 1–5 is adopted on 2026-12-12 for the authorized desktop records
workspace. This is additive to HAL-219, HAL-404 section 12, HAL-086,
HAL-140, HAL-151, HAL-328 and HAL-408. Source/API delivery and runtime
qualification are separate from adoption. Other desktop-chrome drafts
retain their own statuses.

## 1. Separate shape from purpose

| Composition | What the active identity denotes | Owner |
| --- | --- | --- |
| `TabbedCommandBar` | A visible command category | The command composition |
| `DocumentTabs` | An open working item | The document/session owner |
| `ViewTabs` | A view within an already active working item. A sheet is one such view. | The document's view owner |
| Tabbed `ToolPalette` | A collection of related tools | The palette composition |

Use one selection primitive, `TabBar`, for these roles. These are recipes or
roles, not four tab widget implementations. Tool buttons within the palette
remain ordinary commands or modes. Switching the palette category is not
selecting a tool. Switching a view does not change the open document.

## 2. TabBar presentation extension

Provide tab entries with a stable `TabId`, a label, optional icon, enabled
state, and a declared display of text, icon, or both. The label remains
available as the identifying name in icon-only presentation. Item metrics
come from these fields and the actual theme, density and allocation.
Caption edits, reorder, and status changes do not replace the identity.
The checked entry projection refuses duplicate `TabId` values before
changing props, navigation or geometry. Prepare the entry data at its
ordinary owner update boundary. A settled strip does not rebuild item
lists, resolve content, or allocate per frame.

The strip takes a horizontal or vertical axis. The axis orders its cells,
measurement, overflow, and directional navigation. It does not own the
position or lifetime of the selected content. Vertical stacks use readable
unrotated labels in the initial slice. Existing horizontal text-only
construction and default appearance are unchanged.

Retain scrolling along the strip's axis as the constrained-space policy.
A tab clipped by scrolling remains reachable. Directional navigation uses
Left/Right on a horizontal strip and Up/Down on a vertical strip, skips
disabled entries, and can reveal the navigation target through the current
scroll owner. The unowned directional axis is not intercepted by the strip.
Focus motion, hover, scroll, and clipping do not select content. Explicit
activation uses the existing TabBar selection intent. Reselect is a no-op.
Changing offered tabs never implicitly chooses a replacement document or
view. Selection remains projected by the owner.

On entry change, preserve the current roving target by `TabId` if it is
still offered and enabled, even when it moved. If it is gone or disabled,
take the first eligible entry at or after its former ordinal in the new
list, otherwise the nearest eligible preceding entry. With no former
target use the first eligible entry. With no eligible entries there is
no roving target. Reconcile the roving target silently, without moving
the actual framework focus to another widget or emitting selection.

`TabBar` paints the selected, resting, hovered, unavailable, and focus states
as distinct facts. A compact treatment can omit separators and still make
inactive tab units legible. Where an adopted attachment contract applies,
the placing composition supplies one surface for the active face and its
content. Shared-edge, fill and clip rules are owned there. Ordinary
standalone strips do not acquire a frame or panel dependency here.

## 3. Associated operations

Document identity, dirty state, close eligibility, content, and replacement
selection belong to the existing document owner. A dirty mark is passive
item metadata, not an extra hit target. Its meaning also reaches the item's
accessible description. A close request may be refused or may require an
ordinary confirmation. The strip changes only on the owner's returned
projection. It never saves, closes, or selects another open item on its own.

`DocumentTabs` may place an Add action beside the strip as an ordinary
control. The first composed per-item Close topology is:

```text
DocumentTabs composition
  ScrollArea (one viewport)
    TabBar (one strip layout and selection owner)
      Close controls (ordinary, separately mounted by the composition)
```

The composition mounts Close controls as direct chrome children of
the TabBar and binds each child to one offered `TabId` and its own
document action. These are control slots, not document views. Only
this admitted composition supplies such children. The TabBar's one
layout measures the actual close control and publishes both the entry's
primary hit region and its reserved trailing suffix in content
coordinates. The primary region excludes the suffix, even when Close
is disabled. The Close control owns ordinary input, focus and action
in its allocated suffix. Nothing overlays the selection region.

The ancestor ScrollArea owns the entire clip and scroll transform for
this composed strip, including its body, Close controls and focus
reveals. The TabBar reuses its entry layout and paint geometry in
content coordinates, without its own wheel capture or a second local
scroll offset on this path. Paint and hit testing use the same
allocation and clip. Standalone TabBar retains its own existing strip
overflow path; no second tab selection implementation is introduced.

For real Close focus use the ordinary ancestor ScrollArea reveal route.
For roving tab navigation, pass the current eligible primary rectangle
from the TabBar's actual layout to that same viewport's reveal owner
after the event borrow, with current mount, identity and viewport
membership checked at use. Use its nearest reveal and existing
gesture/anchor precedence. Do not reveal the whole TabBar or adjust
both scroll owners in one frame. Clicking or keyboard-activating a
Close control never emits tab selection. The TabBar itself emits
selection only.

Section 5 adopts this narrow layout and slot extension to HAL-219 and
HAL-404 section 12.3. Adoption does not assert API availability. The
placing composition mounts the controls. The TabBar never mounts,
owns, or lays out the document's content.

`ViewTabs` may have an end action to create a view, scoped to the current
working item. Its request is distinct from adding a document. `ToolPalette`
uses the same tab captions and axes over ordinary tool content, with no
document metadata or close behavior inferred from the layout.

## 4. Acceptance

- Change labels and reorder entries with repeated captions. Click, scroll
  and traverse both orientations. The same identities, disabled behavior,
  active selection, and distinct keyboard target remain correct.
  Reorder while focus is on a different tab from the active one, then
  activate the retained target by ID. Remove that target and prove
  fallback navigation without activation. Refuse duplicate IDs without
  altering the live strip.
- Switch between two open items with independent view selections. Change
  one item's view and return to it after selecting the other item. Only the
  app's own projection controls which content appears.
- Close a nonactive item through pointer and keyboard without selecting it.
  Refuse closure of an item with unsaved edits and preserve both the dirty
  mark and selection. Scroll through a partially clipped item and reveal
  either the roving target or the actual Close control. Both use the same
  viewport and their hit regions remain disjoint, including disabled Close.
- Change a palette category and a command category without changing the
  active document, view, or tool mode.

Reorder gestures, pinning documents, tear-off, docking, and document
recovery are separate capabilities. None is admitted by this SPEC.

## 5. Adopted complete tab-strip unit — 2026-12-12

The authorized outcome is the complete section 4 consumer, including both
axes, item presentation, stable roving identity, ordinary per-document
Close controls, and preserved application-owned records, views and drafts.
It is not a new document/session service. The command/palette categories
in that witness use ordinary existing controls; this adoption does not
adopt HAL-419, HAL-421, HAL-422 or HAL-423 by reference.

### 5.1 Prepared entry data and compatibility

Use the existing public TabId, core::icon::IconId and core::layout::Axis.
Add TabEntry, TabDisplay and checked owned TabEntries in widgets::tab_bar.
TabDisplay has Text, Icon and TextAndIcon alternatives. Each TabEntry
carries its identity, retained label, optional icon, enabled state,
display choice, passive dirty flag and optional explicit description.
Text remains the default. An icon-only entry requires an icon; a dirty
entry requires a nonempty description that states its meaning. No
platform-specific accessibility text is inferred from pixels or color.

TabEntries::try_new prepares the owned snapshot and returns a typed error
for duplicate IDs, a missing required icon or a missing dirty description,
before any live mutation. Empty collections are valid. TabEntries exposes
read-only entries, never mutable access that bypasses validation.
TabBar::set_entries consumes a checked snapshot at an ordinary update.
TabBar::with_axis selects a construction-time axis; Horizontal is the
default. The mounted DocumentTabs axis is fixed for that composition.

Keep TabBar::new, set_tabs, set_active_tab, scroll_x, set_scroll_x and
set_disabled source-compatible. Valid legacy tuple input keeps its
horizontal text presentation and uses the same identity reconciliation.
The legacy void-returning set_tabs refuses a duplicate input by leaving
the entire prior projection and navigation state unchanged; it does not
deduplicate, partially update, select, or panic. Document this nonreporting
compatibility behavior and direct callers needing a refusal result to
TabEntries::try_new. No additional selection sink or Close variant is
added to TabBarSink.

A borrowed item_semantics(TabId) projection exposes the retained label,
description and dirty meaning from the same checked data. This is the
pure non-UI semantic observation described by HAL-125, not a platform
accessibility tree or screen-reader bridge. No such platform delivery
claim follows. Caption/description preparation occurs on update, and
idle paint does not build an item collection or description string.

### 5.2 Retained ordinary Close composition

Add document_tabs and its closed recipe to core::composition. It consumes
a configured ordinary TabBar and the explicit (TabId, Button) Close set.
Validate the complete entries and distinct Close keys before installation;
every Close key must name an offered entry. Keep the existing sealed Mount
installation, placement builders, candidate cleanup and output rules.
Install one ScrollArea, its one TabBar content root, and the real ordinary
Buttons as that TabBar's direct chrome children. No placeholder, second
TabBar, raw public child slot or document-content role is admitted.

The recipe returns MountedDocumentTabs. It privately retains its exact
ScrollArea/TabBar handles and Close-role handles. Its public operations
project entries/Close membership, project the external active TabId, and
return a cloned Close WidgetHandle<Button> for a declared TabId. That
token is checked at use; a getter alone is not evidence of present
liveness. The containing structural owner owns removal of the enclosing branch.
Dropping this capability does not remove its mounted subtree.

The checked structural projection takes the next TabEntries, the desired
Close TabIds and configured Buttons only for newly required Close roles.
Retained roles keep their actual Button mounts, state and bindings.
A role removed and later added receives a fresh mount. Close availability
continues to belong to its ordinary Button/action provider, independently
of selection eligibility. The application uses the existing availability
owner when it disables a whole subtree.

Before mutation, refuse an illegal phase, foreign/retired/unavailable
handle, wrong parent/content relation, unexpected child, duplicate Close
key, unknown entry or an added-Button set different from the required new
roles. Validate retained concrete mounts and the full topology. Prepare
new roles through ordinary insertion/capture while old roles remain.
An installation refusal removes only those candidates and preserves the
old entries, roving target, Close roles and child order. After all
fallible preparation succeeds, publish the complete projection and retire
removed roles in the same lawful owner update, before layout or input.

Actual direct Close-child order follows offered tab order. Add one
crate-private WidgetTree permutation operation for this composition:
validate the complete duplicate-free current direct-child permutation
before writing links, then preserve every parent, node, concrete mount
and widget state. Use existing structure generation, layout/paint and
hit-cache invalidation; equal order is a no-op. No remove/reinstall,
reparenting or paint-order metadata substitute. Candidate additions and
retiring children remain explicit parts of the composition update.

Return newly installed Close handles for ordinary App action enrollment.
Complete required bindings in that same application owner update before
layout, input or action-presentation publication. Use
AppContext::bind_action_button_handle and explicit provider/document
subjects. The semantically enrolled Button has no competing on_click or
FormBinder binding. Unchanged roles are not rebound. An application
binding refusal is reported under its own owner; this structural API
does not promise rollback of a previously successful projection or
arbitrary registrations and external effects.

### 5.3 One geometry and scroll owner

The composed viewport is a strip profile of the existing ScrollArea,
with actual axis-sensitive natural measurement, viewport constraints,
scrollbar clearance and reveal. It is not a Toolbar configuration.
The TabBar layout measures each actual Close child and assigns disjoint
primary and suffix rectangles in content coordinates. Disabled Close
still reserves its suffix. Text, icon and passive dirty mark belong to
the primary presentation; none creates another activation target.

The ScrollArea supplies the sole composed clip and translation on both
axes and uses its existing scrolling/gesture/anchor owners. Horizontal
reveal must be explicitly admitted on this profile; enabling a scrollbar
alone does not establish it. Existing ordinary ScrollArea and Toolbar
profiles retain their behavior. The composed TabBar has no second local
offset or wheel ownership. Its standalone overflow path remains.

Carry a roving reveal request through the existing deferred event effects
after the active widget borrow ends. Bind the request to the concrete
TabBar mount and requested TabId. Before applying it, qualify the current
owning input root/domain, actual framework focus, current eligible target,
current layout and nearest ancestor viewport membership. Resolve the
fresh primary rectangle, not a captured old rectangle or the whole strip.
A stale request is discarded without choosing another target. Use the
same post-layout nearest-owner reveal calculation, active-gesture and
pending-anchor precedence as ordinary Close focus. An ordinary focus reveal for a composed TabBar also resolves its current
eligible primary target. Coalesce coincident focus/roving requests for that
same mount so the viewport receives one applicable reveal. A later real
Close focus supersedes the stale strip request. Consume the request once;
no replay, second scroll owner or continuing idle frame demand.

### 5.4 Existing navigation route and visual authority

Horizontal Left/Right keep their current original-key route. For a live,
enabled vertical TabBar in the actual qualified Navigation focus, the
existing engine Up/Down path yields to the same ordinary widget route.
Do not synthesize a key, add an application interception, generic routing
hook, capture mode or focus scope, or repurpose Widget::layout_axis.
The owned axis clamps without wrapping and remains consumed at its
boundary, matching current horizontal behavior. The unowned axis falls
through to the existing framework navigation. PointerDriven and actual
Capture, modal, window and physical-input reservations retain precedence.

This narrowly qualifies HAL-328's navigation-mutation wording only for
the already authorized internal TabBar roving target. No navigation
event writes active selection, document state, a value or a Close action.
Explicit ordinary activation remains the only selection request.
Restoring navigation-cue eligibility and invalidation use their existing
owners. Reconciliation alone never moves framework focus or requests
reveal.

Retain the existing horizontal standalone default appearance and adopted
horizontal shared-surface attachment. A vertical strip uses unrotated
labels and current theme/density values, with clearly separate selected,
hovered, disabled and keyboard-target facts. It introduces no vertical
shared-surface attachment contract, new renderer or independent color
system. Existing icons and ordinary Close Buttons keep their own paint,
input, focus and retained invalidation.

### 5.5 Complete consumer and qualification

Provide one ordinary retained records_workspace example. Two initially
open records have independent selected views and application-owned
committed/draft values. Drain the actual TextField/FormBinder emissions
before switching a view or record and before evaluating Close. Keep
the records and drafts through checked ordinary view-child replacement.
A refused dirty Close leaves the item, its dirty description, draft and
active selection unchanged. Closing a nonactive clean item never selects
it. If an active clean item closes, the example's document owner chooses
the next offered item at its former position, otherwise the preceding
item, otherwise no item. That is example policy, not TabBar behavior.

Keep document selection, view selection, palette category, command
category and tool mode separate in the same consumer. Ordinary Add and
Reopen controls belong to that example's explicit record owner. This
unit supplies no persistence, recovery, save backend or docking runtime.

Qualify checked refusal, both axes, icon/text/dirty presentation, duplicate
captions, identity-preserving reorder, silent roving fallback, Close
mount continuity and actual structural Tab order, new/retired role
binding, same-slot stale refusal, one viewport, clipped hit exclusion,
disabled suffix separation and both kinds of reveal. Exercise the
production App/session keyboard route, not only direct widget calls.
Preserve existing Toolbar reveal, focus neutrality and applicable
horizontal shared-surface evidence. Observe the actual native consumer
in Light and Dark at constrained allocations, with two records and the
unsaved draft surviving the required operations. Distinguish source tests,
rendered pixels, presented frames and maintainer visual acceptance.

### 6. Coherent ordinary tab chrome and inline Close presentation (2026-12-12)

**Status: Binding, scoped visual correction.** This section extends the new vertical and composed tab presentation under sections 2 and 5. It does not replace the previously adopted ordinary horizontal standalone or horizontal shared-surface material. HAL-012 remains the appearance authority and HAL-328 remains the focus authority.

The ordinary vertical strip must use the existing Light/Dark TabBar material family, with quiet perceptible resting cells, restrained hover and a mechanically distinct selected face. Its row geometry and common boundaries follow the vertical axis; no horizontal bottom-underline imitation, oversized focus enclosure, rotated captions, fabricated vertical panel attachment or independent palette. Each allocated row is a coherent tab unit. Text-bearing vertical entries have a shared leading caption alignment and theme-defined spacing; icon-only entries remain centered. Stock keyboard cues reuse the existing bounded independent tab mark. The actual selection and focus remain separate. Custom theme colors retain precedence and equivalent state distinctions.

Document Close remains a real ordinary Button with its own separate action, mount, input, focus and measured suffix. The application may explicitly select a compact inline Button appearance through the existing Button appearance configuration owner. Inline appearance is an explicit ordinary appearance selection, not inferred from caption, icon, parent, density or semantic action. It resolves current Theme tokens at the normal Update boundary, uses no resting raised face or bevel, preserves truthful hover, press, disabled and eligible focus projection, and uses the existing icon-only presentation for named icon actions. Existing explicit prepared appearance replacement and default restoration retain their semantics; while inline appearance is explicitly selected it takes precedence over inherited/explicit SDF material just as a prepared appearance does. No global material or geometry changes are implied.

The records workspace uses the framework CLOSE icon, a meaningful action name and the compact inline appearance for both initial and subsequently installed Close roles. Its document and category strip cross extents follow their actual themed natural geometry and the existing viewport's necessary scrollbar clearance, not unrelated fixed row heights. Visible vertical cells fill their real usable cross allocation without manufacturing new natural content extent or clipping text. The visual correction preserves disjoint actual Close and primary hit rectangles, stable retained roles, both-axis clipping/reveal, all existing APIs and document/command ownership. Other supplied ordinary Buttons retain their configured appearance and measured size.

Qualification includes real current ordinary rendered Light/Dark workspace frames at intended normal and constrained allocation, distinct selected/hovered/disabled/focused cells, legible captions and dirty marks, integrated Close at rest and on interaction, preserved old horizontal attached/standalone contours and all affected behavior. No mockup or screenshot of a different binary establishes these facts. Maintainer subjective visual acceptance remains separate.

## 7. Explicit intra-strip document reorder (2026-12-13)

**Status: Binding, scoped adoption following JC's explicit request.** A horizontal composed DocumentTabs strip may explicitly author an ordinary mouse reorder sink. This is a second, separately typed output of the existing TabBar in that role, not a document state owner, global drag service, form binding, tear-off or docking facility. Other TabBars keep their existing selection-only behavior and timing. Touch and Pen retain their existing selection/scroll contracts; this first reorder role uses the existing Mouse pointer and qualified DragStart route.

Use an explicit typed request identifying the dragged TabId and insertion before another offered TabId, or at the end. The application owner consumes and validates it against its current ordered identities; stale source, destination, membership/order mismatch and self/no-op moves do not mutate anything. Identity, not caption or captured index, determines the move. No per-frame semantic reorder, speculative removal, duplicate Close enrollment or content replacement. The current checked DocumentTabs projection publishes the accepted new order and retains the actual Close mounts, active identity, roving identity, record values and view/editor identities. A reorder of an inactive item does not select it.

In the authored reorder role, a primary press originating in an eligible primary tab region arms a single captured candidate. A non-drag release on the same live visible primary region activates it once; a qualified DragStart changes only this press's local interaction state into reorder. This narrowly defers mouse click selection until release to disambiguate reorder; default non-reorder TabBar PrimaryDown and keyboard selection behavior are unchanged. No Close suffix, including disabled Close, initiates a reorder. A captured DragStart/Move determines one valid current insertion boundary from current cell geometry and visible strip allocation. Display the current source and a restrained insertion cue; the cue is advisory only. Source and current candidate use stable identities. No new interactive ghost, no slow animated geometry or second global DragDropState. Pointer release at a valid changed destination emits one request. Release outside, Escape, capture/focus loss, disable, source/target retirement or ordered identity change during the gesture clears its preview without any request or selection. Existing framework pointer capture and cancellation remain sole routing authority. A stale release cannot revive the gesture.

The existing composed ScrollArea remains sole scroll and clip owner. Reordering works at current visible destinations under real nonzero scroll, using current displayed geometry and existing scroll offset exactly once. Existing scrollbar/wheel access and reveal remain available; no independent drag scroll offset, automatic cross-strip transfer or new auto-scroll scheduler is required by this initial intra-strip capability. No drop into clipped/hidden or off-strip geometry. Actual emitted selection/reorder, action routing and retained projection must be verified by real mounted input, including a nonactive dirty document, repeated captions, cancellation, disabled suffix, nonzero scroll and unchanged keyboard paths.

### 7.1 Live lifted reorder presentation (2026-12-13)

**Status: Binding, scoped adoption following JC's explicit visual request.** For the explicitly authored horizontal composed DocumentTabs mouse reorder role of section 7, a captured active reorder shall present the current dragged tab as a passive lifted face following the pointer, and current neighboring tabs displaced to expose the candidate insertion gap. This replaces section 7's initial source-marker-only presentation and qualifies its prohibition of animated geometry solely for bounded paint-only neighbor displacement. Canonical layout, model order, selection, document content, typed release validation, routing and every other section 7 boundary remain unchanged.

The preview contains the current tab caption, icon, dirty/selected/focus appearance and the current ordinary Close visual. A content, theme or action-appearance change must reach the next ordinary frame even without pointer movement. The source follows the current captured pointer immediately; neighbors use the existing frame-clock animation service, 0.22-second EaseOut, retargeting from current visual values, or settle directly when that service is unavailable. The live TabId set bounds transient state. No copied widget, bitmap captured at gesture start, duplicated paint occurrence, new input widget, global drag owner or per-frame semantic reorder is admitted. On release/cancel/retirement/disable/capture or focus loss, clear the preview and its animation demand immediately under the existing owner paths. An unchanged settled preview and an idle strip must quiesce.

TabBar paints only its own current entry visuals. The engine paints each real Close at canonical geometry and composes that same current immutable fragment once with a private finite translation derived from the same current tab preview. This keeps the concrete Close mount, keys, resource and SDF/image dependencies and current child-local invalidation. The translation moves the fragment's paint and its descendant-owned clips; inherited viewport clips stay fixed and the ordinary ScrollArea offset is applied once. No fabricated ScrollNode, Layout mutation, shifted Button SDF admission or adoption of Proposed HAL363/364 is permitted. Retained and fresh traversal must agree.

All declared Close controls of the strip are temporarily excluded from pointer hit/tooltip sidecars while its captured reorder preview is active, including a neighbor whose displacement is still zero. The preview is passive. This does not disable actions or change their availability, keyboard contract or document semantics. Existing focus/capture cancellation clears the preview before ordinary conflicting input. The exclusion is qualified by the current TabBar, its declared Close role and concrete mount, applies equally to canonical and accelerated hit testing, and is removed with current hit-grid invalidation when the preview ends. Outside that interval ordinary Close input is unchanged.

The current host's main paint hierarchy contains the entire preview. Ordinary neighboring faces and Close order remain in their existing range; the lifted face is strictly above them, and its actual Close is strictly above that face through the private current composition interval defined by HAL359's live-document-tab amendment. No global overlay, maximum-Z policy, local child Z rewrite or structural child permutation is admitted during motion. Current ancestor clip/scroll and unrelated modal/menu order remain intact. The original source occurrence is omitted rather than duplicated. Shared tab/panel contact must describe the current preview: while active, the strip withdraws only its selected-face attachment aperture through the existing shared-surface paint owner, preserving the real panel/chassis geometry and restoring ordinary contact immediately afterward. No painted patch conceals a stale seam.

Required proof uses mounted ordinary input and current ordinary GPU output: both reorder directions, current content and Close appearance updates while the pointer is stationary, exact current Close/image identity, current clipping/nonzero scroll, strict face/Close overlap order, unchanged document state, cancellation and restored Close targeting, retained/fresh equality and no continuing idle demand. Native behavior and subjective visual acceptance remain separate observations.
