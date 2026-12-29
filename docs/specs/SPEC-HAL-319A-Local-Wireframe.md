# SPEC-HAL-319A — Local Wireframe

**Adopted 2026-12-29.** This contract covers the independent native Wireframe
tool and its Rust library. It uses the public Halcyon API. It grants no
control over a host application. The earlier agent, transport and designer
drafts remain drafts.

## 1. Editing a running preview

A developer should be able to put an input in a form, type a test value,
move the field to a different section, inspect the result and save the
design. A process driving Wireframe should see the same order and the same
refusals as the person editing the design. Neither should need a runtime
node number, a rebuild of the application or a server.

Use a separate, unpublished native consumer in `tools/wireframe`. Provide
a Rust library, a `wireframe` executable, editable Settings and Dashboard
examples and a blank document. Keep serialization and process I/O outside
the framework. Do not introduce any new feature requirement for the core
composition API.

## 2. Document and operations

**INV-319A-DOCUMENT.** Own one versioned JSON design. Its root is a permanent
column with an ordered list of children. Give each authored widget a unique,
persistent, nonempty string key. A location names a parent key, a content
slot and an optional zero-based gap. A single ordinary list uses the default
slot. Split and tab panels have distinct stable slots. No positional
identifier may stand for a widget. Key references such as a label's target
resolve inside this document to an appropriate control, including forward
references during load. Reject an edit that would leave a dangling reference.

Store type, authored configuration, child layout, order, slot membership,
optional hint and design note. Keep transient text, caret, focus, active
drags, scroll, internal helper nodes, concrete handles, callbacks, external
resources and runtime IDs out of the design. A field's authored initial
value can be saved. Typing in the preview tests the design without changing
that initial value.

**INV-319A-EDIT.** Provide a typed command API. Use the same definitions in
the editor and the local JSON protocol. Expose a catalog of valid types,
configuration and defaults, a full snapshot suitable for loading, and a
compact hierarchy showing keys, slots and order. The following operations
are required.

| Operation | Effect |
| --- | --- |
| `AddWidget` | Install a keyed widget or composed branch at the requested gap. Return its key. |
| `ConfigureWidget` | Apply an explicit partial change to this type's properties or flex placement. Keep omitted properties. |
| `MoveWidget` | Move an existing branch to a parent, slot and gap. Keep its exact live installation. |
| `RemoveWidget` | Retire just the named branch. |
| `ClearChildren` | Retire the direct children of the named slot with their descendants. Keep the parent and other slots. |
| `SetHint`, `Annotate` | Set or clear the selected entry's separate design metadata. |
| `Compose` | Validate and install a whole design as one undoable edit. |
| `Undo`, `Redo` | Apply one inverse or forward edit. Clear redo on a fresh change. |

Omitting a gap appends. Compute the gap after taking out the moving child.
An equal edit has no effect on history or retained state. Never move or
remove the root. Reject wrong versions, unknown kinds, properties or slots,
bad types, invalid numbers and ranges, duplicate identities, missing targets,
cycles, children of leaves and gaps outside the list. Report the responsible
key or field and reason. Validate the entire candidate before publication.
Refusal preserves the last good design, selection, preview and history.
Record a bounded undo history. Removal followed by undo creates fresh live
mounts from the authored values. A move, its undo and its redo all preserve
the same mounts. Retired handles never become live again.

## 3. Catalog and installation

**INV-319A-CATALOG.** A type exposed for insertion has working construction,
configuration, validation, description, serialization and preview. Use
existing compiled widgets and recipes. Supply the following vocabulary,
grouped by use. No inert entries.

- `Flex` — direction, spacing, align_items
- `Container` — width, height
- `GroupBox` — title
- `Card` — title, radius
- `ScrollArea`
- `Button` — text
- `ComboBox` — options, label, value, allow_empty, empty_label, default
- `TextField` — placeholder
- `TextArea`
- `Checkbox` — label
- `Switch` — label
- `Slider` — min, max, value, style, show_value, value_side
- `SpinBox` — min, max, step, value, label
- `RadioGroup` — options
- `Label` — text, size, color, target
- `ProgressBar` — value
- `Divider` — orientation
- `FixedSpacer` — height
- `FlexSpacer`
- `SectionHeader` — text, secondary
- `AuxiliaryText` — text
- `TextBlock` — text, font_size, align
- `BusyIndicator` — label
- `Gauge` — value, label, min, max
- `LinearGauge` — min, max, label, value
- `Sparkline` — data
- `TimePicker` — hour, minute, second, show_seconds
- `DatePickerField`
- `ColorPickerField`
- `SegmentedControl` — options, selected
- `RangeSlider` — min, max, low, high, label

These names describe design properties. Use faithful typed values, including
the parts of choice entries, and document the precise spellings and units.
Use authored text for text editors and actual initial state for choices.
Implement Card as a styled content container. Where the catalog describes a
compound, map its public content to an owned ordinary Flex. Do not expose
private children for editing.

Also supply `TabLayout` with a working selector and retained named panels,
`SplitLayout` with a real adjustable split and two named panels,
`FormSection` with heading and optional description, and `WindowRegion`
as a titled, optionally sized design region inside the preview. Creation
uses AddWidget or Compose just like other kinds. Retain the shell and
each slot across edits inside it. Use ordinary control links and stable
references for labels. Do not turn a design region into a platform window.

**INV-319A-RETAIN.** Keep authored data and a mapping to checked live
mounts. Halcyon alone owns topology and runtime state. Construct through
public composition. Edit ordinary collections under HAL-408 §30. Use the
checked property APIs of HAL-407 with precise effects. For a setting that
is available only at construction, prepare a replacement for the affected
control or shell first. Preserve existing editable children on compatible
shell changes. Never reconstruct the preview to implement a move, selection,
annotation, property change, insertion, deletion or clear. Full document
replacement is explicit. On a returned construction failure remove the
candidate and retain established content. Only publish successful edits.
Keep bindings and reference links current. No serialized closures or code.

## 4. Human and process input

Provide a usable native workspace with a readable hierarchy, live preview,
property editing, a discoverable catalog, insertion and movement with
explicit order and destination, removal, clear, undo, redo and save.
Show the selection and destination clearly. Use normal Halcyon controls,
theme and density. Keep the preview interactive. Use dedicated drag grips
and explicit drop positions in the editor for direct rearrangement. Resolve
the live source, destination and gap again at drop. Cancel stale, invalid
or incomplete drops without editing. Ordinary control gestures and text
editing keep their existing meaning. Do not globally intercept keyboard
input or turn a display widget into a control.

**INV-319A-SETTLE.** Use Screen construction and the existing post-route
command boundary for edits, including those from external input. Preserve
HAL-409 and HAL-410. Widget callbacks express intent. No structural changes
in callbacks, update, routing, Layout or Paint. Authorize selection and
edits against their original document and subject. A stale inspector or
drag cannot change another selection.

The normal launch opens an editable design. Provide `--load PATH` and
local save of the same versioned format. Do not silently overwrite an
unrelated design. Report failures visibly and preserve unsaved edits.
Provide `--check PATH` for validation without opening a window. A process
may start a live editor with `--stdio`. Only this invocation accepts
one local JSON command per line on stdin and returns one correlated JSON
result per command on stdout in order. Write diagnostics elsewhere. Send
success only after settlement, with no promise of presentation. Bound line
size, document size, node count, nesting, variable data and retained history.
Reject excess explicitly. Apply backpressure off the UI thread, use the
native UI wake handle after publishing input and never wait for I/O on the
UI thread. EOF ends intake, leaving the design usable. Closing the window
must not wait for another line. No remote listener, synthetic input, program
execution or file access controlled by JSON.

## 5. Evidence

Demonstrate the two examples in real mounts, full catalog coverage, authored
round trip, ordered edits across nested slots, retained text through move
and history, narrow retirement, link integrity and failure isolation.
Exercise editor actions and drag settlement, bounded protocol errors and
recovery. Verify a real native session receiving local commands, displaying
the changed design and producing a snapshot that loads successfully.
Document the exact local workflow, schema, bounds, refusals and limits of
history and preview state. Neither loading nor validation depends on a
network or a timing delay.
