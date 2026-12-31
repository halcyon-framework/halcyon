# SPEC-HAL-404: Application Chrome, Command Surfaces, and Mechanical Affordance

**Author:** JC
**Date:** 2026-12-01
**Status:** Adopted / Binding composition and presentation contract; implementation conformance is not asserted
**Layer:** Application composition / reusable control presentation
**Scope:** Command surfaces, intermediate chrome, spatial predictability, visible affordance, and tab presentation
**Inspected source baseline:** `364bc2edd24e8be0c10f123c0a0b7609777e876c`

## 1. Problem and required outcome

A general-purpose UI framework needs a richer compositional vocabulary than a
header, a left navigation tree, a central content area, and a right inspector.
That arrangement is useful for some tasks. Repeating it as the default answer
to unrelated tasks makes the framework's demonstrations and applications
structurally indistinguishable and leaves important working context implicit.

The missing quality includes the useful upper working area, command groupings,
local tool strips, legible control surfaces, distinct inactive tabs, and clear
relationships between an operation and the object it affects. Adding a large
title, another empty horizontal strip, or a more saturated accent does not by
itself supply those relationships.

This contract establishes a vocabulary for composing an interface as a working
instrument. A user must be able to understand the current working context,
recognize available operations and editable values, distinguish persistent
state from temporary interaction, and predict where recurring commands remain.
Applications must also be free to arrange these capabilities around their own
tasks and visual identity.

The accepted direction consists of six decisions:

1. Make interaction and state perceptible through mechanical affordance.
2. Keep persistent command locations predictable while context changes.
3. Give every command exposure an explicit semantic scope and legitimate owner.
4. Support useful intermediate chrome between global controls and content.
5. Preserve artistic freedom without a universal aesthetic prohibition.
6. Treat Scope, Placement, Persistence, and Presentation as independent dimensions.

The desired desktop character is a composition and interaction quality. It is
not a backend designation. The same Halcyon application running through an
admitted Web target retains the same ownership and composition contract.

## 2. Scope, authority, and status

### 2.1 What this SPEC establishes

This SPEC governs how existing capabilities are exposed, grouped, placed, and
visually distinguished in application chrome. It also establishes the quality
requirements for control presentation used in those compositions.

"Must" and "must not" state requirements within the declared scope. "Should"
states design guidance; "may" permits a choice within the actual admitted
component and owner contracts. Explanatory examples do not grant capabilities.

Its requirements apply when designing or revising these surfaces and when
claiming conformance to this contract. The document does not assert that every
existing example, skin, or widget already conforms. Existing working behavior
is preserved during a presentation change unless a separate applicable owner
decision expressly changes that behavior.

The scope includes:

- persistent and contextual command surfaces;
- application, document, tool, selection, pane, and view relationships;
- pane headers, local strips, groups, separators, and status regions;
- tabs as visible navigation controls;
- mixed compositions of actions, selectors, editors, and readouts;
- constrained-space behavior and the continuity of a live interaction;
- appearance, input, layout, and retained-publication boundaries;
- observable acceptance of a concrete composition.

### 2.2 Existing authorities remain owners

The Constitution remains supreme. This document neither amends it nor creates
a parallel application, widget, style, command, focus, layout, or timing system.

| Governing document | Boundary retained by this SPEC |
|---|---|
| [HAL-002](SPEC-HAL-002-Constitution-and-Architectural-Invariants.md) and [HAL-002A](SPEC-HAL-002A-Constitution-Amendment-Guidelines.md) | Single ownership, retained identity, lawful phases, constitutional amendment rules |
| [HAL-012](SPEC-HAL-012-Theming.md) | Theme configuration, resolved appearance, admitted values and materials, appearance without semantic authority |
| [HAL-020](SPEC-HAL-020-Action-System.md), [020A](SPEC-HAL-020A-Action-System-Core-Model-and-Invariants.md), [020B](SPEC-HAL-020B-Contextual-Action-Resolution-and-Dispatch-Contract.md), [020C](SPEC-HAL-020C-Action-Binding-and-Input-Mapping.md), [020D](SPEC-HAL-020D-Action-Execution-and-Scope-Lifecycle.md) | Existing action identity, binding, resolution, execution, and scope lifecycle |
| [HAL-021](SPEC-HAL-021-Animations.md) | Generic Timeline, engine time, playback and handle lifetime |
| [HAL-108](SPEC-HAL-108-Text-Editing-Policy.md) | Editor policy and the adopted mounted availability transitions within their actual admitted scope |
| [HAL-112](SPEC-HAL-112-Button-Interaction-and-Activation-Contract.md) | Discrete activation, pointer qualification, cancellation, and disabled behavior, as qualified by later adopted owners |
| [HAL-127](SPEC-HAL-127-Overlay-Stack-and-Input-Capture-Contract.md) | Actual overlays, capture, dismissal, and informational tooltip boundaries |
| [HAL-142](SPEC-HAL-142-Visual-vs-Interaction-State-Separation.md) and [HAL-142A](SPEC-HAL-142A-Visual-vs-Interaction-State-Enforcement.md) | Separation of semantic interaction state and derived visual state |
| [HAL-145](SPEC-HAL-145-Layout-Transitions-and-Reflow-Authority.md) and [HAL-147](SPEC-HAL-147-Animation-as-Authorized-State-Interpolation.md) | Canonical layout and separately authorized geometry projection |
| [HAL-208](SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md) and [HAL-208A](SPEC-HAL-208A-Configurable-Label-Side.md) | Control-owned labels, unified geometry, label side, and the scoped default-selector focus exception |
| [HAL-218](SPEC-HAL-218-DropdownMenu-Control-Invariants.md) | DropdownMenu as an action selector with one trigger and no remembered value |
| [HAL-219](SPEC-HAL-219-TabBar-Control-Invariants.md) | TabBar as a selection surface without content ownership |
| [HAL-309](SPEC-HAL-309-Documentation-System.md) | Normative status, explanatory guidance, source evidence, and documentation boundaries |
| [HAL-328](SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md) | Actual focus/capture, interaction policy, input precedence, current cue truth, and adopted scoped corrections |
| [HAL-333](SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md) | Application main-menu model, host choice, native projection, and in-window MenuBar |
| [HAL-350](SPEC-HAL-350-Readout-Typography.md) | Existing readout families, their distinct appearance contracts, and passive versus action-bearing admission |
| [HAL-354](SPEC-HAL-354-Retained-Value-Updates-and-Scene-Fragments.md) | Effect-based invalidation, retained scene lifetime, and engine-owned frame demand |

References preserve each document's declared status and the exact scope of its
adopted amendments. A reference does not promote an unrelated Draft or Proposed
clause, prove a runtime capability, or revive superseded wording.

### 2.3 Status boundaries that must remain explicit

HAL-332 is rejected, retired, inactive, and not binding. This SPEC does not
replace it with another universal visual charter. The proposed global visual
rules in HAL-093 and the Draft geometry system in HAL-096B are not adopted here.
Neither the Draft docking system in HAL-016 nor the Draft authority-projection
runtime in HAL-190 becomes a prerequisite for composing a toolbar or pane.

Proposed HAL-363/364 and their marked proposed amendments remain unadopted by
this document. Their historical presentation or transition machinery must not
be assumed available to animate chrome removal or relocation.

An independently active component requirement remains active even when an old
paragraph cites a subsequently retired general charter. For example, the
specific in-window MenuBar presentation in HAL-333 does not become an ordinary
raised button family merely because this SPEC permits raised control surfaces
elsewhere. Changes to such a component rule belong to that component's owner.

[Design Rules](../DESIGN-RULES.md) provides advisory desktop design guidance.
It supplies useful distinctions between framework capability, default control
craft, and application composition. It does not compete with this SPEC or the
component contracts.

### 2.4 Implementation and product boundaries

This is a normative design contract, not an instruction to redesign an existing
application during its authorship. It adds no Rust API, Cargo feature, runtime
switch, renderer capability, or mandatory application shell.

It does not select new document-management, docking, tab-closing, tab-reordering,
window-management, command-execution, editing, or accessibility-platform
semantics. Those capabilities require their legitimate existing contracts or
an explicit scoped extension when they are actually requested.

No visual genre, operating-system imitation, era, palette, font size, universal
radius, fixed toolbar height, or mandatory animation duration is selected.
Final product composition and subjective visual acceptance remain with the
product owner. Technical conformance must still be established independently.

## 3. Vocabulary

| Term | Meaning in this SPEC |
|---|---|
| Application chrome | UI surrounding or framing the principal work: commands, navigation, context, pane framing, and status |
| Working area | The part of the application in which the user performs the current task; it may include several coordinated views |
| Command | A semantic operation owned by an existing application, domain, or framework owner |
| Command exposure | One visible way to invoke a command, such as a button, menu item, or palette entry |
| Command surface | A composition that presents related operations and may also contain selectors, editors, or readouts |
| Semantic scope | The domain or concrete target over which an operation has meaning |
| Presentation host | The actual region or component that contains an exposure; it does not acquire the operation's semantic ownership |
| Context | Explicit owner-supplied facts relevant to a composition, such as current document, selected identities, or active tool |
| Band or strip | An allocated layout region containing related chrome; the term does not require horizontal orientation |
| Group | A perceptible association among controls or information with a shared purpose |
| Persistent exposure | An exposure retained across the context changes for which the composition declares it persistent |
| Contextual exposure | An exposure whose presence or contents depend on a particular declared context |
| Mechanical affordance | Visible evidence of how a control can be operated and of its current operation or value state |
| Latched state | A durable owner-supplied value or mode, distinguishable from a temporary press |

These are composition terms. They do not declare new framework types, traits,
registries, tree nodes, or authority-projection mechanisms.

"Tool" must be interpreted precisely. A selectable drawing tool has a durable
mode selected by its owner. A one-shot operation such as export is a command.
They may sit beside each other, but the composition must not silently give the
one-shot command a latched value or turn mode selection into repeated execution.

"Status" is a presentation role, not an additional command domain. A status
region can report application, document, view, or operation facts. An actual
action inside that region retains its own semantic scope.

## 4. Four independent composition dimensions

**INV-404-AXES:** Scope, Placement, Persistence, and Presentation must be decided
independently. No value on one axis may implicitly determine another axis or
grant input or execution authority.

| Dimension | Question it answers | Representative choices |
|---|---|---|
| Scope | What does this operation or information concern? | Application, document, active tool, selection, pane, view, an explicit operation |
| Placement | Where is it composed? | Upper band, leading rail, pane header, local footer, content-adjacent strip, admitted floating surface |
| Persistence | When does this exposure exist? | Always within a screen, while a document exists, while a tool is active, while selection exists, during an explicit transient session |
| Presentation | How is its meaning made visible? | Icon with text, compact icon control, raised or flat surface, recessed editor, latched segment, grouped strip, readout |

The choices above are an open descriptive vocabulary, not a closed public enum
or a mandatory data model. Their combination must remain lawful under the
actual host, component, and semantic owner contracts.

### 4.1 Scope

An exposure must identify a legitimate operation or information owner. Its
scope must be understandable from a combination of local context, grouping,
labels, target identity, and surrounding composition.

The product may use fewer visible scope labels when the context is unambiguous.
It must provide enough distinction when two simultaneously visible documents,
views, selections, or panes make the target ambiguous.

These composition scopes do not add variants to the current `ActionScope`.
They do not change the existing action resolver, create a global selection
service, or imply that a widget may read arbitrary application state.

### 4.2 Placement

A command may be exposed near the affected content, in a persistent global
area, or in both. Placement alone must not change its operation or target.

Moving an exposure to the top of a window does not make it application-wide.
Moving it into a pane does not make it the pane's semantic property. A visual
group may contain several declared scopes when their relationship is clear,
but it must not conceal a change of target behind a shared background.

### 4.3 Persistence

Persistence describes the exposure's lifetime in the composition. It does not
assert that its command is always enabled, that its target always exists, or
that the containing widget owns semantic persistence.

For example, Save may remain in a document command group while the current
document is clean. Its enabled state follows the command owner. Tool options
may remain in an allocated area while their values change with the active tool.
A selection strip may disappear when its declared selection context ends.

The declared persistence boundary must be specific enough to distinguish a
routine context change from a legitimate screen or workspace transition.

### 4.4 Presentation

Presentation describes the visible treatment of an exposure and its parts.
It must communicate the underlying role without manufacturing that role.

A button-shaped value selector remains a value selector. A chevron region
inside a single DropdownMenu trigger remains part of that trigger. A framed
readout remains passive unless an actual activation contract is supplied.

An application may use different visual treatments for the same operation in
different locations. Its semantic identity, target qualification, availability,
and side effects must still agree at the lawful execution boundary.

### 4.5 Other independent facts

Interaction kind, availability, value selection, focus, capture, hover, press,
validation, and operation progress are additional facts. They must not be
compressed into the four composition dimensions or into one universal state
enum.

In particular:

- contextual does not mean floating or temporary input capture;
- persistent does not mean enabled;
- local does not mean positioned above content;
- selected does not mean focused, captured, or currently pressed;
- a toolbar does not imply a collection of buttons only;
- a status region does not imply passive children only;
- a floating surface does not imply a detached operating-system window.

## 5. Ownership and command projection

### 5.1 Ownership ledger

**INV-404-OWNER:** A presentation host must expose an operation through its
legitimate owner. It must not acquire authority merely by containing its
controls, knowing a target's identity, or drawing the current state.

| Concern | Legitimate owner | What the composition may do |
|---|---|---|
| Product meaning and document state | Existing application/domain owner | Supply explicit values and receive admitted intents |
| Registered action identity and dispatch | Existing Action System | Expose the same registered action through its ordinary route |
| Control activation, value editing, or selection | Existing control and policy owner | Compose the appropriate control and consume its ordinary result |
| Current target set and transaction scope | Existing application/domain or component owner | Present a qualified snapshot and preserve its declared binding semantics |
| Widget instances and mount lifetime | WidgetTree | Retain IDs and perform lawful construction/update operations |
| Layout and hit geometry | Existing layout/input owners | Allocate real regions and consume their completed geometry |
| Focus, capture, modal and overlay precedence | Existing framework/domain owners | Project truthful facts and make ordinary requests |
| Colors, material, and metric configuration | Existing theme/appearance and component contracts | Select admitted values without semantic feedback |
| Animation time and continuing frame demand | Timeline and existing engine scheduler | Consume admitted samples and release owned work |
| Readout content and semantic tone | Existing content owner | Supply explicit text/value/tone; never infer meaning from a string |

### 5.2 One operation, several exposures

**INV-404-EXPOSURE:** Multiple exposures of the same semantic operation must
reach the same existing operation owner. No exposure may implement a second
business rule, shortcut table, availability policy, or mutation path.

Where the operation already has an `ActionId`, its menu, toolbar, and palette
projections must use that identity and the admitted action path. A composition
must not manufacture a second action merely because its label or placement
differs.

Each host's actual action admission remains binding. In particular, HAL-333's
app-scope menu binding and engine-ranged ActionId rejection are not widened by
this vocabulary. An exposure must use a supported host/operation relationship;
its desired placement does not make an otherwise inadmissible route legal.

Existing widget-local intents and value-editing operations remain on their
existing paths. This SPEC does not require every checkbox, tab selection,
slider value, or local editor operation to become an application-global action.

One accepted activation produces the effects of one operation. Displaying the
same operation twice does not authorize duplicate execution. The ordinary
control, routing, and semantic owner contracts determine activation and
rejection; visual feedback is not an execution receipt.

### 5.3 Target identity and visible context

**INV-404-TARGET:** An exposure must preserve the identity and scope that its
operation owner actually qualifies. Numeric positions, labels, nearest panes,
hovered objects, and cached visual selection must not substitute for that
identity.

The same ActionId may operate on different owner-qualified targets in different
contexts. Equality of action identity does not make those target contexts
interchangeable. Conversely, different presentation instances do not create
different semantic state owners.

A command that changes document content must not silently become a command on
the toolbar's newly focused widget. A view command must not alter document
data merely because the view and document share a header. An application must
use its existing explicit target/context path when focus moves into chrome.

The composition must not introduce a heuristic "last focused content widget"
or restore framework focus solely to guess a command target. Framework focus
and application working context are distinct owned facts.

### 5.4 Group coherence

Controls in a group must have a concrete shared purpose. Useful relationships
include operations on the same document, options of one active tool, view
orientation controls, or commands on the same selected object set.

A visual separator may distinguish purposes or scopes. It must not create
execution order, transaction boundaries, radio-group membership, or independent
hit regions by itself.

Group membership and ordering must be explicit in the application composition.
They must not be inferred at runtime from labels, icon similarity, registration
order, or a guessed notion of importance.

### 5.5 Availability is supplied, not guessed

The legitimate owner decides whether an operation is meaningful and executable.
Its projection must use the corresponding admitted control policy. Disabling
only paint, reducing opacity, intercepting clicks with a cover, or replacing
an editor with a similar-looking passive drawing is not availability control.

Read-only and disabled remain distinct. An enabled read-only editor may retain
the selection, navigation, Copy, and scrolling admitted by its policy. Chrome
must not collapse that state into a generic disabled panel.

The selected state of a tool or value must not be reconstructed from which
button was most recently pressed. Programmatic owner changes must reach the
same visual projection through the ordinary update path.

## 6. Workspace composition and the upper working area

### 6.1 Composition follows the task

**INV-404-COMPOSITION:** An application composition must express the actual
working task and its useful contexts. No arrangement of header, navigation,
content, and inspector is the mandatory Halcyon shell.

The framework's reusable pieces must remain usable in document workspaces,
canvas tools, data tables, timelines, forms, monitors, and other legitimate
compositions. A tree, inspector, title band, or toolbar is included because it
serves the current task. Its presence in Showcase or another example is not
architectural authority.

A shared application shell may deliberately preserve real navigation and
cross-screen operations. It must leave the working area free to compose the
controls, density, and local framing that each task requires.

### 6.2 Useful upper structure

The upper working area may carry application commands, document identity,
document selection, frequently used actions, active-tool options, or context
readouts. Its value comes from those functions and their relationships.

When the upper region is used as a persistent command area, it must provide an
intelligible arrangement of the selected working controls. A large empty strip,
repeated application name, or decorative title does not satisfy that requirement.

The application may combine compatible roles into one compact band, use
separate bands where that improves scope clarity, or place some roles along
another edge. A title line, menu bar, tab strip, toolbar, and tool-options strip
are distinct roles; this SPEC does not require five stacked rows.

When a document identity or state is already unambiguous in the working chrome,
repeating it as a large in-content heading is a product choice, not a framework
requirement. Existing explicit product decisions about such headings remain
binding for their own applications.

### 6.3 Stable frame and working surface

The composition must make it possible to distinguish its working surface from
the surrounding controls where that distinction matters. It may do so through
surface contrast, a shared edge, compact spacing, enclosure, or clear alignment.

An application does not need to draw a box around every region. Several related
controls may share one surface while their individual targets remain readable.
A continuous work surface may remain visually dominant over restrained chrome.

Different panes need not have identical headers or identical framing. A pane
with one view command and a pane with a filter, search field, count, and menu
have different compositional needs. Consistency concerns coherent relationships
and behavior, not compulsory duplication of the same rectangle.

### 6.4 Locality is an available capability

Frequently used operations may be placed near their affected content. The
composition should use that capability when it improves target clarity or
reduces needless movement between remote areas of the application.

This does not require every action to appear locally. A local exposure must
earn its space through the actual task. Rare commands may use an existing menu
or action palette while remaining discoverable through the product's admitted
command access.

## 7. Command-surface families

The following families describe purpose and composition. They are not nine
required new widget classes, nine rows in every application, or a proposed
framework inheritance hierarchy.

**INV-404-FORMS:** A surface family must not determine semantic ownership or
interaction policy by its name alone. An application must instantiate only the
forms that serve its task, using actual admitted components.

### 7.1 Application Toolbar

An application toolbar exposes recurring operations whose legitimate scope is
the application or its current working session. It may also host clearly
distinguished navigation or global context information.

Its persistent core should remain available in the declared application context
without being reordered when document selection or active tool changes. A
document-specific operation placed in the same band must remain visibly and
semantically document-specific.

The application toolbar is separate from the application main menu. It does
not replace the main-menu model or duplicate the main menu's shortcut handling.

### 7.2 Document Toolbar

A document toolbar exposes operations and state concerning a specific document
or owner-defined working object. Typical content can include Save, Undo/Redo,
an operation mode, and document-state information when those capabilities
exist in the application.

The associated document must remain clear when more than one document or view
is visible. A toolbar can be attached to a document area or use a shared
location that explicitly projects the current document. Sharing the location
does not merge the documents' state, undo history, or transactions.

Changing active document must update the qualified projection coherently and
preserve independently retained document state. Toolbar construction does not
become a document-management service.

### 7.3 Tool Palette

A tool palette exposes an owner-defined set of working tools or modes. It may
be a compact rail, a grid, a horizontal group, or another lawful arrangement.

For an exclusive tool set, the current tool must be visibly latched according
to the real selection. Hover and a temporary press must remain distinguishable
from that selected state. Any nonexclusive modes must use their actual
independent value semantics.

A one-shot command placed beside tool selectors must remain recognizable as
an operation. Its activation must not manufacture a selected tool or inherit
selection behavior from its neighbors.

### 7.4 Tool Options Bar

A tool-options surface exposes the parameters of the current tool. It may
contain numeric editors, discrete selectors, checkboxes, color controls,
presets, and readouts, as admitted by their component contracts.

It may occupy a stable allocated region while its internal contents change.
It may also appear beside a tool palette or inside another appropriate local
region. A second horizontal band is not required.

Option edits retain the tool owner's actual application timing, validation,
draft, Apply/Cancel, and persistence semantics. Placing an editor in a toolbar
does not make it commit immediately, and hiding the surface does not grant
permission to discard its draft.

### 7.5 Contextual Toolbar

A contextual toolbar exposes operations relevant to an explicit context, such
as a selected object set or a current editing mode. Its context can change
while the surface remains at a fixed location.

The composition must make the context boundary clear enough to prevent a user
from confusing its actions with persistent global commands. An explicit target
label or count can be useful when the selection is remote, filtered, or spread
across a working area. Such a readout must reflect the owner's real target set.

The absence of a meaningful context may remove the contextual group, preserve
a declared neutral region, or project a meaningful unavailable state, according
to the composition's explicit policy. It must not move unrelated persistent
commands merely because the contextual group's member count changed.

### 7.6 Pane Toolbar

A pane toolbar belongs to the composition of one pane and exposes operations
on that pane or its explicitly identified content. Examples include a search,
filter, sort command, refresh operation, or local display mode when these are
real capabilities of the owner.

It may share the pane header with the pane's identity. It may occupy a separate
local strip when its controls need that space. A heading alone does not require
an extra toolbar, and a toolbar does not require a separate heading above it.

Commands on two instances of the same pane type must address the intended
instance. A global lookup by type, label, or most recently painted pane is not
a valid binding.

### 7.7 View Controls

View controls affect the representation through an existing view owner: for
example, zoom, fit, orientation, presentation mode, or visible-range navigation.
They may be placed in a pane header, local footer, edge strip, or admitted
content-adjacent surface.

Their visible values must distinguish current view state from document data.
A zoom readout does not become an editor unless the actual control supports
editing. A Fit action does not become a persistent toggle unless the view
owner defines an actual continuing fit mode.

The control's placement must not grant camera, viewport, or scroll ownership to
the containing toolbar. Existing view and scroll operations remain responsible
for geometry and input.

### 7.8 Status Bar or Status Region

A status region presents persistent or changing facts about a declared scope.
It may contain operation feedback, coordinates, counts, document state, view
state, or connection state supplied by their legitimate owners.

It need not span the entire window or sit at its bottom. Local pane status and
global application status are both valid when their scopes are clear.

Passive information and action-bearing controls may coexist. An action-bearing
status item must expose its actual operation through an admitted control.
Passivity must not be changed merely to make a demonstration feel interactive.
Existing StatusGrid, KeyValueStrip, StatusBadge, and LabelValueReadout contracts
retain their distinct typography, geometry, and activation policies.

A status message must distinguish requested, pending, completed, failed, and
unavailable facts where those states exist. It must not claim completion from
button animation or successful command enqueue alone.

### 7.9 Floating Toolbar

A floating toolbar is a placement and lifetime choice for a command surface.
It can remain associated with a selection, tool, or view without becoming an
independent application window or a docking system.

Its anchor, target context, visibility, and dismissal must have explicit owners.
If it participates as an interactive overlay, it must use the existing overlay
and input authority. If it is ordinary allocated chrome, its layout and input
must follow that actual topology. A high paint Z is not an overlay contract.

A floating toolbar must not be implemented as an informational TooltipSurface
with hidden action semantics. Its required actions must be operable under the
actual admitted input policy, and its dismissal must not accidentally execute
the content underneath or cancel an unrelated document transaction.

## 8. Menus, titles, and window chrome

### 8.1 Main-menu integration

The application main menu remains governed by HAL-333. MenuModel owns its
declared model state, the selected MenuHost projects it, and ordinary command
activation follows the existing Action System and lifecycle boundaries.

When the active macOS native host requires no in-window MenuBar node, this
composition must not reserve a phantom menu row to make the upper area look
more desktop-like. The application's actual toolbar or document context may
still occupy useful space beneath the window boundary.

When the in-window host is active, its menu titles retain their own bar-level
interaction and specific title chrome. Generic buttons arranged in a row do
not substitute for the menu host. No toolbar-local mnemonic or shortcut table
is introduced by this SPEC.

### 8.2 Window and document identity

Window title, application identity, document identity, and pane title describe
different objects. The composition may combine compatible information, but it
must not use a decorative title as a substitute for missing working context.

Fake close/minimize/maximize controls, window-drag regions, or native title-bar
behavior are not admitted as decoration. Such controls require actual window
operations and the existing window/input contracts.

This SPEC neither requires native chrome nor asks Halcyon to reproduce another
platform's window appearance. Existing host and platform boundaries remain.

## 9. Spatial predictability

### 9.1 Persistence has a layout consequence

**INV-404-STABILITY:** Within the same declared composition, available space,
and metric configuration, a context change must not reorder or shift the
persistent command group merely because another contextual group changed.

Persistent groups need stable relative order, recognizable locations, and
clear boundaries. Stable placement may be achieved through ordinary layout
allocation, separate groups, or a stable contextual slot. It does not require
absolute coordinates or a second layout system.

A context change may replace the contents of its own contextual region. If
the region's size can change, its allocation policy must keep unrelated
persistent targets stable. No rule requires reserving the largest imaginable
toolbar forever or leaving a meaningless blank header in an application that
has no persistent command area.

### 9.2 Availability does not imply removal

**INV-404-PRESENCE:** A command declared persistent must remain in its declared
place when it is temporarily unavailable. The owner supplies disabled state;
its neighbors do not close the gap solely because enablement changed.

This applies to meaningful commands that are temporarily unavailable, such as
Undo with no applicable history or an operation requiring a current selection.
It does not require exposing commands outside their declared semantic context
or retaining empty chrome after its owning screen has ended.

Hidden, absent, disabled, collapsed, and overflowed are separate conditions:

| Condition | Composition meaning |
|---|---|
| Disabled | The exposure exists, but its owner denies activation |
| Context absent | This exposure has no declared place in the current contextual composition |
| Explicitly hidden | Product policy intentionally omits the exposure; this is not inferred from disabledness |
| Collapsed group | An explicit group representation conceals its members behind an admitted access mechanism |
| Overflowed | Constrained-space policy presents access through another qualified representation |

Changing only a visual opacity does not establish any of these semantic states.
Overflow does not make an otherwise enabled command semantically hidden.

### 9.3 Boundaries of the stability guarantee

The guarantee is relative to the declared layout, not to immutable screen
coordinates. Resizing, changed scale, changed typography, localization, explicit
customization, a different screen, and a real structural context change may
legitimately produce new geometry.

Their behavior must be explicit and deterministic. A window resize must not
silently reorder commands by a new guessed priority. Content measurement may
change natural sizes; it must not become an opportunity to redefine command
scope or replace a value editor with an unrelated action.

| Change | Required response |
|---|---|
| Hover, press, selected appearance | Preserve allocation unless a component's existing contract expressly requires otherwise |
| Enabled to disabled | Preserve persistent exposure allocation; settle interaction through its owner |
| Selection changes | Update the qualified contextual projection; preserve unrelated persistent groups |
| Active tool changes | Update that tool's options; preserve persistent commands and the declared options-region policy |
| Label or readout value grows | Measure through the existing text/layout owner and apply the declared fit/overflow policy |
| Available width changes | Apply the explicit constrained-space arrangement while preserving meaning and reachability |
| Owning screen or pane retires | Perform ordinary structural and interaction teardown; persistence does not outlive its owner |

### 9.4 Interaction must not chase moving targets

**INV-404-LIVE-TARGET:** A presentation change must not redirect an already
qualified interaction or admitted command to a different operation, object,
pane, or mount occupying the same pixels afterward.

When a target or meaning ceases to be valid during a press, popup session, edit,
or drag, its existing lifecycle and operation owner must settle or retire that
interaction. A replacement exposure requires fresh qualified interaction.
The composition must not replay old input or treat a late release as consent
to operate on the replacement.

Spatial predictability does not authorize delaying actual disabledness,
retaining stale capture, or freezing application facts until an animation ends.
Semantic settlement occurs through its existing owner before the next dependent
input or publication boundary required by that contract.

## 10. Mechanical affordance

### 10.1 Required information at rest

**INV-404-AFFORDANCE:** In its ordinary resting presentation, a control or
coherent group must provide enough visible structure to recognize the offered
interaction and its target. Hover is supplementary evidence, not the sole way
to discover every actionable object in the working chrome.

This requirement concerns perception of the actual control. It does not
require a bevel around every icon, a border around every label, or a simulated
physical material. A flat control can have clear boundaries through its shared
rail, segmentation, alignment, spacing, icon treatment, or surface relationship.

The following are legitimate visual resources when the component and renderer
admit them:

- a perceptible control face or shared group surface;
- raised, recessed, or inset treatment;
- an edge, contour, seam, divider, or connected surface;
- a durable latched treatment for an actual selected value or mode;
- a distinct temporary pressed treatment;
- a recognizable editor well and real editable content;
- meaningful grouping and alignment;
- an actual disclosure cue, expansion cue, or more-actions cue;
- a real resize boundary or drag handle where the operation exists;
- material, color, weight, and restrained depth supporting the same meaning.

The selected recipe must remain effective against its actual surrounding
surface. Painting an imperceptible border technically does not establish a
readable control boundary.

### 10.2 Role-specific evidence

| Actual role | What must be understandable | Permitted presentation resources |
|---|---|---|
| Discrete action | A bounded operation can be invoked | Face, icon and label, group cell, clear hover/press progression |
| Durable toggle or selected tool | The current value or mode persists after release | Latched surface, mark, stable selected emphasis |
| Mutually exclusive selector | Which option is selected and what alternatives exist | Segmentation, option cells, coordinated selection treatment |
| Editable scalar or text | This is an editable value with its own interaction boundary | Editor well, value typography, caret/capture treatment where admitted |
| Action-menu trigger | Activation opens further operations | A clear trigger and an admitted disclosure or menu cue |
| Passive readout | The surface reports an owner-supplied fact | Label/value hierarchy, semantic tone, restrained framing |
| Navigation tab | Each option is a selectable view and one is active | Tab faces or cells, strip structure, explicit active treatment |
| Resizable boundary | This actual boundary can change allocation | Divider/handle/cursor treatment tied to the real splitter |
| Movable or dockable object | A real move/dock operation exists at the indicated target | A handle only under that operation's admitted contract |

No individual visual resource establishes the semantic role by itself. A
passive readout may have a contour and hover feedback under its existing
contract. It must not be assigned an action merely because it looks like a
compact control. Conversely, an action-bearing readout must provide truthful
activation feedback and follow its admitted interaction policy.

### 10.3 Pressed and latched are different

A press is a temporary interaction condition. A latched state represents an
actual durable owner value or mode. A skin may use related visual material for
both, but the complete composition must let the user distinguish them.

After release, a one-shot action must not appear selected merely because it
was last used. A selected tool must remain identifiable after hover leaves.
Moving keyboard focus to a different tool must not falsely show that tool as
the committed selection.

The existing Button may display externally supplied selected appearance where
its appearance contract permits it. That projection does not add a Button-owned
toggle state or transfer durable selection out of the application owner.

### 10.4 Truthful secondary-action cues

**INV-404-CUE-TRUTH:** A visual cue that promises an operation must correspond
to an actual admitted operation at that target.

A caret can indicate a menu or disclosure. Its meaning must follow the actual
control. A seam between the label and caret of a single DropdownMenu trigger
does not create a split button. Both regions remain one trigger unless a
separate split-action contract actually exists.

Ellipsis or more-actions marks must open the represented access surface when
actionable. A decorative drag grip must not imply docking that the product does
not implement. A splitter-looking edge must not imply resize when the actual
boundary is fixed. Ordinary visual separators remain valid without pretending
to be handles.

Cursor changes must follow actual hit and operation policy. A painted icon must
not independently manufacture a cursor, hit region, focus target, or raw input
handler.

### 10.5 Disabled appearance remains legible

A disabled control must visibly communicate its actual unavailable state while
preserving the useful information it is required to show. The selected recipe
must make that state distinguishable from ordinary secondary text, placeholder
content, passive information, and an enabled read-only editor.

The specific colors and modulation remain with the component and theme owners.
This SPEC does not impose a universal alpha or recolor every child of a panel.
Existing disabled-content corrections and explicit instance appearance
contracts remain intact.

### 10.6 Labels and discovery

A control's operation must be understandable through its admitted icon, label,
group context, or existing descriptive help. Compact icon-only presentation is
valid when the operation remains identifiable in that context.

An informational tooltip can supplement recognition or explain a command. It
must not be the only indication that an entire persistent command area exists,
and it cannot become an interactive substitute for a missing control.

Where a control owns its label under HAL-208/208A, composition must use that
owned label. A detached Label sibling with click forwarding is not a compact
toolbar adaptation. Standalone group headings and informational captions remain
ordinary text and must not impersonate the control's interaction owner.

## 11. State readability and simultaneous facts

### 11.1 No universal state collapse

**INV-404-STATE:** Appearance must consume the actual independently owned
facts. It must not infer semantic state from a visual result or collapse
different facts merely to simplify a toolbar recipe.

The composition must account for the combinations that its controls can
actually reach. For example, an enabled selected tool can also be hovered; a
value editor can be read-only and captured; a command can be persistent and
disabled; a tab can be active while keyboard focus is elsewhere.

| Fact | Required distinction |
|---|---|
| Selected or latched | Actual durable value/mode, independent of hover and focus |
| Hovered | Pointer-related presentation, not selection or keyboard authority |
| Pressed | A current qualified interaction, not completed execution |
| Focused | Actual framework navigation target, subject to the selected interaction policy |
| Keyboard captured | Actual exclusive keyboard ownership in the current domain |
| Pointer captured | A separate qualified pointer session, not keyboard Capture |
| Disabled | Owner-denied interaction, not faint paint alone |
| Read-only | Owner-denied mutation with the remaining admitted read operations |
| Validation or error | A real owner-supplied condition, not a substitute for focus/capture truth |
| Busy or pending | An actual operation state, not an animation inferred as work |
| Domain inactive or suspended | An inactive presentation of retained state, not current input authority |

This table does not prescribe one precedence chain for all components. Their
existing resolved appearance contracts retain their state-selection rules.
The complete output must still preserve every distinction required by those
contracts when facts coexist.

### 11.2 Focus and capture projection

All focus and capture presentation follows HAL-328 and HAL-012. The composition
must not draw another independent focus ring around a control that already
provides its complete coordinated projection.

Navigation-cue eligibility remains separate from semantic focus. PointerDriven
does not become NavigationAndCapture because an application adopts toolbars.
An eligible current Capture cue remains truthful, immediate, and distinct
under the existing contract.

The HAL-208 default-selector exception remains exact: the stock Checkbox,
RadioButton/RadioGroup options, and Switch do not gain an additional full-label
focus enclosure or a required substitute navigation ornament from this SPEC.
Their actual focus and selection remain separate facts. Other recipes retain
their applicable enclosure and capture requirements.

### 11.3 State changes do not become layout effects by default

The default chrome presentation must preserve allocated control geometry
across ordinary rest, hover, press, disabled, and selected appearance changes,
except where the actual governing component contract explicitly selects a
different geometry behavior.

An edge treatment may change within admitted decorative bounds without moving
the label, neighboring targets, or canonical hit box. A metric change must
enter the existing measurement/layout path. Paint must not enlarge padding,
shift a target, or compensate for a different border width after layout.

## 12. Tabs as complete navigation surfaces

### 12.1 Inactive tabs are part of the interface

**INV-404-TABS:** A conforming working tab strip must make inactive tabs
perceptible as selectable tab units at rest. The active tab must not be the
only item with a visible surface while every other tab dissolves into
unstructured words.

The complete strip can establish those units through individual faces,
segmented cells, separators, a connected rail, surface transitions, or another
coherent admitted treatment. Each tab need not have an independent full border.
The active tab needs a distinct relationship to the selected view and to the
inactive alternatives.

The requirement is about visible structure and selection. It imposes neither
a particular tab silhouette nor a universal underline, bevel, radius, shadow,
or color. A restrained flat family can satisfy it when its inactive units and
active state remain clear.

### 12.2 Preserve TabBar's semantic boundary

HAL-219 remains binding. TabBar presents navigation alternatives and emits an
explicit selection intent. It does not own document content, mount views,
manage a screen stack, remember document history, or become a layout manager.

Its externally supplied active identity, internal navigation target, hover,
and disabled state must remain distinct. Re-selecting the active tab retains
the existing no-op semantics. Hover must not switch content.

The word "face" in this section describes paint. It does not turn tabs into
independent Button instances with unrelated side effects or assign each tab a
new framework focus owner.

### 12.3 Identity, metadata, and secondary operations

A tab label identifies a view under the existing owner. Changing its visual
treatment must not change its `TabId`, selection sink, or content association.

Document-dirty marks, close actions, pinning, reordering, drag-out, and tear-off
are separate capabilities. This SPEC does not add them to TabBar's current
selection-only contract or authorize application-side fake hit regions over
its painted tabs. A future admitted capability must name its semantic and
interaction owner and preserve the original selection behavior.

This boundary does not reduce the present visual objective: complete inactive
tab treatment can be designed and verified within the existing selector
contract.

### 12.4 Width, clipping, and overflow

Tab geometry must remain self-contained and derived from its actual labels,
icons where supported, spacing, and admitted metrics. The content behind a tab
does not determine the tab's own size.

Overflow must follow the TabBar owner's explicit behavior. It must not silently
hide arbitrary tabs, shrink text until it becomes illegible, or change selection
to whichever item still fits. The inspected current TabBar uses horizontal
scrolling; this SPEC does not replace that policy or claim other modes exist.

A presentation change must preserve the existing reachability, scroll position
where retained by its owner, and distinction between active tab and current
navigation target. Any new tab-overflow control would need its actual admitted
component behavior rather than a decorative arrow.

## 13. Intermediate chrome and local structure

### 13.1 Pane headers

**INV-404-LOCAL-CHROME:** A local header or strip must make a useful relationship
between identity, local state, operations, and content. Its layout position
must not make it an independent semantic owner.

A pane header may contain a title, target identity, compact state, and a small
set of local commands. It may also contain a real filter or search editor when
that is the pane's working entry point. Empty titles and redundant rows are
not required to reproduce a uniform template.

When a header can collapse a section, its disclosure control follows the actual
section policy. When a header is merely descriptive, clicking its title must
not acquire an invented expand, focus, selection, or drag behavior.

### 13.2 Local command strips

A local strip can sit between a pane's heading and its body, within a larger
working area, or below the body. It may combine operations and relevant state.
Its composition must explain which content it concerns and which parts are
interactive.

The strip's scroll relationship must be deliberate. A persistent local toolbar
can be an ordinary layout sibling of the scrolling body. A form's transaction
row can instead be part of the form's scrolling content. Neither choice is a
universal rule, and existing product-specific placement decisions are retained.

Painting a toolbar over scrolling content without the proper layout and input
topology is not a substitute for choosing that relationship. A fixed header
must not need application-side scroll compensation to remain in place.

### 13.3 Group boundaries and separators

Groups need enough separation to be read as groups. That may come from spacing,
alignment, a common surface, a short label, or a separator.

Separators must distinguish real compositional relationships. They must not be
repeated between every control without purpose, used as an invisible alignment
patch, or made to look draggable when no drag operation exists.

The outer edge and internal seams of a connected group must be deliberately
composed. Overlapping child borders must not accidentally create double-width
seams, broken corners, or an active control whose material appears detached
from its group.

### 13.4 Pane edges and resize affordance

A real splitter belongs to the existing split/layout and input owners. Chrome
must preserve its actual hit region, constraints, gesture cancellation, and
state. Changing its appearance must not create another width/height writer.

The visible pane edge and the splitter may have different roles. A decorative
border cannot substitute for a real resize affordance, and a required visible
splitter must not be erased merely to remove an adjacent redundant pane edge.

No universal rule requires every pane border to be draggable or every pane to
be dockable. A meaningful fixed division is a valid composition.

## 14. Mixed controls and group semantics

### 14.1 Select the control by meaning

**INV-404-CONTROL-KIND:** A command surface must preserve the semantic kind of
each operation, value, and readout. Compactness or visual uniformity is not
permission to substitute a different control contract.

| Need | Required semantic kind |
|---|---|
| Execute once | Discrete action through the existing action/control path |
| Choose one durable option | Existing value or mode selector with an explicit owner |
| Maintain an independent boolean | Existing boolean control and its declared application timing |
| Enter an exact quantity | Existing typed value editor with its real parsing and commit policy |
| Adjust a spatial or continuous value | Existing admitted value control and interaction policy |
| Open a list of operations | Action-menu trigger under its action-selector contract |
| Switch the displayed view | Navigation selector with external content ownership |
| Report a fact | Readout, unless an actual separate activation is explicitly supplied |

The table does not instantiate missing APIs or change the interaction category
of an existing control. It guides lawful composition of real capabilities.

### 14.2 Editors inside chrome

A toolbar editor must retain its normal editing, text selection, validation,
IME, clipboard, focus/capture, availability, and commit semantics. It must not
acquire a shorter, less reliable editing path because its allocation is compact.

A preset chooser and a free numeric editor may coexist when their common value
has one legitimate owner. Their coordination must use existing owned values
and intents. Neither may read or mutate the other widget as a shortcut.

The group must provide enough allocated width and height for the actual editor
metrics. Ellipsizing a passive caption is different from truncating an editor's
logical text or accepting only the portion that fits.

### 14.3 Apply, Cancel, and immediate actions

Apply and Cancel describe real owner-defined transactions. Their presence,
availability, and placement must follow that transaction, including any
existing product-specific rule for when a pending-draft row appears.

The composition must not infer immediate application from a Switch, deferred
application from a Checkbox, or rollback from closing a popup. Control choice
can communicate an established convention; the actual semantic owner still
defines when the value changes.

Escape remains governed by the existing structural input and adopted scoped
contracts. It must not become a universal form Cancel, toolbar close, document
close, or application exit command.

### 14.4 Surface continuity does not merge controls

Adjacent controls can form a connected visual group while retaining their
actual separate operation and focus contracts. A shared background is not a
shared input owner.

Conversely, an existing single control with internal visual parts remains one
control. Splitting its paint into regions does not create independent
activation targets. HAL-208's owned label and HAL-218's single trigger remain
concrete examples of this boundary.

## 15. Geometry, density, and constrained space

### 15.1 Density is useful information per allocated area

**INV-404-GEOMETRY:** A compact command surface must retain legible content,
truthful hit geometry, and complete operations through the existing measurement
and layout owners. Compactness must not be obtained by falsifying geometry.

Density can improve through shorter meaningful labels, grouping, removal of
redundant framing, shared surfaces, appropriate editor widths, and careful use
of local context. It must not depend on illegible text, tiny invented hit areas,
overlapping controls, clipped required values, or a bitmap scaled to resemble
a smaller live interface.

There is no universal pixel size for all command surfaces. Actual component
metrics, font metrics, icon metrics, theme configuration, constraints, and
supported display scale determine geometry. Existing specific numeric component
contracts remain exact within their scope.

### 15.2 Measurement and alignment

Labels and values must use their actual admitted text shaping and metrics.
Related controls should align through their canonical baseline and content
geometry. Per-caption paint offsets and manual glyph-position corrections are
not a composition mechanism.

A shared visual height must be achievable through ordinary constraints and
admitted component metrics. It must not make an editor paint taller than its
allocated hit box or force a passive readout to adopt a different control's
typography policy.

Theme changes that alter measurements must invalidate layout/text through the
existing owner. Pure color, hover, selection, and other metric-stable changes
must use their correct paint/composition invalidation.

### 15.3 Explicit fit and overflow policy

**INV-404-OVERFLOW:** Every constrained command composition must have an
explicit policy for insufficient space. Required operations and values must
remain reachable through that policy without changing their meaning.

The product may choose an admitted combination of wrapping, scrolling,
group collapse, command overflow, label adaptation, or a different responsive
arrangement. The choice belongs to the composition and actual component
capabilities. This SPEC does not assume a generic overflow manager exists.

The policy must define:

1. which groups retain their relative order and recognizable location;
2. which content can wrap or shorten and which values must remain intact;
3. how the user discovers operations moved out of the immediate strip;
4. how a focused editor, open popup, or active gesture is handled;
5. how the ordinary arrangement returns when space becomes sufficient.

No universal priority list is imposed. If priorities are needed, the product
declares them explicitly rather than deriving them from button width, label,
usage guesses, or source registration order.

### 15.4 Preserve semantics in an overflow representation

A discrete action moved into a menu must reach the same operation owner with
the correct target and availability. Its shortcut hint, when present, must
derive from the existing shortcut authority.

A value editor cannot be replaced with a menu command that silently applies a
default value. An editor or complex control may move into another admitted
surface only if that surface preserves its actual value, transaction, input,
and lifetime contracts. Otherwise the composition must use a supported fit or
scroll arrangement that keeps the control operable.

Separators and group labels must not become orphaned at an overflow boundary.
A collapsed group's access control must identify the group or operations it
actually reveals. An overflow menu must not claim to include commands that
the current owner has not supplied.

### 15.5 Extreme constraints and empty compositions

At the supported minimum size, the composition must remain finite and obey
its actual constraints. When all content cannot be simultaneously visible,
the declared access mechanism must remain reachable.

An empty command group must not leave a decorative shell solely to satisfy a
template. A deliberately reserved contextual slot may remain when its stable
allocation serves the task; its neutral appearance must not imply missing or
loading commands unless that is the actual state.

An empty document, no current selection, one item, many items, long labels,
and large readout values must all have intentional presentations when those
states are admitted by the application.

### 15.6 Space, scale, and input are separate

Changing available width does not by itself authorize a different interaction
model. A narrow surface is not proof of touch input, and a wide surface is not
proof of a mouse. The existing admitted device and interaction policy remain
authoritative.

Display scaling must preserve the relationship between paint, hit regions,
clipping, and text measurement through the established geometry path. This
SPEC introduces no alternate coordinate system or per-toolbar scale transform.

## 16. Context transitions and lifetime

### 16.1 Coherent context publication

**INV-404-CONTEXT:** A command surface must present a coherent current
projection of its actual owner context. It must not combine one document's
label, another document's values, and an old selection's activation target.

Context changes enter through existing application or component update
mechanisms. The composition may retain owned immutable values needed for its
projection. It must not retain peer widget references, phase-scoped borrows,
or a second mutable application model.

The exact point at which a command or edit binds its target remains defined
by that operation's legitimate owner. A new exposure must preserve that point.
This SPEC does not replace an established snapshot-target context menu with a
live-selection command, or give a live view control a frozen document target.

Once an interaction or operation has acquired a qualified target under that
contract, a later context change must not silently retarget it. Fresh
interaction may use the new current context after normal qualification.

### 16.2 Ordinary transition cases

| Transition | Required composition behavior |
|---|---|
| No selection to a valid selection | Present the current contextual actions and state through their ordinary owner path |
| One selection to several | Use the actual target-set semantics; do not silently operate on the first or visible subset |
| Selection changes while a menu is open | Preserve or retire the existing qualified menu session according to its owner; never substitute a new set behind unchanged session meaning |
| Document changes while an editor has a draft | Preserve and settle the draft through its existing transaction owner; do not transfer it to the new document |
| Active tool changes | Update its options and selected-tool projection; preserve the tool owner's actual parameter persistence |
| Command becomes disabled during a press | Retire the pending activation through existing availability/lifecycle machinery; no late execution after re-enable |
| Pane is removed or replaced | Retire the old mount's input and sidecars; do not bind old input to its replacement |
| Overlay or modal takes precedence | Respect the existing domain/overlay suspension and input boundary |
| Theme changes during an operation | Preserve semantic and interaction ownership; re-resolve the necessary appearance and metrics |
| Window or domain becomes inactive | Project the actual inactive/suspended facts; do not display remembered capture as current authority |

These requirements are applied through the existing owners. They do not add
a toolbar session manager, rollback service, context bus, or global selection
registry.

### 16.3 Draft and transaction preservation

**INV-404-DRAFT:** Recomposition, hiding, overflow, or removal of a command
surface must not itself commit, cancel, discard, normalize, or transfer an
application draft.

The actual transaction contract determines settlement. An existing accepted
commit-on-leave or explicit cancellation policy remains valid when that policy
genuinely governs the operation. Composition must not manufacture such a policy
to simplify control replacement.

If the same semantic owner remains live, changes that can be expressed through
ordinary value/appearance updates must not rebuild the entire working tree and
lose caret, selection, scroll, draft, or view state.

When structural replacement is genuinely required, the owning application
retains the domain state it is responsible for and uses the existing mount
lifecycle. A new mount must not inherit stale framework capture or unconsumed
input from the old mount.

### 16.4 Transient surface dismissal

Closing a contextual or floating surface means only what its declared owner
contract says it means. It must not implicitly close a document, cancel an
unrelated form, clear selection, or dismiss an underlying modal.

Structural Escape, popup Capture release, overlay dismissal, and adopted
residual semantic operations retain their existing priority and once-only
behavior. The generic composition must not intercept Escape to flatten those
distinct transitions into one close-all operation.

Outside-click handling must preserve the actual overlay contract. A click
consumed to dismiss the current surface must not additionally activate the
newly exposed command beneath it.

### 16.5 Retained identity

Surviving controls must retain their ordinary mounted identity across
appearance-only and value-only updates. Reordering or relocating a visual
projection does not justify cloning an interaction owner.

This is not a requirement to keep every hidden contextual widget mounted
forever. Real topology changes use the existing lifecycle, and their domain
state remains with the legitimate owner. Retained visual fragments and input
sidecars must not outlive their current mount eligibility.

## 17. Artistic freedom, material, and motion

### 17.1 No universal aesthetic ceiling

**INV-404-FREEDOM:** The framework and its applications may select expressive
appearances within admitted capabilities and existing semantic contracts.
This SPEC must not be used to impose a universal visual genre.

Square or rounded contours, flat or dimensional surfaces, quiet or saturated
color, gradients, shadows, glow, texture, and motion are neither universally
required nor universally prohibited here. A material's usefulness depends on
the actual composition and its truthful state projection.

The default family must itself be coherent and deliberately crafted. An
application must not need a custom skin to repair a deficient default.
Application skinning remains independently permitted through the existing
appearance contract; it does not depend on unrelated default-family work.
A refined default is not a restriction on lawful application identity.

Existing exact component recipes remain scoped requirements. This permission
does not silently change MenuBar title chrome, readout typography, editor
baselines, disabled-content roles, or a selected Button material contract.

### 17.2 Configuration is not capability

A requested effect must use the actual admitted renderer/material path and
resource lifetime. A design sketch, theme field, or generic word such as
"glass" or "shadow" is not proof that the capability exists.

Unsupported effects must follow the existing appearance owner's declared
fallback or explicit unresolved-result contract. They must not be silently
ignored, simulated through an unrelated subsystem, or implemented by escaping
clipping and surface ownership.

This SPEC grants no generic transform graph, backdrop engine, group-opacity
runtime, arbitrary appearance shader program, or historical-widget retention.
It also places no ban on those capabilities when they have their own adopted
contracts and verified implementation.

### 17.3 Motion communicates an actual transition

**INV-404-MOTION:** Motion in chrome must remain a visual projection of an
authorized state transition or explicitly owned continuing effect. It must not
determine operation acceptance, semantic state, input authority, or layout.

Finite state feedback, material response, selection emphasis, and contextual
appearance can use the existing Timeline and component appearance paths when
admitted. No mandatory zero-duration rule or compulsory animation is introduced.

Required current state cues must be identifiable at the next admitted paint
under their existing contracts. An animation must not delay the only current
Capture cue, show an old target as still active, or display execution success
before the operation owner establishes success.

Geometry transitions remain subject to HAL-145/147. Canonical layout and hit
testing retain their existing authority; a toolbar must not move hit regions
according to decorative interpolation. A transition that cannot preserve its
actual interaction contract must use a conforming admitted treatment rather
than invent a second input geometry.

### 17.4 Lifetime and idle behavior

Timeline handles and presentation resources need their existing identifiable
owners. Superseded, cancelled, retired, and unmounted effects must release
their continuing demand through those owners.

An intentionally repeating admitted effect remains explicit work. A static
toolbar, visible status row, mounted contextual slot, or idle data receiver
does not by itself justify continuous painting or a private timer.

Performance claims must be established on the actual rendering path and
workload. The number of visible borders, a particular radius, or absence of
animation is not by itself evidence of performance or correctness.

## 18. Input, focus, and descriptive semantics

### 18.1 Existing input policy applies

**INV-404-INPUT:** Command composition must use the existing routed control
operations and the application's actual interaction policy. It must not add
a toolbar-specific keyboard mode or raw-input bypass.

Ordinary pointer activation, cancellation, key-repeat handling, capture entry,
and release remain governed by their component and framework owners. A custom
icon drawn inside a strip is not permission to hand-code a second version of
Button interaction.

The composition must preserve working keyboard paths where the actual selected
policy admits them. PointerDriven must retain its specified boundary; a
keyboard-parity claim must not silently change that policy or claim navigation
that the actual configuration intentionally excludes.

### 18.2 Grouping and focus topology

A visual group does not automatically become a focus scope, roving-focus
composite, or keyboard Capture owner. Existing controls retain their declared
interaction categories and the framework retains traversal authority.

If the composition needs a genuine composite control with different navigation
semantics, that behavior must be established at its proper owner. Adding
visual segmentation alone does not establish such a composite.

Persistent control placement must not be obtained by suppressing normal focus
settlement on disable or removal. Focus relocation follows the existing live
mount and scope rules, without heuristic restoration or automatic recapture.

### 18.3 Descriptive names and shortcuts

Control labels, icon descriptions where supported, and group names must describe
the actual operation or value. A tooltip, shortcut hint, or accessible name
must not promise an action that the current control cannot perform.

Shortcut displays must project the existing binding authority. No toolbar or
overflow menu may maintain an independent shortcut assignment merely to print
its hint.

The composition must preserve the semantic unity of a control and its owned
label. It must not create a second focusable label, duplicate activation, or
contradict the actual enabled/selected state through descriptive metadata.

This document defines no new platform accessibility bridge and makes no claim
of screen-reader conformance. Where existing semantic metadata is available,
its facts must remain consistent with the real control. Capability and platform
verification remain separate from visual review.

## 19. Layout, phase, and retained-publication integration

### 19.1 One normal composition path

**INV-404-PHASES:** Chrome uses the ordinary retained WidgetTree, lawful
application/update boundaries, layout, paint, and scene composition. It must
not introduce a hidden UI tree or a parallel execution path.

| Boundary | Allowed responsibility | Authority that must remain elsewhere |
|---|---|---|
| Application/domain update | Decide the actual product context and project owned values/intents | Framework focus/capture, raw geometry, renderer execution |
| Existing deferred mutation | Apply admitted structural and availability changes after required qualification | Paint-time repair and reentrant input |
| Widget update | Consume authorized values and update owned presentation state | A peer widget's model or another domain's state |
| Layout | Measure and allocate real chrome/content geometry | Command execution, draft settlement, capture decisions |
| Paint and retained composition | Consume coherent facts, resolved appearance, and completed geometry | Semantic mutation, new widget construction, independent time advancement |
| Rendering and presentation | Execute the admitted immutable scene through existing owners | Application commands, selection, context, or focus decisions |

This table summarizes responsibility. It does not redefine the Constitution's
frame order or add another update/layout pass.

### 19.2 Invalidation follows the actual effect

**INV-404-RETAINED:** A chrome change must invalidate the affected projection
and its required composition dependencies through HAL-354. It must not use a
whole-screen rebuild or layout invalidation as a generic repaint signal.

A color, selected treatment, enabled foreground, or label/readout replacement
is paint-only when the existing owner establishes that size, child geometry,
constraints, scroll extent, and tree structure remain valid. Changed text
still requires the corresponding text shaping and paint-resource updates
through their existing owners.

If new content or metrics may change measurement, wrapping, allocation, or
another layout dependency and the owner has not established continued
validity, the update requires layout-and-paint. Actual changes to those
layout dependencies follow the same path. The composition must not infer
layout stability from string length or the previous paint output.

An equal owner value or equal appearance request must not produce unnecessary
scene replacement. A changed context must nevertheless invalidate every
dependent visible value and sidecar required to prevent stale projection.

### 19.3 Clipping, ordering, and sidecars

Local chrome must remain in its actual clip, scroll, surface, and composition
scope. Decorative coverage cannot pop an ancestor clip, move to a global
maximum Z, or acquire an interactive overlay merely to remain visible.

Required layering must use the admitted ordering of the actual renderer path.
Incidental paint call order or equal-Z cross-pipeline assumptions must not be
used to establish a control's face, seam, label, and focus relationship.

Actual interactive overlays retain their separate input and composition
contracts. Decoration that resembles an overlay remains paint only and gains
no hit region, focus target, tooltip trigger, or capture.

Retained sidecars must match the current live control and its qualified geometry.
Removing or replacing a contextual strip must retire its obsolete hit and
tooltip registrations together with the old projection through the existing
owners. No stale floating control may remain clickable after its owner ends.

### 19.4 No new general infrastructure from this vocabulary

The descriptive axes and surface families require no new global context
registry, toolbar manager, docking runtime, universal shell builder, automatic
layout scorer, density engine, or general cross-widget authority service.

A concrete reusable mechanism may be designed when a requested capability
requires one and existing owners cannot express it. Its scope must arise from
that actual requirement and inspected gap. Naming a visual pattern in this
SPEC is not sufficient justification for new infrastructure.

## 20. Source grounding and reuse boundaries

### 20.1 Inspected implementation facts

The following observations describe the source baseline named in the header.
They identify existing reuse points and limits; they are not claims of complete
conformance to this new SPEC.

| Inspected source | Observed fact | Consequence for this contract |
|---|---|---|
| [Widget inventory](../../src/widgets/mod.rs) | The module surface includes existing layout, panel, group, menu, tab, editor, selector, readout, tooltip, and split-pane families | Compose existing capabilities before proposing another family |
| [Action definitions and registry](../../src/runtime/actions.rs) | `Action` carries identity, metadata, optional shortcut, scope, and handler; current `ActionScope` variants are Global, Screen, and Widget | The composition scope vocabulary does not pretend that document/tool/selection enums already exist |
| [ActionRegistry](../../src/runtime/actions.rs) | The current registry holds registered actions and the existing binding registry | No toolbar-local action or shortcut registry is justified by this SPEC |
| [TabBar](../../src/widgets/tab_bar.rs) | Tabs have stable `TabId` values, labels and enabled facts; active identity is supplied externally; selection goes to the existing sink | Preserve selection/content separation while improving visual structure |
| [TabBar layout and input](../../src/widgets/tab_bar.rs) | The current strip measures labels, uses its own allocated geometry, tracks horizontal scrolling and an internal focus index | No new document manager, close/reorder semantics, or overflow mode is established by its visual treatment |
| [TabBar paint](../../src/widgets/tab_bar.rs) | The current painter emits a background for every tab, a bottom active indicator, and a separate eligible focus treatment | The visual complaint must not be misreported as literal absence of all inactive-tab painting |

The inventory does not expose a generic Toolbar or Dock widget under those
names. This observation is limited to the inspected module surface; it is not
a repository-wide absence proof or a reason to create a manager. The family
names in section 7 remain composition vocabulary.

The current TabBar paint can still fail the desired perceptual distinction
when neighboring resting surfaces visually merge. A readable inactive-tab
requirement is therefore an appearance-quality obligation, not a claim that
the source paints only the active tab.

### 20.2 Existing ownership is the starting point

| Needed result | Existing owner to inspect/use | Forbidden shortcut |
|---|---|---|
| A row or rail of controls | Ordinary layout and actual control widgets | A second immediate UI tree or a painted screenshot |
| Pane framing and local bands | Existing container/panel/section/layout composition | Reconstructing child rects from paint-time offsets |
| A real resize division | Existing SplitPane and its admitted input/layout policy | A decorative line plus application-owned drag geometry |
| An action menu | Existing DropdownMenu, menu surface, and semantic sink/owner | A ComboBox storing the last command as its value |
| Application main menu | Existing MenuModel/MenuHost/MenuBar path | Generic buttons with a private command map |
| View selection tabs | Existing TabBar plus the external content owner | TabBar mounting and owning documents |
| Tool values and options | Existing typed selectors/editors and explicit owner values | Cross-widget field access or callback-driven peer mutation |
| Compact status information | Existing applicable readout family | Repainting a readout as fake active buttons or overriding its internal geometry |
| Descriptive hover help | Existing noninteractive tooltip path | Interactive command content hidden in a tooltip |
| State feedback | Existing appearance, Timeline, and retained invalidation | Per-toolbar clocks, polling, or paint-time mutation |

Reuse does not mean that every required visual configuration is already exposed
as a current API. A future concrete implementation must inspect the exact
component interface and, when needed, add the smallest owner-correct admitted
extension. It must not publish pseudocode constructors as available features
or declare support from a specification alone.

### 20.3 Default family and application responsibility

Framework work owns the correctness and craft of reusable controls: their
admitted appearance configuration, geometry, state projection, and interaction
behavior. Application work owns the selected arrangement, contextual grouping,
domain targets, and task-specific visual hierarchy.

A deficient reusable control must not be repaired in every application by
adding duplicate labels, overlay borders, raw event handlers, or private input
geometry. A deficient application composition must not be used to impose a new
universal widget behavior on unrelated applications.

## 21. Conformance and acceptance

### 21.1 Scope of a conformance claim

A concrete implementation must identify the surfaces, controls, contexts,
themes, targets, and supported sizes for which it claims conformance. The claim
must be bounded by the actual changed behavior and the available evidence.

Source review establishes owner and phase correctness. Routed behavior checks
establish operation semantics. Actual rendered output establishes geometric
and visual facts for the tested path. Product-owner review establishes
subjective visual acceptance. These are separate observations.

A mockup can express direction. A passing test can establish a mechanical
property. Neither by itself proves the complete quality of a running working
surface. Conversely, attractive pixels do not establish command targeting,
draft preservation, or input lifecycle correctness.

The scenarios below are applied to the capabilities actually changed or
claimed. They do not require re-running unrelated suites, implementing every
surface family, or adding a new public test/diagnostic subsystem.

### 21.2 Composition and optical acceptance

| ID | Scenario | Required observable result |
|---|---|---|
| C01 | Inspect the surface at rest without hovering each item | Actual control units, editors, selectors, and passive information are understandable from the complete composition |
| C02 | Compare active and inactive tabs | Inactive alternatives remain perceptible tab units; active selection and eligible focus remain distinct |
| C03 | Inspect persistent and contextual command groups together | Their purpose and target relationships are clear; context changes do not scramble the persistent group |
| C04 | Inspect the upper working area | Included bands carry useful identity, operations, options, or state; no empty header is required merely by a template |
| C05 | Inspect local pane controls with more than one pane visible | The intended pane/view/document target is clear without a guessed global current pane |
| C06 | Inspect a connected mixed-control group | Contours, seams, labels, baselines, and spacing form a coherent group while each real control keeps its role |
| C07 | Compare disabled, secondary, passive, and read-only content | The states remain distinguishable and required values remain legible under the actual component recipes |
| C08 | Inspect a selected tool while another is hovered or focused | Durable selection remains identifiable; hover and navigation do not fabricate a new selected tool |
| C09 | Inspect normal and constrained allocation | Text, icons, editors, and command access obey real constraints without paint/input mismatch |
| C10 | Inspect the declared default family and light/dark or custom skins | Evaluate each claimed appearance independently; required distinctions survive actual backgrounds and simultaneous states, and material choice does not change semantics |
| C11 | Inspect a floating command surface | Its anchor and context are clear; its controls are real, and it does not pretend to be a passive tooltip |
| C12 | Inspect the chosen application compositions as a set | A claim of general compositional range is demonstrated by materially different task arrangements, not repeated shell geometry with changed content |

Optical review must use the actual supported rendering path and intended scale.
Magnified mockups or crops alone do not establish the usability of the complete
working area. No arbitrary subjective score is introduced by this SPEC.

### 21.3 Behavioral acceptance

| ID | Scenario | Required observable result |
|---|---|---|
| B01 | Invoke the same operation from two admitted exposures | Each invocation reaches the same legitimate operation owner once, with its correctly qualified target |
| B02 | Change only availability of a persistent command | It stays in its declared place; disabled input is inert through the real policy |
| B03 | Move from no selection to one and several selected objects | Contextual projection and operation targets follow the existing owner; no invented first-item or visible-only subset |
| B04 | Change target while a contextual menu/session is active | Its established target-binding contract is preserved or the session is retired; no silent substitution |
| B05 | Disable or replace a target during an armed press | The old activation is cancelled/retired by the existing owner; a late release cannot activate a successor |
| B06 | Move focus into chrome before invoking a document operation | The operation retains its explicit document context; toolbar focus does not become an accidental document target |
| B07 | Edit a tool option, then change context or available space | Existing draft and commit/cancel semantics survive; recomposition does not invent a commit or discard |
| B08 | Re-select the active tab or hover another tab | Existing no-op and explicit-selection semantics remain intact |
| B09 | Open and dismiss a command menu | Exactly the admitted action is emitted on selection; dismissal emits none and respects structural input precedence |
| B10 | Use a read-only editor embedded in a strip | Admitted reading/selection/Copy remains available and mutation stays denied |
| B11 | Invoke a control with a single visual trigger split by a seam | The actual single-trigger behavior remains; no second action appears from its decorative part |
| B12 | Use the surface under each interaction policy claimed by the implementation | Navigation, activation, Capture, and pointer behavior match that actual policy without a toolbar-specific bypass |
| B13 | Resize until a command moves into its admitted overflow access | Operation identity, availability, target, and shortcut authority remain correct |
| B14 | Resize while an editor or popup is active | The actual owner settles the operation lawfully; no draft loss, input replay, or stale clickable surface |
| B15 | Remove a pane or change screens | Old mount sessions, retained fragments, and sidecars retire; another instance cannot receive their delayed input |
| B16 | Close a floating/contextual surface over actionable content | Dismissal follows its real contract without accidental click-through or unrelated document cancellation |

The owning test layer must exercise the production route necessary for the
claim. Calling a final handler directly cannot prove pointer cancellation,
modal precedence, current focus, or qualified target delivery.

### 21.4 Geometry, retention, and lifecycle acceptance

| ID | Scenario | Required observable result |
|---|---|---|
| R01 | Hover, press, select, or disable with unchanged metrics | Canonical allocation remains valid; only required paint/composition changes occur |
| R02 | Replace a label; change typography, label length, scale, or wrapping | Owner-qualified stable layout remains paint-only with refreshed text; changes that may affect layout trigger the existing measurement/layout path, with coherent paint, hit, clipping, and required text |
| R03 | Publish an equal value or appearance state | No unnecessary rebuild or continuing render demand is introduced |
| R04 | Change one local command or readout | The changed owner and dependent composition invalidate; unrelated local fragments remain reusable |
| R05 | Settle or cancel an admitted animation | Current cues are truthful, old owner effects retire, and unused continuing demand ends |
| R06 | Replace theme during a live editing/selection state | Appearance and actual metrics update while semantic values, identities, and valid interaction ownership remain intact |
| R07 | Repeatedly show and retire contextual chrome | Mount/resource/sidecar lifetime remains bounded; no accumulating hidden controls or stale hit targets |
| R08 | Leave a static working surface idle | Its mere presence does not produce layout, paint, scene replacement, or anonymous frame demand |

Where a visual effect is intentionally continuous, R08 applies to the settled
parts and to the period after that effect ends. It does not silently prohibit
explicitly admitted repeating animation.

### 21.5 Adversarial state combinations

Review must include the reachable combinations most likely to conceal an owner
or presentation error: selected plus hover; error plus Capture; disabled after
press; read-only during editing; a context change while a popup is open; and
the disappearance of the current pane or target.

The exact set follows the changed control and scope. No exhaustive Cartesian
product of unrelated states is required. Existing valid evidence may be reused
when its source and relevant behavior remain unchanged.

### 21.6 Completion of a concrete future implementation

A future implementation is complete only when its requested surfaces actually
work, the changed requirements above are satisfied at their real owners, the
appropriate visual evidence exists, and the declared remaining limitations
are truthful.

Compilation alone, a newly named widget, a completed diagram, a task dispatch,
or a specification commit is not implementation completion. Subjective visual
approval must not be claimed on the product owner's behalf.

## 22. Composition examples

This section is explanatory. It illustrates how the same vocabulary can serve
different tasks. It does not prescribe new product features or fixed layouts.

### 22.1 Document work

A document-oriented application can combine a compact document selector with
a persistent group of common document operations and a separate contextual
group. A document-specific status region can expose the real modified or
operation state. An inspector is useful only when the task actually requires
one; the document remains the principal working surface.

When document selection changes, the common group stays recognizable and the
new owner supplies its values and availability. The toolbar does not inherit
the former document's draft or undo state. TabBar remains the selector, while
the application or existing content-switching owner controls the views.

### 22.2 Canvas work

A canvas-oriented application can use a tool palette along one edge, an
allocated tool-options region, view controls near the canvas, and a compact
local status region. This composition need not contain a left navigation tree
or a global inspector.

The selected tool is visibly latched. The options reflect the tool's actual
parameter owner. Fit, zoom, and orientation belong to the view. A selection
command surface can be fixed or floating according to the actual product
design without changing the selection command's semantic owner.

### 22.3 Table or analysis work

A data-oriented application can give the main table a local header with its
actual filter/search and a clearly scoped group of operations. It can keep
summary readouts nearby and expose selection actions only when their context
exists. An auxiliary pane may show an explicitly selected object.

The table, filter owner, command target set, and auxiliary content keep their
existing ownership. Hidden-by-filter objects must follow the actual operation
contract; their treatment cannot be guessed from visible rows.

### 22.4 Timeline or transport work

A temporal working area can place an admitted transport or navigation group
near a time readout and range controls, with local controls on individual
tracks or panes. That arrangement can favor horizontal continuity and a large
working surface instead of a generic two-sidebar shell.

Play, stop, record, range selection, and view navigation are distinct semantic
operations when they exist. Their visual proximity does not merge them into
one toolbar-owned state machine or authorize a new global Space handler.

### 22.5 Forms and small utilities

A form or small utility can have little chrome. A compact identity/context
area, the actual fields, and an owner-defined transaction row may be sufficient.
It need not acquire a menubar, tab strip, tool palette, or persistent status
bar solely to appear desktop-like.

Its controls should still feel deliberately made. The same requirements for
owned labels, complete states, geometry, drafts, and truthful actions apply
without expanding the interface into a workbench.

## 23. Explicit prohibitions

The following summarize the forbidden failure modes within this contract.
They do not replace the detailed obligations in the preceding sections.

| ID | Forbidden behavior | Governing sections |
|---|---|---|
| FORBID-404-SHELL | Treating one header/tree/content/inspector composition as the mandatory framework shell | 1, 6 |
| FORBID-404-AXIS-COUPLING | Inferring scope, persistence, placement, or presentation from another axis | 4 |
| FORBID-404-SHADOW-OWNER | A toolbar-local command, shortcut, selection, context, focus, or application-state authority duplicating an existing owner | 5, 18, 19 |
| FORBID-404-RETARGET | Redirecting qualified old input or a bound operation to a replacement context or mount | 5, 9, 16 |
| FORBID-404-DISABLED-REMOVAL | Removing a declared persistent exposure solely because its operation becomes temporarily unavailable | 9 |
| FORBID-404-FAKE-AFFORDANCE | Cues promising move, dock, resize, split action, disclosure, or activation with no actual admitted operation | 10, 13, 14 |
| FORBID-404-HOVER-ONLY-DISCOVERY | Making the existence of the working command surface discoverable only by probing invisible hover targets | 10 |
| FORBID-404-STATE-INFERENCE | Deriving semantic selection, availability, capture, or completion from paint or animation | 5, 11, 17 |
| FORBID-404-TAB-OWNERSHIP | Turning visual tab improvements into implicit document/content ownership or unadmitted close/reorder behavior | 12 |
| FORBID-404-CONTROL-SUBSTITUTION | Replacing a value editor or selector with a different semantic control solely for compact uniform appearance | 14, 15 |
| FORBID-404-DRAFT-LOSS | Committing, discarding, transferring, or cancelling drafts solely because chrome is recomposed | 16 |
| FORBID-404-INPUT-BYPASS | New raw key/pointer handling, fake focus, private capture, or tooltip actions outside the existing owner contract | 7, 18 |
| FORBID-404-GEOMETRY-REPAIR | Paint-time layout correction, fake hit boxes, manual scroll compensation, or a parallel geometry writer | 13, 15, 19 |
| FORBID-404-AESTHETIC-DOGMA | Universal zero radius, no shadow/gradient/glow, fixed tiny metrics, or no-animation rules inferred from this SPEC | 2, 17 |
| FORBID-404-CAPABILITY-CLAIM | Treating a named pattern, design image, Draft, or Proposed document as implemented capability | 2, 17, 20 |
| FORBID-404-IDLE-WORK | Continuing layout, paint, polling, or timer-driven animation solely because static chrome is mounted | 17, 19 |
| FORBID-404-STALE-PROJECTION | Retaining obsolete context, hit sidecars, ownership cues, or fragments after their qualifying owner changes | 16, 19 |

## 24. Traceability and constitutional consistency

### 24.1 The six accepted decisions

| Accepted decision | Normative realization | Main acceptance evidence |
|---|---|---|
| Mechanical affordance | Role-specific resting structure, pressed/latched distinction, truthful cues, complete inactive tabs; sections 10-12 | C01, C02, C06-C08; B08, B11 |
| Spatial predictability | Stable persistent groups, separate availability and presence, explicit resizing and live-target rules; sections 9, 15-16 | C03, C09; B02, B05, B13-B15 |
| Command scope | Explicit semantic owner, target qualification, operation reuse, view/document distinction; sections 4-5, 7 | C05; B01, B03-B07 |
| Intermediate chrome | Pane headers, local strips, groups, status, and view controls as useful compositions; sections 6-7, 13-14 | C04-C06, C11-C12 |
| Artistic freedom | Admitted materials and motion without universal genre rules; exact component contracts preserved; section 17 | C10; R05-R06 |
| Independent dimensions | Scope / Placement / Persistence / Presentation kept orthogonal and separate from state and interaction kind; section 4 | Source/composition review; C03, C05, C11; B02, B06 |

### 24.2 Constitutional consistency

| Constitutional concern | Preservation in this SPEC |
|---|---|
| Single semantic owner | Hosts project values and invoke existing owners; no duplicate command or context service |
| Single retained widget tree | Real controls and ordinary layout compose chrome; paint does not create interactive subtrees |
| Stable qualified identity | Surviving mounts retain identity; old input and sidecars cannot bind to replacements |
| Phase isolation | Structural/availability changes use legal mutation boundaries; layout and paint consume authorized inputs |
| Pure presentation | Material and motion do not decide selection, availability, focus, capture, command acceptance, or draft settlement |
| Engine sovereignty | Existing input, layout, clipping, ordering, time, cadence, and renderer owners remain authoritative |
| Platform boundary | Native main-menu projection remains scoped to HAL-333; no operating-system semantic shortcut is introduced |
| Explicit capability and status | Draft/Proposed documents are not adopted by reference; runtime and visual claims require actual evidence |

No constitutional amendment is required or made. A future implementation that
cannot satisfy these boundaries must resolve the actual owner-specific gap;
it must not reinterpret this composition contract as constitutional permission.

## 25. Implementation disposition

The adopted result is this complete composition and presentation contract.
Its publication does not establish that the current default family or any
existing example or application has been redesigned or visually accepted
under it.

The inspected existing source supplies reusable owners and concrete limits.
No new command-surface API or implementation unit is selected merely by naming
the families. Concrete follow-up work must retain the requested application
objective, select the actual affected owners, and verify its observable result
under section 21 without weakening existing functionality.

Documentation acceptance consists of coherent authority and status, complete
coverage of the six decisions, valid references, explicit owner boundaries,
and reviewable acceptance criteria. Runtime correctness, actual rendered
quality, and final product visual approval remain separately evidenced facts.

## Action System completion relationship — 2026-12-01

**Status: Adopted / Binding clarification.** Section 5's existing
ownership and one-operation/multiple-exposure rules remain controlling.
The completed semantic admission, availability publication, target
qualification and execution contracts are owned by HAL-020A/B/C/D.
The dated managed-action extension of HAL-333 qualifies section 5.2's
app-only menu restriction for enrolled requests, not for engine IDs or
arbitrary domain access. A command surface can use these actual managed
capabilities when implemented; it does not gain a separate action,
state, target or gesture owner. Section 20's source observations remain
historical baseline evidence, not a claim that the completion exists.
No Toolbar implementation or new product semantics is adopted by
this cross-reference.

## Concrete Toolbar component — 2026-12-01

**Status: Adopted / Binding extension.**
[SPEC-HAL-405](SPEC-HAL-405-Toolbar-and-Tool-Groups.md) establishes the
ordinary retained Toolbar and ToolGroup component, its actual tree
construction, grouped layout, Scroll/Wrap constrained-space policies,
Theme appearance and concrete consumer acceptance. This extends
the earlier composition vocabulary into a real widget contract.
HAL-404's semantic scope, placement, persistence, presentation,
mechanical affordance and lifetime laws remain controlling.
HAL-020A/B/C/D continue to own enrolled command admission, shared
availability and execution. This extension adds no toolbar-local
action or value owner, docking runtime or arbitrary widget-to-menu
conversion. The source observations in section 20 remain historical;
design adoption is not implementation evidence.

## Desktop chrome and workspace draft family — 2026-12-12

**Status: Family reference; authority is per specification.** All five were
registered as Draft on 2026-12-12. Adopted scope is stated in each specification
and the scoped extensions below. Registration and adoption do not establish
API availability or implementation conformance.

The intended result is an application-composed compact working window with its
own menus, command surfaces, document and view navigation, selectors, and
status controls. A developer configures each part locally; a user customizes
the offered bars and recalls a named arrangement of the working area. The
names identify roles and recipes, not five new widget families. Domain state,
action resolution, component lifetime, and saved presentation preferences
remain with their existing owners.

| Specification | Proposed scope | Existing owners retained |
| --- | --- | --- |
| [HAL-419](SPEC-HAL-419-Command-Composition.md) | ApplicationMenu, PinnedCommands, TabbedCommandBar, GroupDetails, SplitAction | Main-menu host, menu surfaces, Toolbar, ordinary controls, action system |
| [HAL-420](SPEC-HAL-420-Tab-Strip-Composition.md) | Tab presentation, axes, DocumentTabs, ViewTabs, tabbed ToolPalette | TabBar selection, retained mounting, focus, scroll and external content owners |
| [HAL-421](SPEC-HAL-421-Choice-Presentation-and-Associated-Actions.md) | ChoiceItemPresentation and ChoiceActionPopover | ComboBox, OptionId, anchored Popover, ordinary controls and qualified actions |
| [HAL-422](SPEC-HAL-422-Status-Regions-and-Bar-Customization.md) | StatusBar and local BarCustomization | Readouts, controls, authored item catalog and application-owned preferences |
| [HAL-423](SPEC-HAL-423-Workspace-Presets.md) | Named arrangement capture and prepared apply | Application state, bar preferences, settled SplitPane preferences and placement |

HAL-002, HAL-020/A-D, this SPEC, and the applicable component contracts remain
controlling. HAL-405 remains the ordinary Toolbar owner and HAL-333 the main-menu
host owner. Draft references do not adopt docking, document recovery, another
workspace runtime, or a new focus profile.

### Integrated qualification target

The proposed family is qualified through one ordinary records workspace in the
native primary base Screen profile admitted by HAL-415 section 7. It has two
independently opened working items, two views within one item, shared and
item-local command groups, a selector with several status marks, and a status
region. It offers two named arrangements. An unsaved change in one item must
survive switching views, applying a record action, customizing a bar, and
switching arrangements.

Commands address their intended instance, open items and unsaved changes
survive presentation changes, and required controls remain reachable in a
narrow allocation. Disconnected widget samples do not establish this combined
composition claim.

The dependency order is the tab and choice primitives, ordinary command and
status compositions, then customization and preset replay. Use existing
widgets whenever a witness needs no new behavior. Tab-to-content visual
attachment retains its separately admitted shared-edge owner; this family
does not replace that contract. No runtime qualification is asserted by this
registration.

## Tab-strip composition adoption — 2026-12-12

**Status: Binding, narrowly extends section 12.3.** Adopt HAL-420 sections
1–5 for the complete retained records-workspace tab consumer. The former
withholding of document dirty/Close presentation is superseded only by
that contract. TabBar remains the single selection primitive; the
composition supplies ordinary Close Buttons and one ScrollArea.
Application owners retain document identity, dirty/Close policy,
content, drafts and replacement selection.

Checked entries, both axes, identity-preserving roving, prepared Close
membership, direct-child ordering, current semantic item descriptions
and the existing qualified navigation/reveal path form this unit.
Its native records witness also keeps view, command and palette
selection separate using ordinary controls. No document service,
docking, session recovery or other member of the draft family is
adopted by reference. Existing horizontal shared-surface attachment
keeps its separate owner. Adoption does not certify implementation.

## Command composition adoption — 2026-12-12

**Status: Binding, scoped continuation of the desktop-chrome family.** Adopt
HAL-419 revision 3 sections 1–9 for the complete connected records-workspace
command unit. Existing action providers, qualified current subjects, main-menu
host, Toolbar/ToolbarGroup, ordinary Button/DropdownMenu/ComboBox/TabBar and
HAL-415 section 7 Popover retain their owners. HAL-419 defines only the missing
Button content policy, bounded sealed Toolbar recipes and explicit application
composition/qualification. Pinned mounts persist across record/category changes;
category notes remain bound to their captured category.

HAL-420 remains accepted at its own source boundary. This adoption does not
assert implementation, alter existing defaults or adopt HAL-421 through
HAL-423 by reference. Future customization and presets retain separate
application ownership and explicit adoption. No second command engine,
menu host, popup/focus profile or window-wide arrangement is prescribed.

## Status region and local bar customization adoption — 2026-12-19

HAL-422 revision 3 sections 1–5 are Accepted for the initial retained
StatusBar and local BarCustomization composition, including the same local
preference contract in PinnedCommands. Existing HAL-404 composition,
action, value, focus, layout, and transient-surface owners remain unchanged.
This adoption does not activate HAL-423 or establish a storage service,
additional interaction profile, reorder editor or global bar authority.

## Workspace preset adoption — 2026-12-19

**Status: Binding, final bounded member of the desktop-chrome family.**
HAL-423 revision 3 sections 1–5 are Accepted for the application-owned
Records Workspace arrangement and its existing attached native-primary
Screen owner. HAL-422 section 6 admits the shared bar preparation seam.
HAL-267 sections 18–19 and HAL-408 sections 25–27 retain their existing
placement, preference and dynamic-branch authority. Qualify the integrated
workflow defined above with real named arrangements, retained records and
drafts, local customization and reachable required controls. Adoption is
not qualification. No document/session recovery, docking, configuration
store or additional runtime/presentation profile is adopted.
