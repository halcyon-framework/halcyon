# SPEC-HAL-419: Command Composition

**Author:** JC
**Date:** 2026-12-11
**Revision:** 3; scoped technical adoption 2026-12-12

**Status: Binding, sections 1–12.** Primary adopts this complete command
composition unit under JC's 2026-12-12 control-audit and back-to-back mandate.
The original sections 1–5 retain their requirements; sections 6–9 define
the missing public seams and the connected consumer/qualification boundary.
Additive over HAL-020/A-D, HAL-122, HAL-218, HAL-223, HAL-333, HAL-404,
HAL-405, HAL-408 and HAL-415 section 7. HAL-112 INV-P1 and HAL-092 section
8A govern the existing Button geometry and baseline owners. Adoption alone
does not certify an implementation or advance any historical qualification.

## 1. Scope and vocabulary

| Part | Job |
| --- | --- |
| `MenuBar` | The existing main-menu presentation, including cascaded submenus |
| `ApplicationMenu` | One explicit trigger for a task-relevant set of application commands |
| `Toolbar` and `ToolbarGroup` | The existing strip and grouping for commands, modes, editors, and readouts |
| `PinnedCommands` | A small persistent toolbar composition with an explicitly authored or user-selected command set |
| `TabbedCommandBar` | A tab strip whose active item determines the visible command groups |
| `GroupDetails` | An explicit disclosure of additional controls for one command group |
| `SplitAction` | Two distinct controls presented together, one for a default action and one for related choices |

Only the existing menu host presents the application main menu. An
`ApplicationMenu` can re-expose a chosen subset of app actions through an
ordinary trigger and menu, but must not install a second main-menu host.
Cascade navigation, placement, dismissal, and activation stay with the
existing menu surface. A submenu opener is not an implicit command.

## 2. Existing Toolbar is the substrate

Mount real controls in the existing Toolbar content or a ToolbarGroup.
Horizontal and vertical arrangement and Scroll/Wrap remain the HAL-405
policies. A ComboBox, numeric field, toggle, or application control in a
strip retains its original action, value, focus, and popup owner.

Command controls may display text, an icon, or both. An icon-only command
still has a meaningful name. A compact, flat resting treatment may omit
per-item outlines and group separators. Hover, current mode, unavailable,
pressed, and keyboard focus remain distinguishable. Use existing theme and
density owners. Separators identify declared groups only. A group does not
give adjacent controls a shared action scope or exclusive selection.

`PinnedCommands` is a Toolbar composition, not a second registry. Its
ordered entries identify particular compatible exposures. Switching a
document or command category does not reorder, remount, or rebind the strip.
When an exposure concerns the current document, the admitted current target
changes through the existing action owner. An unavailable target does not
send the action to the previously active document. Optional pinning belongs
to [Bar Customization](SPEC-HAL-422-Status-Regions-and-Bar-Customization.md).

## 3. Command groups selected by tabs

`TabbedCommandBar` mounts one ordinary TabBar and one working band for the
active category. Selection intent is settled by the placing component, then
reflected as the active tab and the group's actual projection. It may show
ordinary ToolbarGroups for commands, tool modes, and value controls. The
tab changes command presentation only. It must not change document, view,
domain selection, or working mode by implication.

Persistent strips remain outside the selected category. Each category has
a stable identity independent of its label. Availability and captions
derive from their real owners after a target change. A control on another
exposure of the same action still reaches the same qualified operation.
If selection removes an active popup or captured target, use the normal
retirement and focus recovery path. Category-owned drafts and values stay
with their owners when their widgets are not displayed.

`GroupDetails` is a separately labeled disclosure in a group. Its first
interactive composition uses `open_popover` from the attached native
primary base Screen's ordinary update, within HAL-415 section 7. The
ordinary button is the anchor; extra controls remain ordinary editable
children. The existing focus owner admits the first eligible visible
body target. Normal traversal out closes the surface without stealing
the new focus. Other dismissal restores only the exact eligible prior
focus under the same owner. No separate focus trap or broader platform
profile is supplied by the disclosure.

Visible group controls keep their mounts. A simple list of alternative
commands uses the existing menu. The disclosure does not select a
category, choose a tool, or run the first action.

## 4. Default action and related choices

A menu-only control exposes one open-menu action over its whole target.
`SplitAction` instead places an ordinary action button and an ordinary
menu trigger in two nonoverlapping allocations. Each has a name, its own
enabled state, and an ordinary keyboard route. Activating the primary
target requests only the declared default. Activating the secondary
target opens the menu without executing that default.

Disabling the default does not disable a still-admitted menu. Neither
region covers the other's hit area. If the two regions share chrome,
appearance composition may join their outline without merging input,
focus, capture, or action dispatch. Existing one-target menu triggers are
unchanged.

## 5. Acceptance

- One action exposed in the main menu, a pinned strip and a command group
  targets the same current eligible working item from every surface.
- In horizontal and vertical toolbars, labeled, icon-only and mixed
  controls retain their actual input. An embedded selector opens and
  settles through its own popup even when the bar is constrained.
- Switching categories changes only the command band. A contextual
  action disappears or becomes unavailable through its declared owner.
- Open extra group controls by pointer and keyboard; dismiss them without
  a hidden action or replacement of visible controls. In `SplitAction`,
  each target activates separately, including when its neighbor is disabled.

No separate command engine, global bar registry, prescribed window bands,
or mandatory change to existing toolbar defaults.

## 6. Standalone Button content presentation

This section is additive. The ordinary Button remains the input, capture,
focus, semantic-action and appearance owner. Command composition does not
introduce a toolbar-specific button or a second dispatch path.

The public content policy is ButtonPresentation::{Text, Icon, TextAndIcon},
with TextAndIcon as Default. Button::try_with_presentation(self, policy)
returns Result<Self, ButtonPresentationError>. The error is a typed public
enum with ChildBacked and MissingName cases and ordinary Display/Error
implementations. The policy is fixed by construction; this unit adds no
setter or separate inspection accessor.

Nondefault policy requires a standalone Button. If child is Some, Text or
Icon is refused with ChildBacked. Icon also requires a nonblank authored
Button text at construction, otherwise MissingName. Explicit default policy
retains existing child-backed behavior. These are construction-time checks:
the existing public text and child fields remain compatible. The admitted
consumer/provider must preserve standalone form and a meaningful current
resolved name after construction; the API does not claim public later mutation
is impossible. Do not retain a second construction name or change existing
provider-label precedence to manufacture a lifetime guarantee.

Text keeps the resolved caption and existing ActionMark slot, suppressing
only the action icon. TextAndIcon keeps current caption, action icon and mark
measurement and painting without changing existing defaults. Icon retains
the same ordinary resolved caption as its descriptive name while using the
icon allocation for visible content. A registered action icon paints there.
If the icon is absent or not registered, paint the fitted descriptive name in
that allocation. No arbitrary vector, fixed placeholder glyph, second naming
authority, layout-time IconRegistry access or platform accessibility bridge
is introduced.

Existing action projection still owns the current caption, icon, mark,
enabled state and activation token. A content-only projection change retains
existing invalidation and activation-retirement rules. All modes preserve
published appearance metrics and content color, theme/density, ordinary and
SDF material ownership, keyboard activation, disabled behavior and capture.
An Off mark reserves the same slot as before. No policy changes the meaning
or eligibility of an action.

### 6.1 Measurement and bounded painting

Let C be the current standalone Button content-height result: the actual
styled run height for explicit typography, or the existing control-line
height from the theme and actual default-font metrics otherwise. Let Ph/Pv
be the sums of the existing published horizontal/vertical padding, and S
the existing IconSize::S logical extent. Icon's natural height is
max(C, S) + Pv. Its natural unmarked width is max(C + Pv, S + Ph).
An existing mark slot adds its current glyph extent and gap to that width.
This is a preferred-size formula, not a square guarantee.

Apply ordinary parent constraints once to that complete natural box. The
resulting size is the sole published layout and activation geometry under
HAL-112 INV-P1. No font fitting, icon lookup, fallback or paint operation
changes it. The icon-height floor belongs only to Icon; Text/TextAndIcon
keep the current explicit-typography and theme-height branches.

Paint within the actual available content allocation and the real control
clip, preserving existing content alignment, text offset and baseline helper.
Registered icon content uses existing icon painting. Descriptive fallback
uses actual shaped text and actual fitted font metrics under HAL-092 section
8A. Explicit TextStyle fitting uses a temporary style whose font size and
absolute cluster gap scale proportionally; family, weight and italic
selection are preserved. Changing a default_size argument alone does not
fit an explicit style. Preserve the configured style and full descriptive
name. If available area is zero, omit visible content; do not shape with a
zero or invalid font size. Fitting never overdraws a neighbour or repairs
layout in paint.

### 6.2 Proof boundary

Extend the nearest existing Button appearance/interaction proof to
distinguish Text, Icon and default mode; typed construction refusal; known
and missing icon fallback; explicit typography including nonzero cluster
gap; mark reservation; and constrained final geometry. Existing child/default
measurement, label projection and ordinary action lifetime remain valid.
Use current Light/Dark themes and existing material owners. Native command
surfaces below prove the actual composed consumer; headless geometry alone
does not claim native presentation.

## 7. Checked Toolbar and ToolbarGroup recipes

Add bounded sealed recipes in the existing core::composition module:

- toolbar<C: Children>(Toolbar, C) returns ToolbarRecipe<C>.
- toolbar_group<C: Children>(ToolbarGroup, C) returns ToolbarGroupRecipe<C>.
- Their ordinary Mount::Output is C::Output, unchanged.
- capture() returns CapturedToolbarRecipe<C> or CapturedToolbarGroupRecipe<C>.
  Captured outputs are (WidgetHandle<Toolbar>, C::Output) and
  (WidgetHandle<ToolbarGroup>, C::Output), respectively.
- Both ordinary and captured forms provide with_flex(FlexParams) and
  with_z_order(i16). Existing defaults, last-setting precedence and
  capture-order independence apply.

Configuration and children are consumed once. Requested root capture occurs
only after the complete candidate succeeds. An uncaptured recipe allocates
no otherwise unused root handle. No public raw strip, scroll or parent
capability is returned by these recipes.

The Toolbar recipe installs exactly HAL-405's existing Toolbar, ScrollArea
and private ToolbarStrip. It reuses the same Toolbar-owned assembly and
required-role wiring as the existing direct Toolbar::mount entry. The outer
root goes through the existing sealed installer, including reserved roots
when nested in Panel, SplitPane or another admitted role. Calling raw
Toolbar::mount from the recipe and bypassing that root slot is invalid.

Children are actual direct children of ToolbarStrip or ToolbarGroup.
No convenience Flex is inserted between the strip and its declared groups.
The tuple and build closure forms retain their ordinary output shapes,
borrows, order and failure behavior. HAL-408 section 12's temporary
MountScope applicability is extended only to these two admitted actual
child owners, alongside Flex; there is no public constructor, tree access,
generic arbitrary-container factory or additional App capability.

All infrastructure, child installation and requested capture complete
before the recipe returns success. On a returned failure, ordinary removal
retires only the newly installed enclosing candidate and its descendants.
The original error propagates; established siblings remain. No rollback of
arbitrary external side effects or panic interception is claimed.

A complete Toolbar recipe is an ordinary candidate for HAL-408 section 24
replace_single_child. Keep the existing owner, direct Flex slot, concrete
previous mount, requalification and prepare-before-retire contract. Do not
retire the previous band by publishing an empty replacement before building
its Toolbar. This extension supplies no second replacement transaction,
structural phase, viewport, command registry or rendering owner. Legacy
Toolbar::mount and its public MountedToolbar output remain compatible.

## 8. Integrated retained records-workspace consumer

The first consumer extends examples/records_workspace.rs from the accepted
HAL-420 unit. It retains all records, drafts, committed values, independent
per-record views, explicit document Close subjects, dirty Close refusal,
application-owned active-close fallback, Add/Reopen, theme choice and the
separate palette category and tool mode. It remains an ordinary retained
native primary base Screen. No persistence or record backend is introduced.

### 8.1 Qualified record operations

Add one application-owned ApplyDraft operation with a unit request and the
existing builtin IconId::CHECK. Its exposed name is "Apply draft".
Its operation is committed := draft for the one qualified active record;
the draft text and selected view are retained. It has no effect on another
record or category-owned value.

All new Apply exposures use ActionTarget::current_subject with the exact
RecordsWorkspace provider. Evaluation resolves the current live active
RecordId into an explicit ActionSubject. It is enabled only while that
record is dirty. A clean record produces disabled facts. No active record
produces BlockedContext; an explicitly supplied absent record produces
ObsoleteLifetime, a malformed subject produces InvalidRequest, and an
explicitly supplied nonactive Apply subject produces BlockedContext.
Execution revalidates the frozen concrete subject and those conditions.
It never falls back to another record.

Extend the existing Close evaluator to resolve an absent supplied subject
from the current active record for the new current-subject exposures.
Existing explicit document Close subjects still address their exact live
record, including a nonactive record. A missing current record produces
BlockedContext; existing lifetime validation remains. Dirty Close remains
an enabled request whose actual owner refuses unsaved data, as in HAL-420.
Do not globally disable or silently discard its established refusal behavior.

An already open menu keeps the existing frozen occurrence subject. Apply
refuses that subject if it is no longer active; Close still addresses that
exact live record under its preserved explicit/nonactive contract. This is
not a fallback from a missing current target. Do not rebind an open menu's
subject or impose Apply's current-only rule on explicit Close.

Before either operation changes record state, drain the displayed record's
TextField/FormBinder and pending view against that displayed record.
Retain HAL-420's ordinary form-before-view-before-document ordering.
Pending document selection does not retarget an already qualified operation.
Current-subject evaluation and delivery retain the existing action owner's
settlement, publication and token validation; no alternate direct path is
introduced. Invalidate action publication when actual record membership,
current record or dirty facts change, not only for Add/Reopen commands.
Managed Buttons and menu rows have no competing callback or FormBinder action.

### 8.2 Surfaces and actual control inventory

Install the ordinary main MenuModel once, using its existing native or
in-window host. A "Record" menu exposes Apply draft and Close current.
An ordinary "Application" DropdownMenu re-exposes the same two qualified
operations and installs no second main-menu host.

A persistent horizontal Toolbar outside the selected category contains
the pinned Apply draft Button in Icon presentation. Its authored name
remains meaningful. Record and category changes preserve the exact pinned
mount, order and original enrollment; changes in target and availability
come only from the action owner.

Replace only the command-category SegmentedControl with an ordinary
horizontal TabBar for stable categories Edit and Inspect. Their identities
remain independent of labels, document/view selection, palette category
and tool mode. One actual Toolbar forms the selected working band:
Horizontal for Edit and Vertical for Inspect, using the existing Scroll
policy. Both categories contain two declared ordinary ToolbarGroups and
the same following roles, arranged along the category's actual axis:

| Group | Real roles and owners |
| --- | --- |
| Record | Mixed TextAndIcon Apply draft, Text Close current, and a separately named ordinary Group details Button |
| Options | Existing ComboBox named Inspection detail, and a SplitAction consisting of Text Apply draft plus an ordinary Related actions DropdownMenu containing Close current |

The split's two controls have disjoint ordinary allocations, names,
keyboard routes and enabled states. A clean current record disables its
Apply default while the related Close menu remains admitted. Opening either
menu performs no record operation. Ordinary menu selection is the only
delivery path for a menu row.

Inspection detail is an application-owned Summary/Full value, initially
Summary, retained across record and category changes. It changes a separate
inspection readout: Summary displays the active record's caption; Full
also displays its selected view and dirty/clean state. With no active
record the readout says "No active record". It neither selects a record/view
nor stores a command. Its ComboBox retains its original value, input, focus
and popup owner in both actual Toolbar axes and constrained allocations.

Use current theme/density, Toolbar configuration and ordinary control
appearance. This unit prescribes neither a new window-wide band layout nor
a change to legacy resting appearance. Optional joined SplitAction chrome
does not authorize a new input owner.

### 8.3 Category replacement and GroupDetails

Each category has its own retained Group note string, initially empty.
A GroupDetails opening intent captures that category identity and the exact
ordinary Button anchor. Consume it once from the Screen's ordinary update;
open only if the category and eligible anchor still match. An old intent
must not open against a replacement anchor or another category.

Use the existing HAL-415 section 7 open_popover path. The body contains a
meaningfully labeled ordinary TextField, initialized from the captured
category's Group note. Store its FormBinder, slot and captured category
alongside its exact PopoverHandle. Text producer values belong to that
captured category even if another category later becomes current. Drain
them before discarding the body state, retiring its anchor or replacing
the band, including after normal surface dismissal. Dismissal retains the
note. Opening the already live occurrence is a no-op. No record Apply/Close,
category selection or hidden default action follows from opening/dismissal.

The body uses no managed semantic action. No Screen context extension,
second focus trap, custom popup registry or new generic close route is
needed for this consumer. Existing pointer/keyboard opening, focus entry,
Tab traversal, outside dismissal and exact eligible focus restoration apply.
Opening and closing the body preserve the visible group's concrete mounts.

A category transition drains record and category-owned values first,
prepares the complete new Toolbar recipe, and replaces only the old band
through checked replace_single_child. Retained document/view/editor,
pinned strip, Application menu and palette/tool peers keep their mounts.
The successful new controls are enrolled once through existing checked
action bindings before publication; retained controls are not rebound.
Only after successful complete replacement is the new category projection
published. Returned recipe or topology refusal preserves the old band
and category. Pending GroupDetails intent for the retired band is consumed
without retargeting. Existing popup/capture retirement owns removed targets.
Do not rebuild the whole Screen or re-create a band on ordinary dirty facts,
record changes, theme changes, readout updates or idle frames.

## 9. Complete qualification boundary

The reusable API and this connected consumer are one coherent unit.
Qualify both Toolbar axes and existing Scroll/Wrap/retained-editor behavior
at their existing owner, plus recipe output, placement, reserved-root wiring,
complete preparation and candidate-only failure cleanup. Observe actual
old/pinned mounts during failed and successful category replacement.

Use the existing Button appearance and behavior owners for section 6,
including the unchanged child/default path, real explicit typography and
absolute cluster gap, an exhausted content allocation, Off mark reservation,
managed content projection and activation retirement. Do not add a renderer,
typography API or production test bypass to obtain the proof.

The mounted consumer must discriminate qualified current-subject actions
across the main menu, pinned Button and category group; stale prior-record Apply
delivery, no active record, clean/dirty gates and independent split targets;
stable pinned enrollment; actual category retirement; and Group note values
queued before a category transition or dismissal. Preserve the existing
actual TextField/two-tab batch witness and direct Close ownership witness.

Native Light/Dark observations must use the final source and built ordinary
records_workspace, actual main-menu presentation and ordinary input.
Keep an unsaved value in Record 1, operate on Record 2 through the three
Apply surfaces, and return to Record 1 without losing its draft or view.
Observe both category axes, a constrained embedded ComboBox popup,
GroupDetails pointer/keyboard opening and dismissal, category-owned note
restoration, independent SplitAction targets with disabled default, and
preserved document/view/palette/tool identities. Bind actual PID/window,
source, executable, menu/window targets, input and raw frames. An App source
test does not substitute for the main-menu native observation.

Preserve prior valid proofs with explicit unchanged-source boundaries.
No full HAL-420 replay or unrelated PE/ListView qualification is required.
Record actual platform limits. Native observation and technical acceptance
do not assert JC's subjective pixel acceptance. HAL-421 through HAL-423
remain Draft until their own explicit adoption.

## 10. Compact working command deck and immediate category presentation (2026-12-13)

**Status: Binding, scoped Records Workspace correction following maintainer visual review.** Preserve sections 1-9 except the example-specific placement/axis arrangement clarified here. The example uses a compact upper working area. An explicitly bounded Application trigger and ordinary application commands share the persistent header. Pinned commands remain a separate retained toolbar composition. Immediately below the header, place the command-category tabs and their working band, then the document strip and the working view/editor region. Use a single retained command-band slot and a single actual active Toolbar.

Edit uses the ordinary horizontal Toolbar; Inspect uses the ordinary vertical Toolbar. For this consumer, the outer Toolbar axis orders the two real groups; a group's own axis and nested ordinary layout may be chosen independently to form compact group rows. Thus section 8.2 does not require every individual control to follow the outer strip axis. Both axes retain their existing scroll owners and all admitted operations. Do not mount a hidden parallel band or turn vertical Inspect into another horizontal toolbar.

The two command categories share one stable cross-screen allocation large enough for two ordinary themed control rows, their group captions and required scrollbar clearance. The application does not change the outer band's height, move document/view/editor or persistent controls, or animate their rectangles on category selection. A successful checked replacement publishes the new active category and complete current geometry in the next ordinary frame. The TreeView principle applies: settle the semantic change once at its actual owner, then layout the resulting current content; do not stage the semantic transition over multiple frames. The existing ComboBox 25ms reveal is the reference for fast, bounded disclosure timing; preserve its ordinary opening/closing effect. No decorative 300ms slide, scale, height interpolation, stale outgoing interactive controls or separate input geometry is admitted for this category switch. The default here is immediate replacement, rather than inventing a second local animation.

The complete workspace uses existing Halcyon surfaces, mechanical tab material, typography, Regular density and ordinary control state presentation. Groups should read as coherent, aligned units at rest; the Inspector is not a centered tower of isolated controls. All existing commands, named icon exposure, dirty marks, actual split action, record/view/palette/tool identities, category note persistence, focus and popup retirement remain. Visual arrangement does not change semantic ownership. Verify ordinary and constrained layouts in both categories and both stock themes; immediately after actual pointer/keyboard category replacement, prove canonical hit and paint geometry, retained unrelated mount identities, no lingering workspace motion, real embedded popup input and ordinary scroll reachability. Native main-menu and actual native interactive qualification remain required under section 9.

## 11. Compact GroupDetails and record reorder (2026-12-13)

GroupDetails uses a compact theme-framed ordinary body; its anchored placement and category note ownership remain under sections 8.3 and HAL415. The record strip explicitly authors the HAL420 section 7 reorder sink; the record owner accepts the order-only projection without remounting content.

## 12. Records Workspace visual coherence — 2026-12-20

**Status:** Adopted / Binding scoped visual refinement of the existing consumer.

**INV-419-SURFACE-CONTINUITY.** In Records Workspace, the header/command and status bands are attached window surfaces. Their background and attached edge continue to their owning client allocation; content insets belong inside the band. Do not create a visible outer background strip by placing the entire attached surface inside the workspace's content padding. Use the existing ordinary composition and surface owners; no global window-band system follows. Ordinary compact scrolling/wrapping remains usable.

**INV-419-SINGLE-PANE-BOUNDARY.** The docked Inspector is a working pane, with a continuous themed surface and internal content padding. Its boundary with the editor is presented once by the existing SplitPane seam; do not place a second rounded card frame immediately alongside it. Keep the existing splitter hit area, drag/capture, placement/collapse, saved ratios and Left/Right/Bottom behavior. A pane heading stays readable within that pane. This does not change the default appearance of unrelated Panels.

**INV-419-GROUP-EDGE.** A visible command-group separator lies in the existing inter-group gap with visible clearance on both sides. It must not overlap a neighboring control or caption. Placement uses actual settled group allocations, axis and Theme spacing. Preserve existing layout, overflow, action and group membership owners; decorative stroke placement must not repair or cover input geometry.

**REQ-419-VISUAL-COHERENCE.** Inspect the connected ordinary Records Workspace in both stock themes, wide and constrained, with current ordinary Application/Presets/Related triggers, disabled and enabled Apply, the actual pinned icon, command categories and inspector placements. Verify continuous attached bands, uncluttered pane boundary, separator clearance and retained input reachability. Preserve all working record/view/draft/action/customization/preset behavior. Use the existing mounted/renderer route for actual output; no physical desktop claim follows from offscreen frames.

## 13. Authored standalone icons (2026-12-31)

**Status.** Binding additive extension to §6. A standalone Button with a descriptive text may supply a registered IconId and stock IconSize at construction. The same ordinary Button supports a local callback and an authored symbol. Use a typed fallible builder. Refuse an explicit child or blank authored name using the current typed construction errors. Keep the existing public presentation policy and its default. No extra name or action owner. Existing constructors and all buttons without the option keep their behavior.

**INV-419-ICON-CONTENT.** A current action projection always wins as a whole, including an absent icon and the existing mark and size. With no projection, use authored content, subject to the same eligibility, presentation and name requirements. Authored content never supplies an activation, action availability or mark. Apply the same effective content and extents for invalidation, layout and paint, including replacement by a projected action with the same icon ID at a different extent and subsequent withdrawal. Preserve the old mark slot. Never add a second icon slot. Text suppresses the icon. Icon uses §6.1 with the effective icon extent and full descriptive fallback. TextAndIcon uses the ordinary inline placement with that same effective extent and gap. Keep the current bounded clip, published metrics, live theme, resolved ink, surface and activation retirement. A regular square allocation can show a full 16 logical px symbol at 26 logical px. No widget-held geometry, scene cache, second input owner or icon registry lookup in Layout.

Prove local activation with and without a registered icon, the three presentations, fallbacks and refusals, projected precedence and withdrawal including an absent projected icon, equality, appearance and cue parity with the same read-only illustration, and unchanged action eligibility. Preserve current §6 coverage.
