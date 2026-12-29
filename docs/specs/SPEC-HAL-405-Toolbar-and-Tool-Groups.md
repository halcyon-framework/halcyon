# SPEC-HAL-405: Toolbar and Tool Groups

**Status:** Adopted / Binding design; implementation open.
**Date:** 2026-12-01.
**Layer:** Retained widget composition, command presentation and local layout.
**Depends on:** HAL-002, HAL-008/010/011, HAL-012, HAL-020/A/B/C/D, HAL-026,
HAL-037/148, HAL-086/088, HAL-112, HAL-151, HAL-154, HAL-158/159,
HAL-176/328, HAL-207, HAL-213/218/221/222/223, HAL-226A, HAL-235/236/247,
HAL-333, HAL-354, and HAL-404.
**Constrains:** The ordinary Toolbar component, its ToolGroup composition,
its public construction surface, and the directly affected existing layout,
scroll, appearance and action-exposure paths.

## 1. Purpose

A Toolbar is a first-class reusable retained composition of recurring
operations, tool modes, parameter editors and information. Its purpose is
to make those capabilities immediately accessible in the working context,
with a coherent visual structure and a reliable constrained-space policy.

It is not a menu bar, document manager, docking system, selection manager,
or independently executable command system. A generic Toolbar must not
require an application to implement a toolbar-specific business model,
handler registry, keyboard map or state synchronization mechanism.

This document adopts the concrete component previously described in the
composition vocabulary of HAL-404. HAL-404's scope, placement, persistence,
presentation, mechanical affordance and owner boundaries remain controlling.
The completed HAL-020 semantic action contracts govern managed command
exposures. Their runtime implementation must exist before a managed Toolbar
exposure can be claimed complete.

The requested component includes horizontal and vertical strips, purposeful
groups, ordinary embedded widgets, fixed and flexible spaces, truthful
momentary/latched states, explicit constrained-space behavior, and genuine
integration with existing action and value owners. The implementation is
not complete merely because a sample row of Buttons can be drawn.

## 2. Vocabulary and model

| Term | Contract |
|---|---|
| Toolbar | The allocated local command surface and its ordinary retained content. |
| Tool | A composition role for an existing interactive capability. It does not denote a new generic executable object. |
| Command exposure | An actual admitted presentation of a semantic action under HAL-020. |
| Mode exposure | A presentation of an actual owner-defined persistent working mode. |
| Parameter control | An ordinary editor or selector for an existing value or transaction. |
| Readout | An ordinary nonmutating presentation of owner-published facts. |
| ToolGroup | An explicitly composed, ordered association of related real widgets. |
| Strip | The internal layout of the Toolbar's content, owned by the Toolbar composition. |
| Viewport | The actual allocated visible content region owned by the ordinary ScrollArea. |

A tool may be a one-shot command, a mode selector, an editor, or another
lawful control. The role does not change the underlying widget's operation.
Save and Pan can be adjacent; Save does not become latched, and selecting
Pan does not replay a gesture. A Zoom editor retains its actual edit,
validation and settlement contract.

Groups are structural and visual associations. Group membership implies
neither mutual exclusion nor a separate command or keyboard scope.
Exclusive mode selection remains the responsibility of the existing
selection/tool owner. A label, icon, separator, spacer or readout does not
become an action merely because it appears in a Toolbar.

The HAL-404 composition dimensions remain independent. The same Toolbar
component may be placed in application chrome, a document, a pane, an
owner-qualified contextual region, or the content of an existing transient
surface. These placements do not require distinct Toolbar subclasses or
global toolbar registration.

## 3. Ownership and invariants

| Concern | Sole legitimate owner |
|---|---|
| Action definition, request, provider admission and shared availability | Existing Action System, HAL-020A/B |
| Effective input binding and shortcut hint | Existing BindingRegistry, HAL-020C |
| Operation effects and continuations | Actual operation owner, HAL-020D |
| Domain values, current document, selected object set and mode | Actual application/component owner |
| Parameter editing and transaction | Existing editor/value owner and HAL-207 |
| Concrete widget instances and mount lifetime | WidgetTree |
| Band allocation and local content arrangement | Toolbar and its actual layout children |
| Scroll range, visual offset, viewport, scrollbar and scroll gestures | Existing ScrollArea |
| Activation, focus, capture, modality and ordinary interaction policy | Existing control, router and framework authority |
| Surface/material/text metrics | Existing Theme, text and scene owners |

**INV-405-ACTION:** An enrolled command reaches the same qualified operation
as its other presentations. The Toolbar shall not evaluate a second
business-availability predicate, cache an authoritative selected value,
maintain another binding table, or call an extracted handler.

**INV-405-TREE:** There is one ordinary retained WidgetTree. The Toolbar
does not own arbitrary widgets outside it. A stable presentation instance
uses its actual mount identity and lifetime, not a row index, caption,
pointer address, ActionId alone, or a second global toolbar identity.

**INV-405-GEOMETRY:** Layout alone determines actual allocations. Paint,
clipping, scrolling, hit testing, focus reveal, sidecars and overlays consume
their existing qualified geometry. No paint-time geometry repair.

**INV-405-REACH:** Under supported constraints, every present required
control remains reachable in its actual semantic form. Lack of immediate
space cannot silently delete a command or discard an editor's value,
draft, selection or interaction state.

**INV-405-IDLE:** A settled static Toolbar introduces no periodic update,
animation, polling, frame demand or whole-tree discovery work.

## 4. Public composition surface and actual topology

Provide a public Toolbar and ToolbarGroup component family in the ordinary
widget inventory and public exports. Supply a normal, reusable mounting
entry that builds the component's real structural nodes during a lawful
construction/update phase, and gives the caller the actual content parent
for ordinary WidgetTree child construction. A caller must be able to
compose it without repeating private scroll, clipping, focus or layout
wiring and without requiring an Action System for unbound controls.

The canonical topology is:

    Toolbar
      ScrollArea
        ToolbarStrip (internal layout component)
          ordinary direct child or ToolbarGroup
            existing real widgets
          ordinary direct child or ToolbarGroup
          ...

The outer Toolbar owns the stable band appearance and the allocation of
its one actual ScrollArea. The ScrollArea owns its normal viewport and
one actual content node. ToolbarStrip owns only ordered content layout
and declared local group-boundary geometry. ToolbarGroup is a normal
retained group container. It uses the existing layout/child ownership
mechanisms; it does not own command definitions or semantic state.

The mounting entry constructs and wires this fixed infrastructure once
through the existing tree/construction route. Required child references
are sealed according to HAL-154. Do not manufacture a temporary sentinel,
replace the sealed scroll-content identity on resize, or create a hidden
tree in Layout/Paint. The live ordered children of the strip or group are
ordinary tree structure; an application may add, remove or replace them
through the existing lawful tree mutation path. Unchanged children
retain their actual concrete mount identity.

The public configuration must provide:

- Axis::Horizontal and Axis::Vertical, with horizontal the ordinary default;
- ToolbarOverflow::Scroll and ToolbarOverflow::Wrap, as explicit real
  composition policies, with Scroll the ordinary default;
- ordinary Theme-resolved padding, within-group spacing and between-group
  spacing, with explicit instance overrides;
- ordinary band appearance and a transparent appearance for an existing
  host surface; an optional declared attached edge or no boundary;
- ToolGroup construction with ordinary real child widgets, explicit
  orientation, and an optional leading group boundary (gap or divider);
- actual ordinary direct-child composition, including the existing
  FixedSpacer and FlexSpacer and normal FlexParams allocation;
- a normal public means of addressing the actual mounted content and
  using the existing scroll owner, without references to borrowed peers.

Use existing Axis, layout constraints, geometry, spacing, appearance and
tree types wherever they carry the required meaning. No new general
declarative UI DSL, cross-widget construction protocol or independently
owned widget list is authorized. A convenient action-exposure construction
path may compose an existing Button and its ordinary content, enroll its
request through HAL-020A, and return the normal concrete mount; it must
not construct a separate action executor or force the application to
supply duplicated labels, availability and handler registrations.

All ordinary existing control types that can lawfully be laid out in
the offered region remain usable: Button, DropdownMenu, SegmentedControl,
ComboBox, SpinBox, Slider, TextField, CheckBox, Radio/Switch, color/value
controls, labels, icons, readouts, separators and application-authored
widgets. No closed Tool enum limits that set. An ordinary stateful control
is mounted once as itself, not as a flattened toolbar record.

## 5. Layout and sizing

### 5.1 Axes and declared units

The main axis is the declared toolbar direction. The cross axis is its
perpendicular. A ToolGroup occupies one ordered layout unit in its parent
strip; an ordinary direct child is a singleton unit. A group can compose
ordinary child arrangements, including an explicit nested Flex. Its
group orientation is declared during normal construction, not inferred
from ancestor names or current screen size.

Use the actual live child order. No sorting by ActionId, width, usage,
label, icon, enabled state or registration order. A fixed spacer reserves
its authored size. A flexible spacer consumes only positive surplus
under the existing FlexParams rules. Neither is an action or hit target.

The normal group treatment does not introduce a mandatory surrounding
frame or an additional GroupBox. An optional divider separates actual
adjacent groups. Allocate its real thickness and local spacing through
Layout and paint the existing Divider appearance in that allocation.
A divider has no independent input authority. Do not place a separator
before the first real group on a line, after the last, next to an empty
group solely to mark its absence, or between two lines because the
original groups were adjacent in declaration order. An explicitly
authored standalone Divider remains an ordinary widget.

### 5.2 Natural measurement

Measure actual children through LayoutContext and their existing
LayoutResult, using the established natural-measurement and final
allocation paths. A normal intrinsic child receives an unbounded
main-axis measurement and the applicable cross-axis offer. A genuinely
viewport-dependent child follows the existing bounded-measurement
exception; its composition supplies a finite applicable extent using
ordinary constraints/slots. Do not turn infinity into an allocated size,
treat structural corruption as a valid zero, or invent a natural size for
a fill-only widget.

A group's natural main extent is the real ordered child allocation
including admitted spacing and any explicitly reserved slots; its natural
cross extent is the extent required by that child composition. Respect
the existing child content_size when it legitimately exceeds size.
The strip uses that measured result rather than measuring labels by
character count or reconstructing a second Button/editor sizing formula.

The ordinary natural controls do not shrink merely because the toolbar
has less room. A consumer may explicitly constrain a control through
its lawful existing sizing contract. That does not authorize painting
or hitting outside the actual slot or pretending a clipped required
value is available. The retained content extent must include legitimate
overflow reported by the child. Explicit flexible spacers distribute
surplus, not negative space. Cross-axis alignment is centered by
default, using the real measured child height/width. Explicit nested
layout may choose another ordinary alignment. Shared baselines and
editor labels remain with their current component owners.

### 5.3 Scroll policy

The Scroll policy presents one ordered line along the declared main axis.
Let N be the finite required natural main extent of all admitted units,
including their actual internal spacing, group boundaries and authored
slots. Let V be the actual final main-axis extent of the ScrollArea
viewport. The outer Toolbar owns its padding exactly once, outside that
viewport; neither N nor the strip's layout counts the outer padding.
The content receives at least its natural extent. For a finite V greater
than N, distribute only V - N through the existing explicit flexible-space/
grow mechanism. With no declared grow, retain ordinary leading alignment.
For N greater than V, preserve natural child allocations and report their
complete content extent.

The ordinary ScrollArea computes the actual scroll range from the
settled content extent and its actual viewport, including the existing
axis/cross-axis contract. Do not independently translate the strip,
implement a second scrolling system, or allocate a scrollbar track that
changes child measurement. Preserve the existing overlay scrollbar,
scrollbar reveal, pointer/wheel/touch, focus-reveal and nested-scroll
ownership. If a valid child or explicitly constrained band requires
cross-axis overflow, the same existing scroll owner admits the required
axis; an oversized child is not made permanently unreachable.

### 5.4 Wrap policy

For a finite main offer, pack natural layout units in declaration order
into the current line. Include the actual applicable spacing and group
boundary in the fit test. If the next nonempty unit would exceed the
available main extent and the line is nonempty, start the next line.
A single oversized unit occupies its own line at its lawful natural
extent and remains reachable through the scroll viewport. Never split
an admitted group solely to fit an arbitrary number of items.

Within each line, distribute only positive surplus using the existing
explicit flexible-space/grow allocation. A zero-basis flexible spacer
does not by itself create a line; it receives no allocation at an unused
wrap boundary. Cross extent is the maximum of the real allocated units
in that line. Consecutive lines use the declared group spacing. Do not
reserve an empty line or orphan a group separator. Under an unbounded
main measurement offer, measure one finite natural line.

Use the actual final main-axis offer for packing. Report full natural
cross extent of all lines and any actual main overflow. The ScrollArea
provides access when the parent constrains either extent. Wrap changes
geometry, not widget identities or semantic bindings. It must not
reconstruct child controls or reset their state merely because a
group moves to another line.

### 5.5 Fit-sized viewport through the existing scroll owner

Current ScrollArea is a fill-style viewport: its ordinary layout derives
the container extent from the finite incoming maximum (or finite
minimum during unbounded measurement), then measures content with
that allocated width and its admitted height constraint. It does not
currently supply a natural cross-sized toolbar viewport. The Toolbar
requires this concrete sizing capability; do not make a parallel
ScrollArea or force every caller to manually calculate a toolbar height.

Add the narrowly scoped, explicitly constructed toolbar viewport
sizing policy to the existing ScrollArea layout owner. Keep its default
fill-style behavior and all existing consumers unchanged. The outer
Toolbar first removes its actual padding from the incoming constraints,
using the existing box-model path. The ScrollArea's finite main-axis
maximum determines its main allocation; with an unbounded maximum, use
the actual finite natural content main extent and the admitted minimum.
Determine the cross allocation from the actual natural line/line-stack
extent under that main offer, constrained by the inner cross minimum/
maximum. Add the outer padding exactly once to the settled ScrollArea
allocation and return the lawful finite Toolbar size.

The scroll owner measures the actual strip through the normal child
layout path, then settles the actual viewport. When the measured offer
differs from final allocation, perform the necessary existing
final-constraint child layout before publishing geometry; do not publish
a measurement-only rect as the final one. Compute the wrap decisions and
natural extent from the original admitted main-axis offer, not from a
previous scroll position, scrollbar visibility, hover or a previous
measurement. The content's final size/content_size and viewport form
one coherent settlement. Commit offsets and range only at the existing
final-geometry settlement boundary, preserving the original behavior
of all other scroll modes. No additional frame phase, iterative
size-feedback loop, repeated full-subtree layout while idle, or
unbounded child measurement for an owner requiring a finite extent.

Use finite, nonnegative geometry with checked accumulation. A real
zero or physically degenerate offer produces a bounded result and no
fabricated hit target. A usable supported offer must permit access to
the entire required content through the existing scroll owner. At
positive constrained sizes, do not report all controls as fitted if
some remain outside the viewport. The owner-visible content extent
and actual scrollbar/reveal affordance must communicate that access.
When space increases, ordinary range settlement clamps obsolete
offsets; if all content fits, it returns to zero.

This is a local sizing extension of HAL-086/011, governed by HAL-158
and the existing ScrollArea/Flex feedback invariants. It is not a
general-purpose alternate layout solver.

### 5.5.1 Toolbar-only scrollbar interaction clearance

**Adopted / Binding refinement (2026-12-02).** The usable toolbar
content viewport must exclude the complete interaction coverage of
each required scrollbar. The existing ScrollbarH/V owner derives
that coverage from its track thickness and inward hit expansion.
A stock horizontal bar with thickness 12 and expansion 6 intercepts
the center of a 30-logical-unit control line. Merely revealing a
control within that allocation does not satisfy INV-405-REACH.

For the explicitly constructed Toolbar fit-viewport mode only,
reserve a bottom clearance for required horizontal scrolling and a
right clearance for required vertical scrolling. Each clearance is
the corresponding actual layout-synchronized ScrollbarConfig
thickness plus hit_expansion. Use the existing resolved metrics;
do not introduce a constant, Theme role, or independent hit policy.

Determine required axes from actual overflow, independently of
transient hover, fade, drag and scroll position. Begin with the
no-clearance fit measurement of section 5.5. Preserve the finite
parent-assigned main-axis allocation. Where the incoming constraints
permit, increase the natural fit-sized cross allocation by the
required clearance; an intrinsically measured unbounded main
allocation likewise includes its required trailing clearance.
Constrain the resulting container to the actual parent's offer.
The usable viewport is that container minus the admitted right
and bottom clearances, with nonnegative extents.

Measure and finally arrange the actual strip within that usable
offer. Preserve natural child allocations and authored bounded
slots; do not shrink controls to make room for a scrollbar.
Wrap uses the usable main offer, including any opposing scrollbar
clearance, and may move whole groups. Positive surplus distribution
uses that same offer. An opposing axis made necessary by this
adjustment is admitted from real overflow within the same bounded
layout settlement. Resolve the two possible scrollbar axes locally;
no recurrent layout/visibility feedback, artificially enlarged
content extent or extra frame phase. An axis without actual overflow
requires no scrollbar. When all content fits without either bar,
retain the original compact no-clearance fit.

The existing ScrollArea remains the sole owner of the actual
container, usable viewport, full content extent, offsets and
scroll range. Use the usable viewport consistently for content
clipping, descendant hit containment, reveal and scroll bounds.
The ordinary scrollbar geometry, paint, hover, drag and expanded
hit region still derive from the full container, not the usable
viewport. Its interaction strip must not cover an exposed control.
Keep clearance stable while its axis requires scrolling, even if
the bar temporarily fades. Restore the compact fit and clamp
obsolete offsets when overflow ceases. Commit range and offsets
only at the existing final-geometry settlement boundary.

If a parent constrains the allocation below the required clearance,
keep all geometry bounded and nonnegative; an axis with no usable
content extent admits no fabricated control hit. Do not exceed the
parent allocation, shrink natural controls, or claim full access
through a physically degenerate viewport.

This narrowly qualifies sections 5.3–5.5 and the ordinary HAL-086
and HAL-110 overlay/viewport rules only for Toolbar fit sizing.
All ordinary ScrollArea consumers retain their existing allocation,
overlay occlusion, visibility, clipping and input behavior. No
global scrollbar or Theme metric change is authorized.

Verify the actual focus-revealed last control is pointer-hittable
while its scrollbar is interactive, the scrollbar itself remains
operable, both orientations and the opposing-axis case preserve
real reach, and expansion back to a fitting allocation removes
the clearance. Reuse the existing mounted toolbar and ordinary
ScrollArea witnesses.

### 5.6 Overflow access, not lossy substitution

Scroll and Wrap are the built-in constrained-space policies of this
component. They preserve the actual controls and their state. There
is no automatic conversion of arbitrary widgets to menu items, no
silent command eviction, and no resize-time remounting of parameter
editors. The normal scrollbars and qualified reveal route provide
access to off-viewport content. A partially clipped control does not
acquire extra hit geometry.

An application can explicitly compose an ordinary DropdownMenu for
a declared collection of discrete commands, including a group-level
More menu if that is the desired product composition. That menu uses
the same enrolled action requests, current qualified subjects, marks,
availability and binding hints under HAL-020 and HAL-223/333. It may
not imply that it reveals an editor that it cannot faithfully expose.
The Toolbar does not inspect arbitrary child widgets, guess their
semantic meaning, or construct an independent automatic menu model
from captions. A future automatic menu-collapse policy would need its
own explicit, lossless presentation/retirement contract; it is not
silently claimed by the two complete policies adopted here.

The supported default is thus meaningful for a mixed toolbar as well
as an action-only strip. Lack of space is not semantic Hidden, Disabled
or removal. A provider-defined Hidden action remains governed by
HAL-020A and the actual application composition; it is not invented
by the layout solver.

## 6. Action integration and interaction

Managed action enrollment is the ordinary external mount-qualified
relation defined by HAL-020A. The Toolbar is not an ActionProvider by
virtue of containing presentations. A real action-bound Button uses
the existing Button activation owner and one admitted execution route.
No duplicate on_click effect, local ActionId-to-handler table, implicit
scope stack or execution from paint.

The actual provider and subject determine availability and Mark.
All enrolled exposures of the same qualified operation share its
current owner-derived facts under HAL-020. One-shot commands return
to ordinary rest; a durable mode remains truthfully marked until the
owner changes it. Selection, hover, temporary press, actual keyboard
focus, capture, disabled and read-only facts stay independent. A
selection/mode group may compose existing selectors, or use ordinary
managed action Buttons with their actual owner-derived marks and
admitted selected appearance. ToolbarGroup does not invent an
exclusive-selection contract. Press alone never establishes a mode.

An ordinary unbound control remains usable with its existing value
binding, ChangeWriter, selection sink or lawful callback. Preserve
editor state, validation and commit/cancel timing. Do not turn a
continuous slider drag, text change, checkbox value or tool gesture
into a stream of generic ActionIds. HAL-020 governs discrete semantic
commands, not a replacement for normal control behavior.

For document/pane/working-context commands, the application explicitly
qualifies the subject. Focus moving into the Toolbar is not a change
to the document or operation target. Contextual and explicit targeting,
armed identity, stale-target retirement and chooser continuation
follow HAL-020B/D. A live command disabled or retargeted while armed
cannot complete against the new subject. Fresh activation qualifies
the current subject. A normal scroll/reflow or theme change that
preserves the live interaction and its admitted geometry does not
itself authorize a business cancellation; where the existing input
or lifetime contract retires the interaction, obey that retirement.

The Toolbar band, groups, separators and spacers are not focusable
or capturable interactive targets. Their actual scroll child retains
its existing scroll routing. Use existing control focus/traversal,
navigation and capture policy. Do not introduce a roving-focus
composite, toolbar keyboard mode, interception of structural
Escape/Tab, raw key replay or implicit focus transfer. Respect
PointerDriven and NavigationAndCapture. An admitted focus reveal
uses the actual ScrollArea geometry/scroll owner. The unadmitted
portion of a child cannot be hit by painting it outside the clip.

Menus, tips, color/date pickers and other real control overlays retain
their ordinary overlay owner and anchor/lifetime qualification. A
reflow, scroll, resize or domain change must update or retire the
actual overlay anchor under its existing policy. A closed or retired
presentation does not retain an interactive stale sidecar. Toolbar
does not add an independent popup or tooltip stack.

## 7. Appearance

The default is compact, restrained desktop chrome, not a row of
unrelated raised cards. Resolve appearance through the existing Theme.
The outer band occupies the real allocated viewport, including blank
space, and is stationary while content scrolls. Its background must
not scroll away leaving an unpainted strip. It is a quiet common
surface; the actual children retain their ordinary accepted materials,
metrics, input affordances and user-supplied appearances.

For stock Light, use a subtle warm neutral band face with a cross-axis
gradient from #F4F3F1 at the leading cross edge to #E5E4E1 at the
trailing cross edge, with no external shadow. For stock Dark use the
existing chrome surface and subtle boundary roles. Do not alter the
global chrome, canvas, editor, data-view or accent palettes for this
component. Explicitly authored colors/appearance remain authoritative.
The transparent band emits no independent background. A product can
use an existing Panel or lawful transient host to provide another
material, radius or elevation without giving the Toolbar new
placement or lifetime authority.

Where an attachment boundary is declared, paint a single thin existing
Theme boundary at that real edge, snapped to one physical pixel within
the band allocation. Default attached horizontal strip boundary is
the bottom edge; default vertical strip boundary is its right edge.
A composition may choose another explicit edge or None; adjacent
owners must not both paint the same seam. Do not attach independent
decorative outlines to every group. Grouping uses spacing and an
optional existing visual divider; no invented drag grip or split
button seam. The ordinary group boundary is perpendicular to the
main axis and bounded to the group's line interior.

Use the current density's ordinary small/medium spacing and padding
tokens, actual component metrics, text shaping and icon geometry.
Stock defaults: outer main-axis padding uses the existing medium
padding token, outer cross-axis padding uses the existing small
padding token, within-group spacing uses the existing small spacing
token, between-group spacing uses the existing medium spacing token.
No global hardcoded Toolbar height. Vertical placement does not
rotate editor contents or force all labels to become icons.
An icon-only command must still have a truthful descriptive name and
ordinary managed Tooltip where applicable. Use the existing icon/text
content, Button appearance and tooltip paths; no separate icon-button
input handler or artificial tiny hit target. Effective shortcut
descriptions derive from the current BindingRegistry.

The ordinary action availability/mark projection, actual focus and
press states must remain discernible. Decorative separators and
material changes never create additional hit regions, split
activation, semantic selection or a fake overflow operation.
No additional animations are required for Toolbar. Any admitted
existing child effect remains owned and settled by that child.

## 8. Retained lifecycle and costs

Mount and initial child construction occur only in ordinary lawful
tree mutation phases. Content arrangement uses actual current
children; no repeated construction from a cached descriptor list.
Metric and constraint changes invalidate the affected layout owners.
Pure color/mark/hover changes that do not alter measured content
remain paint/composition updates under HAL-354. Actual label/icon or
mark-slot metric changes use existing text/layout invalidation.
The scroll owner alone updates viewport/offset/scrollbar projections.
Identical publication produces no extra dirty work.

On resize, orientation or wrap-policy changes, retain the existing
content mount identities whenever the structure remains the same.
A configuration change may legitimately require new constraints
and layout; it does not independently replace application state,
rebuild the containing screen, or create a second UI tree. If a
construction-time structural change requires actual replacement,
use normal mount retirement and the existing domain owner; never
reuse stale input or focus from a retired mount. The mandatory public
API can treat orientation/overflow policy as construction-time
configuration; live geometry must remain correct under ordinary
resizing and actual child updates.

On group removal, action exposure retirement, pane removal,
availability change or target replacement, the existing owner
settles input/capture/sidecars and action enrollment. The Toolbar does
not commit/discard a draft to simplify layout. It does not reset
scroll on every model update. The actual scroll owner clamps/reveals
according to its current admitted viewport and lifetime.

Work in ordinary layout is bounded by the actual composed groups
and children; wrap packing is deterministic linear order, not
exhaustive search or adaptive priority scoring. Reuse existing
retained measurement/invalidation and scratch storage where
appropriate. No per-frame tree walk for actions, hidden control
preparation, background task, timer, or speculative rendering.
No second general Flex or ScrollArea implementation. Extending an
existing local layout helper to support the actual grouping/sizing
law is preferable to copying its algorithms. The default Toolbar
requires no new renderer pipeline, runtime dependency or Cargo feature.

## 9. Actual consumer completion

The requested component is complete only after it is available as
a reusable normal public widget composition and genuinely used by
ordinary existing applications. Do not stop after defining types,
drawing a mock strip or writing a synthetic layout fixture.

The concrete reuse targets are:

1. Showcase Workbench's existing filter/summary strip above the
   pipeline ListView. Replace its hand-composed wrapping Flex and
   FlexSpacer region with the canonical Toolbar Wrap composition,
   preserving the existing SegmentedControl filter, real summary,
   current row/selection behavior, relative order and responsive
   access. This is an ordinary mixed-control consumer, not a new
   application command model.
2. Showcase's existing real Push Toast and Toggle Push Toast Enabled
   commands from the HAL-020 completion witness. Expose them in an
   ordinary horizontal Toolbar using the existing action-bound
   Buttons and the same operation owners used by the main menu,
   ActionPalette and shortcut. Change the owner availability once;
   every enrolled presentation reflects it.
3. Showcase's actual Plot tab: mount a vertical Toolbar beside the
   existing Plot within its ordinary plot/ladder composition. Expose
   its already registered Pointer, Measure, HorizontalLine and
   DrawRect modes using the existing Plot action identities and a
   qualified live Plot provider under HAL-020. The real Plot remains
   the sole active-tool and gesture owner: activation reaches its
   existing activate_tool path, and the durable mark reflects its
   actual active_tool_id. Existing admitted 1/M/H/R input must reach
   the same existing semantic operation, without duplicate execution.
   Demonstrate that changing mode changes the actual Plot interaction,
   and that selection persists independently of focus/hover. Do not
   add a new Plot tool, adopt unimplemented HAL-297 behavior, or change
   the existing chart, ladder, tool outputs or gesture semantics.
4. TODO's current toolbar in screens/home.rs: replace its wrapping
   Flex and nested command row with the canonical Toolbar Wrap and
   ToolGroup composition. Retain the actual search editor, status and
   date selectors, New task, Actions and Sort controls, their current
   authored order/width policy, real filters and target qualification.
   Preserve the existing planner and inspector transactions. Do not
   change the meaning of New/Duplicate/Delete/Complete/Reopen/Apply/
   Cancel, create another selection, discard the inspector draft, or
   move unrelated permanent controls solely to showcase the component.

The exact placements in each example must reuse the existing
working region and current lawful owner. Preserve all original
example capabilities, source-valid layout and interaction tests,
ordinary native and WASM entry paths. The actual project design
does not require a separate new demo application or an artificial
global app shell. Application-specific product layout outside
these concrete uses remains the consumer's choice.

## 10. Verification and acceptance

Apply HAL-404's actual composition and visual acceptance rules.
Use nearest existing owner tests and real mounted normal App
routes. The following are the required behavioral boundaries;
they are not permission to replay unrelated test suites.

| Boundary | Required observed result |
|---|---|
| Composition | Real horizontal and vertical mounts, ordered groups/direct children, fixed and flexible spaces, actual non-command editors. |
| Measurement | Correct natural/unbounded measurement, explicit bounded children, finite constrained allocation, same actual child geometry consumed by paint and hit routing. |
| Scroll | One line; natural allocations preserved as width/height shrink; complete reachable extent, both ends reached using ordinary scroll/reveal; correct clamping when space returns. |
| Wrap | Deterministic complete groups/units, exact boundary behavior, no blank lines/orphan dividers, oversized unit accessible, ordinary wide arrangement restored. |
| Mixed controls | Actual mounted TextField/selector/SpinBox or equivalent editor remains operative and retains its real state and transaction across resize/scroll/reflow. |
| Lifetime | Same mounted child identities through ordinary layout changes; actual retirement on removal/replacement; no stale tooltip, popup, hit, press or action binding. |
| Action | A real operation through Toolbar, menu, palette and shortcut uses one provider/subject and one availability authority; disabled and stale requests produce no effect; one valid activation produces one effect. |
| Mode and authority | Durable actual tool/mode selection survives hover/focus changes; focus and press remain distinct; ordinary Capture, Escape/Tab and PointerDriven behavior unchanged. |
| Targeting | Two live owner contexts remain distinct; focus entering chrome and a changed/retired target cannot retarget an armed action. |
| Appearance | Actual stock Light/Dark and explicit appearance, bounded local band/group chrome, real child materials and labels, clipped narrow geometry at 1x, fractional scale and 2x. |
| Retention | Unchanged settled toolbar and children retain their scene fragments and produce no new work; changes affect the correct owner, no forced full screen rebuild. |
| Existing behavior | Original ScrollArea default sizing and scrolling, Flex, group/separator and existing input/overlay behavior remain qualified. |

The focused tests belong at the actual new Toolbar/layout owner and
existing ScrollArea, action, availability, retained-scene and input
owner boundaries. Extend existing witnesses where they already
exercise the same owner. No shadow implementation or artificial
test-only Toolbar used as evidence for production behavior.

Build the ordinary locked native Showcase and TODO and check their
ordinary WASM equivalents. Verify the real rendered native Workbench,
command surface and TODO at ordinary and constrained extents,
including actual routed interaction and settled restoration. Verify
a real local browser/WASM Toolbar command/scroll path, not merely a
compile check presented as runtime evidence. A native proof does not
establish browser behavior; a missing physical/native/browser
qualification must be disclosed explicitly. Reuse still-valid
earlier HAL-020 and visual/scroll evidence where its exact source
and claim remain valid.

Document the actual public construction and action-enrollment usage
with real compiling examples in the existing guide. Include the two
fit policies, mixed controls and grouping, identity/owner boundaries,
and any real API/behavior limitations. The user should not need
private framework knowledge to mount a normal Toolbar.

One coherent implementation result includes the actual reusable
component, its concrete consumers and the required evidence.
Primary independently verifies and authorizes the local commit.
Subjective visual acceptance remains with the maintainer. The
completion of this design document does not establish runtime
implementation, user visual approval or release authorization.

## 11. Explicit non-goals and constitutional consistency

No new generic tool runtime, action registry, context bus, working
document state, docking/reordering system, OS-native toolbar host,
window chrome ownership, generalized visibility engine, arbitrary
widget-to-menu conversion, alternate scroll or render pipeline,
or adoption of unimplemented Plot/Dock/transition specifications.
Do not add resize-time destruction of a stateful editor, automatic
command priorities, global keyboard mode or inferred target selection.

This component contract extends HAL-404 only within its explicit
scope. It does not amend the Constitution.

- Retained ownership: WidgetTree owns all actual nodes; the existing
  operation, value, scroll and input owners remain sovereign.
- Phase separation: lawful construction and state publication precede
  layout; layout publishes geometry; paint consumes it; activation
  requests settle through existing input/action authority.
- Identity: concrete mounts and existing qualified action subjects
  distinguish presentations and operations without persistent peer
  references or index-derived business identity.
- Data and explicit intents: domain facts remain owner-published;
  a command exposure requests the existing operation once.
- GPU rendering: ordinary retained scene composition and existing
  materials/clip/text owners; no additional rendering authority.
- No hidden global state or scope leakage: normal per-mount structure
  and current domain qualification; no toolbar-local command,
  transaction, focus, capture, or overlay manager.

## 12. Showcase Plot composition correction (2026-12-02)

The maintainer rejects the vertical Toolbar inserted between Plot and AlignedOrderBook. This supersedes section 9 item 3's required visible Toolbar consumer placement. Restore the adjacent Plot/ladder composition without that toolbar, its buttons or reserved width. Retain the actual Plot tool registrations, qualified semantic action provider, existing 1/M/H/R input, active-tool and gesture behavior, chart and ladder. The independent Plot/Toolbar action regression remains valid and must be retained. No replacement tool strip or other Showcase layout change is implied. Other HAL-405 consumer requirements remain unchanged.

## 13. Showcase toast command composition correction (2026-12-02)

The maintainer's marked Overlays and Windows view rejects the redundant visible Disable/Enable Push Toast toolbar button and clipped toast commands. This supersedes section 9 item 2's requirement to expose the availability toggle as a Toolbar button only. Keep the existing availability action, owner, main-menu and ActionPalette exposures and any existing bindings. Keep the ordinary Push Toast, Action Toast, Burst x5 and Dismiss commands in a compact wrapping command region with all controls fully visible and reachable at the existing Showcase viewport widths. Preserve all modal, context-menu, tooltip, child-window, toast, counter and embedded-host behavior. No generic Toolbar contract or action semantics change.

**2026-12-07 correction.** Section 9 item 2 no longer requires a Toolbar host in the Showcase Toast command region. Use one plain wrapping row for the four existing commands, with no toolbar surface or reserved toolbar padding. Keep their existing action bindings and the availability action's existing exposures. This does not change any other Toolbar consumer or contract.

## 14. Checked command-composition recipes — 2026-12-12

**Status: Binding, additive to section 4.** HAL-419 section 7 admits the
bounded sealed Toolbar and ToolbarGroup recipes, including their opt-in
root capture and direct Children lowering. They construct this SPEC's
existing topology and reuse its owner wiring, Scroll/Wrap, sizing,
appearance and lifecycle. The direct Toolbar::mount entry and its public
MountedToolbar output remain compatible. This is no new toolbar family,
command registry or viewport. Whole-band checked replacement is supplied
by HAL-408 section 24 after complete candidate construction.

## 15. Explicit quiet Button chrome in toolbars - 2026-12-25

**Status: Binding, additive appearance profile.** This section supplies a named
quiet appearance for the existing ordinary Button. It does not create another
interactive control or change the Toolbar's structural, action, focus, overflow
or appearance ownership.

### 15.1 Explicit selection and ordinary primary actions

**INV-405-TOOLBAR-CHROME-OWNER.** A toolbar author may explicitly select quiet
chrome on an ordinary Button. The same profile is usable outside a Toolbar.
Parent type, ancestry, caption, icon, density, position and action identity never
select it. Toolbar paints only its band and existing boundaries; it does not
rewrite its children. Button remains the sole owner of its content, input,
activation, focus, capture and actual mount. Application commands retain their
existing owners and qualification.

The public appearance discriminator is
`core::appearance::ToolbarButtonTone::{Neutral, Destructive}`, also exported
through the ordinary Button/widget exports. Tone is authored appearance intent,
not an action policy or a declaration that an operation requires confirmation.
The following ordinary Button methods are public:

~~~rust
pub fn with_toolbar_chrome(self, tone: ToolbarButtonTone) -> Self;

pub fn set_toolbar_chrome(
    &mut self,
    tone: ToolbarButtonTone,
    selection: Option<ProductSelectionFact>,
) -> bool;
~~~

The builder records the requested tone with no product selection fact. The
setter replaces the requested appearance and optional existing owner-qualified
selection for the next ordinary Update. It returns true exactly when that
requested input changed, false for an equal request. This is prospective input,
not resolution, rendering or presentation success, and requests no frame.
It does not replace the Button's content, bindings, callback, availability,
material preference, explicit padding or focus-cue modality. Existing
set_appearance and use_default_appearance retain their normal latest-request
replacement/restoration semantics.

**INV-405-TOOLBAR-CHROME-MATERIAL.** A primary action is composed as an ordinary
Button using its existing configured material, including Theme-selected or
explicit SDF. There is no separate primary Toolbar widget or primary-only
activation path. No rule limits a band to one primary action or infers which
command is primary. Quiet toolbar chrome, while explicitly installed, has the
same appearance-over-material precedence as prepared/inline appearance and uses
the existing ordinary finite paint path. It suppresses an effective SDF request
without changing the stored material preference. Restoring default appearance
restores the ordinary material selection. Toolbar itself never suppresses SDF.
No new SDF producer/profile, configurable ghost SDF capability, or global material
default is adopted. Existing InlineChrome and its compact inline metrics remain
unchanged.

### 15.2 Product selection and independent interaction facts

**INV-405-TOOLBAR-CHROME-SELECTION.** Optional ProductSelectionFact retains its
existing exact ProductAppearanceOwner identity. The Button's finite appearance
contract declares that supplied owner and ordinary resolution validates the
same fact. With no fact there is no product selection owner or selected mode.
The profile stores only the requested projection, not the underlying mode.
Click, hover, temporary press and focus never manufacture or toggle selection.
An application or semantic operation owner publishes the actual mode at its
lawful update boundary. A managed ActionMark remains the existing action-owned
mark; this profile neither rewrites it nor infers a new mode from its glyph.

Enabled, hovered, pressed, product selected and eligible framework focus remain
independent. Existing paint-case precedence stays compatible. The finite recipe
preserves the selected accent perimeter/tint through actual hover and press by
preparing those paint values from the same selected input; no generic resolver
precedence or universal state enum is changed. Disabled paint takes precedence
without clearing the product fact. Re-enabling reveals its current selected
projection again. Required eligible focus remains independent of tone, selected,
hover and press; danger color is not a substitute focus indicator.

### 15.3 Theme-owned metrics and finite paint recipe

**INV-405-TOOLBAR-CHROME-METRICS.** The profile uses the current Theme's ordinary
Button geometry padding, radius, text shaping, content mode and layout owner.
An explicit Button padding override remains authoritative. State, selection,
tone and focus do not change measurement or hit geometry. No 26/38-pixel control
or band height, counter width, expanded hit region, zero-gap routing rule,
paint-time inset repair or independent geometry schema is introduced. Actual
Toolbar height still follows normal composition and density.

**INV-405-TOOLBAR-CHROME-STATE.** The stock neutral profile is perimeter-reveal:
rest is transparent and borderless, using typography.secondary; hover uses
controls.background_hover, typography.primary and borders.default; press uses
controls.background_pressed, typography.primary and borders.strong. All borders
use the existing ordinary one-border-width token, and the face radius uses the
current Button geometry radius. Optional underlay and overlay are absent.

For Destructive, rest remains transparent and borderless. Its readable danger
ink is semantic.error blended toward typography.primary by 0.35 using the
existing linear Color interpolation. Hover/press ink blends semantic.error
toward typography.primary by 0.15 in Light and 0.55 in Dark. This also applies
during selected hover and press. In both stock palettes, enabled destructive
ink on each opaque hover and press face, with and without selection, must
reach a contrast ratio of at least 4.5:1 using the existing linear RGB
contrast calculation. This qualification does not override custom colors or
add a runtime correction pass.
Hover face blends controls.background_hover toward semantic.error by 0.08;
pressed face blends controls.background_pressed toward semantic.error by 0.14.
The active danger perimeter blends semantic.error toward borders.default by
0.35. This supplies a danger hint before pointer hover, including keyboard use;
the authored operation name remains essential. It does not own confirmation or
execution policy.

For a true product-selected fact, selected rest uses accent.background and an
accent.primary perimeter. Selected hover blends that background toward
controls.background_hover by 0.20; selected press blends it toward
controls.background_pressed by 0.30. Both preserve the accent perimeter. Neutral
selected content uses typography.primary; destructive selected content retains
the above danger ink for the corresponding interaction. This persistent mode
face differs from an ordinary momentary pressed face. It uses existing surface,
border and content slots, not a new bottom-edge primitive.

For both tones, disabled uses a transparent face, typography.muted and no border,
underlay or overlay. It cannot resemble an enabled raised action. The existing
ordinary Theme Button focus stroke is consumed through the existing independent
focus role and geometry. No focus offset/width API or new focus owner is added.
Consumers that require keyboard-only cues explicitly use the already public
FocusCueModality::KeyboardOnly; this profile does not silently replace an
authored modality. Custom Theme values and explicit complete prepared appearance
retain their normal ownership and precedence.

### 15.4 Publication, use and qualification

**INV-405-TOOLBAR-CHROME-QUIET.** Reuse the normal Button Update publication,
immutable appearance result, metric comparison and effect collector. A color or
state change with unchanged metrics is paint-only. A real Theme/density/padding
change follows ordinary metric/layout invalidation. An equal request or settled
unchanged projection introduces no invalidation, animation, frame demand,
periodic discovery or second scheduler. Paint consumes the same admitted
geometry and published appearance. No input or semantic callback is emitted by
appearance installation, replacement, selection or restoration.

Qualification includes public external use, retained mount/content and mode
preservation, unchanged activation/release/cancellation, effective equal-input
quiescence, paint-only state changes, real Theme/density replacement, explicit
padding, both tones, selected hover/press, disabled boxless output, independent
eligible keyboard focus and appearance/material replacement. Preserve ordinary
default, prepared, inline and primary SDF behavior. Actual current rendered
Light/Dark output must show the profile on a real ordinary Toolbar and a primary
ordinary Button, with readable complete content and existing constrained-space
behavior. Primitive tests or a concept image do not prove native visual quality.
State the actual target, scale, source and observation scope; subjective maintainer
acceptance remains separate.

Existing examples may explicitly adopt this profile without changing their
command, document, draft, overlay, customization or lifetime owners. Contextual
selection bars remain application composition. Roving focus, menu tracking,
automatic collapse, split-button semantics, new tooltip behavior and additional
appearance slots are not adopted by this section.

## 16. Stock desktop Toolbar (2026-12-29)

**Status: Adopted / Binding.** For stock Dark at the measured densities
the following replaces the generic token choices of the Toolbar layout
defaults. Use 8 main-axis and 5 cross-axis padding, the desktop density
gap within a group, 8 between groups, and a one-pixel divider with 4
inset at each cross end. Resolve a regular 26 control to a natural 36
band. Keep larger content, overrides, wrap, the existing toolbar viewport
and scrollbar clearance. The defaults apply in the appropriate axes.
HAL-012 supplies the toolbar background and quiet and toggled recipes.
Keep the explicit ToolbarButtonTone selection, hover, focus and disabled
contract of §15. Any ordinary action may opt into the explicit HAL-012
ButtonTone with the prescribed ordinary appearance precedence. The
Toolbar never chooses that tone or alters a child.

## Stock Light desktop presentation (2026-12-29)

**Status: Adopted / Binding under HAL-012 INV-012-DESKTOP-PARITY.**
Apply §16 stock desktop toolbar geometry, grouped spacing, overflow
and command appearance to Light. Keep command ownership and explicit
tones unchanged.
