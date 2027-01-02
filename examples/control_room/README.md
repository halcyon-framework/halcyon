# Control Room

An independent Halcyon desktop application with five sheets of local, fictitious
sample data. It does not connect to equipment, people, clinical systems or a feed.
The original Showcase remains a separate example.

Run the native application:

```sh
cargo run --locked --example control_room
cargo run --locked --example control_room -- --page 1
```

The normal launch opens **04 Complex composition**. Five visible stock tabs in the
40px header select **01 Widgets**, **02 Fields**, **03 Forms**, **04 Composition**
and **05 Density**. Each tab's passive tooltip includes its full sheet title,
description and actual Ctrl+Shift+1–5 shortcut. The compact chevron opens the
supplementary all-sheets chooser. The sun/moon **Theme** menu at the right offers
explicit **Light**, **Dark** and **System** actions through the ordinary application
Theme, retaining the current sheet, density, splitters and drafts. Its checkmark follows
the actual application theme or system-following mode. The footer reports the current control, row, radius
and text measurements, alongside the actual screen updates/s. The reference native
client is 1920×1080. Window resizing shares both axes among the functional panes
while retaining the same controls, input and selection. Tables and inspector
bodies keep their ordinary inner scrolling; smaller windows can scroll the working board.
The five-state matrix and retained lists on 01, joined vector rows on 02, paired
worksheet on 03 and grouping comparison on 05 keep readable natural widths inside
ordinary horizontal viewports when their docked panes are narrower. Their controls
remain mounted during resize.

All five page layouts use ordinary SplitPane, Flex, shared measured forms, frames
and ScrollAreas. Thin themed dividers have the stock wider hit band; drag them
to adjust adjacent functional panes. Ordinary keyboard resizing, cancellation and
double-click reset remain with SplitPane. The default proportions reproduce the
reference composition. Settled preferences survive sheet navigation in this running
window, without disk persistence or changing the reset proportions.

On 04, extra height grows both the upper asset/chart area and the point table.
The asset list, details, telemetry and inspector have independent pane boundaries.
01 also separates the matrix, cells, variants, menus, indicators and equipment/event
workbench. The three form columns on 02 and 03 resize independently. On 05, the
upper examples and lower density comparisons share height; Grouping and Depth
also have an adjustable boundary. The three density samples keep equal widths.
Compact, Standard and Relaxed are ordinary stock Buttons with visible resting
chrome and their measured action widths. A passive Current label follows the
actual application density independently of focus. Their peer rows keep a 30px
minimum and grow naturally for taller controls, retaining the mounted samples
and raw drafts. Section-band and disclosure captions share a baseline centered
from their actual face metrics as the global density changes.

The public `viewport_content` recipe supplies the working board's explicit
1200×768 logical minimum while filling a larger viewport. Typography, icons and
control heights do not scale with the window. Narrow panes keep genuinely wide
forms and examples reachable through their own scrollports. Telemetry shares its
bounded height between four growing chart rows and the visible common axis,
shrinking only the surrounding intervals under pressure. Real data views receive bounded viewports.
There is no application widget, placement engine or custom page painter.

Forms use public `FormRow` composition: one mounted Label and one separately
mounted body, grouped by `ControlAlignmentGroup`. Immutable caption declarations
keep the 10px gap stable across related sections and paired columns. Additional window width
belongs to their editor regions; choices, numeric units and joined fields keep
the same outer edges. Inspector columns remain stable while filtering or folding;
hidden rows preserve their real editors and drafts in `RetainedSlot`. Raw and
Scaled ranges use equal fields, and point units update the existing numeric editors.
The Inspector filter uses its natural stock control height with 6px clearance above
and below. Each present section body has 6px vertical edge padding, while empty or
collapsed bodies occupy no space; all sections share the same immutable caption reserve.
Editor rows use the stock theme-derived control height with their existing 4px
vertical padding; the compact General readout rows retain their 28px minimum.

Workspace navigation uses one ordinary `TabBar` with opt-in entry-description hints,
alongside the real chooser Button and icon theme menu with TooltipHosts. Its intrinsic strip
is vertically centered at 28px in Regular. The descriptor yields first at narrower
widths, then the stock strip scrolls while the chooser and theme action remain available.
Peer pane headings share a 30px allocation with centered titles and controls and aligned bottom seams.
They use ordinary `Flex` surfaces and mounted Labels. Optional explanatory text disappears as a complete run
when it does not fit. The selected equipment heading keeps its status and commands
in the same measured flow. Inline confirmations use `inline_frame` with the same
chrome and body as the real modal; their independent dismissal preserves the
background rows and the other frame's position through `underlay` composition.
The visible information and pause hints use `InlineHint`, sharing the managed
tooltip's stock material and measured font. Spacing brackets are ordinary Dividers,
and the fixed-metric reference is a retained `ReadoutTable`.

Feedback bands use ordinary `Flex` rows with a stock message treatment, mounted
Labels, PriorityBadges and real Buttons. Labels resolve semantic foregrounds from
the active Theme. Pending editors display only their own TextField feedback.
Dense `ValueReadout` rows keep caption, value, independent direction and unit
separate; keyed rows own their shared baseline and bottom seam. The two selected
equipment readout lists and four headline figures share one prepared update.

The state matrix and inactive density comparisons use public, read-only
`ControlPreview` declarations. Their measurement, faces, text, symbols and cues
come from the same component owners as the adjacent live controls. Repeated
icons and binary controls are ordinary composition, and current model values
project into the retained illustrations. Previews own no input, editing, popup
or animation session. A `RetainedSlot` excludes the inactive density's Patient,
Profile and numeric value fields from focus and hits while preserving their
values. All three density Volume sliders remain ordinary interactive controls,
sharing the same value in every preset. Command icons use named ordinary
`Button` instances and the stock symbol registry. Text illustrations preserve
the live field's document verbatim, including admitted tabs and Unicode.

Joined numeric entries use one ordinary `TextField` with public `TextAffixes`.
The field measures its passive prefix and unit beside one editable viewport;
selection, clipboard text, raw drafts, focus and keyboard shortcuts contain only
the value. The target-offset cm/mm selector updates the same retained fields.
Providers can offer the same presentation through `DataSource::text_cell_affixes`
without changing `TextCellEditorSpec` or adding a child editor.

Numeric form, inspector and resident point-table fields explicitly admit decimal
editing, including signs, fractions and scientific prefixes. Typing, paste and IME
reject a mixed or nonnumeric insertion as a whole; the application still owns
parsing, ranges and submission. Ordinary right-aligned entry places the caret at
the end, while explicit select-all entry remains stable through the original press.
Changing a constraint or projecting the same raw draft preserves the real editor.

Each set of radio choices is one horizontal `RadioGroup`: Left/Right moves its
keyboard target and explicit activation chooses that member. Section bands use
`DisclosureSectionHeader`; the application projects expansion into a public
`RetainedSlot`, preserving child drafts while excluding hidden content from input
and focus. The sheet and inner `TabBar` strips deliver selection at normal command intake,
including the first action on a quiet sheet. Arrow navigation alone does not
switch content. Search and filter fields use the stock leading search adornment.

On 01, All trains is a public `AggregateCheckbox` projected from Train A/B/C and
their authored equipment members, including collapsed or filtered members. It
requests one bulk edit; accepted inclusion fields supply the next summary and one
ordinary draft Undo. The typed tree summary request publishes together with the
explicit enabled policy at the normal availability cutoff, retiring input when
membership becomes empty. Other units and Bypass remain independent. The equipment
TreeView refreshes only when its inclusion/readout inputs or query change. The
split action has a primary Acknowledge all Button and a separate named icon menu
trigger. Hold follows the pause state; Trend and Alarm follow the actual workbench
tab without sharing the Hold selection.

The equipment master and the single Feed line B choice use the ordinary virtualized
`List` with prepared `ListItem` data. Stable row identities survive search and live
content updates; a filtered-out subject keeps its detail until another real choice.
Status marks, explicit priorities and large value/unit readings are public passive
`StatusMarker`, `PriorityBadge` and `ValueReadout` components. They do not intercept
commands or establish alarm state from their captions.

TreeView hierarchy columns now show persistent node checkboxes by default, using
real Checkbox children only in the visible window. These marks belong to stable
node IDs independently of row selection, focus, collapse and CMS Boolean data.
Checking a parent does not implicitly check descendants. Equipment uses this
built-in lane instead of a separate data checkbox column; its check callback
enqueues the ordinary inclusion command. All trains and Undo still operate on
the application membership, which projects silently back into the tree after
changes or filtering. Hidden members keep their domain inclusion.

The 01 cell sample, five alarm rows, worksheet goals and both point tables use
ordinary `ListView` with the shared adapter and resident CMS controls. On 01,
Table cells has nine independent field-backed checkboxes, initially only TT-2043
checked. Explicit checkbox operations change only that row; any subset, including
none, may remain checked. Row clicks and Cmd/Ctrl/Shift selection use ordinary
ListView multi-selection without changing these flags. Undo and sheet remounts
retain the model's actual values. Row focus and editor focus remain independent.

The point tables retain their separate checked subject and detail association.
`set_subject_row` presents that association without selecting or revealing a row.
Cell captions and pending, status and priority marks use the stock immutable presenters.

Both point tables use the stock numeric `ValuePresentation`: flow and temperature
keep one decimal, ordinary pressure keeps two, and unavailable readings show a dash.
Committed limit excursions have a solid warning face and an up/down triangle;
the value retains the same Medium face, size and baseline. The independent marker
uses its own text run so its font fallback cannot change the number.
Acknowledgment keeps the condition visible. Mode popups use the same desktop menu
as standalone selectors, with the accepted row independent of the hovered choice.

**Ctrl+Shift+1–5** also choose a sheet. Bare digits always remain ordinary input.
These Normal bindings avoid the framework's Ctrl+Alt proximity-scroll gesture.
The title and palette actions
have keyboard focus and ordinary tooltips. The chooser opens at the actual title
button; use its ordinary arrow-key selection and Enter, or point to a sheet.
Escape or a click outside dismisses it without changing the current sheet.

- **01 Widget anatomy** places working controls beside explicitly comparative
  hover, focus, active and disabled presentations. Only the live controls acquire
  real focus or Capture. The public retained `ChoiceList` and `MenuList` are
  independently interactive controls, with one ordinary keyboard target each.
  Their real selector and Actions triggers open the framework popup owners.
  Pressure control uses the same ordered menu offer in its retained list and
  actual popup, including codes, the divider and unavailable Override. A neutral
  accepted-row highlight and compact inset cue remain independent of hover;
  labels align with the trigger without a check column. Either presentation can
  request the next value through the same app command, which projects the accepted
  identity back into both controls and survives reopening. Up/Down navigate enabled
  visible rows independently of pointer hover; unmodified Enter/Space activate.
  A qualified touch tap requests once, while cancellation and a surrounding
  ScrollArea's pan leave the value or command unchanged. The example maps its
  sparse option identities explicitly to model ordinals in both presentations.
  The retained Actions list and its trigger share one
  flat declaration, separators, disabled command, hints and command IDs. Hints do
  not install shortcuts. An overlapping retained list is withheld, including its
  focus and hits, only while the real popup is presented. Neither list opens a
  popup session or draws an example-owned shadow.
  Equipment inclusion checks toggle independently of the adjacent leaf names.
  A name opens that asset in the console; disclosure and filtering keep their
  ordinary TreeView behavior and tracing.
- **02 Fields and rows** retains text and numeric drafts, linked sliders and
  validation. Distinct error, warning, local-address and pending rows retain
  their own feedback. Gateway validation is offline. Save and Cancel operate
  on the local permit draft.
  The three offset inputs convert between cm and mm without changing their
  physical values. Link applies the edited axis's delta to the other two;
  an incomplete offset refuses a unit conversion and keeps its input.
- **03 Forms** includes an editable loop, planning worksheet and two inline
  dialog examples. Their confirmation buttons open one real modal at a time.
  Invalid values refuse application without losing the draft. The PIC-2041
  setpoint is independent of the console's PT-2102 point; Cancel keeps its
  committed value.
  The five alarm rows use real numeric Value and Delay fields and independent
  enable checkboxes. Values accept 0–100; delays accept 0–3600 seconds. The
  eight goal Limit fields accept 0–100 Gy and update the existing sample
  comparison. These retained fields preserve partial input across palette
  changes. Loop Apply/Revert and plan Save plan/Cancel validate, commit or
  restore their own group. Setup edits Limits with passive comparison and Gy
  labels; Optimisation edits Current against those same limits. Enter validates
  only that cell's current draft. Escape restores only that field's committed
  spelling and value; blur keeps its draft. No cell submission applies a group.
- **04 Complex composition** uses the same virtualized ListView point table as 01.
  Its viewport and overscan realize ordinary TextFields for Low, High and applicable
  Setpoint alongside real selection checks and integrated Mode choices. Active
  editors use the table's normal residency pins. Columns controls the actual
  table columns; selection and Tag stay pinned and visible. The inspector's
  ordinary fields, choices and output slider bind the same point properties.
  Raw numeric input, including a partial number, survives palette changes,
  ticks, filtering, column changes and selection. Enter validates and stages
  it once. Escape restores that field's staged value; merely leaving the
  field keeps its draft. Apply validates all provider-owned input, including hidden
  rows, before committing anything. Invalid input refuses Apply and remains
  available to correct. Revert deliberately drops all drafts. Apply/Revert
  settle local drafts; Add, Duplicate, Remove and filtering affect the actual
  64-point sample. Acknowledgment records history while retaining a true alarm.
  Telemetry has two hours of bounded time-based history, a real clock, pause and
  three ranges. Independent display domains make each irregular local signal
  readable without changing its operating limits. The four matching point rows
  share those exact timed samples; other rows use independent stable point paths.
   The public Sparkline-family `LineChart` and immutable `LinePresentation` share
   vector traces between telemetry, smaller histories and real table cells.
   Caller-authored `AxisLabels` use the same parent column allocation. Public
   `RangeIndicator` and `RangePresentation` show the admitted interval and a
   current-value marker. Unchanged samples share immutable storage; unrelated
   Bias and Output edits retain chart inputs and do not rebuild histories. The list
  shows real alarm/edited counts and equipment-specific readouts. Low-flow cut-off
  is a Boolean inspector setting.
- **05 Density and nesting** keeps three comparisons visible together. Select
  Compact, Standard or Relaxed to change the application's live density while
  retaining the same values. All three sliders are live. Numeric and profile
  input is live in the selected preset; the other two columns show explicitly
  comparative presentations of those same values. The three actual ReadoutTables
  use explicit stock densities, trailing numeric alignment and the shared value
  presentation for semantic readings. The crossed-out nested-card specimen is intentionally
  the rejected pattern, rather than the application shell.

Application intents settle after routing. Palette changes do not reconstruct a
sheet. Sheet navigation retires its live controls and timer; authored drafts stay
in the shared model. There is no network, persistence or equipment command.

Numeric fields initially request no focus. A real click uses ordinary Capture
and selects the number, including PI-2151 Low's `1.80`. This is independent of
the selected FI-2102 row. Live process values are
read-only. Properties, Alarms and History have separate inspector content;
the property filter hides unmatched rows. A stale inspector command cannot
edit a newly selected or removed point. Other sheets retain their real
ListView and integrated PropertyEditor paths; no framework editor is replaced.

Build the same composition for the browser:

```sh
cargo build --locked --target wasm32-unknown-unknown --example web_control_room
wasm-bindgen --target web --out-dir target/control-room-web target/wasm32-unknown-unknown/debug/examples/web_control_room.wasm
cp examples/control_room/web/index.html target/control-room-web/index.html
python3 -m http.server 8765 --bind 127.0.0.1 --directory target/control-room-web
```

Open `http://127.0.0.1:8765` in a browser with WebGPU. The browser entry uses the
same model, widgets and Screen as native. The page adds no web-only toolbar.
Its client follows the browser host size; a larger host does not leave an
unused fixed-size region beside the board.

To embed the example, set its child window fragment to `#theme=light&page=4`,
using `dark` or `light` and a sheet number from 1 through 5. Missing or invalid
values independently use Dark and sheet 04. Listen on the child window before
initializing WASM for `halcyon-control-room-ready`, emitted once after the App
reports real primary output, submission and a present call. Startup refusals
and panics emit `halcyon-control-room-error` with details in the browser console.
Dispatch `halcyon-control-room-light` or `halcyon-control-room-dark` on that same
window to change the palette in place. Actual changes, including the in-app
palette action, emit `halcyon-control-room-is-light` or `halcyon-control-room-is-dark`.

Listen on that same window before WASM initialization for current-sheet observations:

- `halcyon-control-room-is-page-1`: Anatomy (01 Widgets).
- `halcyon-control-room-is-page-2`: Rows (02 Fields).
- `halcyon-control-room-is-page-3`: Forms (03 Forms).
- `halcyon-control-room-is-page-4`: Console (04 Composition).
- `halcyon-control-room-is-page-5`: Density (05 Density).

These numbers follow the existing `Page::number()` meaning. The initial actual model
sheet is published once, including when the app stays idle without navigation.
Thereafter, an observation is emitted only when the actual settled sheet changes.
Several page requests in one ordinary command intake publish the final sheet, not
intermediate requests. Selecting the same sheet again, remounting, model ticks and
palette changes do not repeat an unchanged page observation.

The model remains the sole sheet authority. The browser bridge captures the page
and releases its model lock before queuing a microtask; listeners run after the
current App dispatch stack. This observation does not navigate, change the URL or
History, or accept an inbound page command. It is separate from readiness: only
`halcyon-control-room-ready` reports the genuine first-presented boundary described
above. Existing ready, error, palette and startup-fragment behavior is unchanged.
All these signals use ordinary DOM Events on the app's own Window.

An existing browser application can reuse this canonical Screen through the
Control Room module's crate-local `screen_for_host(observer, page_number, dark)`
factory on wasm32. It returns `Result<impl halcyon::core::app::Screen,
wasm_bindgen::JsValue>` and rejects a sheet number outside 1 through 5. Supply the
`AppFrameObserver` belonging to the caller's sole App and its actual initial
palette. The caller owns that App, its theme, extent, canvas, window and device;
the factory creates none of these and fabricates no viewport. The ordinary
`web_control_room` entry uses this same factory.

Construction does not start presentation polling. The first actual Control Room
mount captures the observer's then-latest run-qualified attempt identity and arms
the existing finite first-presentation observation. Ready requires a different
actual attempt with primary output produced, submitted and presented; a resumed
or presented snapshot of the older attempt cannot certify this mount. Without a
prior snapshot, the first qualifying actual attempt is eligible. Later internal
remounts and sheet changes do not rearm a completed observer or repeat ready.
The page and palette events remain independent of this readiness boundary.

The caller owns ordinary Screen activation, `on_enter`/`on_leave` forwarding and
AppRoot replacement. Drop an outgoing Control Room Screen when ending that
activation: its Workspace/Clock, commands, palette listener and pending
presentation request belong to that Screen and their existing owners. This seam
retains the prior fresh-activation behavior; it supplies no document/session
retention or generic Screen host.

Run the example-local checks:

```sh
cargo test --locked --example control_room
```
