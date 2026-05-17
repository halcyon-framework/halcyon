# 01 — Status-Quo Capture: Current PropertyEditor Implementation

**Purpose.** Document what the existing PropertyEditor does today, line by
line. No prescription, no judgment, no design implications. The truth of
the code at workspace HEAD on 2026-05-17, verified via grip.

**Out of scope for this document.** Bugs (handled in 02-bug-inventory),
contradictions with binding SPECs (handled in 04-design-review), and
recommendations of any kind.

---

## 1. Sources

All citations refer to files in the Halcyon checkout at
session HEAD.

| File | Lines | Bytes |
|---|---:|---:|
| `src/widgets/property_editor/mod.rs` | 10 | 382 |
| `src/widgets/property_editor/types.rs` | 161 | 5,530 |
| `src/widgets/property_editor/property_editor.rs` | 2,717 | 109,074 |
| `examples/property_editor.rs` | 387 | 12,341 |
| `docs/specs/SPEC-HAL-260-PropertyEditor-and-Grid-Specialization-Model.md` | 639 | — |

Two governing SPECs referenced by the implementation (both read in full
this session):
- `SPEC-HAL-260` (PropertyEditor & Grid Specialization Model)
- `SPEC-HAL-176` (Explicit Keyboard Authority Modes) — referenced by
  general framework code, not directly by PE.

PE module imports also reference `SPEC-HAL-260 §5`, `§6`, `§6.1`, `§6.2`,
`§10` in inline comments (`property_editor.rs:1-7, 38-40, 226, 254-258,
355, 502, 1696-1700, 1716-1721, 2242-2244, 2258-2259, 2270-2273`).

---

## 2. Module Layout

### 2.1 `mod.rs` (`src/widgets/property_editor/mod.rs:1-10`)

```rust
mod property_editor;
mod types;

pub use property_editor::PropertyEditor;
pub use property_editor::PropertyEditorHandle;
pub use types::{PropertyDataSource, PropertyNode, PropertyValue};
```

Public surface of the module is exactly these five names. No further
public exports.

### 2.2 File breakdown

`property_editor.rs` contains, in order:
- Imports (`:1-36`)
- `linear_to_srgb` helper (`:42-49`)
- `create_edit_widget` factory (`:51-100`)
- Three layout constants (`:103-109`)
- `ResizeState` enum + `Default` impl (`:115-134`)
- `PropertyEditorCore` struct (`:140-220`) + `impl` with `commit_value`
  (`:222-249`)
- `PropertyEditor` struct (`:259-267`) + `impl` (`:269-875`)
- `Default for PropertyEditor` (`:877-881`)
- `PropertyEditorHandle` struct (`:890-892`) + `impl` (`:894-919`)
- `Widget for PropertyEditor` impl (`:921-1533`)
- `WidgetDowncast for PropertyEditor` impl (`:1535-1542`)
- `PropertyEditorBody` struct (`:1549-1567`) + `impl` (`:1569-1648`)
- `Widget for PropertyEditorBody` impl (`:1650-2708`)
- `WidgetDowncast for PropertyEditorBody` impl (`:2710-2717`)

---

## 3. Data Model (`types.rs`)

### 3.1 `PropertyValue` (`types.rs:13-36`)

Nine variants:
- `String(String)`
- `Integer(i64)`
- `Float(f64)`
- `Bool(bool)`
- `Choice { selected: usize, options: Vec<String> }`
- `Color(Color)` — sRGB-stored linear internally; see `display_text` for
  conversion at `:55-67`
- `KeyBinding(String)` — display string, e.g. `"Ctrl+S"`
- `ReadOnly(String)`
- `Section` — group header; rendered without a value cell

`display_text()` (`:40-72`) returns a `String` for each variant:
- `String`/`KeyBinding`/`ReadOnly`: cloned
- `Integer`: `to_string()`
- `Float`: `format!("{:.2}", f)`
- `Bool`: `"Yes"` / `"No"`
- `Choice`: option string at `selected` (empty if out of range)
- `Color`: `#RRGGBB` hex, sRGB-converted
- `Section`: empty string

`is_section()` (`:75-77`): pattern match on `Section`.

### 3.2 `PropertyNode` (`types.rs:83-94`)

Five fields:
- `node_id: u64` — stable identifier; maps 1:1 to HTS `NodeMeta.node_id`
- `label: String` — name-column display text
- `value: PropertyValue`
- `editable: bool`
- `parent_id: Option<u64>` — root nodes have `None`

### 3.3 `PropertyDataSource` trait (`types.rs:99-160`)

Required methods:
- `properties() -> Vec<PropertyNode>` (`:101`)
- `revision() -> u64` (`:104-105`)
- `commit(&mut self, node_id: u64, value: PropertyValue) -> bool` (`:109`)

Optional methods with defaults (multi-column hooks):
- `value_columns() -> Vec<String>` (`:123-125`) — default returns
  `vec!["Value".into()]`
- `cell_value(&self, node_id, column) -> Option<PropertyValue>`
  (`:133-135`) — default returns `None`
- `commit_cell(&mut self, node_id, column, value) -> bool` (`:143-149`)
  — default delegates to `commit()` only for column 0; returns `false`
  for columns ≥ 1
- `validate(&self, node_id, &value) -> Option<String>` (`:158-160`) —
  default returns `None`

---

## 4. Editor Widget Factory (`property_editor.rs:51-100`)

`create_edit_widget(value: &PropertyValue) -> Option<Box<dyn Widget>>`
maps each variant to a widget instance:

| Variant | Returned widget |
|---|---|
| `Bool(checked)` | `ComboBox` with two options `(0, "No")`/`(1, "Yes")`; input text set to current label (`:55-69`) |
| `String(s)` | `TextField::new().with_text(s.clone())` (`:71`) |
| `Integer(n)` | `TextField::new().with_text(n.to_string())` (`:72`) |
| `Float(f)` | `TextField::new().with_text(format!("{:.2}", f))` (`:73`) |
| `KeyBinding(_)` | `None` — no editor widget (capture mode handled by PE outer) (`:74`) |
| `Color(c)` | `TextField::new().with_text("#RRGGBB")` hex via `linear_to_srgb` (`:75-83`) |
| `Choice { selected, options }` | `ComboBox` with options from the vec; input text set to current selection (`:84-97`) |
| `ReadOnly(_)` \| `Section` | `None` (`:98`) |

`linear_to_srgb` (`:42-49`) is the standard linear→sRGB transfer
function returning `u8`.

---

## 5. Layout Constants (`property_editor.rs:103-109`)

- `TREE_INDENT_STEP: f32 = 20.0` — per-depth horizontal indent (px)
- `TREE_CONTROL_WIDTH: f32 = 16.0` — disclosure hit zone width
- `SEPARATOR_HIT_HALF_WIDTH: f32 = 3.0` — column separator hit slop
  (each side)

---

## 6. `ResizeState` Enum (`property_editor.rs:115-134`)

```rust
enum ResizeState {
    Idle,
    Armed    { column_id, start_x, initial_width },
    Dragging { column_id, start_x, initial_width },
}
```

Default = `Idle` (`:130-134`).

---

## 7. `PropertyEditorCore` (`property_editor.rs:140-220`)

Shared state held by `Rc<RefCell<…>>`. Forty-one fields. Grouped by role:

### 7.1 Composition / tree state
- `hts: HierarchicalTabularSubstrate` (`:142`)
- `nodes: HashMap<u64, PropertyNode>` (`:144`) — property metadata keyed
  by `node_id`
- `name_column_id: ColumnId` (`:146`)
- `value_column_id: ColumnId` (`:147`) — primary value column (column 0)
- `value_column_ids: Vec<ColumnId>` (`:195`) — all value columns
- `column_titles: HashMap<ColumnId, String>` (`:149`)
- `data_revision: u64` (`:157`) — tracked against
  `PropertyDataSource::revision()`
- `data_source: Option<Rc<RefCell<dyn PropertyDataSource>>>` (`:168`)

### 7.2 Focus / hover / scroll
- `focused: bool` (`:151`) — outer-widget focus mirror
- `focused_node_id: Option<u64>` (`:163`)
- `hovered_separator: Option<ColumnId>` (`:153`)
- `active_resize_separator: Option<ColumnId>` (`:155`)
- `requested_scroll_y: Option<f32>` (`:159`)
- `scale_factor: f32` (`:161`)

### 7.3 Editing state
- `editing_node_id: Option<u64>` (`:176`) — set on activation, cleared
  by Enter or Escape via `.take()`
- `editing_child_widget_id: Option<TreeWidgetId>` (`:178`)
- `editing_column: usize` (`:197`)
- `cancel_node_id: Option<u64>` (`:219`) — set on activation; comment
  states "Decoupled from editing_node_id which is touched by Enter"
- `pending_commit: Option<u64>` (`:181`) — set by outer keyboard
  handler, consumed by body layout
- `pending_cancel: Option<u64>` (`:184`)
- `keybind_capture: bool` (`:187`) — true when editing a `KeyBinding`
  property; no widget is mounted
- `validation_error: Option<String>` (`:199`)

### 7.4 Filter feature state
- `filter_query: Option<String>` (`:190`) — case-folded substring
- `filter_revision: u64` (`:193`)
- `filter_enabled: bool` (`:201`)
- `filter_child_node: Option<NodeId>` (`:203`) — internal TextField
- `filter_child_widget_id: Option<TreeWidgetId>` (`:205`)
- `filter_bar_height: f32` (`:207`) — 0.0 when disabled
- `scroll_area_node: Option<NodeId>` (`:210`)
- `outer_widget_id: Option<TreeWidgetId>` (`:213`)
- `pending_clear_filter_text: bool` (`:215`)

### 7.5 Body identity / chrome
- `body_widget_id: Option<TreeWidgetId>` (`:165`)
- `on_property_changed: Option<Box<dyn Fn(u64, &PropertyValue)>>`
  (`:171`)
- `tree_chrome: TreeChromeConfig` (`:173`) — initialized to
  `TreeChromeConfig::property_editor()` at construction
  (`:307`)

### 7.6 `commit_value` method (`:222-248`)

Called from multiple sites with the new committed value:
- If `editing_column == 0`, mutates `nodes[node_id].value` directly
  (`:233-235`)
- Calls `data_source.borrow_mut().commit_cell(node_id, column, …)`
  (`:240-241`)
- Calls `on_property_changed(node_id, &new_value)` if set (`:244-247`)

Reading `editing_column` (`:228`) — the local column is captured before
the borrow chain.

---

## 8. `PropertyEditor` Outer Widget (`property_editor.rs:259-1542`)

### 8.1 Struct (`:259-267`)
- `id: WidgetInternalId`
- `core: Rc<RefCell<PropertyEditorCore>>`
- `header_height: f32` (initialized 24.0 in `new()`, `:327`)
- `resize_state: ResizeState`
- `body_taken: bool` — guard for `create_body_widget()` (called at most
  once, asserted at `:345-348`)
- `last_filter_revision: u64`

### 8.2 `new()` (`:271-332`)
Constructs HTS with row height 24.0, two columns:
- Name: preferred 200, min 100
- Value: preferred 200, min 80, flex 1.0

All `Core` fields initialized to defaults; `value_column_ids` is empty
on construction (`:315`) — only populated by `set_data_source()`.

### 8.3 `enable_filter(enabled: bool)` (`:339-341`)
Sets `core.filter_enabled`. Actual filter TextField is created lazily
in layout (see §8.10).

### 8.4 `create_body_widget()` (`:344-351`)
Returns a new `PropertyEditorBody` cloned-sharing `self.core`. Asserts
`!body_taken`. Consumer adds this as content of a `ScrollArea`.

### 8.5 `set_data_source(...)` (`:357-409`)
- Reads `properties()` and `revision()` from source (`:358-361`)
- Moves nodes into `HashMap<u64, PropertyNode>` (`:364-367`)
- Reads `value_columns()` (`:370`) — list of column labels
- Constructs HTS columns: one Name column + one per value-column entry
  (`:373-385`)
- Populates `core.value_column_ids`, `core.value_column_id`,
  `core.name_column_id`, `core.column_titles`, `core.nodes`,
  `core.data_revision`, `core.data_source`
- Calls `rebuild_hts_data()` (`:408`)

### 8.6 `rebuild_hts_data()` (`:419-499`)
- Sorts nodes by `node_id` ascending (`:423-424`)
- If `filter_query` is `Some`:
    - First pass collects nodes whose lowercased `label` contains the
      lowercased query and are not Sections (`:431-438`)
    - Second pass adds parent nodes of matching nodes (one parent level
      only) (`:441-448`)
- Builds `id_to_phys`, `has_child_flags`, `depths` (`:463-487`)
- Builds `Vec<NodeMeta>` and calls `hts.set_tree_data(node_metas)`
  (`:489-498`)

### 8.7 `set_on_property_changed<F>(callback)` (`:505-510`)
Boxes the callback and stores it in `core.on_property_changed`.

### 8.8 Filter API
- `set_filter(query)` (`:520-529`) — lowercases query, sets
  `filter_query`/`filter_revision`
- `clear_filter()` (`:532-536`) — sets `filter_query = None`, bumps
  revision

### 8.9 `invalidate_data()` (`:543-547`)
Sets `core.data_revision = u64::MAX`. Comment states this forces re-read
on next layout pass; that re-read is not visible in this file (no
`if revision changed` block was found in the layout method during this
session's read of `:921-1030`).

### 8.10 `Widget for PropertyEditor::layout` (`:921-1030`)

Receives `constraints: Constraints` and `children: &[NodeId]`. Steps:
- Resolves HTS column geometry against `constraints.max_width` and
  current scale factor (`:933-935`)
- If `filter_enabled` and `filter_child_node.is_none()`, creates the
  internal filter `TextField` (`:937-981`):
    - Constructs `TextField::new().with_placeholder("Filter properties...")`
    - Calls `set_select_all_on_capture(true)`
    - Wires `on_change`: updates `filter_query`/`filter_revision`
    - Wires `on_cancel` (Escape from inside TextField): clears query, sets
      `pending_clear_filter_text`
    - Wires `set_on_submit_redirect(pe_wid)` and
      `set_on_escape_redirect(pe_wid)` — focus returns to PE outer
    - Adds the TextField as a child via `cx.tree.add_child`
- Lays out filter TextField at full width and height `filter_h` (28.0
  if enabled, else 0.0) (`:984-988`)
- If `filter_revision` changed, calls `rebuild_hts_data()` and marks
  scroll area dirty (`:991-998`)
- Identifies ScrollArea child node by exclusion (any child that is not
  the filter node) (`:1004-1015`)
- Lays out ScrollArea at `(0, filter_h + header_h)` size
  `(w, h - content_y)` (`:1019-1023`)
- Stores `filter_h` on core (`:1026`)
- Returns `LayoutResult::new(size, size)` with `size = (w, h)`

### 8.11 `Widget for PropertyEditor::paint` (`:1032-1120`)
- Stores `scene.scale_factor()` on core (`:1040`)
- Paints the header background at `y = rect.y + filter_h` (`:1043-1052`)
- Iterates `column_layout().header_slots()` (`:1055`):
    - Draws title text (clipped) for each column
    - Draws separator between adjacent columns (1px / 2px based on
      `hovered_separator` / `active_resize_separator`) (`:1091-1107`)
- Draws the bottom header border (`:1113-1119`)

### 8.12 `Widget for PropertyEditor::handle_event` (`:1122-1504`)

Diagnostic eprintln at the entry for Text/Key events (`:1122-1135`),
tagged `[PE-EVT]`.

For `Event::Pointer` with `Down | DoubleClick` and `button == Primary`:
- Calls `cx.request_focus()` (`:1144-1152`). Phase-unchecked.

Captures `outer_widget_id` on first event reception (`:1138-1140`).

#### 8.12.1 Target phase, key/text routing

`if phase == EventPhase::Target` (`:1154`):

Branches on whether `editing_node_id.is_some()` (`:1155`):

**A. Editing active + `Event::Key(ke)` where `ke.is_down`** (`:1158-1300`):

A.1. If `core.keybind_capture` (`:1160`):
- Diagnostic `[KB-CAP]` eprintln (`:1161-1168`)
- `Escape`: takes `editing_node_id` into `pending_cancel`, sets
  `keybind_capture = false`, returns `true` (`:1170-1183`)
- Modifier-only keys (Shift/Control/Alt/Meta): return `true`
  (consume, no commit) (`:1185-1190`)
- Plain `Backspace` (no modifiers): commits empty `KeyBinding`,
  clears state, returns `true` (`:1192-1210`)
- Otherwise: builds `Shortcut::from_key_and_modifiers`, commits
  `KeyBinding(display_string)`, clears state, returns `true`
  (`:1212-1225`)

A.2. Otherwise editing-with-keybind-off, key match:
- `Enter`: forwards event to `editing_child_widget_id` first
  (`:1236-1239`), then takes `editing_node_id` into `pending_commit`,
  invalidates layouts, returns `true` (`:1241-1250`)
- `Escape`: takes `cancel_node_id` (fallback to `editing_node_id`),
  clears `editing_node_id`, `editing_child_widget_id`,
  `validation_error`, `cancel_node_id`, sets `pending_cancel`,
  invalidates, returns `true` (`:1253-1276`)
- Default: dispatches to editing child; if not handled, absorbs
  Up/Down/Left/Right/Tab to prevent framework fallback (`:1278-1297`)

**B. Not editing + `Event::Key(ke)`** (`:1301-1304`):
- Calls `self.handle_keyboard(cx, ke)`

**C. Editing active + `Event::Text(te)`** (`:1305-1374`):

C.1. If `core.keybind_capture`:
- Bare letter (no Ctrl/Alt/Meta): commits as `Shortcut::key_only`,
  clears state, returns `true` (`:1307-1330`)
- Otherwise: consumes the event (returns `true`)

C.2. Otherwise, `te.text == "i"` (`:1333`):
- If the editing property is `Bool` or `Choice` (i.e. mounted widget
  is a ComboBox): forwards `'i'` to the child, then triggers
  `pending_commit` like Enter (`:1345-1366`)

C.3. Otherwise: forwards text to `editing_child_widget_id` via
`cx.dispatch_to_child` (`:1369-1372`)

**D. Not editing + `Event::Text(te)`** (`:1375-1378`):
- Calls `self.handle_text_input(cx, te)`

#### 8.12.2 Pointer (resize / hover)

Outside the Target-phase block, only Pointer events are handled
(`:1383-1503`). All non-Pointer events return `false` here.

Pointer routing:
- `Move + Idle`: hit-tests separator, sets `hovered_separator` and
  request col-resize cursor (`:1389-1406`)
- `Move + Armed`: transitions to `Dragging`, captures pointer, applies
  width (`:1407-1428`)
- `Move + Dragging`: applies width, invalidates layouts, requests
  continuous frames (`:1429-1447`)
- `Down + Primary + Idle + on-separator`: transitions to `Armed`
  (`:1449-1478`)
- `Up + Primary + Dragging`: releases pointer, calls `finalize_resize`
  (`:1483-1490`)
- `Up + Primary + Armed`: calls `finalize_resize` without releasing
  (was never captured) (`:1492-1498`)

### 8.13 `handle_keyboard(cx, event)` (`:623-759`)

Returns `true` for key-up events to prevent leak (`:624-626`).

- Escape while resizing: cancels resize, returns `true` (`:629-636`)
- Empty visible rows: absorbs Up/Down/Left/Right/Tab/Enter (`:645-657`)
- Otherwise resolves `current_vi`:
    - `Enter`: calls `activate_editing(cx)` and returns its value
      (`:665-668`)
    - `Up` / `Down`: moves focus by one row, calls `request_reveal`,
      invalidates layout, returns `true` (`:669-696`)
    - `Left`: if expanded → collapse current; else → move focus to parent
      (`:697-734`)
    - `Right`: if has children and collapsed → expand; else no-op
      (`:735-750`)
    - `Tab`: absorbs (returns `true`), comment notes
      "Full Tab-to-next-editable implementation is a follow-up task"
      (`:751-755`)
    - Default: returns `false`

### 8.14 `handle_text_input(cx, te)` (`:761-800`)

Diagnostic eprintln `[PE-HTINPUT]` at entry (`:766`).

Returns `false` if Ctrl/Alt/Meta is held, or if text is not exactly one
character (`:767-772`).

For single-char text:
- `j` / `J` → synthesizes `KeyCode::Down` and calls `handle_keyboard`
- `k` / `K` → `KeyCode::Up`
- `h` / `H` → `KeyCode::Left`
- `l` / `L` → `KeyCode::Right`
- `i` → calls `activate_editing(cx)` directly (no synthesis)
- `/` or `f` → if `filter_child_widget_id` is set, calls
  `cx.redirect_focus(wid)`, returns `true`
- otherwise → returns `false`

### 8.15 `activate_editing(cx)` (`:806-853`)

- Reads `focused_node_id`; returns `false` if `None` (`:807-813`)
- Checks `editable` and that value is not `Section`/`ReadOnly` (else
  returns `false`) (`:815-825`)
- Sets `core.editing_node_id`, `core.cancel_node_id`, and
  `core.editing_column = 0` (`:827-830`)
- Clears `core.keybind_capture` (`:835`)
- If the property is `KeyBinding(_)`, sets `core.keybind_capture = true`
  (`:838-846`)
- Invalidates outer layout and body layout, returns `true` (`:848-852`)

`activate_editing` does NOT mount any widget. Mounting happens during
the body's next `layout` pass when it observes
`core.editing_node_id != None`.

### 8.16 `request_reveal(node_id)` (`:856-874`)
Computes the row's vertical span; if outside viewport, sets
`core.requested_scroll_y` to bring it just inside (top or bottom edge).

### 8.17 `on_focus` / `on_blur` (`:1518-1532`)
- `on_focus`: sets `core.focused = true`, invalidates layout
- `on_blur`: sets `core.focused = false`; if resize state is
  non-`Idle`, releases pointer if dragging and calls `cancel_resize()`;
  invalidates layout

`on_blur` does NOT alter `editing_node_id` or any commit/cancel state.

### 8.18 `focusable() -> bool` (`:1514-1516`)
Returns `true`.

### 8.19 `PropertyEditorHandle` (`:890-919`)
External handle. Holds an `Rc<RefCell<PropertyEditorCore>>` clone. Three
methods (`set_filter`, `clear_filter`, `invalidate_data`) duplicate the
parent PE's equivalents, operating on the same core via the shared Rc.
The handle's `clear_filter` sets `pending_clear_filter_text = true` in
addition to clearing the query (`:912`).

---

## 9. `PropertyEditorBody` Inner Widget (`property_editor.rs:1549-2708`)

### 9.1 Struct (`:1549-1567`)
- `id: WidgetInternalId`
- `core: Rc<RefCell<PropertyEditorCore>>` — same Rc as outer PE
- `visible_rows: Vec<VisibleRow>` — snapshot from HTS each layout
- `first_sorted: usize`
- `viewport_height: f32`
- `content_height: f32`
- `value_widgets: HashMap<u64, NodeId>` — mounted editor child nodes
  keyed by `node_id`
- `editing_node_id: Option<u64>` — body-local mirror of editing identity
- `editing_original_text: Option<String>` — body-local original value
  string at activation
- `pending_commit: Option<u64>` — body-local; also drained from core's
  `pending_commit` (see `:1795-1800`)
- `pending_cancel: Option<u64>` — body-local; also drained from core's
  `pending_cancel` (see `:1801-1806`)

### 9.2 Hit-test helpers
- `hit_test_row(local_y) -> Option<usize>` (`:1587-1607`) — converts
  viewport-local Y to a visible-row index, accounting for scroll offset
- `is_on_separator(local_x) -> bool` (`:1610-1623`)
- `is_on_disclosure(local_x, vi) -> bool` (`:1626-1647`)

### 9.3 `Widget for PropertyEditorBody::layout` (`:1651-2089`)

Phases of work:

**P1. Pending-clear-filter-text consumer** (`:1661-1673`):
If `core.pending_clear_filter_text`, finds the filter TextField in the
tree and calls `set_text("")`, then clears the flag.

**P2. Viewport / visible-rows snapshot** (`:1675-1693`):
- Sets HTS viewport height
- Snapshots `visible_rows`, `row_height`, `scroll_offset`,
  `content_width`
- Computes `first_sorted`, `content_height`

**P3. Body widget id registration** (`:1709-1713`):
On first layout, registers self's `TreeWidgetId` on `core.body_widget_id`
so outer PE can invalidate body layout from key handlers.

**P4. ComboBox auto-commit poll** (`:1725-1793`):
If `editing_node_id == Some(nid)` and a widget exists for that node:
- Downcasts to `ComboBox` and calls `take_committed()`
- If a `CommittedValue::ExistingOption(id)` is returned:
    - For `Bool`: commits `Bool(id.raw() == 1)`
    - For `Choice`: commits `Choice { selected: id.raw() as usize, options }`
- Runs `validate()`; if error → stores `validation_error` and keeps
  editing open; else → calls `core.commit_value` and clears editing
  state on both body and core (`:1778-1790`)

**P5. Pending commit/cancel drain** (`:1795-1806`):
- `pending_commit = core.pending_commit.take().or(self.pending_commit.take())`
- `pending_cancel = core.pending_cancel.take().or(self.pending_cancel.take())`

**P6. Pending commit consumer** (`:1808-1923`):
If `pending_commit = Some(nid)` and the editing widget exists:
- Reads current `PropertyValue` from `core.nodes[nid]` (`:1811`)
- Reads new value from the mounted child widget per variant:
    - `String`/`Integer`/`Float`/`KeyBinding`/`Color`: reads `TextField::text()`,
      parses as needed (`:1814-1846`)
    - `Bool`/`Choice`: takes `ComboBox::take_committed()` (`:1847-1880`)
- If a new value was produced:
    - Calls `data_source.validate(...)`
    - If `Some(error)` → stores `validation_error`, sets `keep_editing`
      (`:1894-1898`)
    - Else → calls `core.commit_value(nid, val)` (`:1900-1901`)
- If `!keep_editing`:
    - Clears `editing_node_id`, `editing_original_text` (body),
      `editing_child_widget_id`, `keybind_capture`, `editing_column`,
      `cancel_node_id` (core) (`:1906-1916`)
- If `keep_editing`:
    - Restores `core.editing_node_id = Some(nid)` (`:1920`)

**P7. Pending cancel consumer** (`:1925-1936`):
- Clears `editing_node_id`, `editing_original_text` (body),
  `editing_child_widget_id`, `keybind_capture`, `editing_column` (core)
- Does NOT revert the value in `core.nodes[nid]` (cancel ≠ revert here)

**P8. Sync editing_node_id from core to body** (`:1939-1946`):
If body's `editing_node_id` is None, mirrors `core.editing_node_id` and
captures `editing_original_text` from the node's current `display_text()`.

**P9. Mount/unmount diff** (`:1948-2039`):
- Builds `needs_widget` set: contains `editing_node_id` if and only if
  it is in `visible_rows` (`:1952-1958`)
- Unmounts stale children (any `value_widgets` key not in `needs_widget`)
  via `cx.tree.remove_node(child_node)` (`:1961-1971`)
- Mounts new editing widget if absent:
    - Calls `create_edit_widget(p.value)` (`:1976-1981`)
    - If the widget is a `TextField`:
        - Wires `set_on_submit`: closure sets `core.pending_commit = Some(nid)`
          and `core.editing_node_id = None`
        - Wires `set_on_cancel`: closure sets `core.pending_cancel = Some(nid)`
          and `core.editing_node_id = None`
        - Calls `tf.set_start_captured(true)` (`:1999`)
        - Diagnostic eprintln `[PE-ACTIVATE-DIAG] #1` at `:2000-2003`
        - Sets `set_input_filter` per value type
          (Integer / Float / Color / other) (`:2004-2023`)
    - Adds child via `cx.tree.add_child(self_node_id, widget, None, 0)`
    - Stores `widget_id` on `core.editing_child_widget_id` (`:2028-2030`)
    - If widget is a `ComboBox`, calls `cb.open_popup()` immediately
      (`:2031-2036`)

**P10. Mounted-widget cell positioning** (`:2042-2084`):
- Computes which value column is the editing column (`core.editing_column`,
  defaulting to primary `value_column_id` if out of range) (`:2042-2053`)
- Iterates `visible_rows`; for each mounted widget, computes cell rect:
    - `cell_x = slot.x`, `cell_y = (first_sorted + i) * row_height`
    - `cell_w = slot.width`, `cell_h = row_height`
    - If the property is `Color`: offsets `cell_x` rightward by
      `swatch_size + 4` and shrinks `cell_w` correspondingly (`:2071-2077`)
- Calls `cx.layout_child` and `cx.set_child_rect` (`:2080-2081`)

**P11. Returns** `LayoutResult::new((available_width, available_height),
(content_width, content_height))` (`:2086-2088`).

### 9.4 `Widget for PropertyEditorBody::paint` (`:2091-2408`)

- Paints full-content background at row colors (`:2104-2114`)
- **Pass 1**: per-row backgrounds — Section header background, or
  alternating-stripe via `borders.subtle` at α=0.25, or selection
  background + focus border (`:2148-2195`)
- **Pass 3**: per-row content (`:2200-2367`) — label name, disclosure
  indicator (when applicable), value text. For each value column:
    - If a widget is mounted and `col_idx == editing_column`, skips the
      text paint for that cell (`:2315-2317`)
    - Color swatch in column 0 is painted regardless of editing state
      (`:2284-2312`)
    - Display text comes from `PropertyNode::value.display_text()` for
      column 0; from `data_source.cell_value(node_id, col_idx)` for
      columns ≥ 1 (`:2324-2336`)
    - If `keybind_capture && editing_node == this_row && col == editing_column`,
      paints `"Press a key combination..."` in muted color (`:2340-2347`)
- **Pass 4**: column body separators between adjacent columns
  (`:2370-2405`) — non-active separators at α-subtle, active/hovered
  separators at 2px focus/default color

### 9.5 `Widget for PropertyEditorBody::paint_overlay` (`:2410-2505`)

If `core.validation_error` is set and the editing row is visible:
paints a small tooltip below the editing cell on `LAYER_OVERLAY` —
rounded border ring + text-with-background.

### 9.6 `Widget for PropertyEditorBody::handle_event` (`:2507-2666`)

Returns `false` for Capture and Bubble phases (`:2508-2515`) and for
non-Pointer events (`:2521-2523`). Target-phase Pointer routing:

#### 9.6.1 `PointerEventKind::Down` (`:2526-2573`)
- Skips wrong button or absent rect
- Skips if on separator
- Hit-tests row; skips if off-row
- If editing on a different row: clears `body.editing_node_id`,
  `body.editing_original_text`, `core.editing_node_id`,
  `core.editing_column = 0` (NO `pending_cancel` flag set) (`:2547-2558`)
- Disclosure click: calls `hts.toggle_by_id(node_id)`, returns `true`
  (`:2561-2567`)
- Otherwise: sets `core.focused_node_id = Some(node_id)`, invalidates,
  returns `true` (`:2570-2572`)

The body does NOT call `cx.request_focus()` here — only the outer PE's
`handle_event` does that (`:1144-1152`), and it does so for any phase.

#### 9.6.2 `PointerEventKind::DoubleClick` (`:2574-2663`)
- Skips wrong button / no rect / on-separator / off-row
- Parent rows (`vr.has_children`): toggle expand/collapse, return `true`
  (`:2593-2597`)
- Editable leaf rows: set `editing_node_id`, `cancel_node_id`,
  `editing_column = clicked_column`, capture `editing_original_text`;
  if `KeyBinding`, set `keybind_capture = true`; invalidate, return
  `true` (`:2600-2660`)
    - `clicked_column` is computed by iterating `value_column_ids` and
      matching `local_x` against each body slot's range (`:2615-2632`)
- Non-editable / Section / ReadOnly: return `false`

### 9.7 Other body methods
- `sync_scroll(scroll_y)` (`:2668-2676`) — updates HTS scroll offset
- `take_requested_scroll_y()` (`:2678-2680`)
- `separator_hit_bands()` (`:2682-2695`) — returns body-coord X
  positions of column separators
- `needs_viewport_constraint() -> true` (`:2701-2703`)

---

## 10. Demo (`examples/property_editor.rs`)

### 10.1 `SettingsSource` (`:29-281`)
Implements `PropertyDataSource` with a static `Vec<PropertyNode>`:
- 4 sections (General, Appearance, Keybindings, Network), each with
  4 properties beneath
- 1 root-level `ReadOnly("0.7.0-alpha")` "Version" entry
- Property types exercised: `String`, `Integer`, `Float`, `Bool`,
  `Choice`, `Color`, `KeyBinding`, `ReadOnly`, `Section`
- `revision()` returns constant `1` (`:228-230`)
- `commit()` always returns `true` (`:232-234`)
- `validate()` (`:236-280`) inspects label and rejects:
    - "Auto-save Interval": `≤0` or `>86400`
    - "Proxy Port": `<1` or `>65535`
    - "Font Size": `<6` or `>72`
    - "Corner Radius": `<0`

### 10.2 `PropertyEditorDemoScreen` (`:283-376`)

In `build` (`:298-350`), constructs the tree once (`built = true` flag):
- `tree_root → Flex::column() → PropertyEditor (flex 1.0) → ScrollArea
   → PropertyEditorBody`
- Calls `editor.set_data_source(...)`, `editor.set_on_property_changed(...)`,
  `editor.enable_filter(true)`, `editor.create_body_widget()`
- Wires `ScrollArea::wire_content(body_id)`
- Sets `cx.tree.deferred_focus = Some(editor_id)` (`:347`)

`handle_input` (`:352-354`) returns `false` unconditionally (Demo Law
compliant — does not consume Escape, does not call request_exit).

### 10.3 `main()` (`:378-386`)
Initializes tracing, constructs `App` with 600×600 window, calls
`app.run(PropertyEditorDemoScreen::new())`.

### 10.4 Single-column only
The demo uses the default `PropertyDataSource::value_columns()` which
returns `vec!["Value"]`. Multi-column code paths (`cell_value`,
`commit_cell` for columns ≥1, multi-cell positioning, multi-column
header rendering) are not exercised by this demo.

---

## 11. Shared State Inventory (Where Editing Lives)

The same conceptual identifier — "the node currently being edited" —
appears in four places:

| Holder | Field | Type | Cleared by |
|---|---|---|---|
| `PropertyEditorCore` | `editing_node_id` | `Option<u64>` | Enter handler `.take()` (PE outer); Escape handler clears (PE outer); pending_commit/cancel consumer (body); cross-row click (body) |
| `PropertyEditorCore` | `cancel_node_id` | `Option<u64>` | Escape handler `.take()` (PE outer); pending_commit consumer (body) |
| `PropertyEditorBody` | `editing_node_id` | `Option<u64>` | pending_commit/cancel consumer; cross-row click; ComboBox auto-commit |
| `PropertyEditorBody` | `pending_commit` | `Option<u64>` | drained in body layout (joins core.pending_commit via `.or_else`) |
| `PropertyEditorBody` | `pending_cancel` | `Option<u64>` | drained in body layout |

`pending_commit` / `pending_cancel` on `PropertyEditorCore` and the
body's own `pending_commit` / `pending_cancel` are coalesced via
`Option::or_else` at body layout (`:1795-1806`). The TextField
`on_submit` / `on_cancel` callbacks set the core fields; the outer PE's
Enter/Escape handlers also set the core fields; the body's pointer
handler (cross-row click) clears state directly without setting either.

---

## 12. Commit Pipeline Surfaces

The "commit a value" operation is initiated from four distinct sites:

| Site | Trigger | Mechanism |
|---|---|---|
| Outer PE Enter key (`:1231-1252`) | Key event in editing | Forwards Enter to child, sets `core.pending_commit = Some(nid)`, takes `editing_node_id` |
| Outer PE `'i'` text in editing on ComboBox (`:1331-1366`) | TextInput while editing Bool/Choice | Forwards `'i'` to child, sets `core.pending_commit` |
| TextField `on_submit` callback (`:1987-1991`) | Internal TextField submit event | Sets `core.pending_commit`, clears `core.editing_node_id` |
| Body ComboBox auto-poll (`:1725-1793`) | Each layout, polls `take_committed()` | Calls `core.commit_value` directly (no pending_commit) |

Two paths bypass the pending_commit drain: ComboBox auto-poll calls
`commit_value` inline (`:1775`, `:1901`), and the keybind capture
branch in outer PE's Key arm calls `commit_value` inline
(`:1200-1216` and `:1216`).

---

## 13. Cancel Pipeline Surfaces

| Site | Trigger | Mechanism |
|---|---|---|
| Outer PE Escape key (`:1253-1276`) | Key event in editing, not keybind | Takes `cancel_node_id` (falls back to `editing_node_id`), sets `core.pending_cancel`, clears multiple core fields |
| Outer PE Escape in keybind capture (`:1170-1183`) | Key event when `keybind_capture` | Takes `editing_node_id` into `pending_cancel`, clears `keybind_capture` |
| TextField `on_cancel` callback (`:1994-1998`) | Internal TextField cancel | Sets `core.pending_cancel`, clears `core.editing_node_id` |
| Body cross-row click (`:2547-2558`) | Pointer Down on different row | Clears body and core editing fields directly; does NOT set `pending_cancel` |

The cross-row-click path skips the `pending_cancel` consumer and
therefore skips:
- Clearing `core.editing_child_widget_id`
- Clearing `core.keybind_capture`
- Clearing `core.editing_column`

---

## 14. Diagnostic Logging Currently In Source

| Tag | Location | Trigger |
|---|---|---|
| `[PE-EVT]` | `:1122-1135` | Every Text or Key event entering outer PE handle_event |
| `[KB-CAP]` | `:1162-1168` | Every key during keybind capture |
| `[PE-HTINPUT]` | `:766` | Every text event entering outer PE handle_text_input |
| `[PE-ACTIVATE-DIAG] #1` | `:2000-2003` | Each time the body mounts an editing TextField |

All four are unconditional `eprintln!` calls (no env-var or threshold
gating).

---

## 15. Mounted Editor Widgets (Concrete Bindings)

| `PropertyValue` variant | Mounted widget (`create_edit_widget`) |
|---|---|
| `Bool` | `ComboBox` with `[(0,"No"), (1,"Yes")]` |
| `String` | `TextField` |
| `Integer` | `TextField` (input filter: digits + `-`) |
| `Float` | `TextField` (input filter: digits + `.` + `-`) |
| `Color` | `TextField` (input filter: hex digits + `#`) |
| `KeyBinding` | `None` — handled by outer PE's `keybind_capture` branch |
| `Choice` | `ComboBox` populated from `options` |
| `ReadOnly` | `None` |
| `Section` | `None` |

Once mounted, a `TextField` has:
- `set_start_captured(true)` (`:1999`)
- `set_on_submit` → `core.pending_commit`
- `set_on_cancel` → `core.pending_cancel`
- type-specific `set_input_filter`

Once mounted, a `ComboBox` has:
- `cb.open_popup()` called immediately (`:2034`)
- No explicit submit/cancel wiring — committed value is polled from
  `cb.take_committed()` each layout (`:1727-1731`)

---

## 16. Items NOT Verified in This Session

The handoff document §6 bug list refers to file:line locations in
files outside `src/widgets/property_editor/`:

- `src/core/app.rs:6844-8628` (`App::run`)
- `src/core/app.rs:3157-3177` (`run_ui_loop` deferred_focus consumer)
- `src/core/event_router.rs:4507+` (text-input swallow)
- `src/core/event_router.rs:1211-1254` (`keyboard_capture_requested`)
- `src/core/event_router.rs:1256+` (release path)
- `src/core/widget/mod.rs:122-126` (`defer_focus_to_self`)
- `src/core/widget/mod.rs:1360-1363` (`request_keyboard_capture`)
- `src/core/widget/mod.rs:1400-1424` (`dispatch_to_child`)
- `src/core/event/mod.rs:2379-2418` (`InteractionDomainState`)
- `src/widgets/text_field.rs` capture-related fields (memory cites
  `:186, 256, 799-810, 1760-1762, 1764-1770`)

These were not read in this session and are not verified here. They
belong to subsequent steps (Bug Inventory will verify each before any
claim is made).

Additionally, the prior-session transcript archive at
`/mnt/transcripts/` is empty in this session; the transcript-derived
content of the Bug Inventory will need either a later session with
transcripts mounted, or treatment as carry-over from the handoff §6
seed list alone.

---

## 17. Document Sign-Off Conditions

This document is intended to be accepted as the truth of the current
implementation at session HEAD. Acceptance criteria:

- Every file:line citation can be re-verified independently.
- No claim makes a recommendation or implies a design choice.
- No SPEC conformance judgment is made (deferred to design-review).
- Items not verified in this session are explicitly listed in §16.

End of 01-status-quo.md.
