# TreeView ↔ ListView Parity Reconciliation Audit

**Reconciled against:** commit `0e8c6c2` (HEAD of master)
**Scope:** Selection, Column System, Invalidation, Footer, Expansion API

---

## 1. Executive Delta Table

| Feature | ListView | TreeView | Verdict | Required Change |
|---------|----------|----------|---------|-----------------|
| **Selection state engine** | Yes — `OrderedSelectionState<RowId>` via `TabularSubstrate` (`tabular_view/mod.rs:1453`) | No — ad-hoc `selected_node: Option<u64>` on `TreeViewCore` (`body.rs:68`) | **Divergent** | Integrate `OrderedSelectionState` into TreeViewCore or HTS; remove ad-hoc fields |
| **Selection intent pipeline** | Yes — `IntentPolicy.interpret()` → `TabularIntent::Selection` → `handle_selection_intent()` → `reduce_ordered_selection()` (`tabular_view/mod.rs:1846-1924`) | No — direct `core.selected_node = Some(node_id)` assignment (`body.rs:779`) | **Missing** | Route selection through intent policy + reducer pipeline |
| **Multi-selection** | Yes — `SelectionMode::Multi` with `HashSet<RowId>` (`ordered_selection/mod.rs:99, 158`) | No — single node only (`body.rs:68`) | **Missing** | Integrate OrderedSelectionState with mode support |
| **Range selection (Shift)** | Yes — `ExtendTo` action + range sessions (`ordered_selection/mod.rs:762-848, 928-950`) | No | **Missing** | Integrate via intent pipeline |
| **Toggle selection (Ctrl/Cmd)** | Yes — `Toggle` action (`ordered_selection/mod.rs:918-926`) | No | **Missing** | Integrate via intent pipeline |
| **Selection anchor** | Yes — `anchor_key` + `range_anchor_key` (`ordered_selection/mod.rs:168-172`) | No | **Missing** | Comes with OrderedSelectionState integration |
| **Keyboard navigation** | Yes — Up/Down/Home/End/PgUp/PgDn → intent dispatch (`list_view.rs:349-441`) | No — zero keyboard handling (`tree_view/` has no `KeyCode` references) | **Missing** | Add `handle_keyboard()` to TreeView with intent dispatch |
| **Drag-select** | Yes — `DragSelect`/`DragEnd` actions + pointer capture (`body.rs:690-698, 603-630`) | No | **Missing** | Add drag selection with intent pipeline |
| **Selection paint: inactive focus** | Yes — `row_selected_inactive` color when list unfocused (`body.rs:254-255`) | No — uses `row_selected` always (`body.rs:442`) | **Divergent** | Add `list_focused` state check to TreeViewBody paint |
| **Selection paint: zebra striping** | Yes — alt rows use `row_background_alt` (`body.rs:258`) | No — uniform background (`body.rs:437-453`, only paints selected/focused) | **Missing** | Add zebra striping to TreeViewBody paint |
| **Column resize** | Yes — `ResizeState` machine (`list_view.rs:54-77`) | Yes — mirrors ListView (`tree_view.rs:37-53`) | **Parity** | None |
| **Column reorder** | Yes — `ColumnDragState` + animations (`list_view.rs:68-86, 870-1072`) | No — no drag state, no reorder surface | **Missing** | Add `ColumnDragState` machine + `ReorderIntent` dispatch |
| **Column pinning** | Yes — Cmd/Ctrl+Click → `PinnedLeft`/`PinnedRight` (`list_view.rs:541-600, 2061-2086`) | No — all columns `Scrollable` only | **Missing** | Add pin toggle surface + domain-aware paint in body/footer |
| **Column visibility** | Yes — `set_column_visible()`, `toggle_column_visible()`, `is_column_visible()` (`list_view.rs:202-218`) | No — no visibility API | **Missing** | Add visibility API delegating to HTS/column model |
| **Column config persistence** | Yes — `view_config::save_column_config()` at all mutation sites | No | **Missing** | Add config persistence hooks |
| **Resize invalidation** | Yes — `invalidate_layout_by_id(body_id)` at every width change (`list_view.rs:1950,1990,2261`) | Yes — same pattern (`tree_view.rs:551-553, 569-573, 715-718`) | **Parity** | None |
| **Header per-slot clip** | Yes — `begin_clip`/`end_clip` per cell with ghost occlusion (`list_view.rs:1309-1341`) | Yes — `begin_clip`/`end_clip` per cell, no ghost occlusion (not needed) (`tree_view.rs:454-469`) | **Parity** | None (ghost occlusion only relevant with reorder) |
| **Footer widget** | Yes — `ListViewFooter` with separator paint + hit-test (`footer.rs:1-354`) | Yes — `TreeViewFooter` with separator paint, no hit-test logic (`footer.rs:1-174`) | **Partial** | TreeViewFooter `handle_event` returns false; resize arming works via bubble to TreeView |
| **Footer renderer hook** | No — ListView footer renders separators only, no `set_footer_renderer()` | No | **Parity** (both absent) | None |
| **Expand/collapse: id-based API** | N/A | Partial — public API uses `row_index` (`tree_view.rs:184-196`); DisclosureToggle uses `toggle_by_id(node_id)` (`body.rs:331`) | **Violation** (FORBIDDEN-2) | Add `expand_by_id()`, `collapse_by_id()`, `toggle_by_id()` to TreeView public API |
| **Expand/collapse: bulk ops** | N/A | Missing — no `expand_all()`, `collapse_all()`, `expand_subtree()`, `collapse_subtree()` on TreeView or HTS | **Missing** | Add bulk ops to HTS, expose on TreeView |

---

## 2. Evidence Pack

### 2.1 Selection Pipeline (events → intent → state mutation → paint)

**ListView does:**
- `ListViewBody::handle_event` (PointerDown) at `body.rs:638` → builds `IntentInput::Click` at `body.rs:675-678` → calls `policy.interpret()` at `body.rs:680` → dispatches intents via `core.substrate.handle_intent()` at `body.rs:703`
- `ListView::handle_keyboard` at `list_view.rs:349` → builds `IntentInput::KeyPress` at `list_view.rs:423-426` → calls `policy.interpret()` at `list_view.rs:427` → dispatches via `core.substrate.handle_intent()` at `list_view.rs:432`
- `TabularSubstrate::handle_intent` → `handle_selection_intent` at `tabular_view/mod.rs:1846` → maps `SelectionIntent` → `OrderedSelectionAction` at `tabular_view/mod.rs:1860-1877` → calls `reduce_ordered_selection()` at `tabular_view/mod.rs:1881-1885`
- Paint reads `core.substrate.ordered_selection().is_selected(row_id)` at `body.rs:245-248`

**TreeView does:**
- `TreeViewBody::handle_event` (PointerDown) at `body.rs:723` → direct assignment `core.selected_node = Some(node_id)` at `body.rs:779` and `core.focused_node = Some(node_id)` at `body.rs:780`
- No keyboard handling (zero `KeyCode`/`KeyEvent` references in `tree_view/`)
- No intent policy, no reducer, no OrderedSelectionState
- Paint reads `selected_node == Some(vr.node_id)` at `body.rs:435`

**Mismatch:** TreeView bypasses the entire intent-policy-reducer pipeline. Selection is a raw `Option<u64>` field mutated directly on pointer down, with no modifier key interpretation, no multi-select, no range, no toggle, no anchor, and no keyboard navigation. The full pipeline (IntentPolicy → SelectionIntent → OrderedSelectionAction → reduce_ordered_selection → state) is absent.

### 2.2 Selection Semantics (single/multi/range/toggle/anchor/focus)

**ListView does:**
- `SelectionMode` enum: `None`, `Single`, `Multi` at `ordered_selection/mod.rs:92-100`
- Default: `SelectionMode::Multi` at `list_view/core.rs:217`
- `selected_keys: HashSet<ItemKey>` at `ordered_selection/mod.rs:158` — holds 0..N selected items
- `anchor_key: Option<ItemKey>` at `ordered_selection/mod.rs:168` — persistent anchor
- `range_anchor_key: Option<ItemKey>` at `ordered_selection/mod.rs:172` — Shift-range anchor
- `focus_key: Option<ItemKey>` at `ordered_selection/mod.rs:150` — keyboard focus position
- Range sessions: `begin_range_session()` at `ordered_selection/mod.rs:325`, `apply_range_session()` at `ordered_selection/mod.rs:339`

**TreeView does:**
- `selected_node: Option<u64>` at `body.rs:68` — single item only
- `focused_node: Option<u64>` at `body.rs:70` — independent, but both set identically on click (`body.rs:779-780`)
- No mode enum, no multi-select, no range, no toggle, no anchor

**Mismatch:** TreeView supports exactly single-selection with no deselect capability (re-clicking the same node re-selects it). ListView supports None/Single/Multi modes with full range session semantics, anchor tracking, and toggle. The gap is the entire OrderedSelectionState type and reducer.

### 2.3 Selection Rendering (row highlight, focus ring, partial row regions)

**ListView does:**
- Selection bg: `core.substrate.ordered_selection().is_selected(row_id)` at `body.rs:245-248`
- Active vs inactive: `list_colors.row_selected` when `list_focused`, `list_colors.row_selected_inactive` otherwise at `body.rs:252-256`
- Focus ring: `cx.scene.push_border_rect()` with `borders.focus` at `body.rs:264-267`
- Zebra striping: `row_background_alt` for odd rows at `body.rs:257-260`
- Text color per selection: `body.rs:288-296` (Pass 2), `body.rs:364-372` (Pass 3)

**TreeView does:**
- Selection bg: `selected_node == Some(vr.node_id)` at `body.rs:435`; uses `list_colors.row_selected` always (no inactive variant) at `body.rs:442`
- Focus ring: `push_border_rect()` with `borders.focus` at `body.rs:444-451`
- No zebra striping (only selected/focused rows get non-default background)
- Text color per selection: `body.rs:524-529`

**Mismatch:** TreeView lacks (1) inactive-focus selection color, (2) zebra striping. Focus ring rendering is structurally identical.

### 2.4 Column Resize Invalidation Propagation

**ListView does:**
- Drag move: `apply_column_width(column_id, new_width)` → `invalidate_layout_by_id(body_id)` at `list_view.rs:1938,1950` (Dragging), `list_view.rs:1986,1990` (Armed→Dragging)
- Auto-size: `apply_column_width` → `invalidate_layout_by_id(body_id)` at `list_view.rs:2254,2261`
- `apply_column_width` routes via `TabularIntent::Resize(ResizeIntent::Commit{})` at `list_view.rs:751-758`
- Body layout calls `core.substrate.resolve_layout_geometry(available_width)` at `body.rs:194`
- Body widget ID registered at `body.rs:580-585`

**TreeView does:**
- Drag move: `apply_column_width(column_id, new_width)` → `invalidate_layout()` + `invalidate_layout_by_id(body_id)` at `tree_view.rs:551-553` (Armed→Dragging), `tree_view.rs:569-573` (Dragging)
- Auto-size: same pattern at `tree_view.rs:715-718`
- `apply_column_width` calls `hts.set_column_width(column_id, width)` at `tree_view.rs:287-291`
- Body layout calls `core.hts.column_layout().total_width()` at `body.rs:229`
- Body widget ID registered at `body.rs:710-711`

**Mismatch:** Width application differs: ListView routes through `TabularIntent::Resize(ResizeIntent::Commit{})` (substrate intent pipeline with clamping); TreeView calls `hts.set_column_width()` directly. Both invalidate body correctly. The intent routing difference means TreeView bypasses any substrate-level resize policy (min/max clamping, etc.) that TabularSubstrate may apply.

### 2.5 Column Reorder/Pin/Visibility Surfaces

**ListView does:**
- **Reorder:** `ColumnDragState` enum at `list_view.rs:68-86`. Armed on header PointerDown (`list_view.rs:2190-2212`). Activates on 4px threshold move (`list_view.rs:1874-1917`). Commits via `commit_drag_reorder()` (`list_view.rs:870-920`) which dispatches `ReorderIntent::Apply`. Ghost column rendering with shadow in paint. Slide animations for displaced columns (`list_view.rs:961-1072`).
- **Pinning:** Cmd+Click (macOS) / Ctrl+Click (others) at `list_view.rs:2061-2086`. `is_platform_pin_modifier()` at `list_view.rs:683-692`. Routes to `ColumnConfigAction::PinLeft`/`PinRight`/`Unpin` at `list_view.rs:541-600`. Updates `ColumnScrollDomain` on column model. Body/header/footer paint is domain-aware (pinned vs scrollable clip regions).
- **Visibility:** `set_column_visible(id, bool)` at `list_view.rs:203`. `toggle_column_visible(id)` at `list_view.rs:211`. Guard against hiding last visible column at `list_view.rs:460-463`. Delegates to `substrate.set_column_visible()`.

**TreeView does:**
- **Reorder:** Not implemented. No `ColumnDragState`, no drag threshold, no reorder intent, no ghost rendering.
- **Pinning:** Not implemented. No pin modifier detection, no `ColumnConfigAction`, no domain-aware body/footer paint (footer.rs handles pinned domain structurally at `footer.rs:113-116` but TreeView never produces pinned columns).
- **Visibility:** Not implemented. No `set_column_visible()`, no toggle, no guard.

**Mismatch:** All three column management features (reorder, pin, visibility) are absent from TreeView. ListView has full production implementations of all three.

### 2.6 Header Paint Clipping Model

**ListView does:**
- Global header clip at `list_view.rs:1289` (scrollable domain)
- Per-slot clip with ghost occlusion: 4-way clip computation at `list_view.rs:1309-1328` handling no-overlap, full-occlusion, left-clip, right-clip
- `begin_clip`/`end_clip` per slot at `list_view.rs:1331,1341`
- Pinned slots: separate paint pass at `list_view.rs:1384-1500` (no per-slot ghost occlusion needed)

**TreeView does:**
- Global header clip at `tree_view.rs:440`
- Per-slot clip: `cell_clip_w = (sep_x - visual_x).max(0.0)` → `begin_clip`/`end_clip` at `tree_view.rs:456-469`
- No ghost occlusion (no column reorder → no ghost)
- Domain-aware visual_x at `tree_view.rs:444-449` (pinned branch exists structurally but never exercised)

**Mismatch:** Structural parity on per-slot clipping. Ghost occlusion absent in TreeView but is only needed when column reorder is implemented. No current rendering defect.

### 2.7 Footer Surface Existence + Integration

**ListView does:**
- `create_footer_widget()` at `list_view.rs:267-273`. Returns `ListViewFooter<S>` sharing `Rc<RefCell<ListViewCore<S>>>`.
- `set_footer_height()` at `list_view.rs:279-281`. Default 0 (structural no-op).
- Footer paint: 3-phase separator rendering (normal, border, hovered/active) at `footer.rs:127-304`. Domain-aware: scrollable separators clipped to scrollable area; pinned separators unclipped. Boundary separators at pinned→scrollable transitions.
- Footer events: `is_in_separator_hit_zone()` at `footer.rs:73-98`. Domain-aware hit-testing. During active resize, returns false to bubble (`footer.rs:324-335`).

**TreeView does:**
- `create_footer_widget()` at `tree_view.rs:131-138`. Returns `TreeViewFooter` sharing `Rc<RefCell<TreeViewCore>>`.
- `set_footer_height()` at `tree_view.rs:120-122`. Default 0.
- Footer paint: 2-phase separator rendering (normal, hovered/active) at `footer.rs:76-156`. Domain-aware visual_x computation at `footer.rs:113-117,140-143`. Top border at `footer.rs:125-131`.
- Footer events: `handle_event` returns false always at `footer.rs:158-163`. No separator hit-testing in footer itself.

**Mismatch:** ListView footer performs its own separator hit-testing and participates in hover detection. TreeView footer is purely visual — all resize interaction relies on event bubbling to TreeView. This works for the current architecture (TreeView's `handle_event` covers the footer band via Y-acceptance expansion), but TreeView footer lacks boundary separator styling (pinned→scrollable transitions) and independent hover detection.

### 2.8 Tree Expansion Surfaces

**TreeView public API (tree_view.rs:183-196):**
- `expand(&mut self, row_index: usize)` → `hts.expand(row_index)` at `tree_view.rs:184-186`
- `collapse(&mut self, row_index: usize)` → `hts.collapse(row_index)` at `tree_view.rs:189-191`
- `toggle(&mut self, row_index: usize)` → `hts.toggle(row_index)` at `tree_view.rs:194-196`

**DisclosureToggle callback (body.rs:328-332):**
- Closure captures `node_id: u64`, calls `core_rc.borrow_mut().hts.toggle_by_id(node_id)` — identity-based, correct.

**HTS has both variants (engines/hierarchical/mod.rs:196-243):**
- Index-based: `expand(row_index)`, `collapse(row_index)`, `toggle(row_index)` at lines 200, 208, 216
- ID-based: `expand_by_id(node_id)`, `collapse_by_id(node_id)`, `toggle_by_id(node_id)` at lines 222, 230, 238

**Bulk operations:**
- `expand_all()` / `collapse_all()`: exist on `model/tree.rs` (TreeModel) but NOT on HTS
- `expand_subtree(node_id)` / `collapse_subtree(node_id)`: not implemented anywhere in HTS

**Mismatch:** TreeView's public API exposes index-based expansion (FORBIDDEN-2 violation). The internal DisclosureToggle correctly uses id-based expansion. HTS has id-based variants that TreeView does not surface. Bulk operations are absent from HTS.

---

## 3. Patch List (Minimal)

### Selection Parity

**Patch 1: Add OrderedSelectionState to TreeViewCore**
- Target: `tree_view/body.rs` — `TreeViewCore` struct (line 63)
- Change: Add `ordered_selection: OrderedSelectionState<u64>` field. Remove `selected_node: Option<u64>` and `focused_node: Option<u64>`.
- Acceptance: `TreeViewCore` has no ad-hoc selection fields; all selection queries go through `ordered_selection.is_selected(node_id)`.

**Patch 2: Add intent policy to TreeViewCore**
- Target: `tree_view/body.rs` — `TreeViewCore` struct
- Change: Add `intent_policy: TabularIntentPolicy` field (or equivalent policy type). Add `selection_mode: SelectionMode` field.
- Acceptance: TreeViewBody pointer events produce `IntentInput` and dispatch through `policy.interpret()`.

**Patch 3: Wire TreeViewBody pointer selection through intent pipeline**
- Target: `tree_view/body.rs` — `handle_event()` (line 723-785)
- Change: Replace direct `selected_node = Some(node_id)` with: build `IntentInput::Click`, call `policy.interpret()`, dispatch resulting `SelectionIntent` variants through `reduce_ordered_selection()`.
- Acceptance: Shift+click produces range selection; Ctrl/Cmd+click toggles; plain click selects single.

**Patch 4: Add drag-select support to TreeViewBody**
- Target: `tree_view/body.rs` — `handle_event()`
- Change: Add `drag_active`, `drag_anchor`, `drag_last`, `drag_is_range` fields. Wire PointerMove during drag to `DragSelect` action, PointerUp to `DragEnd`.
- Acceptance: Click+drag across rows extends selection range.

**Patch 5: Add keyboard navigation to TreeView**
- Target: `tree_view/tree_view.rs`
- Change: Add `handle_keyboard()` method. Handle Up/Down/Home/End/PgUp/PgDn. Compute target from visible rows projection. Build `IntentInput::KeyPress`, dispatch through policy.
- Signature: `fn handle_keyboard(&mut self, cx: &mut EventContext, event: &KeyEvent) -> bool`
- Acceptance: Arrow keys move focus; Shift+Arrow extends range; Ctrl+Arrow toggles.

**Patch 6: Update TreeViewBody paint for selection parity**
- Target: `tree_view/body.rs` — `paint()` (line 431-454)
- Change: Read `ordered_selection.is_selected(node_id)` instead of `selected_node == Some(...)`. Add `list_focused` check for `row_selected_inactive` color. Add zebra striping for non-selected rows.
- Acceptance: Multi-selected rows render correctly; unfocused list shows inactive selection color; alternating row backgrounds visible.

### Column Features

**Patch 7: Add column reorder to TreeView**
- Target: `tree_view/tree_view.rs`
- Change: Add `ColumnDragState` enum and fields (`drag_state`, `drag_slide_handles`, etc.). Add Armed→Active transition in PointerMove. Add `commit_drag_reorder()` and `cancel_drag_reorder()`. Add ghost column rendering in paint. Wire `ReorderIntent` dispatch.
- Acceptance: Header click+drag reorders columns; animation slides displaced columns; Escape cancels.

**Patch 8: Add column pinning to TreeView**
- Target: `tree_view/tree_view.rs`
- Change: Add `is_platform_pin_modifier()`. Wire Cmd/Ctrl+Click on header separator to `ColumnConfigAction::PinLeft`/`Unpin` toggle. Update body and footer paint to handle pinned domain (separate clip regions, boundary separators).
- Acceptance: Cmd+Click pins/unpins column; pinned columns stay fixed during horizontal scroll.

**Patch 9: Add column visibility to TreeView**
- Target: `tree_view/tree_view.rs`
- Change: Add `pub fn set_column_visible(&mut self, id: ColumnId, visible: bool)`, `toggle_column_visible()`, `is_column_visible()`. Delegate to HTS/column model.
- Acceptance: Hidden columns disappear from header/body/footer; last visible column cannot be hidden.

### Expansion API

**Patch 10: Add id-based expansion API to TreeView**
- Target: `tree_view/tree_view.rs` — public API (after line 196)
- Change: Add `pub fn expand_by_id(&mut self, node_id: u64)` → `hts.expand_by_id(node_id)`. Same for `collapse_by_id`, `toggle_by_id`.
- Acceptance: Callers can expand/collapse by stable node identity without index lookup.

**Patch 11: Deprecate or remove index-based expansion API**
- Target: `tree_view/tree_view.rs` — `expand()`, `collapse()`, `toggle()` (lines 184-196)
- Change: Either remove or mark `#[deprecated]` with guidance to use `_by_id` variants.
- Acceptance: No public `row_index: usize` expansion API remains (or is clearly deprecated).

**Patch 12: Add bulk expansion ops to HTS**
- Target: `engines/hierarchical/mod.rs`
- Change: Add `pub fn expand_all(&mut self)`, `collapse_all(&mut self)`, `expand_subtree(&mut self, node_id: u64)`, `collapse_subtree(&mut self, node_id: u64)`. Route to topology engine.
- Acceptance: Bulk operations work correctly and increment revision.

**Patch 13: Expose bulk expansion ops on TreeView**
- Target: `tree_view/tree_view.rs`
- Change: Add `pub fn expand_all()`, `collapse_all()`, `expand_subtree(node_id)`, `collapse_subtree(node_id)` delegating to HTS.
- Acceptance: TreeView public API surfaces all RFC-262 expansion operations.

---

## 4. Tests / Verification

### Selection Interaction Parity

- [ ] Plain click on row → single selection (selected_keys contains exactly that row)
- [ ] Click different row → previous deselected, new selected
- [ ] Shift+click → range from anchor to target selected
- [ ] Ctrl/Cmd+click → toggle individual row in/out of selection
- [ ] Ctrl/Cmd+click on selected row → deselects it (Multi mode)
- [ ] Click+drag across rows → continuous range selection
- [ ] Up/Down arrow → focus moves, selection follows (no modifier)
- [ ] Shift+Up/Down → extends selection range from anchor
- [ ] Home/End → focus jumps to first/last
- [ ] PageUp/PageDown → focus jumps by page
- [ ] Escape during drag → cancels drag, selection unchanged
- [ ] Expand/collapse does NOT clear selection (INV-TV-SEL-4)
- [ ] Selection survives scroll (identity-based, not index-based)

### Column Resize

- [ ] Drag separator → body re-layouts without window resize
- [ ] Double-click separator → auto-sizes to content
- [ ] Resize during scroll → no visual tearing (scroll freeze active)
- [ ] Escape during resize → reverts to initial width

### Header Clip

- [ ] Header text cannot bleed past separator at minimum column width
- [ ] All columns clipped independently (begin_clip/end_clip per slot)
- [ ] Separator visual alignment matches between header, body, and footer

### Footer

- [ ] Footer separators align with header separators
- [ ] Footer hover highlight matches header hover highlight
- [ ] Footer active resize highlight matches header active highlight
- [ ] Footer with height=0 is invisible (no paint, no hit-test contribution)

### Expansion API

- [ ] `expand_by_id(node_id)` expands correct node regardless of scroll position
- [ ] `collapse_by_id(node_id)` collapses correct node
- [ ] `toggle_by_id(node_id)` toggles correct node
- [ ] No `expand(row_index)` / `collapse(row_index)` / `toggle(row_index)` in public API (or deprecated)
- [ ] `expand_all()` expands all nodes
- [ ] `collapse_all()` collapses all nodes
- [ ] `expand_subtree(node_id)` expands node and all descendants
- [ ] `collapse_subtree(node_id)` collapses node and all descendants

---

## 5. "No Damage" Audit (Regression Risk)

### Recently Touched Files

| Commit | File(s) | Change | Regression Risk |
|--------|---------|--------|-----------------|
| `4fa99b8` | `tree_view.rs` | Header per-slot clip + diagnostic cleanup | Low — clip logic is additive; diagnostics removed |
| `ee25a24` | `tree_view.rs`, `body.rs` | Body invalidation via `invalidate_layout_by_id` + lifecycle diagnostics | Medium — body_widget_id registration path is new; verify body receives layout after every resize drag frame |
| `0e8c6c2` | `body.rs` | DisclosureToggle column clip + debug logging | Low — clip_bounds logic scoped to disclosure toggles only |
| `036b8de` | `tree_view.rs` | Debug logging for resize PointerDown path | None — debug_assertions only |
| `33b82d9` | `tree_view.rs`, `body.rs` | Body separator drift fix + resize drag from body + horizontal alignment | Medium — separator X formula changed; verify header↔body↔footer separator alignment |
| `c5dcd42` | `tree_view.rs`, `body.rs` | Resize hit-testing vs scrollbar + tree-column clip boundary | Medium — hit-test exclusion zone affects resize arming; verify scrollbar clicks don't arm resize |

### Verification Checklist

- [ ] **Event routing capture/bubble:** TreeView uses `EventPhase::Capture` for dragging PointerMove (`tree_view.rs:559`), `EventPhase::Target`/`Bubble` for arming (`tree_view.rs:583`). Verify DisclosureToggle clicks (Target phase) are not intercepted by TreeView's capture-phase handlers during non-resize state.
- [ ] **ScrollArea clip invariants:** TreeViewBody is inside ScrollArea. Body paint at LAYER_CONTENT with clip_hash from ScrollArea. Verify no clip leak when body content exceeds viewport.
- [ ] **Column separator hit-test:** `hit_test_separator()` at `tree_view.rs:222-247` converts viewport X to content X by adding scroll_x for scrollable columns. Verify accuracy at scroll extremes (scroll_x=0 and scroll_x=max).
- [ ] **No new per-frame allocations:** TreeViewBody `paint()` allocates `Vec<ColumnSlot>` via `header_slots().collect()` at `body.rs:416`. This is pre-existing. Verify no additional allocations introduced by recent changes.
- [ ] **body_widget_id race:** `body_widget_id` is set on first `handle_event` dispatch to TreeViewBody (`body.rs:710-711`). If TreeView attempts `invalidate_layout_by_id` before body receives any event (e.g., immediate resize on mount), the invalidation silently no-ops. Verify first resize after mount correctly invalidates body.
