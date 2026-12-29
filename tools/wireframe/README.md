# Wireframe

Wireframe is a native Halcyon editor and an unpublished Rust library. An
authored design owns stable keys, configuration and ordered slots. The live
preview uses normal Halcyon widgets. Typing in the preview tests the design
without changing the authored initial value. See the [adopted contract](../../docs/specs/SPEC-HAL-319A-Local-Wireframe.md)
and [checked live composition](../../docs/specs/SPEC-HAL-408-Component-Composition-and-Lifecycle.md#30-editing-ordinary-flex-children--2026-12-29).

## Open and edit

From the checkout root, run:

~~~sh
cargo run --locked --manifest-path tools/wireframe/Cargo.toml
cargo run --locked --manifest-path tools/wireframe/Cargo.toml -- --load tools/wireframe/designs/dashboard.json
cargo run --locked --manifest-path tools/wireframe/Cargo.toml -- --check tools/wireframe/designs/settings.json
~~~

The editor opens [Settings](designs/settings.json) with its first text field
selected. A loaded design selects its first text field or first authored
entry. Insertion starts at the end of root content. Use Blank, Settings or
[Dashboard](designs/dashboard.json) to replace the current design as an
undoable edit. Drag either pane divider to resize the workspace.

- Select a row in **Design tree** to see its key, kind and authored properties
  in **Inspector**. Click **Apply properties** to validate and install the
  changed fields. Edit hints and notes independently.
- Choose **Destination and order**, then choose the kind from **Widget
  catalog** and click **Insert**. The resulting row has a fresh key.
- Edit the Display name field in Settings, choose the Delivery content slot
  and a gap, then drag the **name-editor** row using its **Drag** grip onto the
  indicated **Drop here** target. **Move selected** performs the same operation
  after selecting that row. Both routes keep the original editor and text.
- **Remove** retires the selected branch. **Clear destination** retires the
  children of the indicated slot. Undoing removal mounts fresh widgets from the
  authored values. Undoing a move moves the original widgets back.
- Enter a new path and choose **Save copy**. A relative path is relative to the
  current working directory. Wireframe requires an unused target and reports
  the result in the status line. A failed save keeps the current design.

The inspector uses text fields for strings and numbers, checkboxes for
booleans and menus for choices such as direction, alignment, track style,
value side, the selected tab and the label's linked control. Reference menus
list current valid entries and offer an unset choice for optional references.
Clear an optional number by leaving its field blank. Erase an optional text
value to clear it. An untouched empty value stays as authored.

Fields marked JSON accept structured values such as color and option arrays.
TextArea content uses a JSON string with escaped newlines. Apply updated
options or panels before choosing among them in the inspector. Click Apply
once to submit the property changes together.
The status line reports refusals. Correct the fields and apply again.

## Use the Rust library

Use the `halcyon-wireframe` path package from your checkout. The crate name
in Rust is `halcyon_wireframe`. The same command type is used by the editor,
`Document::execute` and `LiveDocument::execute`.

~~~rust
use halcyon_wireframe::{Command, Design, Document, Node, Outcome, Slot, WidgetKind};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut document = Document::new(Design::blank())?;
    document.execute(Command::AddWidget {
        at: Slot::content("root").at(0),
        node: Node::new("contact-name", WidgetKind::TextField.defaults()),
    })?;

    let Outcome::Snapshot { design } = document.execute(Command::Snapshot)? else {
        unreachable!();
    };
    assert!(design.node(&"contact-name".into()).is_some());

    Ok(())
}
~~~

For a live preview, capture an empty ordinary `Flex` in your existing
Halcyon tree and pass it to `LiveDocument::mount`. Apply commands through
`execute` at construction or the existing post-route structural boundary.
The caller owns that Flex collection. `handle(&key)` identifies the movable
branch root. `control(&key)` identifies the actual widget, such as a
TextArea, ComboBox or ScrollArea inside its shell, and returns the root
itself for entries without a separate control. Use `slot` for an editable
child collection. These handles never appear in JSON.

For a TextArea, pass its `control` to `WidgetTree::typed_widget_handle::<TextArea>`
before calling `WidgetTree::read_widget`. Moving the branch, undoing and
redoing the move retain both identities and the preview text. A
construction-only property change can replace its control or shell while
keeping compatible authored child mounts. The [live tests](tests/live.rs)
show checked access to both a text area and a time picker after transfer.

## Local JSON lines

Run the native editor with the process interface enabled:

~~~sh
cargo run --locked --manifest-path tools/wireframe/Cargo.toml -- --stdio
~~~

A process sends one JSON object per line on stdin. Stdout carries one JSON
reply per accepted line in order. Other diagnostics go to stderr. Replies
carry the unsigned 64-bit `id` supplied with the command. An invalid command
with a readable numeric ID still returns that ID. A malformed or oversized
line without a readable envelope returns `id: null`. A successful edit is
settled in the live application before its reply. The reply acknowledges
the edit, while rendering follows the window's normal frame scheduling.
EOF stops intake and leaves the window editable. A window close does not
wait for another stdin line.

These requests work on the default Settings design:

~~~json
{"id":1,"command":{"op":"catalog"}}
{"id":2,"command":{"op":"configure_widget","key":"account-field","properties":{"kind":"TextField","properties":{"initial":"Jordan"}}}}
{"id":3,"command":{"op":"move_widget","key":"name-editor","to":{"parent":"delivery","gap":0}}}
{"id":4,"command":{"op":"hierarchy"}}
{"id":5,"command":{"op":"snapshot"}}
~~~

An edit returns `{"id":3,"status":"ok","result":{"type":"edited","change":{"changed":true,"key":"name-editor","history":{"undo":2,"redo":0}}}}`.
A refusal has `status: "error"` and an `error` object with `kind`,
`message` and, for document validation, `key` and `field`. Extract
`result.design` from a Snapshot reply verbatim into a file for
`--check` or `--load`. Use a standalone file containing the design,
beginning with `version` and `root`.

| `op` | Other command fields |
| --- | --- |
| `catalog` | None. Returns types, groups, fields, defaults and limits. |
| `snapshot` | None. Returns the complete loadable design. |
| `hierarchy` | None. Returns keys, kinds, depth, slots and zero-based order. |
| `add_widget` | `at` location and `node` with its whole branch. |
| `configure_widget` | `key`, optional tagged `properties` patch and optional partial `flex`. |
| `move_widget` | `key` and `to` location. |
| `remove_widget` | `key`. |
| `clear_children` | `from` slot address with `parent` and optional `slot`. |
| `set_hint` | `key` and `hint`, a string or null. |
| `annotate` | `key` and `note`, a string or null. |
| `compose` | `design`, the full versioned snapshot. |
| `undo`, `redo` | None. Returns `changed: false` when the selected history direction is empty. |

A location supplies `parent`, optional `slot` defaulting to `content`, and
optional zero-based `gap`. Omitting the gap appends. For a move, count the
gap after excluding the moving child. Slots and keys are case-sensitive.
The protocol has no file, execution or remote commands.

## Design format and limits

A version 1 document has the permanent `root` Flex column and authored
nodes. Each node has a unique string `key` and a `widget` object
`{"kind":"TextField","properties":{"initial":"Sam"}}`. The catalog's
default identifies each kind and its full property record. A properties
object may omit fields with defaults. A configuration patch uses the same
kind and names, with absent fields preserving their previous values.
Optional fields accept explicit null. Unknown fields and mismatched types
are refused.

A node may include `flex` with `grow`, `shrink` and `basis`. The first
two are relative weights, and basis is in logical pixels. The ordinary
defaults are 0, 1 and 0, while FlexSpacer defaults to grow 1. `slots` maps
declared slot names to ordered arrays of child nodes. SplitLayout uses
`first` and `second`. TabLayout uses the stable keys of its
`panels` entries `{"key":"details","label":"Details"}`, and
`selected` is one panel key. The other editable lists use `content`.
Hints and notes are optional strings on the node itself.

Directions and divider orientations are `row` or `column`.
`align_items` accepts `start`, `center`, `end` or `stretch`. TextBlock
alignment accepts `left`, `center` or `right`. Track styles are `track`,
`bar`, `pill` or `radial`, and value field side is `left` or `right`.
Dimensions, spacing, radius and font sizes are logical pixels.
An authored ScrollArea uses a 240-pixel width or 144-pixel height on an
axis where the parent offers no bound.
Progress values are fractions from 0 to 1. Range values and samples are
finite numbers. SpinBox bounds, step and value are integers. TimePicker
uses a 24-hour clock with an optional seconds column. Colors are RGB
arrays of three 8-bit values.

ComboBox and RadioGroup options have independent `label` and `value` strings.
ComboBox initially shows `value`, then `default`, then the empty choice
when `allow_empty` or the first option otherwise. If allowed, the empty
choice uses `empty_label`. A segmented option has a `label` and optional
`enabled` flag, and its selected index is zero-based. Label `target`
refers to an authored interactive control in the same design and can
point forward in a snapshot. Remove or change a reference before
retiring its target.

| Bound | Limit |
| --- | --- |
| Input line | 272 KiB excluding the newline |
| Saved JSON document | 256 KiB |
| Authored nodes | 192 including the root |
| Tree depth | 16 below the root |
| Key | 64 UTF-8 bytes with no control characters |
| Text property or metadata | 4096 UTF-8 bytes |
| Choice, tab or data list | 64 entries |
| History | 24 edits across undo and redo |

The worker reads and writes off the UI thread, with one request in flight.
Excess lines are discarded through their newline before another request
is read. Validation rejects invalid edits before they publish. Equal edits
preserve the existing history and preview. Fresh changes discard redo.
History is local to the session. Save and Snapshot contain only authored
configuration, placement, slots and metadata. They exclude live text,
selection, focus, scroll, drag state, mounted identities and callbacks.
