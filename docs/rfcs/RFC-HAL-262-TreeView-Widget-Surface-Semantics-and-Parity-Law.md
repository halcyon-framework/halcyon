# RFC-HAL-262

## TreeView Widget — Surface Semantics and Parity Law

**Status:** Draft (Binding upon adoption)
**Layer:** Widget Layer (Composite over HierarchicalTabularSubstrate + Column Geometry Engine + Selection Engine)
**Depends on:** RFC-HAL-178, 180-197, 249-259, 261
**Peer Of:** ListView

---

## 1. Purpose

This RFC defines TreeView as a first-class tabular composite widget and establishes strict parity and ownership rules relative to ListView.

TreeView is not a special case widget.
It is a hierarchical specialization of the same tabular substrate stack.

This RFC freezes:

- Authority boundaries
- Selection integration
- Column behavior parity
- Expand/collapse surface semantics
- Rendering invariants
- Forbidden duplication

---

## 2. Architectural Position

TreeView is a composite over:

- HierarchicalTabularSubstrate (RFC-249-259)
- Column Geometry Engine (RFC-180-197)
- OrderedSelectionState (RFC-178)
- Virtualization Strategy (RFC-250, 257)
- Engine Ownership Law (RFC-261)

TreeView does not own:

- Column geometry resolution
- Row topology
- Expand/collapse state storage
- Selection state storage
- Virtualization strategy

TreeView owns:

- Interaction orchestration
- Intent dispatch
- Visual composition
- Surface API

### Implementation Status

| Claim | Status |
|-------|--------|
| Composite over HierarchicalTabularSubstrate | **Implemented.** `TreeViewCore.hts: HierarchicalTabularSubstrate`. |
| Composite over Column Geometry Engine | **Implemented.** HTS wraps ColumnGeometryEngine; `resolve_geometry()`, `column_layout()`, `body_slots()`, `header_slots()` all route through HTS. |
| Composite over OrderedSelectionState | **Not implemented.** TreeViewCore stores `selected_node: Option<u64>` and `focused_node: Option<u64>` directly. OrderedSelectionState exists at `core/ordered_selection/mod.rs` and is used by ListView (via `core.ordered_selection()`), but TreeView does not use it. |
| Does not own selection state storage | **Violated.** Selection state lives in TreeViewCore (widget layer), not in a shared selection engine or substrate. HTS has zero selection methods. |
| Does not own column geometry resolution | **Correct.** `TreeView::layout()` calls `core.hts.resolve_geometry(w)`. No TreeView-specific geometry math. |
| Does not own row topology | **Correct.** HTS owns topology. TreeView/TreeViewBody read projections only. |
| Does not own expand/collapse state storage | **Correct.** HTS owns expansion state. |

---

## 3. Parity Law with ListView

TreeView is a structural peer of ListView.

### INV-TV-PARITY-1

TreeView MUST support:

- Column reordering (RFC-182)
- Column visibility (RFC-196)
- Column pinning (RFC-197)
- Column selection (RFC-198, where applicable)
- OrderedSelectionState (RFC-178)
- Scroll domain separation identical to ListView
- Header behavior identical to ListView
- Optional footer renderer hook (no fixed semantics)

### INV-TV-PARITY-2

All column mechanics MUST route through the same Column Geometry Engine interfaces used by ListView.

No TreeView-specific geometry logic is allowed.

### INV-TV-PARITY-3

Selection visuals MUST match ListView rendering semantics.

TreeView does not invent a new selection model.

### Implementation Status

| Requirement | Status |
|-------------|--------|
| Column reordering (RFC-182) | **Not implemented** in TreeView. (Also not implemented in ListView.) |
| Column visibility (RFC-196) | **Not implemented** in TreeView. (Also not implemented in ListView.) |
| Column pinning (RFC-197) | **Not implemented** in TreeView. (Also not implemented in ListView.) |
| Column selection (RFC-198) | **Not implemented** in TreeView. (Also not implemented in ListView.) |
| OrderedSelectionState (RFC-178) | **Not implemented.** TreeView uses ad-hoc `selected_node: Option<u64>` / `focused_node: Option<u64>` on TreeViewCore. ListView uses `core.ordered_selection()` from its ListViewCore. |
| Scroll domain separation | **Implemented.** Header painted directly by TreeView (outside ScrollArea). Body inside ScrollArea. Footer is a separate child widget outside ScrollArea. Same architecture as ListView. |
| Header behavior identical | **Implemented.** Per-slot clips, scroll-domain-aware visual_x, separator rendering with hover/active states. Matches ListView header paint pattern. |
| Footer renderer hook | **Not implemented.** TreeViewFooter exists as a structural widget rendering separators only. No `set_footer_renderer()` API. |
| INV-TV-PARITY-2 (Column Engine routing) | **Correct.** All geometry through HTS which wraps ColumnGeometryEngine. No TreeView-specific geometry. |
| INV-TV-PARITY-3 (Selection visual match) | **Partial.** Row selection bg and focus border are rendered (body.rs lines 434-454). But TreeView uses primitive single-selection, not OrderedSelectionState, so multi-select/range/toggle visuals don't exist. |

---

## 4. Selection Integration

TreeView MUST use OrderedSelectionState from RFC-178.

### INV-TV-SEL-1

Selection identity is RowId (or equivalent stable key), never projection index.

### INV-TV-SEL-2

TreeView must support:

- Single selection
- Multi-selection
- Range selection (Shift anchor semantics)
- Toggle selection (Ctrl / Cmd)
- Anchor preservation across projection changes

### INV-TV-SEL-3

Selection state lives in substrate or shared selection engine.

TreeView must not duplicate selection state.

### INV-TV-SEL-4

Expand/collapse operations MUST NOT implicitly clear selection unless explicitly requested by API.

### Implementation Status

| Invariant | Status |
|-----------|--------|
| INV-TV-SEL-1 (Identity-based selection) | **Partial.** Selection uses `node_id: u64` (stable identity), not projection index. But it's raw u64, not RowId type. |
| INV-TV-SEL-2 (Selection modes) | **Not implemented.** Only single selection exists (`selected_node: Option<u64>`). No multi, range, toggle, or anchor. |
| INV-TV-SEL-3 (Selection in substrate) | **Violated.** Selection lives in TreeViewCore (widget layer). HTS has zero selection API. OrderedSelectionState (`core/ordered_selection/mod.rs`) exists and is used by ListView, but TreeView does not integrate it. |
| INV-TV-SEL-4 (Expand doesn't clear) | **Satisfied.** Expand/collapse (HTS mutation) is independent of `selected_node` / `focused_node`. No code path clears selection on expand/collapse. |

---

## 5. Expand / Collapse Semantics

TreeView exposes interaction surface only.

Expand/collapse state storage lives in HierarchicalTabularSubstrate (HTS).

TreeView MUST provide:

- `toggle_node(node_id)`
- `expand_node(node_id)`
- `collapse_node(node_id)`
- `expand_all()`
- `collapse_all()`
- `expand_subtree(node_id)`
- `collapse_subtree(node_id)`

### INV-TV-EXP-1

All expand/collapse actions must route via HTS action API.

### INV-TV-EXP-2

TreeView must not mutate topology directly.

### Implementation Status

| Requirement | Status |
|-------------|--------|
| `toggle_node(node_id)` | **Not exposed.** TreeView exposes `toggle(row_index: usize)` which routes to `hts.toggle(row_index)`. HTS has `toggle_by_id(node_id)` but TreeView doesn't surface it. DisclosureToggle callback uses `toggle_by_id` directly via `core_rc.borrow_mut().hts.toggle_by_id(node_id)`. |
| `expand_node(node_id)` | **Not exposed.** TreeView exposes `expand(row_index)` only. HTS has `expand_by_id(node_id)`. |
| `collapse_node(node_id)` | **Not exposed.** TreeView exposes `collapse(row_index)` only. HTS has `collapse_by_id(node_id)`. |
| `expand_all()` | **Not on TreeView or HTS.** Exists on `model/tree.rs` (`TreeModel::expand_all`) and `model/tree_substrate.rs` but not on HierarchicalTabularSubstrate. |
| `collapse_all()` | **Not on TreeView or HTS.** Same as above. |
| `expand_subtree(node_id)` | **Not implemented** anywhere in HTS or TreeView. |
| `collapse_subtree(node_id)` | **Not implemented** anywhere in HTS or TreeView. |
| INV-TV-EXP-1 (Route via HTS) | **Correct.** All three exposed methods delegate to HTS. DisclosureToggle callback also routes through HTS. |
| INV-TV-EXP-2 (No direct topology mutation) | **Correct.** TreeView/TreeViewBody never mutate topology directly. |

**Note:** TreeView's public API uses `row_index: usize` parameters for expand/collapse/toggle, which conflicts with FORBIDDEN-2 (index-based identity for expansion). HTS internally has `_by_id(node_id)` variants that would satisfy this invariant.

---

## 6. Virtualization Law

TreeView projection MUST comply with:

- Fixed row height virtualization (RFC-250)
- Virtualization Strategy Layer (RFC-257)

### INV-TV-VIRT-1

TreeView must operate only on visible projection rows.

### INV-TV-VIRT-2

Expand/collapse must invalidate projection through layout invalidation.

### Implementation Status

| Invariant | Status |
|-----------|--------|
| Fixed row height virtualization | **Implemented.** `hts.visible_rows_with_total()` returns only the visible slice based on scroll offset and viewport height. |
| INV-TV-VIRT-1 (Visible rows only) | **Implemented.** Layout operates on `visible_rows`. Paint iterates `self.visible_rows`. Child widgets (DisclosureToggle) only exist for visible rows. |
| INV-TV-VIRT-2 (Invalidation) | **Implemented.** TreeView resize handlers call `cx.invalidate_layout()` + `cx.invalidate_layout_by_id(body_id)` to force TreeViewBody re-layout. DisclosureToggle callback calls `cx.invalidate_layout()` after toggle. |

---

## 7. Rendering Contract

TreeView must obey the same clipping and geometry invariants as ListView.

### INV-TV-RENDER-1

Per-cell clip boundaries must align with Column Engine separator coordinates.

### INV-TV-RENDER-2

Header clipping must match ListView header semantics.

### INV-TV-RENDER-3

Disclosure controls must remain within tree column clip.

### INV-TV-RENDER-4

Row background, selection highlight, and hover states must not bleed across column boundaries.

### Implementation Status

| Invariant | Status |
|-----------|--------|
| INV-TV-RENDER-1 (Cell clip = separator) | **Implemented.** Body paint uses `(base_x + slot.x + slot.width - 1.0).round()` for clip right edge. Header paint uses `(visual_x + slot.width - 1.0).round()`. Both derived from Column Engine slot geometry. |
| INV-TV-RENDER-2 (Header clip parity) | **Implemented.** Per-slot `begin_clip`/`end_clip` in header paint with whole-header outer clip. Separator rendering outside per-slot clip. |
| INV-TV-RENDER-3 (Disclosure in tree column) | **Implemented.** `clip_bounds()` returns `tree_col_clip`. `eligible_ids` filter rejects toggles that don't fit within effective clip boundary. |
| INV-TV-RENDER-4 (No bleed) | **Partial.** Selection background spans full content width (`row_bg_width`), which is intentional (selection highlight is a row-wide visual, same as ListView). Per-cell text content is clipped per column. No hover state exists. |

---

## 8. Footer Policy

TreeView may expose:

```
set_footer_renderer(|column_id| -> Option<Widget>)
```

### INV-TV-FOOTER-1

Footer has no intrinsic semantics.

### INV-TV-FOOTER-2

Footer must not alter substrate state.

### Implementation Status

| Requirement | Status |
|-------------|--------|
| `set_footer_renderer` | **Not implemented.** TreeViewFooter is a structural completeness widget. Renders column separators aligned with header/body. No renderer hook API. |
| INV-TV-FOOTER-1 (No intrinsic semantics) | **Satisfied.** Footer is purely visual (separators + background). |
| INV-TV-FOOTER-2 (No substrate mutation) | **Satisfied.** `handle_event` returns false. Footer only reads shared state (`hovered_separator`, `active_resize_separator`). |

---

## 9. Forbidden Behaviors

### FORBIDDEN-1

Duplicating selection state inside TreeView.

### FORBIDDEN-2

Index-based identity for selection or expansion.

### FORBIDDEN-3

Column geometry logic inside TreeView.

### FORBIDDEN-4

Substrate mutation outside defined action APIs.

### FORBIDDEN-5

Bypassing Engine Invalidation Graph.

### Implementation Status

| Rule | Status |
|------|--------|
| FORBIDDEN-1 (Selection duplication) | **Not applicable in the duplication sense.** TreeViewCore's `selected_node` / `focused_node` is the ONLY selection state (HTS has no selection). This is not duplication but rather non-conformance with INV-TV-SEL-3 (selection should live in substrate/engine). |
| FORBIDDEN-2 (Index-based identity) | **Violated for expansion surface API.** `TreeView::expand(row_index)`, `collapse(row_index)`, `toggle(row_index)` use `usize` index. Internally, DisclosureToggle correctly uses `toggle_by_id(node_id)`. Selection uses `node_id: u64` (correct). |
| FORBIDDEN-3 (Geometry in widget) | **Clean.** No column geometry math in TreeView or TreeViewBody. All geometry from HTS/ColumnGeometryEngine. |
| FORBIDDEN-4 (Mutation outside action API) | **Clean.** All topology mutations go through HTS (`toggle`, `expand`, `collapse`, `toggle_by_id`, `set_tree_data`, `set_columns`). |
| FORBIDDEN-5 (Bypassing invalidation) | **Clean.** Layout invalidation flows through `cx.invalidate_layout()` + `cx.invalidate_layout_by_id(body_id)`. |

---

## 10. Minimal Surface API (Initial)

TreeView must expose:

- `set_adapter(...)` or equivalent data binding
- `set_columns(...)`
- `set_footer_renderer(...)`
- `selection_state()` accessor
- Expand/collapse API (by node_id)
- Optional selection mode configuration

No additional behavioral flags without RFC.

### Implementation Status

| API | Status |
|-----|--------|
| `set_adapter(...)` | **Not implemented.** TreeView uses `set_tree_data(nodes: Vec<NodeMeta>)` which is lower-level direct data injection rather than an adapter pattern. |
| `set_columns(...)` | **Implemented.** `TreeView::set_columns(model: ColumnModel)`. |
| `set_footer_renderer(...)` | **Not implemented.** Footer exists via `create_footer_widget()` but has no renderer hook. |
| `selection_state()` accessor | **Not implemented.** No public accessor for selection. `selected_node` / `focused_node` are `pub(crate)` on TreeViewCore behind `Rc<RefCell>`. |
| Expand/collapse API | **Partial.** `expand(row_index)`, `collapse(row_index)`, `toggle(row_index)` exposed. Missing: `_by_id(node_id)` variants on TreeView surface, `expand_all()`, `collapse_all()`, `expand_subtree()`, `collapse_subtree()`. |
| Selection mode configuration | **Not implemented.** No SelectionMode integration. |

**Additional surface API present but not specified in RFC:**

- `set_tree_column(column_id)` — Designates which column receives indentation/disclosure/guides.
- `set_column_title(column_id, title)` — Sets header text per column.
- `set_row_height(height)` — Sets fixed row height.
- `set_footer_height(h)` — Sets footer height (0 = none).
- `create_body_widget()` — Creates TreeViewBody for ScrollArea composition.
- `create_footer_widget()` — Creates TreeViewFooter.
- `horizontal_scroll_link()` — Returns HorizontalScrollLink for ScrollArea wiring.
- `hts()` / `hts_mut()` — Direct HTS access (immutable/mutable).
- `revision()` — HTS revision counter accessor.

---

## 11. Implementation Strategy

1. Selection parity with ListView (integrate OrderedSelectionState)
2. Column parity enforcement (reordering, visibility, pinning when ListView has them)
3. Expand/collapse API exposure (node_id variants, bulk operations)
4. Footer hook (optional renderer)
5. Grid/PropertyEditor compatibility alignment

---

## 12. Outcome

After adoption:

TreeView becomes a full Tabular Composite Peer.

ListView and TreeView differ only by:

- Row topology (flat vs hierarchical)
- Disclosure rendering
- Expand/collapse interaction surface

All other mechanics remain unified.

---

## Appendix: Audit Summary

**Reconciliation performed against commit history through `4fa99b8`.**

### Fully Implemented

- Composite architecture (TreeView + ScrollArea + TreeViewBody + TreeViewFooter)
- HTS as sole topology authority
- Column geometry delegation to HTS/ColumnGeometryEngine
- Scroll domain separation (header/footer outside ScrollArea, body inside)
- Header per-slot clipping with separator alignment
- Body per-cell clipping with separator alignment
- Disclosure toggle child widget lifecycle (virtualized, identity-stable by node_id)
- Disclosure toggle tree-column clip constraint (clip_bounds + eligible_ids filter)
- Fixed row height virtualization via HTS
- Column resize (drag + auto-size via double-click)
- Layout invalidation path (body_widget_id + invalidate_layout_by_id)
- Footer separator alignment and structural rendering

### Partially Implemented

- Expand/collapse: surface API uses row_index (FORBIDDEN-2), HTS has _by_id variants but TreeView doesn't expose them. No bulk operations (expand_all, collapse_all, expand/collapse_subtree).
- Selection: single-selection only via raw u64 on TreeViewCore. Not integrated with OrderedSelectionState. No multi/range/toggle.
- Rendering parity: selection bg and focus border present. No hover row state. No inactive-focus visual distinction.

### Not Implemented

- OrderedSelectionState integration
- selection_state() public accessor
- Selection mode configuration
- set_adapter() pattern
- set_footer_renderer() hook
- Column reordering, visibility, pinning, column selection (none of these exist in ListView either)
- expand_all / collapse_all / expand_subtree / collapse_subtree
- node_id surface API for expand/collapse
