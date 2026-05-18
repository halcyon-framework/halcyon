# PE Rewrite — Step 0: TreeView Pattern Extraction

**Purpose.** Inventory the patterns TreeView uses to compose
HierarchicalTabularSubstrate (HTS), reuse `core/` shared utilities,
and split responsibilities between the composite outer widget, the
content body widget, and reconciled per-row child widgets.

**Scope.** Reference document. No code. No SPEC changes. No tasks.
Inputs to Step 1 (Behavior Matrix) and Step 2 (Design Document).

**Source of truth.** Line references against repo HEAD:
- `src/widgets/tree_view/mod.rs`
- `src/widgets/tree_view/tree_view.rs` (1224 lines)
- `src/widgets/tree_view/body.rs` (982 lines)
- `src/widgets/tree_view/disclosure_toggle.rs` (401 lines)
- `src/widgets/tree_view/footer.rs` (175 lines)
- `src/core/ordered_selection/mod.rs` (1185 lines)
- `src/engines/hierarchical/mod.rs` (593 lines)
- `src/core/widget_tree.rs:70-78` (WidgetKey)

---

## 1. Composition Shape

```
TreeView (composite)
  ├─ ScrollArea
  │   └─ TreeViewBody (content widget — owns HTS reads, paint, body events)
  └─ TreeViewFooter (optional, second child — pure visual)
```

- `TreeView::create_body_widget()` (`tree_view.rs:219-221`) returns
  a `TreeViewBody` constructed with a shared `Rc<RefCell<TreeViewCore>>`.
- `TreeView::create_footer_widget()` (`tree_view.rs:235-242`) returns
  a `TreeViewFooter` with the same shared core. Asserts single use.
- The caller wires the returned widgets: `TreeViewBody` becomes the
  content of a `ScrollArea`; that `ScrollArea` becomes `children[0]`
  of TreeView; the footer becomes `children[1]`.

**Composite layout** (`tree_view.rs:786-826`):

1. Cache theme values (`font_size`, `text_padding`) for event-path use.
2. **Resolve HTS column geometry once at composite level** (line 805):
   `core.hts.resolve_geometry(w, scale_factor)`. Body is a pure
   consumer — it never resolves geometry.
3. Layout `children[0]` (ScrollArea) at `(0, header_h, w, body_h)`.
4. Layout `children[1]` (footer, if present) at
   `(0, header_h + body_h, w, footer_height)`.

**Composite paint** (`tree_view.rs:828-936`): paints the header band
only. Body paints rows/cells/separators inside ScrollArea content
space; footer paints itself.

---

## 2. Shared State — `TreeViewCore`

`body.rs:63-100`. Lives behind `Rc<RefCell<…>>` (`tree_view.rs:163`).
Single source of truth for everything shared between outer, body,
and footer.

Fields and their owners (writer → readers):

| Field | Writer(s) | Reader(s) | Purpose |
|---|---|---|---|
| `hts: HierarchicalTabularSubstrate` | Outer (mutations), Body (scroll sync, visible_rows) | Outer, Body, Footer | Topology + geometry + virtualization authority. |
| `tree_column_id: Option<ColumnId>` | Outer (`set_tree_column`) | Body (paint, disclosure layout) | Which column gets tree indentation, disclosure, label. |
| `column_titles: HashMap<ColumnId, String>` | Outer (`set_column_title`) | Outer (paint header) | Header text. |
| `selection: OrderedSelectionState<u64>` | Outer + Body (via reducer) | Outer (keyboard guards), Body (paint highlights), Footer (read-only) | Identity-based selection + focus state. |
| `selection_drag_anchor: Option<u64>` | Body | Body | Active drag-select session anchor. |
| `selection_drag_active: bool` | Body | Body, Body event-phase gate (line 711) | Whether pointer drag is currently extending selection. |
| `selection_drag_did_extend: bool` | Body | Body (decides DragEnd vs ExtendTo on Up) | Distinguishes click+release from drag+release. |
| `hovered_separator: Option<ColumnId>` | Outer (PointerMove on header), Body (clears) | Outer (paint), Body (paint), Footer (paint) | Hover affordance for column separators. |
| `active_resize_separator: Option<ColumnId>` | Outer (PointerDown arm), Outer (finalize) | All three (paint) | Active resize visual. |
| `horizontal_scroll_link: Option<HorizontalScrollLink>` | Outer (set) | Outer (header paint), Body (separator hit-test), Footer (paint) | Header/footer ↔ ScrollArea horizontal alignment. |
| `focused: bool` | Outer (`on_focus`/`on_blur`) | Body (selection color: active vs inactive) | Whole-widget keyboard focus state. |
| `body_widget_id: Option<TreeWidgetId>` | Body (first event, `body.rs:702-704`) | Outer (`invalidate_layout_by_id`) | Allows outer to invalidate body when column widths change. |
| `requested_scroll_y: Option<f32>` | Outer (`request_scroll_to_focus`) | Body (`take_requested_scroll_y`) | One-shot scroll target after keyboard nav. |
| `scale_factor: f32` | Outer (paint, `:836`) | Outer (resolve_geometry input) | Cached DPI for event-path geometry resolution. |
| `row_widget_factory: Option<Box<dyn Fn(RowId) -> Box<dyn Widget>>>` | Outer (`set_row_widget_factory`) | Body (future use, SPEC-HAL-313) | Per-row expanded widget factory. |

**Property to preserve in PE.** Every shared concern has one writer
and a defined reader set. No field is mutated by both outer and body
in conflicting ways. No `pending_*` deferred-flag pipelines.

---

## 3. Selection / Focus Through the Shared Reducer

### 3.1 State

`OrderedSelectionState<u64>` (`core/ordered_selection/mod.rs:141-208`).
Generic over `ItemKey: Copy + Eq + Hash`. TreeView uses `u64` (node_id).
Holds:

- `focus_key: Option<ItemKey>` — single navigation target.
- `selected_keys: HashSet<ItemKey>` — identity-based selection.
- `selection_mode: SelectionMode` — None / Single / Multi.
- `anchor_key`, `range_anchor_key`, range session bookkeeping.
- Transaction state (Immediate vs Transactional — TreeView uses
  Immediate; PE almost certainly will too).

Constructed: `OrderedSelectionState::new(SelectionMode::Multi)`
(`tree_view.rs:188`).

### 3.2 Oracle

`HierarchicalTabularSubstrate` implements `OrderedIndex<u64>`
(`engines/hierarchical/mod.rs:574-593`):

- `len()` → `topology.sorted_indices().len()` (allocation-free).
- `key_at(index)` → `topology.node_id(sorted_indices[index])`.
- `index_of(key)` → `HashMap` lookup for physical row, then linear
  scan for sorted position. Acceptable cost (same pattern ListView's
  RowHeights oracle uses).

PE uses the identical oracle. No new trait impl needed for HTS;
already in production.

### 3.3 Action Set

`OrderedSelectionAction<ItemKey>` (`core/ordered_selection/mod.rs:548-627`).
Closed set the reducer accepts. Categories:

- **Focus movement (no modifier):** `FocusPrevious`, `FocusNext`,
  `FocusFirst`, `FocusLast`, `FocusPage { delta }`.
- **Focus + range extend (Shift):** `ExtendPrevious`, `ExtendNext`,
  `ExtendFirst`, `ExtendLast`, `ExtendPage { delta }`.
- **Focus-only movement (Ctrl):** `MoveFocusPrevious`, `MoveFocusNext`,
  `MoveFocusFirst`, `MoveFocusLast`, `MoveFocusPage { delta }`.
- **Direct selection:** `Select { key }`, `Toggle { key }`,
  `ExtendTo { key }`.
- **Drag selection:** `DragSelect { anchor, current }`, `DragEnd`.
- **Focus-based:** `ToggleFocused`, `FocusTo { key }`.
- **Bulk:** `ClearSelection`, `SelectAll`.

**All actions are row-only.** The action set has no concept of
"column". This is the boundary PE must cross — see §6.

### 3.4 Reducer Invocation Pattern

Single canonical form, used at every callsite in TreeView outer and
body:

```rust
let mut core = self.core.borrow_mut();
let core_ref = &mut *core;
reduce_ordered_selection(
    &mut core_ref.selection,
    OrderedSelectionAction::<action>,
    &core_ref.hts,
);
```

The `let core_ref = &mut *core;` pattern is required because the
reducer needs `&mut state` and `&oracle` simultaneously from the
same `RefMut` borrow. Direct `&mut core.selection, &core.hts` does
not compile (split borrow ambiguity through `RefMut`).

### 3.5 Side Effects (External to Reducer)

The reducer is pure. The caller is responsible for:

- `cx.invalidate_layout()` after any state-changing reduce
  (selection paint, focus border) — every reducer call in tree_view.rs
  is followed by this.
- `request_scroll_to_focus(core_ref)` after focus-changing actions
  (defined `tree_view.rs:51-72`, called e.g. `:618`, `:688`, `:772`).
- `ensure_focus_visible(core, &visible_rows)` after expand/collapse
  changes that may have hidden the focused node (defined
  `:74-124`, called e.g. `:570`, `:599`, `:636`, `:665`, `:902`).

PE inherits both helpers verbatim.

---

## 4. Keyboard Handling

**Owner: Outer.** `TreeView::handle_keyboard` (`tree_view.rs:535-776`)
is the entire keyboard surface. Body does not handle `Event::Key`.

Body explicitly ignores `Event::Text` (`tree_view.rs:947-966`) to
prevent double-dispatch on paired Key+Text platform events
(SPEC-HAL-176 + DAEDALUS §6 paired keyboard events).

Outer keyboard bindings translate keystrokes → `OrderedSelectionAction`
or HTS topology mutation:

| Keystroke | Action |
|---|---|
| Escape | Active resize → `cancel_resize`; else `ClearSelection` reducer call. |
| Ctrl+Right or Ctrl+l | HTS `expand_subtree_by_id(focus_id)` + ensure focus visible + scroll-to-focus. |
| Right or l (collapsed parent) | HTS `expand_by_id(node_id)` + reveal. |
| Right or l (expanded parent, next is child) | `FocusTo { child_id }` or `ExtendTo { child_id }` (Shift). |
| Ctrl+Left or Ctrl+h | HTS `collapse_subtree_by_id(focus_id)` + reveal. |
| Left or h (expanded node) | HTS `collapse_by_id` + reveal. |
| Left or h (depth>0) | Ascend to parent via `FocusTo` / `ExtendTo`. |
| Up / Down | `FocusPrevious` / `FocusNext` (+ Shift→Extend, +Ctrl→MoveFocus). |
| k / j | Same as Up / Down (vim aliases). |
| Home / End | `FocusFirst` / `FocusLast` (+ Shift, +Ctrl variants). |
| PageUp / PageDown | `FocusPage { delta: ±page_size }` (+ Shift variant). |
| Space | `ToggleFocused`. |
| Ctrl+a | `SelectAll`. |

**Page size derivation** (`:700-708`): from cached `body_height`
divided by `row_height`. Outer caches `body_height` from its own
layout pass (`:796`).

**Key/Text dispatch boundary.** Key events are dispatched in
`EventPhase::Target` only. Text events are explicitly dropped here
to avoid the double-dispatch documented in `:947-963`.

---

## 5. Pointer Handling

**Split:** Outer owns column-resize; Body owns row-selection and
expand/collapse-via-double-click.

### 5.1 Outer (`tree_view.rs:938-1192`)

Tracks `ResizeState { Idle | Armed | Dragging }` (`:133-145`).
Handles:

- `PointerMove` (Idle): hit-test separators, set `core.hovered_separator`,
  request `CursorIcon::ColResize`.
- `PointerMove` (Armed → Dragging): transition state, `cx.capture_pointer`,
  apply width via HTS, invalidate body layout.
- `PointerMove` (Dragging): apply width, invalidate body layout.
- `PointerDown` (Primary, Target/Bubble): hit-test separator, if hit,
  set `ResizeState::Armed`, set `active_resize_separator`.
- `PointerUp` (Dragging): `release_pointer` + `finalize_resize`.
- `PointerUp` (Armed): `finalize_resize` (no capture taken).
- `PointerDoubleClick` (Primary, on separator): compute auto-size
  width via `compute_auto_size_width`, apply via `apply_column_width`,
  `finalize_resize`.

**Phase discipline** (INV-SEPARATOR-HITTEST-EXCLUDES-SCROLLBAR):
separator events are accepted only in `Target` or `Bubble` phases,
never `Capture` — Capture phase events may belong to ScrollArea's
scrollbar overlay.

### 5.2 Body (`body.rs:699-914`)

Phase gate (`:711-714`):
```rust
if phase != EventPhase::Target && !(drag_active && phase == EventPhase::Capture) {
    return false;
}
```
Body accepts pointer in Target normally; during active drag-select,
also in Capture (because pointer was captured by body).

Per-event behavior:

- `PointerDown` (Primary):
    - Hit-test separator first via `is_on_separator(local_x)`
      (`body.rs:209-229`). If on separator, return `false` so the event
      bubbles to outer for resize arming. **Cross-layer cooperation
      boundary.**
    - Otherwise hit-test row via `hit_test_row(local_y)`.
    - Shift+click: arm drag session (set `selection_drag_anchor`,
      `selection_drag_active`, `selection_drag_did_extend = false`),
      `cx.capture_pointer`. No reducer call yet.
    - Non-shift click: clear drag session; dispatch `Select { key }`
      or `Toggle { key }` (Ctrl/Meta).
- `PointerMove`: only acts when `selection_drag_active`. If hit row
  ≠ anchor, dispatch `DragSelect { anchor, current }` and set
  `did_extend = true`.
- `PointerUp`: only acts when `selection_drag_active`.
    - If `did_extend`: dispatch `DragEnd`.
    - Else if anchor present (shift+click without movement): dispatch
      `ExtendTo { key: anchor }`.
    - Clear drag session, `release_pointer`.
- `PointerDoubleClick` (Primary, not on separator): if hit row has
  children, HTS `toggle_by_id(node_id)` + `ensure_focus_visible`.

### 5.3 Body↔Outer Signaling for Column Resize

- Body stores its `widget_id` in `core.body_widget_id` on first event
  (`body.rs:702-704`).
- Outer calls `cx.invalidate_layout_by_id(body_id)` after every
  column-width change (`tree_view.rs:1017-1019, 1036-1038, 1181-1183`).
- Body's `separator_hit_bands()` (`body.rs:942-954`) reports
  separator X positions to the framework so it can geometry-gate
  PointerDown bubbling for resize arming (per SPEC referenced as
  INV-RESIZE-ARM-FORWARDING).

---

## 6. Per-Row Child Widget Reconciliation (DisclosureToggle Pattern)

**This is the pattern PE editor-mounting will follow, scaled from
per-row to per-cell.**

### 6.1 Storage

`TreeViewBody::disclosure_nodes: HashMap<u64, NodeId>` (`body.rs:148`).
Keyed by stable `node_id` from HTS visible rows.

### 6.2 Reconciliation Loop (Body Layout)

`body.rs:262-370`:

1. Compute `visible_ids: HashSet<u64>` from `self.visible_rows`.
2. If tree column exists:
   a. Compute `eligible_ids`: subset of `visible_ids` for which
   `vr.has_children && fits_within_tree_col_clip`.
   b. **Remove stale**: iterate `disclosure_nodes` keys; for any not
   in `eligible_ids`, call `cx.tree.remove_node(child)` and remove
   from the map.
   c. **Create or reuse**: iterate `visible_rows`; for each eligible,
   either get existing `NodeId` (downcast widget to
   `DisclosureToggle`, call `set_expanded(vr.expanded)` to sync
   from HTS authority), or create a new `DisclosureToggle::new`
   with `on_toggle` closure that captures `core.clone()` and
   calls `core.borrow_mut().hts.toggle_by_id(node_id)`. Add child
   via `cx.tree.add_child(self_node_id, Box::new(dt), key, 0)`
   with `key = Some(WidgetKey::U64((node_id << 1) | 1))`.
   d. **Position**: `cx.layout_child(child, constraints)` followed
   by `cx.set_child_rect(child, RectF::new(bx, by, w, h))`. Rect
   is in **content-local** coordinates (inside ScrollArea content
   space). Body lives inside ScrollArea so the ScrollNode
   transforms automatically.
3. If no tree column: drain `disclosure_nodes`, removing all child
   nodes.

### 6.3 Key Encoding

`WidgetKey` is `enum { U64(u64), String(String) }` (`widget_tree.rs:75-78`).

TreeView packs: `WidgetKey::U64((node_id << 1) | 1)`. The `<<1 | 1`
guards against accidental id collision with other namespaces using
the same key space (low bit reserved).

**PE will pack `(node_id, column_index)` into one `u64`** —
encoding strategy is a Step 2 decision. Two candidates noted, not
chosen here:

- Bit-packed: `((node_id & MASK) << 16) | (column_index & 0xFFFF)`
  — assumes column_index fits in 16 bits (it does in any realistic
  PE).
- String: `WidgetKey::String(format!("{node_id}:{col}"))` — heap
  alloc per cell per layout pass. Reject.

### 6.4 Child Clip Enforcement

Body sets `self.tree_col_clip: Option<RectF>` during layout
(`body.rs:294`) and returns it from `clip_bounds()` (`:968-970`).
The framework intersects this with every child's paint rect,
constraining DisclosureToggle children to the tree column boundary
even if their nominal rect would overflow. Clip rect uses
**content-local Y coordinates** (height = `content_height`, not
viewport_height) so the ScrollNode coord shift remains correct
across any scroll offset.

**PE applies the same pattern per-column**: each editable column
needs a clip rect; either via multiple `clip_bounds` (not currently
supported) or a single clip per editor at child-position time.
Step 2 decision.

### 6.5 Toggle Callback Closure

`body.rs:343-346`:
```rust
let core_rc = self.core.clone();
let dt = DisclosureToggle::new(vr.expanded).on_toggle(move || {
    core_rc.borrow_mut().hts.toggle_by_id(node_id);
});
```
Closure captures the shared core by `Rc::clone` and a `Copy` u64.
HTS is the topology authority; the callback only requests; widget
reads back via `set_expanded` on next layout. **No widget owns
expansion state.**

PE editor callbacks follow the same pattern: closure captures
`Rc<RefCell<Core>>` plus the cell key; calls into core to dispatch
an edit intent. Cell value lives in PropertyDataSource (consumer
authority), not in the editor widget.

---

## 7. Scroll-to-Focus Helpers

Both `pub(crate)`, defined in `tree_view.rs:51-124`. PE will reuse
verbatim (signatures take `&mut TreeViewCore`; PE will need
equivalents taking `&mut PropertyEditorCore` with the same shape).

### 7.1 `request_scroll_to_focus(core)` (lines 51-72)

- If no `focus_key`: no-op.
- Compute `sorted_index` of focus via `core.hts.index_of(focus_id)`.
- Compute `row_top`, `row_bottom`.
- If row above viewport: set `core.requested_scroll_y = Some(row_top)`.
- If row below viewport: set `core.requested_scroll_y = Some(row_bottom - viewport_h)`.

### 7.2 `ensure_focus_visible(core, visible_rows)` (lines 74-124)

Called after topology mutations that may have hidden the focused
node (e.g., collapse of an ancestor).

- If `focus_key` is in current `visible_rows`: no-op.
- Else walk parent chain via `core.hts.topology().node_meta(phys).parent_index`;
  for each ancestor, check if it's visible; if so, dispatch
  `FocusTo { key: ancestor_id }` via reducer and return.
- Else (no visible ancestor): dispatch `FocusTo { key: first_visible }`.

### 7.3 Scroll Sync (Body → HTS)

`body.rs:923-931`:
```rust
fn sync_scroll(&mut self, scroll_y: f32) -> bool {
    let mut core = self.core.borrow_mut();
    let prev = core.hts.scroll_offset();
    if (scroll_y - prev).abs() < 0.01 { return false; }
    core.hts.scroll_to(scroll_y);
    true
}
```
Body implements `Widget::sync_scroll`; ScrollArea-aware framework
call routes the scroll offset from ScrollArea to HTS. Body returns
`true` if changed so framework marks layout dirty. PE inherits the
exact same impl.

### 7.4 Body → ScrollArea Scroll Request

`body.rs:938-940`:
```rust
fn take_requested_scroll_y(&mut self) -> Option<f32> {
    self.core.borrow_mut().requested_scroll_y.take()
}
```
ScrollArea-aware framework call drains the one-shot scroll target
set by outer's keyboard handler. PE inherits this verbatim.

---

## 8. Layout & Paint Phase Order Summary

### 8.1 Outer Layout (`tree_view.rs:786-826`)

1. Cache theme values (`font_size`, `text_padding`) for event path.
2. **Resolve HTS column geometry** (single resolution point per
   composite, line 805).
3. Layout `children[0]` (ScrollArea wrapping Body) at `(0, header_h, w, body_h)`.
4. Layout `children[1]` (Footer, if present).
5. Return `LayoutResult::new(size, size)` (composite size).

### 8.2 Body Layout (`body.rs:233-377`)

1. `core.hts.set_viewport_height(available_height)`.
2. `(visible, total_count) = core.hts.visible_rows_with_total()` —
   single topology evaluation, no second pass.
3. Compute `first_sorted = (scroll_offset / row_height).floor() as usize`.
4. Compute `content_height = total_count * row_height`.
5. Reconcile child widgets (DisclosureToggle map, §6.2 above).
6. Set `tree_col_clip` for `clip_bounds()`.
7. Return `LayoutResult::new(viewport_size, content_size)` — content
   size drives ScrollArea's scroll domain.

### 8.3 Body Paint (`body.rs:379-697`)

Z-order, from lowest layer up:

1. **LAYER_CONTENT - 2**: row background (full content extent).
2. **LAYER_CONTENT - 2**: per-row selection backgrounds (selected only).
3. **LAYER_CONTENT**: per-row focus borders (focused only).
4. **LAYER_CONTENT - 1**: tree guide lines (clipped to tree column;
   content-local clip rect spanning full visible row extent).
5. **LAYER_CONTENT**: per-cell content (icon + text label for tree
   column; non-tree columns currently empty).
6. **LAYER_CONTENT + 1**: column separators, subtle pass (not hovered,
   not active).
7. **LAYER_CONTENT + 2**: column separators, hovered/active pass
   (2px focus or default color).

DisclosureToggle children paint themselves at LAYER_CONTENT inside
the framework's child paint pass; their `clip_bounds` constraint
keeps them inside the tree column.

### 8.4 Outer Header Paint (`tree_view.rs:828-936`)

Single pass over `column_layout().header_slots()`:
- Header background fill.
- Per-slot clip; column title text.
- Per-slot separator (skip last column), respecting hover/active
  visual states (read from shared `core.hovered_separator`/`active_resize_separator`).

---

## 9. What Carries to PE Verbatim

Confirmed by reading: PE rewrite can import or replicate the
following exactly, no design changes needed.

1. **Composition shape** — Outer + ScrollArea + Body (+ optional
   Footer); shared `Rc<RefCell<Core>>`. §1.
2. **`OrderedSelectionState<u64>` + `reduce_ordered_selection`** —
   row-axis focus/selection state and the canonical mutation path. §3.
3. **HTS `OrderedIndex<u64>` impl** — already in production at
   `engines/hierarchical/mod.rs:574`. PE consumes; no change. §3.2.
4. **Reducer invocation pattern** — `let core_ref = &mut *core;
   reduce_ordered_selection(&mut core_ref.selection, action, &core_ref.hts)`.
   §3.4.
5. **`request_scroll_to_focus` and `ensure_focus_visible`** —
   helper shapes copy directly; signatures take a PE-local core. §7.1, §7.2.
6. **`sync_scroll` and `take_requested_scroll_y`** — body-layer
   ScrollArea integration. Verbatim impl. §7.3, §7.4.
7. **Body↔Outer signaling channels** — `body_widget_id` for
   invalidation, `requested_scroll_y` for scroll reveal, `focused`
   for active-vs-inactive selection paint, `hovered_separator`/
   `active_resize_separator` for resize visuals. §2.
8. **Child widget reconciliation pattern** — `HashMap<key, NodeId>`,
   stable `WidgetKey`, remove stale → reuse existing → create new,
   `cx.tree.add_child`/`remove_node`, `cx.layout_child` +
   `cx.set_child_rect`. §6.
9. **Toggle callback shape** — closure captures `Rc::clone(core)`,
   mutates HTS / dispatches intent. Editor widgets follow the same
   shape, with the cell key (`node_id`, `column_index`) closed over. §6.5.
10. **`clip_bounds()` for child clip enforcement** — content-local
    rect spanning full content extent. §6.4.
11. **Column resize (outer)** — `ResizeState` machine, hit-test
    bands, capture/release, finalize/cancel, double-click auto-size.
    PE has resizable column separators (per current SPEC-HAL-260
    §7.1); same impl. §5.1.
12. **Paired keyboard / TextInput discipline** — outer handles Key
    in Target; body drops Text to prevent double dispatch
    (`tree_view.rs:947-966`). §4. Required by SPEC-HAL-176 paired-event
    architecture.
13. **`TREE_INDENT_STEP = 20.0`, `TREE_CONTROL_WIDTH = 16.0`,
    `SEPARATOR_HIT_HALF_WIDTH = 3.0`** — constants; PE either imports
    from TreeView module (preferred) or duplicates (acceptable).

---

## 10. Cell-Mode Delta — What TreeView Lacks That PE Adds

The genuinely new work in PE. Each item is **PE-internal** initially
(OQ1 resolution); future extraction to a shared `engines/cell_navigation/`
crate is a non-breaking concern for Grid (SPEC-HAL-260 §14, deferred).

### D1. Cursor Addresses `(row, column)`, Not `row` Only

TreeView state: `OrderedSelectionState::focus_key: Option<u64>` —
single dimension.

PE state addition: column dimension. Two candidate shapes (Step 2
decision):

- **Wrapper**: PE Core holds `selection: OrderedSelectionState<u64>`
  (row dimension, unchanged) plus `focused_column: Option<ColumnId>`.
  Cell focus = `(selection.focus_key, focused_column)`. Reducer
  unchanged. Column moves are PE-local handlers (no reducer action).
- **Extension**: define new `OrderedSelectionState<(u64, ColumnId)>`
  with composite key. Requires `OrderedIndex<(u64, ColumnId)>` impl
  for HTS — currently only `OrderedIndex<u64>` exists. Larger blast
  radius into shared core; rejected for Phase 1.

Default: wrapper.

### D2. 2D Keyboard Navigation

TreeView only navigates rows. PE adds column-axis movement and
must decide what Left/Right do on each cell.

- Up / Down: row-axis. Same column preserved. Map directly to
  existing `FocusPrevious` / `FocusNext` reducer actions.
- Left / Right (PE-local): column-axis move. No reducer action;
  PE handler reads column layout, picks adjacent column, sets
  `focused_column`, calls `request_scroll_to_focus` (row part
  unchanged; horizontal reveal is a separate concern).
- Tree column behavior on the tree-column cursor: Left/Right
  reproduce TreeView's expand/collapse + ascend/descend semantics
  (`tree_view.rs:586-697`). PE's interaction policy decides whether
  the cursor "leaves" the tree column on collapsed-at-root Left or
  fully-expanded Right — JC's call, Step 2.

### D3. Tab / Shift+Tab — Cell-by-Cell, Wrap to Next Row

**This is the most architecturally subtle piece.** SPEC-HAL-328
governs it across both modes.

**Navigation mode (PE focused, no editor captured):** PE is a
Category S scope container (SPEC-HAL-328 §11.2). INV-F8: Tab is
trapped inside the scope. PE intercepts Tab in its Navigation-mode
keyboard handler: cell-by-cell forward, wrap to next row at end
of row. Shift+Tab: reverse, wrap to previous row.

**Capture mode (an editor widget owns the keyboard):** SPEC-HAL-328
§3.7 auto-capture chain:

1. Tab dispatched to captured editor first. Editor either handles
   internally (e.g. multi-line TextArea inserts tab) or returns
   `false`.
2. On unhandled: framework releases capture (`on_capture_leave`
   fires), runs `focus_next`, and if the new target is
   `capture_eligible`, re-enters capture immediately.

For Tab to advance cell-by-cell during Capture, every PE editor cell
must be reachable by framework `focus_next`. Options for Step 2:

- (a) Each mounted editor widget is a discrete focusable child in
  PE's child tree, ordered for structural Tab traversal. Framework
  `focus_next` then naturally lands on the next editor; if that
  editor is `capture_eligible`, auto-capture fires. Editor mount
  lifecycle drives "Tab order = cell order".
- (b) PE intercepts the editor's return-false signal at a higher
  level and runs its own cell-advance, then re-mounts and captures
  the next editor.

(a) is the SPEC-aligned answer: it uses framework focus_next +
auto-capture as designed. It requires that mounted editors register
their `tab_index` so structural order matches cell visit order.

Step 2 decision: pick (a) by default; (b) is the fallback if
auto-capture proves not to land precisely on the intended next cell.

### D4. Per-Cell Editor Widget Mount

TreeView mounts `DisclosureToggle`, one per row with children, keyed
by `node_id`. §6.

PE mounts an editor widget per **editable cell**, keyed by
`(node_id, column_index)`. Differences from TreeView's case:

- Key space is larger; encoding: `WidgetKey::U64((node_id << 16) | column_index)`
  candidate (Step 2 decision).
- Editor type varies by `PropertyValue` variant — factory function
  picks per cell. The existing `create_edit_widget` (current
  PE `property_editor.rs:53-100`) is candidate for carry-over;
  Step 2 revisits per OQ4/OQ5/OQ6 with Checkbox-for-Bool,
  ColorPickerField-for-Color, etc.
- Lifecycle hooks differ from disclosure: editor needs commit/cancel
  callbacks (closures into Core that emit intents to consumer's
  `commit_cell(node_id, column, value)` per
  `property_editor/types.rs:143`).

**Same reconciliation pattern.** Same `HashMap → remove stale →
reuse or create → layout_child + set_child_rect` loop. Same
`Rc::clone(core)` closure capture. Same `clip_bounds` discipline
(per-cell clip rect, not just per-column).

### D5. Edit Mode (View vs Edit Toggle)

TreeView has no concept of "edit". PE adds it.

Two display modes per editable cell:

- **View mode (default)**: cell renders a value display (text Label
  or similar). No editor widget mounted, OR editor widget mounted
  but in display-only state. The choice is per-editor:
    - TextField, SpinBox, ComboBox, ColorPickerField, KeybindCapture
      (if/when built — OQ6): mount on edit-begin, unmount on edit-end.
      Default view state shows a text/swatch Label.
    - Checkbox (OQ4): always-mounted; "edit" means a click that
      toggles. There is no separate edit mode. SPEC-HAL-328 §11.1:
      Checkbox is Category A (activation-only, not capture-eligible).
- **Edit mode**: editor widget mounted in cell rect, framework
  enters Capture on it (per SPEC-HAL-328 §3.1: Navigation → Capture
  via `enter_widget` action).

Edit triggers (per handoff §4.5 default, policy-driven):

- Single click: move cursor to cell (Navigation focus only, no edit).
- Double click: begin edit (mount editor, framework auto-captures).
- Keyboard `i` or `Enter` on focused editable cell: begin edit
  (per SPEC-HAL-328 §3.1 enter_widget action — framework runs the
  action when the cell-as-focusable-widget is `capture_eligible`).

For (i) and (Enter) to work via framework binding registry rather
than PE-local handlers, the editor mounted in the cell must be the
focused widget at the moment the key is pressed. This pushes edit
mount to happen on cursor-arrive (default mount, capture deferred)
rather than on edit-trigger (mount-on-demand). Step 2 trade-off:
mount-on-arrive (simpler, larger memory footprint) vs
mount-on-demand (PE intercepts `i`/`Enter` in Navigation handler,
calls own mount + request_capture). Default: mount-on-demand for
non-Checkbox editors; framework auto-capture handles Tab cell
traversal once edit is active.

### D6. Column-Kind Addressing

TreeView: `tree_column_id: Option<ColumnId>` — one privileged
column; everything else is identical "data" column.

PE: `ColumnKind { Data, NonData }` annotation per column (OQ3
resolution; binary enum, marked non-exhaustive for future widening
to `Name | Data | Indicator | Action`).

Used for:

- Section row cursor placement (handoff §4.2): on Section rows, the
  cursor lands on the first **NonData** column (the label column),
  not the first column unconditionally.
- Tree column identity is one specific NonData column; the existing
  `tree_column_id` continues to point at it.
- Per-cell editability: data columns are editable by default; the
  name (NonData, tree) column is not.

### D7. Section Row Handling

TreeView treats all rows uniformly for navigation. PE has Section
rows (`PropertyValue::Section`, `types.rs:34`).

Differences:

- Section row's value cell does not exist (handoff §4.2: cursor
  goes to first NonData column).
- Double-click on Section row's disclosure toggle still toggles
  expand/collapse (same as TreeView). Double-click on Section row's
  body (non-toggle area) per JC's interaction policy decision —
  Step 2.
- Section rows are still navigable via Up/Down (handoff §4.2
  confirmed: "Yes" to cursor on Section rows).

### D8. Interaction Policy Struct

TreeView has no policy struct; behaviors hard-coded.

PE introduces `PropertyEditorPolicy` per handoff §4. Required fields,
default values from JC's answers (handoff §4):

| Field | Default | Source |
|---|---|---|
| `wrap_behavior: WrapBehavior` | `WrapBehavior::NoWrap` | handoff §4.3 |
| `edit_trigger: EditTrigger` | `EditTrigger::DoubleClick` | handoff §4.5 |
| `pointer_down_action: PointerDownAction` | `MoveCursor` | handoff §4.5 |
| `hover_action: HoverAction` | `Highlight` | handoff §4.6 |
| `tab_within: TabWithin` | `CellByCell { wrap_to_next_row: true }` | handoff §4.4 |
| `section_row_cursor_column: SectionRowCursorColumn` | `FirstNonData` | handoff §4.2 |
| `header_click_action: HeaderClickAction` | `MirrorListViewTreeView` | handoff §4.8 |
| `empty_area_click: EmptyAreaClick` | `FocusEditor` | handoff §4.9 |

Policy fields are static configuration set via builder methods on
`PropertyEditor`. They do not change at runtime per call.

---

## 11. State-Ownership Pattern PE Inherits (Anti-Goals)

For contrast against the current PE's hand-rolled state (read for
the rewrite, not copied):

| Anti-pattern in current PE | TreeView equivalent | PE rewrite stance |
|---|---|---|
| `focused_node_id: Option<u64>` in Core | `core.selection.focus_key` (provided by reducer) | Use reducer state. Field deleted. |
| `editing_node_id`, `cancel_node_id`, `editing_child_widget_id`, `editing_column` (four-place mirror) | No equivalent — TreeView has no edit concept | PE introduces ONE `EditSession { cell_key, child_widget_id }` struct; single owner. |
| `pending_commit: Option<u64>`, `pending_cancel: Option<u64>` (deferred-flag pipeline) | No equivalent — TreeView dispatches intents synchronously inside event handlers | PE dispatches commit/cancel synchronously inside event handlers; no pending-flag pipeline. |
| `keybind_capture: bool` (hand-rolled capture) | No equivalent — TreeView uses framework `capture_pointer` only | PE either builds a real `KeybindCapture` widget (OQ6, awaiting JC) or routes through framework Capture mode on a placeholder. No boolean flag. |
| `pending_clear_filter_text: bool`, filter child node + widget id + bar height (5 fields for embedded filter) | No equivalent | PE filter feature (OQ8) — JC decision pending; if preserved, lives as a separate child widget with its own state, not threaded through Core. |

---

## 12. Boundaries This Document Does Not Cross

- No SPEC-HAL-260 v2 text. Step 3.
- No interaction-policy field semantics beyond names + defaults. Step 2.
- No editor lifecycle invariants. Step 2 / Step 3.
- No behavior matrix entries. Step 1.
- No task plan. Step 4.
- No code. Step 5.

---

## 13. Inputs Carried to Step 1 (Behavior Matrix)

- Reducer action set §3.3 — exhaustive vocabulary for row-axis state changes.
- Pointer event surface §5 — what TreeView demonstrates; PE extends with cell-level.
- Keyboard binding inventory §4 — TreeView's row-axis bindings; PE inherits and adds 2D + Tab.
- Cell-mode delta items D1–D8 — the dimensions that must be covered by new matrix rows.
- Interaction policy field list (D8) — axes whose default + alternates define rows in the matrix.

---

## 14. Inputs Carried to Step 2 (Design Document)

- Composition shape §1.
- State ownership table §2.
- Reducer invocation pattern §3.4.
- Reconciliation pattern §6.
- Layout/paint phase order §8.
- Verbatim-carry inventory §9.
- Cell-mode delta §10 with the two-or-three candidate shapes per item flagged for JC choice or design decision.
- Anti-goal inventory §11 (state fields that do NOT carry).

---

**End of Step 0.**
