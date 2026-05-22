# AUDIT — Column-ID Carve-Outs in TreeView / TabularView / Navigator

Scope: src/widgets/{tree_view, tabular_view, navigator}/
Reference: SPEC-HAL-260A §9.1 INV-CELL-PAINT-UNIFORM, §9.2 FORBID-PE-COLUMN-ID-CARVE-OUT
Audited HEAD: fb29c38e

---

## TreeView

Kind-metadata enum present in this widget: none. The tree column is identified solely by the stored `tree_column_id: Option<ColumnId>` (`tree_view/body.rs:65`), resolved to a slot by identity comparison `s.column_id == tree_col_id` (`tree_view/body.rs:446`). There is no `ColumnKind`-style registered metadata.

### Finding TV-1 — body::TreeViewBody::paint
- File: `src/widgets/tree_view/body.rs`
- Line range: 554–567 (carve-out branch; its tree-arm body runs to 615 and the non-tree `else` to 618)
- Symbol: `<impl Widget for TreeViewBody>::paint`
- Pattern: 1 — Paint-pass identity carve-out
- Code excerpt (≤15 lines, verbatim from file):

  ```rust
              for slot in &slots {
                  let cell_x = base_x + slot.x;
                  // INV-CLIP-EDGE-ON-SEPARATOR: Clip right edge matches separator X.
                  let col_sep_x = snap_to_physical(base_x + slot.x + slot.width - 1.0, sf);
                  let cell_clip_w = (col_sep_x - cell_x).max(0.0);
                  let cell_rect = RectF::new(cell_x, row_y, cell_clip_w, row_height);
                  cx.scene.begin_clip(cell_rect, None);
                  #[cfg(debug_assertions)]
                  {
                      clip_depth += 1;
                  }

                  if tree_slot.map_or(false, |s| s.column_id == slot.column_id) {
                      // --- Tree column: icon + text label (disclosure handled by child widget) ---
  ```

- Notes: Inside the per-cell paint loop, the branch dispatches on the tree column's identity (`s.column_id == slot.column_id`, where `tree_slot` was resolved by id at line 446); the tree column paints icon + label, every other column paints nothing (`else { // --- Non-tree column: data columns empty --- }` at 616–618). No kind metadata exists in TreeView, so dispatching by registered kind (as PE now does via `ColumnKind`) is not currently possible — it would require introducing column-kind metadata. The same `tree_slot` identity also gates the standalone guide-lines paint block (478–536), but that block is not at a per-cell iteration seam, so it is not itself one of patterns 1–5.

---

## TabularView

Kind-metadata enum present in this widget: none for columns. `data_adapter.rs:160 enum CellValue { Null, Bool, Int, Float, String }` is a cell-content *value* type (analogous to PE's `PropertyValue`), and `tree_paint.rs:228 enum TreeGuideKind` is a guide-segment kind — neither marks a column's *role*. The tree column is identified by the `first_column_id: ColumnId` parameter (identity / position), not by a registered column kind.

### Finding TS-1 — body::BodyDomain::hit_test_with_tree
- File: `src/widgets/tabular_view/body.rs`
- Line range: 367–379 (within `hit_test_with_tree`, 340–398)
- Symbol: `BodyDomain::hit_test_with_tree`
- Pattern: 3 — Hit-test identity carve-out
- Code excerpt (≤15 lines, verbatim from file):

  ```rust
              // Check tree control zone first (higher priority than cell)
              if tree_data.has_children(row_index) {
                  if let Some(cell) = self
                      .realized_cells
                      .iter()
                      .find(|c| c.row_id() == row_id && c.column_id() == first_column_id)
                  {
                      // Tree control zone: left side of the (indented) cell rect
                      if local_x >= cell.rect.left() && local_x < cell.rect.left() + control_width {
                          return Some(BodyHitResult::TreeControl { row_index });
                      }
                  }
              }
  ```

- Notes: The hit-test special-cases the column whose id equals `first_column_id` to return `BodyHitResult::TreeControl` ahead of the uniform cell scan that follows (382–389) — an identity branch, not a kind dispatch. Governed by sealed SPEC-HAL-172 (Tree Indentation Model; `body.rs:15–28` INVARIANT-7: tree indentation applies to "the first visible column") and SPEC-HAL-167 (Body Domain); per `mod.rs:38–40` these invariants are CLOSED and any behavior change requires a new SPEC. TabularView has no column-role/kind metadata to dispatch on, so kind-based identification is not currently available. (The sibling method `apply_tree_indentation` at 407–429 keys on the same `first_column_id` identity at line 419, but it is a cell-geometry projection step — not a paint pass, hit-test, interaction handler, or separator — so it is outside patterns 1–5 and is not a finding.)

---

## Navigator

Kind-metadata enum present in this widget: N/A — Navigator has no column model. It is a grid/icon view: items are addressed by index (`row * cols + col`) computed from layout geometry (`hit_test_item` 69–103, `item_rect_for_index` 106–126, `compute_insert_index` 129–147, paint loop `first_item..last_item` 286+). `cols` (`navigator/navigator.rs`) is the grid column *count*, not a data column; no `ColumnId` value exists anywhere in the module. `GridAlignment` and `NavigatorViewMode` are layout/display enums.

No carve-outs found.

---

## Summary

| Widget       | Findings | Kind-metadata available?                          | Sealed-SPEC entanglement   |
|--------------|----------|---------------------------------------------------|----------------------------|
| TreeView     | 1        | no — `tree_column_id` (identity), no kind enum    | N/A                        |
| TabularView  | 1        | no — `CellValue` is content-value, no `ColumnKind`| yes — SPEC-HAL-167, SPEC-HAL-172 |
| Navigator    | 0        | N/A — no column model                             | N/A                        |

Total findings: 2
