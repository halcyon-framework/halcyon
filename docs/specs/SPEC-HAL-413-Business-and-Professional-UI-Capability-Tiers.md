# SPEC-HAL-413: Business and Professional UI Capability Tiers

- **Date:** 2026-12-09
- **Authority status:** Draft - proposed product coverage and qualification
  map, not a new source of widget semantics.
- **Implementation status:** Not a runtime change. Presence, governing
  authority and consumer qualification are distinct.
- **Scope:** Tier 0 through Tier 3, the ordinary business baseline, optional
  advanced surfaces, and relevant cross-layer platform/media work.

## 1. Objective

A developer should be able to build a desktop application with a searchable
record list, detail editor, validation, related panels, keyboard operation
and clear pending/error states. A developer of a more demanding tool must
also be able to build a custom editing surface as one independently written
component and place it beside these ordinary controls without using a
second application runtime or engine-private extension hooks.

A tier describes what a capability provides to its consumer. It is not a
ranking by implementation size, a compilation feature, a package boundary,
a release commitment, or a new type hierarchy. A virtualized table may
need sophisticated internals and still be a Tier 2 work block. An app's
domain-specific screen is not a new tier or automatically a core widget.

## 2. Relationship to existing SPECs

[HAL-011](SPEC-HAL-011-Tier1-Widgets.md) continues to own its canonical
Tier-1 core. That list includes FlexRow/FlexColumn, Container/Panel,
Label/Button, Divider, ScrollArea and the two spacers. FlowGrid is the
explicit Tier-2 wrapper on Flex. Its historical mixed future-work list
does not assign each member an implemented tier. This document maps a
broader consumer inventory while keeping the original per-widget
authorities and their statuses intact.

The timeline example in
[historical HAL-282](SPEC-HAL-282-TimeAxis-and-TimelineCanvas.md) explicitly
labelled bar move/resize as Tier 3. HAL-282 is superseded and was never
implemented. It is therefore useful as design history, not as the
current TimelineCanvas contract or delivery evidence. The active temporal
lineage is HAL-334/335 and
[HAL-336](SPEC-HAL-336-TimelineHeader-and-TimelineCanvas.md), each at its
declared authority. A rendered timeline does not by itself prove a
reusable editable timeline.

[HAL-406](SPEC-HAL-406-API-Design-and-Developer-Experience-Foundations.md),
[HAL-407](SPEC-HAL-407-Typed-Widget-Access-and-Mutation.md),
[HAL-408](SPEC-HAL-408-Component-Composition-and-Lifecycle.md),
[HAL-409](SPEC-HAL-409-Application-State-and-Communication.md),
[HAL-410](SPEC-HAL-410-Application-Screen-and-Window-Integration.md) and
[HAL-411](SPEC-HAL-411-Retained-Window-View-Attachment.md) continue to own
their public API, local reasoning, state, lifetime and host contracts.
This Draft changes none of them or
[HAL-002](SPEC-HAL-002-Constitution-and-Architectural-Invariants.md).

## 3. Tier definitions

| Tier | Consumer responsibility the layer handles | Is it part of ordinary business readiness? |
| --- | --- | --- |
| **0 - Engine and composition foundations** | The runtime, retained tree, identity, ownership, frame order, layout/paint, input/focus/capture, ordinary hosting, checked access, styling, scale, text/IME and resource admission that let controls work together. | Yes for ordinary composition and a public extension path. Separate platform capabilities and the session proposal must be qualified at their own scopes. |
| **1 - Ordinary primitives and focused controls** | A building block with a local, comprehensible role or a single editing/selection control. Examples are labels, basic layout/scroll containers, buttons, input fields and independent readouts. | Yes for the relevant control families. This broader planning basket does not expand the canonical HAL-011 Tier-1 set. |
| **2 - Reusable work blocks** | An assembled input, navigation, data or overlay experience. Examples are a picker, a filter popover, tabs plus their content owner, a table, or an inspector. They expose existing behavior with their constituent owners intact. | Yes where ordinary screens need them. Tier 2 does not mean optional or appropriate to defer solely because it is composite. |
| **3 - Professional editing and workspace surfaces** | A reusable surface that owns substantial coherent interaction, such as editing in canvas/time coordinates or letting users rearrange a workspace. It supplies mechanical operations and proposals, not the domain's acceptance rules. | Ready-made surfaces are optional or dictated by the target application. A sound public route to implement and compose one is basic Halcyon DX. |

An application's editor, inspector and host may contain all four without
new global state, another widget tree, a mandatory automatically tracked
dependency graph, or implicit permission to mutate a different owner. Use
ordinary values and scoped actions to connect parts. A convenience binding
or recipe may remove repeated plumbing without becoming the application's
state authority.

## 4. Ordinary business kit by capability

The following is a consumer map of the
[public widget module inventory](../../src/widgets/mod.rs), the
[public composition owner](../../src/core/composition.rs) and their
referenced SPECs. **Present** means the named public piece exists, not
that every backend and interaction is qualified. **Draft** means the
named missing consumer assembly or integration is proposed. Presence of
constituent utilities is not delivery of the composed API.

| Family | Present pieces worth using | Boundary / candidate |
| --- | --- | --- |
| Layout and viewport | Flex, Container, Panel, spacers, Divider, ScrollArea, Scrollbar, GroupBox, sections, FlowGrid, SplitPane. | Do not put motion, layout ownership or persistence inside a recipe. FlowGrid's HAL-011 classification stays Tier 2. Resizing a split is not docking. |
| Text and basic entry | Label, AuxiliaryText, ControlCaption, TextBlock, TextField, TextArea, TextEdit and native Markdown presentation. | Multiline input is not an entire code editor. [HAL-414 §7](SPEC-HAL-414-Form-Field-Composition.md#7-adopted-first-profile---todo-field-composition-2026-12-09) supplies the adopted retained field composition in current source. |
| Simple values/actions | Button, Checkbox, Switch, RadioButton/Group, SegmentedControl, Slider, RangeSlider, SpinBox, ProgressBar and BusyIndicator. | Existing controls keep local selection, edit and interaction semantics. Deriving an app's next value or scheduling a domain operation is not a second control mode. |
| Choice and specialized input | ComboBox including search/projection options, TagInput for token-based multiple choice, DatePickerField, TimePicker, DateTimePicker, ColorPickerField and KeybindEditor. | Start from these capabilities and their exact contracts. A second lookup or multi-select widget is justified only by a real unserved behavior. |
| Navigation and chrome | TabBar, TabSwitcher, SplitPane, Navigator, Breadcrumbs, DisclosureToggle/DisclosureIndicator, MenuBar, toolbar, menus and ActionPalette. | Use existing action and overlay owners. A status strip or search affordance can be composed where its behavior is already supplied by ordinary pieces. |
| Data views | ListView and its tabular substrate, TreeView, PropertyEditor, Console, EventLog and compact readouts. | Advanced internals such as virtualization do not make a table Tier 3. A workbook-style editor with multi-cell edit sessions is a different candidate, not an implementation claim or a replacement for existing lists. |
| Transient feedback and actions | Dialog, Toast, NotificationLog, tooltips, specialized menus and selector popups. | [HAL-415 §7](SPEC-HAL-415-Anchored-Popover-Composition.md#7-adopted-first-native-profile--2026-12-09) supplies native primary-window anchored interactive content in current source. Do not reclassify TooltipHost as interactive or Dialog as an anchored host. |
| Image and attachment presentation | Existing sampled image nodes, image bindings and appearance fills. | [HAL-416 §7](SPEC-HAL-416-Image-View-and-Animated-Image-Presentation.md#7-adopted-first-still-image-profile--2026-12-09) adds static ImageView to current source. A still thumbnail is the same view at another allocation. Animated sources remain Draft. |
| Long-lived workspace context | Controls can expose selected/settled local choices. | [HAL-412](SPEC-HAL-412-Work-Session-Restoration.md) proposes durable app context and hierarchical fallback without reviving widget instances. This is cross-cutting infrastructure for ordinary screens, not a Tier 3 docking requirement. |

Availability, accessibility, keyboard/IME behavior, focus return,
scroll/clipping, refusal and current-state projection are part of the
ordinary flows in which the piece is used. Do not confuse a widget listed
in a module with adequate downstream DX or a passing native/browser feature
matrix. Existing capabilities remain intact until an explicit, qualified
decision otherwise.

## 5. Fix gaps at the smallest legitimate owner

A missing combination of existing behavior does not imply a new primitive.
The form field is a composition of caption, actual control and messages.
A Thumbnail is an ImageView policy. A status strip can be normal text,
readouts and controls. Conversely, an anchored arbitrary interactive popup
needs a qualified overlay/lifetime seam, not a stack of painted Labels that
looks like a popup. The decisive question is what a consumer must still
build or reach outside public authority to accomplish the real workflow.

A control may be common without becoming a framework setting or service.
The application still decides draft/revision rules, lookup semantics,
whether results are valid, what a selected record means, and whether an
operation is accepted. Sources and render mechanisms can often be shared
without promoting application behavior into core.

## 6. Tier 3 surfaces and custom-widget qualification

| Candidate | What makes it Tier 3 | Existing boundary |
| --- | --- | --- |
| Node graph editor | Pan/zoom, hit and selection in canvas coordinates, node/wire gestures, proposal and commit boundaries. The application decides what the graph and its edges mean. | [HAL-294](SPEC-HAL-294-Node-Flow-Editor.md) owns the scoped NodeFlowSurface boundary. A binding, example or internal algorithm is not proof of general independent-host reuse. |
| Editable timeline / schedule | Stable time/track coordinates, range selection, handles and drag previews. The application receives and validates proposed dates/ranges. A read-only interval view is not that editor. | The temporal lineage described in section 2 governs existing projections. This row authorizes no gesture or historical Tier 3 invariant. |
| Dockable workspace | The user can rearrange logical panels/tiles and restore the admissible layout. A static TabBar plus SplitPane gives the developer a layout, not user-owned docking. | [HAL-016](SPEC-HAL-016-Docking-System.md) remains a Draft. [HAL-412](SPEC-HAL-412-Work-Session-Restoration.md) is the separate session proposal. No live cross-window migration or full native placement follows. |
| Specialized editor | Rich domain-agnostic editing mechanics such as a code editing work surface or an editor for a multi-track medium. | These are scope examples, not mandatory stock widgets. Native Markdown, Console and TextArea have different roles. Media support is separate from editorial semantics. |

A serious public extension witness uses one independently authored
component in two different real hosts through established public widget,
composition, input and rendering seams. Establish at least two independent
live instances in a host, separate local state and captures, and the
effect of removing one while another remains live. Verify transformed
content, hit/gesture bounds, focus/keyboard, app-owned proposals and
refusal/retirement as relevant to the surface. Where the selected witness
needs custom GPU rendering, use only its existing qualified path, such as
[HAL-266A](SPEC-HAL-266A-Per-Target-Custom-Render-Preparation.md), at its
admitted scope. Do not invent a private second compositor or make custom
GPU work a requirement for every Tier 3 component.

Discovery and qualification should include a small ordinary host and a
composite professional host. They must use the same component contract.
Screenshots, two copied examples, a large code count, or successful
offscreen drawing do not establish this DX on their own. This is a
qualification objective, not a claim that the existing standalone
or Showcase graph is already the complete proof.

## 7. Optional boundaries often mistaken for new widgets

| Need | Correct ownership and present disposition |
| --- | --- |
| Pick a file | The OS supplies chooser UI through the existing capability/intent authority. [HAL-239](SPEC-HAL-239-System-File-Dialog-Bridge-Intent-and-Authority.md) is a Draft for opening one existing file from the canonical application's primary window. It does not provide generic Save, directory, multiple-file or permission workflows. No new custom file picker or expansion is adopted here. |
| Keep the working context | Application and component state with a normal restore path. [HAL-412](SPEC-HAL-412-Work-Session-Restoration.md) separates verified identity and current admission from last layout and saved navigation. Docking is a future consumer of that path. |
| Animated GIF or short instructional loop | The same ImageView with a timed image source, not a new media player. Still thumbnails don't autoplay. [HAL-416](SPEC-HAL-416-Image-View-and-Animated-Image-Presentation.md) separates static content, changing samples and format APIs. |
| Video | An optional leaf VideoSurface shows the admitted picture selected by a media owner. A Tier 2 VideoPlayer is ordinary controls around it. [HAL-417](SPEC-HAL-417-Media-Presentation-and-Audio-Integration.md) separates presentation from the media clock, backend and sound. |
| Sound | A cue or continuous audio session is an optional application/audio effect. It does not come from layout or paint and does not require a VideoSurface. [HAL-417](SPEC-HAL-417-Media-Presentation-and-Audio-Integration.md) gives separate cue and playback witnesses. |
| WebView | A foreign native panel for actual HTML, through qualified window/domain ownership. Do not promise arbitrary scene clipping or a JS/native bridge. [HAL-418](SPEC-HAL-418-Embedded-Native-Web-Content.md) defines a bounded prospective panel profile distinct from current native Markdown. |

Turning these on for an application means using an explicit owner and
choosing the actual capability, not a new generic framework feature-gating
scheme or a mandatory hidden dependency for ordinary controls.

## 8. Qualification and work ordering

The minimum business proof is a usable screen, not an empty catalog.
Use one ordinary record-management flow. Open the list, filter and select,
show a details pane, edit text and a structured value, display a validation
error without destroying an edit, resolve it and apply an explicit action.
Reach functionality through ordinary pointer and keyboard paths and keep
current focus/scroll/view identities across small updates. Validate a pending
or failed result and the exact behavior when a record disappears. The
session unit has a separate actual process-restart witness in HAL-412.

A more complex flow combines independently authored parts and more than
one instance or surface with ordinary typed access. Show that dynamic
construction/retirement and late data target the current legitimate owner.
Qualify one genuinely custom surface using section 6. Do not require
docking, WebView, audio or installed media to prove ordinary application
composition.

Proceed at the existing API/DX priority. Prefer direct qualification of
present controls and narrow missing composition seams, then consolidate
duplicate glue and explain the actual consumer path. First address the
repeated field/popup and basic image use where concrete consumers require
them. Validate still image presentation before timed frames, and timed
image handoff before claiming media integration. Optional foreign surfaces,
media and docking follow real workloads and exact platform scope. This is
a design progression, not authorization to change code, hide an unmet
behavior or publish support claims.

Each downstream implementation must identify its governing SPEC, actual
public API and owner, supported target, visible workflow and independent
proof. A Draft, runtime hook, source export and working independently built
app are four different results.
