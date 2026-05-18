# PE Rewrite — Step 2: Design Document (v3)

**Revisions in v3 (over v2).** §0.3 table: removed Pagination
row (N/A — HTS virtualization makes pagination irrelevant for
PE); removed Grouping row (split into static — already supported
via `PropertyValue::Section` — and dynamic — deferred, no design
opinion). §15 out-of-scope: data-layer-concerns bullet split
into filter/sort/search vs dynamic grouping vs pagination, each
with specific rationale. Added §0.2.5 "Read-only awareness"
clarifying that Data-Layer Sovereignty does not mean
obliviousness — PE reads data-layer state to display indicators
(sort, filter, grouping) without mutating it. §17.1 enumerates
§0.2.5 as a discrete SPEC input.

**Revisions in v2 (over v1).** Added §0 "Architectural Principle:
Data-Layer Sovereignty" per JC reminder. Tightened §14.2 U8
filter rationale to cite the principle explicitly. §17.1 carries
the principle to Step 3 (SPEC-HAL-260 v2) as an invariant.

**Purpose.** Specifies the architecture of the PropertyEditor
rewrite: composition, state ownership, cell-mode mechanism,
column model, interaction policy, intent flow, editor lifecycle,
and module organization. Closes underdetermined cells U1–U14 from
Step 1 §13 with rationale. Surfaces U7 (KeybindCapture, OQ6) and
U8 (filter, OQ8) for JC decision before Step 4 (task plan).

**Scope.** Reference document. No code. No SPEC text. The SPEC
(Step 3 → SPEC-HAL-260 v2) derives from this. The task plan
(Step 4) derives from this. CC tasks (Step 5) implement from this
via the SPEC.

**Inputs.** Step 0 (TreeView pattern extraction), Step 1 v2
(behavior matrix), handoff §4 + §8.

**Convention.** Where Step 1 said "Step 2 decides X", X is decided
here with rationale. Where Step 1 said "Step 2 confirms X", X is
confirmed here or amended with rationale.

---

## 0. Foundational Principle: Data-Layer Sovereignty

PE separates two state domains. The boundary between them is
architectural and applies to every feature, present and future.

### 0.1 The two domains

**Data domain** — owned by the consumer via `PropertyDataSource`:
- The set of property nodes (existence, count).
- Parent/child relationships (tree topology).
- The order rows appear in (default order, sort).
- The subset of rows currently visible (filter result).
- The values held in cells.
- Validation rules.
- Permission rules.
- Any per-cell formatting beyond `PropertyValue::display_text()`.

**View domain** — owned by `PropertyEditorCore`:
- Which rows are currently expanded (HTS).
- Which row holds focus (reducer).
- Which rows are selected (reducer).
- Which cell holds the cursor (`focused_column`).
- Column widths (HTS geometry).
- Column display order.
- Whether an edit session is active (`edit_session`).
- Hover state, scroll position.
- Cached results of permission / validation queries (display).

### 0.2 The rule

PE emits **intents** about data-domain concerns. The data layer
**decides**. PE never *applies* data-domain operations.

PE mutates view-domain state directly under the FORBID rules in
Step 1 §12.

### 0.2.5 Read-only awareness

Data-Layer Sovereignty does not mean PE is oblivious to data-layer
state. PE READS data-layer state to display it; PE does not MUTATE
it. Concrete examples:

- If data is sorted by column X descending, PE renders a sort
  indicator on column X's header. Sort state read from a
  `PropertyDataSource::sort_state()` query (not implemented in
  this rewrite — added when sort lands per §15).
- If a filter is active, PE may render "N of M shown" status or
  highlight the active-filter UI. Filter state read from
  `PropertyDataSource::filter_state()`.
- If grouping is applied (whether static via
  `PropertyValue::Section` or future-dynamic), PE renders group
  separators / counts as the consumer reports.

Pattern: widget READS via data-layer query; widget DISPLAYS based
on the result; widget does not mutate the underlying state.

This rewrite does not implement any of these queries (no sort /
filter / dynamic-grouping features land), but the principle
applies when they do. New data-layer query methods land on
`PropertyDataSource` as the corresponding features land.

### 0.3 Practical consequences

**Features that route to the data layer (PE provides UI affordance
only; data layer applies the logic):**

| Feature | Widget role | Data layer role |
|---|---|---|
| Filtering | Optional TextField child emits `FilterIntent { query }` | `PropertyDataSource` applies filter, returns filtered set via `properties()`, bumps `revision()`. |
| Sorting | Optional header click emits `SortIntent { column, direction }` | `properties()` returns sorted set; revision bumps. |
| Search / find | Optional TextField emits `SearchIntent { query }` | Consumer highlights matches in `display_text` or returns match metadata. |
| Cell display formatting | PE renders the value via `PropertyValue::display_text()` | Consumer may override via future trait hook for locale, units, format strings. |
| Validation | PE displays the error result | Consumer's `validate()` produces the error. |
| Permissions | PE caches per-frame; PE applies as gate | Consumer's `permission_check()` decides. |
| Edit commit | PE emits `RequestCommitEdit` | Consumer's `commit_cell()` accepts or rejects. |

**Not in the table:**

- **Pagination** — N/A for PE. Halcyon's HTS virtualization
  renders arbitrarily large datasets efficiently; PE has no
  pagination use case. The data layer hands all rows over at
  once; HTS visible-rows mechanism handles the rendering scale.
- **Static grouping** — already supported via
  `PropertyValue::Section` rows in the existing data model;
  consumer emits Section rows in `properties()`. This is a
  current capability, not a future-pending feature.
- **Dynamic grouping / aggregation** — deferred, no design
  opinion. Interaction with HTS virtualization is non-trivial
  (group structure changes row count and ordering dynamically).
  Not in scope for this rewrite.

**Features that stay in PE (view domain):**

- Tree expand/collapse — HTS owns expansion state; PE keyboard
  emits HTS calls.
- Selection — `OrderedSelectionState` reducer.
- Cell focus — `focused_column` + reducer `focus_key`.
- Edit session lifecycle (mount/unmount editor) — PE-local.
- Column resize, column reorder (future) — PE-local UI affordances.
- Hover, scroll position.

### 0.4 Enforcement

This rewrite implements only the features in §0.3's "stay in PE"
list. Filter, sort, etc. are explicitly out of scope (§15) and
their absence in the rewrite is a deliberate consequence of this
principle, not a missing feature.

If a future PE feature has UI surface that could be confused with
data-layer logic (e.g., a built-in filter TextField that filters
client-side), it MUST route through the data layer per §0.3.

**Invariant DLS-1: PE never mutates the visible set of rows, their
order, their values, or their validation/permission outcomes. PE
emits intents and reads back via `properties()` after revision
bump.**

This invariant lifts to SPEC-HAL-260 v2 (Step 3).

---

## 1. Composition

```
PropertyEditor (composite outer widget — focusable)
  ├─ ScrollArea (scroll state, scrollbars, clipping, smooth scroll)
  │   └─ PropertyEditorBody (content widget — owns paint, body pointer events)
  │         └─ HierarchicalTabularSubstrate (HTS)
  │             [via shared Rc<RefCell<PropertyEditorCore>>]
  └─ PropertyEditorFooter (optional, second child — pure visual)
```

Mirrors TreeView's composition exactly. The optional filter widget
(U8 / OQ8) is **not** in the structural diagram — see §15.

### 1.1 File structure

New module `src/widgets/property_editor_v2/` during build, swapped
to `src/widgets/property_editor/` once landed (handoff §8.1, §13).
Files:

| File | Contents | Approx size |
|---|---|---|
| `mod.rs` | Module banner with SPEC reference + invariants list. Public re-exports. | ~20 lines |
| `types.rs` | `PropertyValue`, `PropertyNode`, `PropertyDataSource` (carry over verbatim from current `property_editor/types.rs`). Plus new `ColumnKind`, `EditExitReason`, policy types, permission types. | ~200 lines |
| `property_editor.rs` | `PropertyEditor` composite outer widget. Keyboard handling. Column resize. | ~600 lines |
| `body.rs` | `PropertyEditorBody` content widget. Layout, paint, pointer events, child widget reconciliation. | ~700 lines |
| `core.rs` | `PropertyEditorCore` struct + helper functions (`request_scroll_to_focus`, `ensure_focus_visible`, `EditSession`). | ~150 lines |
| `policy.rs` | `PropertyEditorPolicy` + sub-enums. | ~80 lines |
| `editor_registry.rs` | `create_edit_widget` factory + per-variant editor mounting. Replaces current `create_edit_widget` at `property_editor.rs:53-100`. | ~150 lines |
| `footer.rs` | `PropertyEditorFooter`. Optional, parallels `tree_view/footer.rs`. | ~120 lines |

Total estimated: ~2,000 lines (vs current 2,888 in single `property_editor.rs`). The handoff §2 estimated 50–60 KB; this targets ~50 KB.

### 1.2 Re-use vs new construction

| Source | Carried over | New |
|---|---|---|
| `types.rs` PropertyValue, PropertyNode, PropertyDataSource | ✓ verbatim | adds ColumnKind, EditExitReason, PermissionQuery/Result/Action |
| `linear_to_srgb` helper | ✓ verbatim | — |
| Tree painting (`tabular_view/tree_paint.rs`) | ✓ via import | — |
| HTS (`engines/hierarchical/mod.rs`) | ✓ as consumer | — |
| `ordered_selection` reducer | ✓ as consumer | — |
| `core/scroll_container::HorizontalScrollLink` | ✓ as consumer | — |
| `core/event_router::Direction` | ✓ as consumer | — |
| `WidgetKey::U64` encoding | ✓ as consumer | new packing scheme (§7.3) |
| TreeView's body↔outer signaling pattern | ✓ pattern | adds cell-mode signals |
| `request_scroll_to_focus`, `ensure_focus_visible` | ✓ pattern | adapted to PE Core |
| TreeView's ResizeState machine | ✓ pattern | unchanged |
| `create_edit_widget` factory function | ✗ deleted | rewritten per §9 |
| Current `PropertyEditorCore` (30+ fields) | ✗ deleted | replaced per §3 |
| `pending_commit` / `pending_cancel` deferred flags | ✗ deleted | not needed |
| `keybind_capture: bool` flag | ✗ deleted | replaced per §14 (U7/OQ6) |
| Filter feature (current `enable_filter`, `filter_query`, etc.) | ✗ deleted (per §0.3 + U8 recommendation) | — |

---

## 2. PropertyEditorCore (state ownership)

Shared state behind `Rc<RefCell<PropertyEditorCore>>`. Single source
of truth for every concern shared between outer, body, and footer.

```rust
pub(crate) struct PropertyEditorCore {
    // --- Topology + geometry (HTS owns) ---
    pub(crate) hts: HierarchicalTabularSubstrate,
    pub(crate) column_kinds: HashMap<ColumnId, ColumnKind>,
    pub(crate) name_column_id: ColumnId,
    pub(crate) tree_column_id: ColumnId,
    pub(crate) value_column_ids: Vec<ColumnId>,
    pub(crate) column_titles: HashMap<ColumnId, String>,
    pub(crate) column_readonly: HashSet<ColumnId>,

    // --- Property data (consumer-provided) ---
    pub(crate) data_source: Option<Rc<RefCell<dyn PropertyDataSource>>>,
    pub(crate) property_nodes: HashMap<u64, PropertyNode>,
    pub(crate) data_revision: u64,

    // --- Row-axis selection / focus (reducer-managed) ---
    pub(crate) selection: OrderedSelectionState<u64>,

    // --- Column-axis focus (PE-local) ---
    pub(crate) focused_column: Option<ColumnId>,
    /// Last Data column the cursor was on, for restoration when
    /// returning from a Section row (U11 resolution).
    pub(crate) last_data_column: Option<ColumnId>,

    // --- Edit state (single-edit invariant) ---
    pub(crate) edit_session: Option<EditSession>,

    // --- Drag selection (inherited TreeView pattern) ---
    pub(crate) selection_drag_anchor: Option<u64>,
    pub(crate) selection_drag_active: bool,
    pub(crate) selection_drag_did_extend: bool,

    // --- Column resize (outer-managed; same as TreeView) ---
    pub(crate) hovered_separator: Option<ColumnId>,
    pub(crate) active_resize_separator: Option<ColumnId>,

    // --- Hover (cell-level, paint affordance) ---
    pub(crate) hovered_cell: Option<(u64, ColumnId)>,

    // --- Body↔outer signaling ---
    pub(crate) body_widget_id: Option<TreeWidgetId>,
    pub(crate) requested_scroll_y: Option<f32>,
    pub(crate) focused: bool,
    pub(crate) scale_factor: f32,
    pub(crate) horizontal_scroll_link: Option<HorizontalScrollLink>,

    // --- Interaction policy ---
    pub(crate) policy: PropertyEditorPolicy,

    // --- Validation feedback (display cache only; per §0 the
    // validation logic lives in PropertyDataSource::validate) ---
    pub(crate) validation_error: Option<String>,
}

pub(crate) struct EditSession {
    pub(crate) row_id: u64,
    pub(crate) column_id: ColumnId,
    pub(crate) child_widget_id: Option<TreeWidgetId>,
    pub(crate) editor_node_id: Option<NodeId>,
}
```

**Field count: 22 (vs current 30+).** Deleted fields:

- `focused_node_id` → use `selection.focus_key`
- `editing_node_id`, `cancel_node_id`, `editing_column`,
  `editing_child_widget_id` → consolidated into `edit_session`
- `pending_commit`, `pending_cancel` → no deferred-flag pipeline;
  intents dispatched synchronously in event handlers
- `keybind_capture` boolean → replaced by editor widget in
  `edit_session` (§14 U7/OQ6)
- `filter_*` (7 fields: `filter_query`, `filter_revision`,
  `filter_enabled`, `filter_child_node`, `filter_child_widget_id`,
  `filter_bar_height`, `pending_clear_filter_text`) → deleted per
  §0 Data-Layer Sovereignty; filtering is a data-layer concern.
- `tree_chrome` → folded into policy
- `scroll_area_node`, `outer_widget_id` → not needed in new
  composition

**Owners (writer → readers):**

| Field | Writer(s) | Reader(s) |
|---|---|---|
| `hts` | Outer (mutations via API), Body (visible_rows, scroll sync) | Outer, Body, Footer |
| `column_kinds` | Outer (builder API) | Outer, Body (paint, hit-test) |
| `name_column_id`, `tree_column_id`, `value_column_ids` | Outer (builder API + `rebuild_hts_data`) | Outer, Body |
| `column_titles` | Outer (builder API) | Outer (header paint) |
| `column_readonly` | Outer (builder API) | Outer, Body (edit gate) |
| `data_source` | Outer (`set_data_source`) | Outer, Body (read property nodes, commit values) |
| `property_nodes` | Outer (`rebuild_hts_data`) | Outer, Body (per-cell rendering) |
| `data_revision` | Outer (`rebuild_hts_data`) | Outer (revision compare) |
| `selection` | Outer + Body (via reducer) | Outer, Body, Footer |
| `focused_column` | Outer (keyboard) + Body (pointer) | Outer, Body (paint) |
| `last_data_column` | Outer (keyboard) + Body (pointer) when crossing row kinds | Outer, Body |
| `edit_session` | Body (mount on layout) + Outer (clear on commit/cancel) | Outer (guards), Body |
| `selection_drag_*` | Body | Body |
| `hovered_separator`, `active_resize_separator` | Outer | All (paint) |
| `hovered_cell` | Body | Body (paint) |
| `body_widget_id` | Body (first event) | Outer (invalidate) |
| `requested_scroll_y` | Outer (after keyboard nav) | Body (`take_requested_scroll_y`) |
| `focused` | Outer (`on_focus`/`on_blur`) | Body (paint color) |
| `scale_factor` | Outer (paint) | Outer (geometry resolve) |
| `horizontal_scroll_link` | Outer (init) | All (paint) |
| `policy` | Outer (builder API) | Outer, Body |
| `validation_error` | Outer (post-commit) | Body (paint inline) |

---

## 3. Cell-Mode Mechanism

### 3.1 Cursor addressing

Cursor = pair `(row_key, column_id)`:
- `row_key` = `core.selection.focus_key: Option<u64>` (reducer-managed)
- `column_id` = `core.focused_column: Option<ColumnId>` (PE-local)

Both are `Option` independently. Valid states:

| `focus_key` | `focused_column` | Meaning |
|---|---|---|
| `None` | `None` | No cursor. Initial state, or after scope-pop. |
| `Some(rk)` | `None` | Row-only focus. Transient — PE always promotes to a cell on next layout if data is present. |
| `Some(rk)` | `Some(cc)` | Cell focus. Normal operating state. |
| `None` | `Some(cc)` | Invalid. Cleared eagerly. |

**Invariant CELL-1: `focused_column` without `focus_key` is normalized to `(None, None)` at every layout entry.**

### 3.2 No reducer extension

Per Step 0 §10 D1, the rejected alternative was extending
`OrderedSelectionState` to `<(u64, ColumnId)>`. Confirmed rejection:

- HTS already implements `OrderedIndex<u64>` for row-axis;
  re-implementing for the composite key would require a parallel
  oracle.
- Column-axis is not row-ordered — there's no `next column` /
  `previous column` operation analogous to `FocusNext`/`Previous`
  in the row reducer.
- Selection-extend (ExtendTo, DragSelect) is row-axis only;
  column-mode selection (range of cells across rows × columns) is
  explicitly out of scope (handoff §3.4 confirmed by JC: "we don't
  have the spreadsheet mechanism right now").

Wrapper pattern is final: row reducer for row state, PE-local
field for column state.

### 3.3 Column navigation operations

Implemented as PE-local functions (no reducer); pure operations
on `core.focused_column` and `core.column_kinds` / `value_column_ids`:

```rust
fn focus_column_next(&mut self) -> bool;     // returns true if changed
fn focus_column_previous(&mut self) -> bool;
fn focus_column_first(&mut self) -> bool;    // navigable for current row's kind
fn focus_column_last(&mut self) -> bool;
fn focus_column_to(&mut self, column_id: ColumnId) -> bool;
```

Algorithm for "navigable column for row kind":

```rust
fn navigable_columns_for_row(&self, row_id: u64) -> &[ColumnId] {
    if self.is_section_row(row_id) {
        // Section rows: only first NonData column.
        // The tree column IS the first (and typically only) NonData column.
        std::slice::from_ref(&self.tree_column_id)
    } else {
        // Data rows: name column + all value columns, in display order.
        &self.all_columns_in_order
    }
}
```

### 3.4 Column preservation across row jumps (U11 resolution)

When `FocusNext`/`FocusPrevious` moves cursor between rows of
different kinds:

- **Data row → Section row**: cache current `focused_column` in
  `last_data_column`; set `focused_column = tree_column_id`.
- **Section row → Data row** with `last_data_column = Some(cc)`:
  set `focused_column = cc` if `cc` is in the new row's navigable
  columns; otherwise clamp to first Data column.
- **Section row → Data row** with `last_data_column = None`: set
  `focused_column = first data column` (skip name column —
  intuitive default for users entering data table region).

**Invariant CELL-2: After any row-axis focus change, `focused_column` is a member of `navigable_columns_for_row(new_row)`.**

`ensure_focus_visible` (Step 0 §3.5 helper) extended to enforce
CELL-2 after expand/collapse-induced re-anchor.

---

## 4. Column-Kind Model (U3-related, §6 of Step 1)

```rust
/// Non-exhaustive for future widening (Name | Indicator | Action | ...).
#[non_exhaustive]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ColumnKind {
    /// Holds property values; subject to per-cell editability.
    Data,
    /// Structural / informational (tree label, action buttons in
    /// future, indicators). Not editable. May render disclosure
    /// toggles. May be a cursor target on Section rows.
    NonData,
}
```

Stored per-column in `core.column_kinds: HashMap<ColumnId, ColumnKind>`.
Builder API:

```rust
impl PropertyEditor {
    pub fn add_name_column(&mut self, ...) -> ColumnId;   // NonData, sets tree_column_id
    pub fn add_value_column(&mut self, ...) -> ColumnId;  // Data
}
```

`tree_column_id` is one specific NonData column — by convention the
first one added, which is the name column. There is exactly one
tree column (HTS's `set_tree_column` API). Future widening could
allow multiple NonData columns (e.g., Name + Indicator); the
current rewrite emits one NonData (the name/tree column) and
≥1 Data columns.

---

## 5. Interaction Policy

```rust
#[derive(Clone, Debug)]
pub struct PropertyEditorPolicy {
    pub wrap_row_axis: WrapBehavior,            // default: NoWrap
    pub wrap_column_axis: WrapBehavior,         // default: NoWrap
    pub tab_at_row_end: TabRowEnd,              // default: WrapToNextRow
    pub tab_at_last_cell: TabBoundary,          // default: NoOp (INV-F8 trap)
    pub edit_trigger: EditTrigger,              // default: DoubleClick
    pub pointer_down_on_cell: PointerDownAction,// default: MoveCursor
    pub hover: HoverAction,                     // default: Highlight
    pub blur_disposition: EditDisposition,      // default: Commit
    pub click_elsewhere_disposition: EditDisposition, // default: Commit
    pub section_row_cursor_column: SectionCursorColumn, // default: FirstNonData
    pub header_click: HeaderClickAction,        // default: None
    pub empty_area_click: EmptyAreaClickAction, // default: FocusEditor
}

#[derive(Copy, Clone, Debug)]
pub enum WrapBehavior { NoWrap, Wrap }

#[derive(Copy, Clone, Debug)]
pub enum TabRowEnd { WrapToNextRow, StayInRow }

#[derive(Copy, Clone, Debug)]
pub enum TabBoundary { NoOp, WrapToFirstCell }

#[derive(Copy, Clone, Debug)]
pub enum EditTrigger { SingleClick, DoubleClick, EnterOrI, ManualOnly }

#[derive(Copy, Clone, Debug)]
pub enum PointerDownAction { MoveCursor, MoveCursorAndBeginEdit }

#[derive(Copy, Clone, Debug)]
pub enum HoverAction { None, Highlight }

#[derive(Copy, Clone, Debug)]
pub enum EditDisposition { Commit, Cancel }

#[derive(Copy, Clone, Debug)]
pub enum SectionCursorColumn { FirstNonData, FirstColumn }

#[derive(Copy, Clone, Debug)]
pub enum HeaderClickAction { None, Sort /* future, emits SortIntent to data layer per §0 */ }

#[derive(Copy, Clone, Debug)]
pub enum EmptyAreaClickAction { FocusEditor, NoOp }
```

`Default for PropertyEditorPolicy` produces the field defaults
above — matches handoff §4 + Step 1 matrix defaults.

Builder API for configuration:

```rust
impl PropertyEditor {
    pub fn with_policy(mut self, policy: PropertyEditorPolicy) -> Self { ... }
    pub fn with_wrap(mut self, row: WrapBehavior, col: WrapBehavior) -> Self { ... }
    pub fn with_edit_trigger(mut self, t: EditTrigger) -> Self { ... }
    // etc.
}
```

---

## 6. Per-Cell-Type Editor Registry

`src/widgets/property_editor_v2/editor_registry.rs`:

```rust
/// Factory: PropertyValue variant → editor widget.
/// Called by PE Body during edit-begin layout.
/// The closure mounts a fresh widget instance bound to the cell.
pub(crate) fn create_edit_widget(
    value: &PropertyValue,
    cell_key: (u64, ColumnId),
    on_exit: Box<dyn Fn(EditExitReason, Option<PropertyValue>)>,
) -> Box<dyn Widget> {
    match value {
        PropertyValue::String(s) => Box::new(make_text_field(s, cell_key, on_exit)),
        PropertyValue::Integer(n) => Box::new(make_spinbox_int(*n, cell_key, on_exit)),
        PropertyValue::Float(f)  => Box::new(make_spinbox_float(*f, cell_key, on_exit)),
        PropertyValue::Bool(_)   => panic!("Bool is always-mounted; not produced by create_edit_widget"),
        PropertyValue::Choice { selected, options } =>
            Box::new(make_combo_box(*selected, options.clone(), cell_key, on_exit)),
        PropertyValue::Color(c)  => Box::new(make_color_picker_field(*c, cell_key, on_exit)),
        PropertyValue::KeyBinding(s) => /* per OQ6 resolution — §14 */,
        PropertyValue::ReadOnly(_) => panic!("ReadOnly is non-editable; not produced"),
        PropertyValue::Section => panic!("Section is non-editable"),
    }
}

#[derive(Copy, Clone, Debug)]
pub enum EditExitReason {
    /// Editor signaled value should be committed.
    Commit,
    /// Editor signaled value should be discarded (Escape path).
    Cancel,
    /// Editor signaled commit and request cell-mode advance.
    CommitAndAdvance { direction: AdvanceDirection },
    /// Editor was forcibly unmounted (PE-side, e.g. blur policy=cancel).
    ForcedCancel,
}

#[derive(Copy, Clone, Debug)]
pub enum AdvanceDirection { Next, Previous }
```

The `on_exit` callback is the editor's signal back to PE. The
editor calls it with the appropriate reason + payload when:
- Enter pressed → `Commit` + value
- Escape pressed → `Cancel` + None
- Tab pressed → `CommitAndAdvance { Next }` + value
- Shift+Tab → `CommitAndAdvance { Previous }` + value
- Click outside / external blur (framework `on_capture_leave`) →
  PE-side check of release reason; editor internally calls
  `on_exit(Commit, value)` per category default

PE Body wires the `on_exit` closure during edit mount; the closure
captures `core: Rc<RefCell<PropertyEditorCore>>` and the cell key,
and dispatches into PE's intent handlers.

**Always-mounted Checkbox.** Bool cells DO NOT go through
`create_edit_widget`. Body's layout pass always-mounts a Checkbox
child for every visible Bool cell, keyed by `(node_id, column_id)`.
The Checkbox's `on_change` closure calls `consumer.commit_cell` directly.
Treated like DisclosureToggle in TreeView body — managed via a
`HashMap<(u64, ColumnId), NodeId>` separate from `edit_session`.

---

## 7. Child Widget Reconciliation

### 7.1 Two child widget pools

PE Body owns two pools of child widgets, both reconciled per
layout pass:

| Pool | Storage | Lifecycle | Purpose |
|---|---|---|---|
| `disclosure_toggles: HashMap<u64, NodeId>` | Keyed by `node_id` | Mount when row has children + is visible; unmount when not | Tree expand/collapse (identical to TreeView body) |
| `always_mounted_editors: HashMap<(u64, ColumnId), NodeId>` | Keyed by `(node_id, column_id)` | Mount when cell is Bool variant + cell is visible + permissions allow; unmount otherwise | Always-mounted editors (currently only Checkbox for Bool) |
| `edit_session.editor_node_id` | Single NodeId, in `core.edit_session` | Mount on `RequestBeginEdit`; unmount on commit/cancel | Active inline editor (TextField, SpinBox, ComboBox, ColorPickerField, KeyBinding) |

The mount-on-demand editor (third row) is **never** a member of a
HashMap — only one is active at any moment.

### 7.2 WidgetKey encoding

```rust
fn cell_widget_key(node_id: u64, column_index: u32) -> WidgetKey {
    // Bits 63..16: node_id low bits. Bits 15..1: column_index. Bit 0: type tag.
    // Type tag = 0: disclosure toggle. Tag = 1: cell editor.
    // node_id values used in practice are u32-class; high 32 bits are 0.
    // Column index fits in u16; cap at 32767 columns (well above realistic).
    let tag = 1u64;
    let col = (column_index as u64 & 0x7FFF) << 1;
    let node = (node_id & 0x0000_FFFF_FFFF_FFFF) << 16;
    WidgetKey::U64(node | col | tag)
}

fn disclosure_widget_key(node_id: u64) -> WidgetKey {
    WidgetKey::U64((node_id << 1) | 1)  // matches TreeView pattern
}
```

Cell editor keys live in a separate bit layout from disclosure keys
so the two pools' keys never collide. (TreeView uses bit-0=1
for disclosure; PE cell editors use a different bit layout via the
shifted node_id + column packing.)

### 7.3 Child clip enforcement

Body's `clip_bounds()` returns a clip rect for the tree column
(`tree_col_clip`, same as TreeView).

For non-tree-column always-mounted editors (Bool cells in Data
columns), the framework's `clip_bounds` mechanism currently
supports a SINGLE clip rect per parent widget. Multiple per-column
clips are not currently expressible via this hook.

**Decision: rely on the editor widget's own clip discipline.**
Each Checkbox / TextField / etc. paints inside its own rect set
by `cx.set_child_rect`. As long as the cell rect is correctly
sized, the editor's paint stays inside. This matches existing
ListView/TreeView body behavior — child widgets are responsible
for their own paint bounds.

A future enhancement (multi-clip child support in framework) would
allow stricter enforcement, but is out of scope for this rewrite.

---

## 8. Editor Lifecycle

### 8.1 Mount-on-demand (Step 0 D5 default — confirmed)

For E (TextField, SpinBox), G (ComboBox), H (ColorPickerField),
I (KeyBinding): editor is mounted only when an edit is active.

Sequence on `RequestBeginEdit { row, col }`:

1. **PE Outer handler** (keyboard) OR **PE Body handler** (pointer
   double-click) emits the intent by writing
   `core.edit_session = Some(EditSession { row, col, ... })`.
2. Caller invalidates layout: `cx.invalidate_layout_by_id(body_id)`.
3. Next layout pass: **Body layout** detects `edit_session = Some`
   without `editor_node_id`, calls `create_edit_widget`, adds as
   child to PE Body. Stores `editor_node_id` in session.
4. Body calls `cx.layout_child` + `cx.set_child_rect` to position
   editor inside the cell rect.
5. Body calls `cx.request_keyboard_capture(editor_widget_id)` to
   transition framework to Capture mode.
6. Editor's `on_capture_enter` fires (per editor category).

### 8.2 Edit exit

Triggered by editor's `on_exit` callback firing with an
`EditExitReason`. The closure (captured during mount) does:

```rust
// In editor_registry.rs, captured by editor instance
let on_exit_closure = {
    let core = core.clone();
    move |reason: EditExitReason, payload: Option<PropertyValue>| {
        let mut c = core.borrow_mut();
        let Some(session) = c.edit_session.as_ref() else { return; };
        let (row, col) = (session.row_id, session.column_id);
        drop(c);

        // Dispatch per reason:
        match reason {
            EditExitReason::Commit => {
                if let Some(value) = payload {
                    let mut ds = core.borrow().data_source.as_ref().unwrap().borrow_mut();
                    let accepted = ds.commit_cell(row, col_index(col), value);
                    // Reject feedback via validation_error if !accepted.
                }
                clear_session(&core);
            }
            EditExitReason::Cancel | EditExitReason::ForcedCancel => {
                clear_session(&core);
            }
            EditExitReason::CommitAndAdvance { direction } => {
                if let Some(value) = payload {
                    let _ = core.borrow().data_source.as_ref().unwrap()
                        .borrow_mut().commit_cell(row, col_index(col), value);
                }
                clear_session(&core);
                // PE-side cell advance:
                advance_cursor(&core, direction);
                // Maybe-begin-edit on new cell per policy (default: yes for Tab).
                maybe_begin_edit_on_cursor(&core);
            }
        }
        // Invalidate so unmount + new mount happens.
        cx.invalidate_layout_by_id(body_id);
    }
};
```

`clear_session` removes the editor child from the widget tree:

```rust
fn clear_session(core: &Rc<RefCell<PropertyEditorCore>>, tree: &mut WidgetTree) {
    let mut c = core.borrow_mut();
    if let Some(session) = c.edit_session.take() {
        if let Some(node_id) = session.editor_node_id {
            tree.remove_node(node_id);
        }
    }
    c.validation_error = None;
}
```

(The actual access to `cx.tree` is via Body's next layout pass —
the closure cannot directly mutate the tree. The closure sets
`edit_session = None`, and Body's next layout pass detects the
`None` + lingering `editor_node_id` and removes the child node.)

### 8.3 Release/disposition mapping (Step 1 §10.1 table — restated)

| Trigger | Editor calls `on_exit` with | Release path |
|---|---|---|
| Enter | `Commit { payload }` | Editor calls `cx.release_keyboard_capture` after `on_exit`. |
| Tab | `CommitAndAdvance { Next }` | Same. |
| Shift+Tab | `CommitAndAdvance { Previous }` | Same. |
| Escape | (does not call on_exit) | Framework releases unconditionally (SPEC-HAL-328 §3.2). Editor's `on_capture_leave` fires; in capture_leave handler, editor calls `on_exit(Cancel, None)`. |
| Click elsewhere (§3.5) | (does not call on_exit during the click) | Framework releases on capture transfer; editor's `on_capture_leave` calls `on_exit(Commit, value)` per category default. Policy (`click_elsewhere_disposition`) can override to Cancel. |
| PE on_blur (F2) | n/a | Outer's `on_blur` checks `edit_session`; if present, calls `on_exit(<policy.blur_disposition>, value)` synchronously, then framework's capture release follows naturally. |
| Programmatic focus change (§3.9) | n/a | Framework releases capture; editor's `on_capture_leave` per category default; PE-side: clear_session. (Default per Step 1 §10.1: cancel; alternative commit-via-policy.) |

### 8.4 Tab cell traversal mechanism (U9 resolution)

**Decision: option (b) — PE-driven cell advance, NOT framework-driven via focus_next + auto-capture.**

Rationale:

- Mount-on-demand makes per-cell focusable children impossible in
  Navigation mode (no editor mounted → no widget for focus_next
  to land on).
- The framework's auto-capture chain (SPEC-HAL-328 §3.7) is
  designed for adjacent capture-eligible widgets in structural
  order. PE's "next cell" is virtual until mounted.
- Option (b) keeps Tab semantics symmetric across Navigation and
  Capture modes:
    - Navigation Tab: PE handler advances cursor cell-by-cell.
    - Capture Tab: editor commits, fires `on_exit(CommitAndAdvance, value)`,
      PE handler advances cursor + mounts next editor + requests
      capture.
- The framework's auto-capture chain still fires in standard
  cross-widget scenarios (e.g., Tab from PE's last cell exits to
  next widget in app — though policy default
  `tab_at_last_cell: NoOp` prevents this).

Concrete implementation: PE Outer's `handle_keyboard` consumes Tab
in Navigation mode and returns `true` (consuming). Editor widgets
in Capture mode handle Tab internally per category, fire
`on_exit(CommitAndAdvance, ...)`, and return `true` to consume.

The framework's `release + focus_next + auto-capture` chain
(§3.7) is NOT invoked for PE-internal cell traversal. It's
reserved for boundary cases (Tab from PE's last cell to next app
widget, if policy allows).

---

## 9. Intent Flow

### 9.1 Pipeline

```
Input event (Pointer / Key / Lifecycle)
  ↓
PE handler (Outer for keyboard; Body for pointer)
  ↓
Decode → policy.interpret(event, state) → Intent
  ↓
Permission gate (§10) — Step 1 §2.6
  ↓
Intent dispatch:
  • Row-axis → reduce_ordered_selection(&mut state, action, &core.hts)
  • Column-axis → PE-local fn (focus_column_*)
  • Edit-axis → mutate core.edit_session + invalidate body layout
  • Tree-axis → core.hts.expand_by_id / collapse / toggle
  • Activation → category-specific (Checkbox child or HTS toggle)
  • Data-layer intent (filter, sort, …) → forwarded to data_source per §0
  ↓
Post-dispatch side effects:
  • request_scroll_to_focus(core) — after focus changes
  • ensure_focus_visible(core, visible_rows) — after tree changes
  • cx.invalidate_layout() — after any visible state change
  • cx.invalidate_layout_by_id(body_id) — after column width changes
```

### 9.2 Permission gate location

Single funnel point: `core.dispatch_intent(intent: PEIntent) -> bool`.

```rust
enum PEIntent {
    Selection(OrderedSelectionAction<u64>),
    Column(ColumnIntent),
    Edit(EditIntent),
    Tree(TreeIntent),
    Activate { row_id: u64 },
    // Data-layer intents — present even when no data-layer feature
    // is currently exposed via UI. Future filter/sort/etc. emit
    // these and route directly to data_source per §0.
    DataLayer(DataLayerIntent),
}

enum DataLayerIntent {
    // Reserved for future use; the enum exists so the seam is
    // present from day one. No variants emit in this rewrite.
}

impl PropertyEditorCore {
    pub(crate) fn dispatch_intent(&mut self, intent: PEIntent) -> bool {
        // Permission gate — Step 1 §2.6 seam.
        if let Some(ds) = &self.data_source {
            let query = self.build_permission_query(&intent);
            if ds.borrow().permission_check(query) == PermissionResult::Deny {
                return false;
            }
        }
        // Default: always-permit (per Step 1 §2.6 default impl).

        // Execute intent:
        match intent {
            PEIntent::Selection(action) => {
                reduce_ordered_selection(&mut self.selection, action, &self.hts);
            }
            PEIntent::Column(c) => self.apply_column_intent(c),
            PEIntent::Edit(e)   => self.apply_edit_intent(e),
            PEIntent::Tree(t)   => self.apply_tree_intent(t),
            PEIntent::Activate { row_id } => self.activate_row(row_id),
            PEIntent::DataLayer(d) => self.forward_to_data_layer(d),
        }
        true
    }
}
```

Every event handler that mutates state calls `dispatch_intent`.
No event handler mutates `selection`, `focused_column`, or
`edit_session` directly. (Body's drag-select callback also routes
through this funnel via `PEIntent::Selection`.)

This satisfies FORBID-PE-PERMISSION-BYPASS (Step 1 §12) trivially
because all intent emission goes through one chokepoint.

`PEIntent::DataLayer` is present as a reserved variant per §0; no
emitters in this rewrite, but the funnel honors future data-layer
intents without architectural change.

---

## 10. Permission Gate Seam (Step 1 §2.6 — location in code)

Per Step 1 §2.6, the seam is `PropertyDataSource::permission_check`
with default `PermissionResult::Permit`.

In `types.rs`:

```rust
pub struct PermissionQuery {
    pub row_id: u64,
    pub column_index: Option<usize>,  // None for row-only actions
    pub action: PermissionAction,
}

#[non_exhaustive]
#[derive(Copy, Clone, Debug)]
pub enum PermissionAction {
    Focus,
    Select,
    Edit,
    Activate,
    DragExtend,
    Tree,        // expand/collapse permission
}

#[derive(Copy, Clone, Debug)]
pub enum PermissionResult {
    Permit,
    Deny,
}

pub trait PropertyDataSource {
    // ... existing methods ...

    fn permission_check(&self, _query: PermissionQuery) -> PermissionResult {
        PermissionResult::Permit
    }
}
```

The action enum is `#[non_exhaustive]` so the access policy port
can extend it without breaking trait users.

Call site: only in `PropertyEditorCore::dispatch_intent` (§9.2).
Body's pointer/keyboard handlers compute the would-be intent and
pass to dispatch_intent; dispatch_intent applies the gate.

`PermissionQuery` construction from PEIntent:

```rust
fn build_permission_query(&self, intent: &PEIntent) -> PermissionQuery {
    match intent {
        PEIntent::Selection(action) => PermissionQuery {
            row_id: extract_row_from_action(action).unwrap_or(0),
            column_index: None,
            action: match action {
                OrderedSelectionAction::DragSelect { .. } => PermissionAction::DragExtend,
                _ => PermissionAction::Select,
            },
        },
        PEIntent::Column(c) => PermissionQuery {
            row_id: self.selection.focus_key.unwrap_or(0),
            column_index: Some(self.column_index_of(c.target_column())),
            action: PermissionAction::Focus,
        },
        PEIntent::Edit(e) => PermissionQuery {
            row_id: e.row_id(),
            column_index: Some(self.column_index_of(e.column_id())),
            action: PermissionAction::Edit,
        },
        PEIntent::Tree(t) => PermissionQuery {
            row_id: self.node_id_for_index(t.row_index()),
            column_index: None,
            action: PermissionAction::Tree,
        },
        PEIntent::Activate { row_id } => PermissionQuery {
            row_id: *row_id,
            column_index: None,
            action: PermissionAction::Activate,
        },
        PEIntent::DataLayer(_) => /* port supplies query shape for data-layer actions */
            PermissionQuery { row_id: 0, column_index: None, action: PermissionAction::Select /* placeholder */ },
    }
}
```

Per-frame caching deferred to access policy port (Step 1 §2.6
caching paragraph).

---

## 11. Body↔Outer Signaling (final)

All channels via `core: Rc<RefCell<PropertyEditorCore>>`. No direct
method calls between widgets.

Channels listed in §2 ownership table. New channels vs TreeView:

| Channel | Reader | Writer | Notes |
|---|---|---|---|
| `focused_column` | Body (paint cell focus border) | Outer (keyboard) + Body (pointer) | Distinct from row focus border. |
| `edit_session` | Body (layout: mount/unmount editor; paint: hide cell label when editor active) | Body (mount on intent), via callback after exit (clear) | Lives in Body's domain; Outer reads for keyboard guards. |
| `last_data_column` | Outer + Body (cursor restoration on row-kind transition) | Outer + Body | Updated whenever cursor moves to/from Data column on Data row. |
| `hovered_cell` | Body (paint) | Body (pointer Move) | Pure paint affordance. |
| `validation_error` | Body (paint inline error) | Outer (post-commit feedback) | Cleared by Body when error rect is replaced or edit re-enters. |

---

## 12. Layout & Paint Phase Order

### 12.1 PE Outer layout

1. Cache theme values (`font_size`, `text_padding`).
2. Resolve HTS column geometry once at composite level.
3. Layout `children[0]` (ScrollArea wrapping Body) at body area.
4. Layout `children[1]` (Footer) below.
5. If `edit_session.is_some()` and editor's `column_id` is column-resized
   between layouts: `cx.invalidate_layout_by_id(body_id)` to re-position
   editor child.

### 12.2 PE Body layout

1. `core.hts.set_viewport_height(...)`.
2. `(visible, total) = core.hts.visible_rows_with_total()`.
3. Compute `first_sorted`, `content_height`.
4. Reconcile `disclosure_toggles` pool (TreeView pattern).
5. Reconcile `always_mounted_editors` pool (Bool cells in visible
   Data rows).
6. **Edit session reconciliation:**
    - If `edit_session.is_some()` with `editor_node_id = None`:
      create editor via `create_edit_widget`, add as child, store
      `editor_node_id`, layout_child + set_child_rect inside cell,
      `cx.request_keyboard_capture(editor_widget_id)`.
    - If `edit_session.is_some()` with `editor_node_id = Some(n)`:
      keep existing; layout_child + set_child_rect (in case cell
      rect moved).
    - Body holds `current_edit_node: Option<NodeId>`, reconciles
      each layout pass: if `core.edit_session.is_none()` and
      `current_edit_node.is_some()`, remove and clear.
7. Set `tree_col_clip` for `clip_bounds`.
8. Return `LayoutResult::new(viewport_size, content_size)`.

### 12.3 PE Body paint

Z-order, lowest to highest:

1. **LAYER_CONTENT − 2**: row background.
2. **LAYER_CONTENT − 2**: per-row selection background.
3. **LAYER_CONTENT**: per-row focus border (selected/focused rows).
4. **LAYER_CONTENT**: per-cell focus border (additional, only at
   `(focus_key, focused_column)` cell).
5. **LAYER_CONTENT − 1**: tree guide lines (clipped to tree column).
6. **LAYER_CONTENT**: per-cell content — name column tree
   rendering, Data column value display label, validation error
   text (if any) on the editing cell.
7. **LAYER_CONTENT**: hovered cell highlight (subtle background
   tint).
8. **LAYER_CONTENT + 1**: column separators (subtle pass).
9. **LAYER_CONTENT + 2**: column separators (hovered/active pass).

Editor child widget paints inside its own cell rect at framework's
child paint pass — Body's paint logic does NOT paint the cell's
display label when `edit_session.row_id == this row` and
`edit_session.column_id == this column` (editor occupies the
visual space).

Always-mounted Bool Checkbox paints similarly at framework's child
paint pass; Body skips its own cell content for Bool cells.

---

## 13. Resolution of Underdetermined Cells

| ID | Decision | Rationale |
|---|---|---|
| **U1** | Right on expanded tree row → descend to first child; `cursor.column_id` preserved across descent (clamped via §3.4 if next row is Section). | Matches TreeView (`tree_view.rs:608-625`). Column preservation per CELL-2 invariant. |
| **U2** | Left on collapsed Section root → no-op. | NoWrap default; Section roots don't ascend. |
| **U3** | First-column Left → no-op (literal NoWrap). | Per handoff §4.3 wrap default; alternate (collapse parent via tree-style ascend) rejected — that's Left's tree-column behavior, not its data-column behavior. |
| **U4** | Last-column Right on leaf → no-op. | NoWrap default. |
| **U5** | Space on E/G/H/I cells → `ToggleFocused` (row selection toggle). | TreeView parity (`tree_view.rs:745`). SPEC-HAL-328 §3.3 ("activate focused thing without mode change") is consistent: the focused thing in PE is the row; row activation = toggle in selection. Edit-on-Space rejected (would contradict §3.3's "no mode change"). |
| **U6** | Header click → no-op. | Per handoff §4.8 (mirror ListView/TreeView). Sort-on-header is future feature; per §0 Data-Layer Sovereignty, will emit `SortIntent` to data layer when implemented. |
| **U7** | **DEFERRED TO JC — see §14.** | OQ6. |
| **U8** | **DEFERRED TO JC — see §14, recommendation (b) per §0.** | OQ8. |
| **U9** | Tab cell traversal: option (b), PE-driven. See §8.4. | Mount-on-demand precludes framework focus_next + auto-capture for cell-mode. |
| **U10** | Click-elsewhere disposition: commit (default per editor category). Policy-configurable via `click_elsewhere_disposition`. | Per editor category convention (SPEC-HAL-328 §11.3–§11.5). |
| **U11** | Cursor column preservation: cache `last_data_column` when Data row → Section row; restore on Section → Data row. See §3.4. | Avoids losing user's column context across navigations. |
| **U12** | Pointer Down on archetype C (Section row Data column): route to A's outcome (cursor moves to first NonData column). | Section row has only one navigable cell; any Section-row click lands on it. |
| **U13** | Pointer outside any cell (below last row): focus PE; cursor unchanged. | Per handoff §4.9. |
| **U14** | PE blur disposition: commit (default). Policy-configurable via `blur_disposition`. | Matches typical form-input behavior; user click-away expects save. |
| **U15** | Access policy port deferred; foundational seam in §10. | Per JC: "lay the foundational basis; full port comes later." |

---

## 14. Remaining Decisions for JC

### 14.1 U7 / OQ6 — KeyBinding editor widget

PE has `PropertyValue::KeyBinding(String)` in current types.rs. The
rewrite must handle this variant. Current PE uses a hand-rolled
`keybind_capture: bool` flag with no mounted widget — that's
deleted.

Two options, JC's call:

**(a) Minimum viable inline editor (recommended for this rewrite).**
PE rewrite includes a local `KeybindEditorField` widget defined in
`src/widgets/property_editor_v2/keybind_editor.rs`. ~150 lines.
- Capture-eligible widget.
- On `on_capture_enter`: clear display, show "Press a key..." prompt.
- On Key event in Capture: capture the key + modifiers, format as
  string (e.g. "Ctrl+Shift+S"), call `on_exit(Commit, KeyBinding(s))`.
- Escape via framework: emits `on_exit(Cancel, None)` per category
  default.
- Tab: commits current capture state if any, fires
  `on_exit(CommitAndAdvance, ...)`.

This is NOT a general-purpose Halcyon widget. It lives inside
PropertyEditor's module. If Halcyon later builds a shared
`KeybindCaptureField` widget, PE's local version is deleted and
the shared one substituted.

**(b) Build shared `KeybindCaptureField` widget as out-of-scope effort.**
PE rewrite blocks on this. Scope grows by ~300-500 lines (full
widget with theming, accessibility, etc.). Violates handoff §8.2
("All editor widgets... untouched. PE consumes them.").

**(c) Mark KeyBinding cells as non-editable for this rewrite.**
Archetype I collapses into D (display-only). User cannot rebind
keys via PE until a real widget exists. Reduces functionality
vs current PE.

Recommendation: (a). Self-contained, doesn't expand scope, matches
"minimum viable" rewrite philosophy.

### 14.2 U8 / OQ8 — Filter feature

Current PE has an embedded filter TextField (toggleable). 7
Core fields, ~150 lines of logic, embedded TextField child widget.

Per §0 Data-Layer Sovereignty, **filtering is a data-layer
concern.** The widget should not implement filter logic; if a
filter UI affordance exists, it emits `FilterIntent` and the data
layer applies the filter via `properties()`.

Three options:

**(a) Preserve filter feature with intent forwarding.** Rewrite
includes filter TextField as a child widget. TextField commit
emits `FilterIntent { query }`. PE forwards to a new
`PropertyDataSource::set_filter(query)` trait method. Consumer
applies, bumps revision, PE re-reads. Adds ~200 lines + 3 Core
fields (no more filter_revision / pending_clear_filter_text —
revision is consumer's). Still adds a TextField child and the
intent dispatch path.

**(b) Drop filter feature (recommended per §0).** New PE has no
filter UI affordance. Consumer wraps PE externally if filtering is
needed: consumer's `properties()` already returns the visible
subset, so filtering happens entirely in consumer's domain with
zero PE involvement. The widget loses the filter TextField; the
data layer keeps full sovereignty.

**(c) Stub the API; defer implementation.** `enable_filter` /
`set_filter` / `clear_filter` API present on PE; bodies are no-ops;
full implementation is a follow-up task post-rewrite.

Recommendation: (b). The current embedded filter is convenience,
not architecture. Per §0, even option (a) would route to data
layer — but option (a) still bakes a TextField into PE, which
constrains future use cases (custom filter UI, multi-field
filters, advanced query builders). (b) leaves the widget clean
and lets consumers compose whatever filter UI they need
externally. If JC wants filter in PE later, it returns as a
separate composable widget (e.g., `PropertyEditorFilterBar`) that
wraps PE, not as a baked-in feature.

---

## 15. Out of Scope (still)

Same as Step 0 §8.2 + handoff §8.2 + new from Step 1 §13 + §0
data-layer concerns:

- TabularSubstrate (SEALED BASE 164–178) — untouched.
- ListView, TreeView — untouched (PE mirrors TreeView; TreeView
  itself unchanged).
- HTS / hierarchical engines — untouched (consumed only).
- All editor widgets (TextField, SpinBox, Checkbox, ComboBox,
  ColorPickerField) — consumed, untouched. Exception: if JC picks
  U7(a), `KeybindEditorField` is created inside PE module (not in
  `src/widgets/`).
- Framework focus/capture/keyboard machinery (SPEC-HAL-038, 089,
  126, 140, 176, 184, 235, 326, 328) — comply with, do not modify.
- Access policy / permissions (full port) — deferred per U15.
- **Filter / sort / search** — per §0, data-layer concerns; not
  implemented in PE rewrite. UI affordances may return as future
  composable features that emit intents. New
  `PropertyDataSource` query methods (`sort_state`,
  `filter_state`, etc.) land alongside each feature so PE can
  display indicators per §0.2.5.
- **Dynamic grouping / aggregation** — deferred; interaction
  with HTS virtualization is non-trivial and has no design
  opinion at this time. Static grouping via
  `PropertyValue::Section` is already supported and is the data
  layer's choice.
- **Pagination** — N/A. HTS virtualization renders arbitrarily
  large datasets efficiently; PE has no pagination use case.
- File/Resource cell archetype — deferred per JC's interruption
  (general "resource" type covering file, link, etc.).
- Date / Duration / URL / Email / Range / Tags / other future
  PropertyValue variants — deferred.
- Multi-clip child widget support in framework — deferred.
- Sort on header click — deferred per U6. When implemented, emits
  `SortIntent` per §0.
- Context menu (P6 — right-click) — deferred per handoff §4.7.

---

## 16. Migration & Cleanup

Per handoff §8.1:

1. Build new module beside old: `src/widgets/property_editor_v2/`.
2. Old `src/widgets/property_editor/` continues to compile and run
   during the build. Showcase / demos that use it continue working.
3. Each Step 5 task is bounded: implements one section of the
   design doc.
4. Order (Step 4 / task plan):
   a. `types.rs` carry-over + new types (ColumnKind, EditExitReason, PermissionAction).
   b. `core.rs` skeleton (struct definition + constructor).
   c. `policy.rs`.
   d. `editor_registry.rs` with factory + types (sans KeybindEditor unless U7=a).
   e. `body.rs` skeleton (Widget impl skeleton, HTS wiring).
   f. `body.rs` layout (visible rows, geometry, scroll sync).
   g. `body.rs` paint (rows, cells, selection, focus).
   h. `body.rs` disclosure reconciliation.
   i. `body.rs` always-mounted editor reconciliation (Bool).
   j. `body.rs` edit_session reconciliation (mount-on-demand
   editors).
   k. `body.rs` pointer event handling (cell focus, drag-select,
   double-click activation).
   l. `property_editor.rs` (outer) skeleton + composition.
   m. `property_editor.rs` layout + paint (header).
   n. `property_editor.rs` keyboard handling (Navigation mode —
   all bindings).
   o. `property_editor.rs` column resize (TreeView pattern).
   p. `dispatch_intent` integration (permission gate location).
   q. `KeybindEditorField` (only if U7=a).
   r. Demo: multi-column showcase exercising every archetype.
   s. Swap import: `src/widgets/mod.rs` re-exports from `property_editor_v2`.
   t. Delete old `src/widgets/property_editor/`.

(Filter task (r) from v1 dropped — per U8 recommendation (b).)

Each task is bounded: ≤ ~200 lines new code, complete and
verifiable. Each has Pre-Flight header per `PRE-FLIGHT.md`.

---

## 17. Inputs Carried Forward

### 17.1 To Step 3 (SPEC-HAL-260 v2)

- §0 Data-Layer Sovereignty → new SPEC §3 "Architectural
  Principle" + INV-DLS-1 in SPEC invariants section.
- §0.2.5 Read-only awareness → SPEC §3 sub-clause covering
  display-side reads of data-layer state (sort indicators,
  filter status, group separators); PE awareness without
  mutation.
- §1 composition + file structure → SPEC §4 "PropertyEditor Structural Shape".
- §2 Core field set + ownership → SPEC §8 "PropertyEditor Composition" + invariants.
- §3 cell-mode mechanism → new SPEC §10 "Cell-Mode Navigation".
- §4 ColumnKind → SPEC §7 "Column Structure".
- §5 PropertyEditorPolicy → new SPEC §11 "Interaction Policy".
- §6 editor registry → SPEC §6 "Editor Mounting Strategy" (revised).
- §8 lifecycle → SPEC §9 "PropertyEditor Invariants" (revised, +cell-mode invariants).
- §9 intent flow → SPEC §12 "Intent Dispatch Pipeline" (new).
- §10 permission seam → SPEC §13 "Permission Gate" (new, foundational only).
- §12 paint/layout → SPEC §14 "Layout & Paint Phase Order" (new, detailed).
- §13 underdetermined resolutions → SPEC invariants where applicable.
- §15 out-of-scope → SPEC "Non-Goals" section.
- §16 migration plan → SPEC §15 "Migration Path" (revised).

### 17.2 To Step 4 (Task plan)

- §16 task order is the seed plan.
- Each task has Pre-Flight header citing §13/§10 invariants and
  §15 out-of-scope.
- JC decisions on U7 and U8 (§14) determine whether tasks (q) is
  included and whether the filter-related task is dropped (v2
  pre-drops it per recommendation (b)).

---

**End of Step 2 (v3).**
