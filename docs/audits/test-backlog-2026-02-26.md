# Test Failures Backlog

Generated from baseline audit at HEAD `4bc0e0c` (post regression fix).
All entries are PERSIST failures — present at both BASE (`fd048c0`) and HEAD.

---

## P0 — Core Invariant Violations

### 1. test_local_pos_from_absolute_paint_rect
- **Status**: debug-only
- **Repro**: `cargo test --lib core::event_router::tests::test_local_pos_from_absolute_paint_rect`
- **Failure**: `SPEC-079 VIOLATION: Operation requires Routing phase but current is None`
- **Cause**: Test calls routing-phase API without establishing phase context
- **Owner**: `core::event_router`

### 2. test_hit_test_after_scroll_targets_correct_row
- **Status**: debug+release
- **Repro**: `cargo test --lib widgets::tabular_view::tests::test_hit_test_after_scroll_targets_correct_row`
- **Failure**: `SPEC-HAL-168 INVARIANT-6 VIOLATION: Geometry read before resolution`
- **Cause**: Test reads column geometry before calling resolve(); missing layout phase setup
- **Owner**: `widgets::tabular_view` / `engines::column_geometry`

### 3. test_update_visible_range_from_scroll_returns_changed
- **Status**: debug-only
- **Repro**: `cargo test --lib widgets::tabular_view::tests::test_update_visible_range_from_scroll_returns_changed`
- **Failure**: `INV-VZ-34: overwriting unconsumed VisibleRangeToken`
- **Cause**: Test sets visible range twice without consuming the first token
- **Owner**: `widgets::tabular_view`

### 4. test_surface_resize_state_basic
- **Status**: debug+release
- **Repro**: `cargo test --lib core::resize_settling::tests::test_surface_resize_state_basic`
- **Failure**: `assertion failed: !immediate` at resize_settling.rs:216
- **Cause**: Test triggers resize path that expects non-immediate settling but gets immediate
- **Owner**: `core::resize_settling`

---

## P1 — Correctness / Behavior

### 5. test_push_text_unauthorized_panics
- **Status**: debug+release
- **Repro**: `cargo test --lib core::scene::scene_text_ownership_tests::test_push_text_unauthorized_panics`
- **Failure**: `note: test did not panic as expected`
- **Cause**: `#[should_panic]` test — push_text no longer panics on unauthorized access (API changed)
- **Owner**: `core::scene`

### 6. test_push_text_with_backgrounds_unauthorized_panics
- **Status**: debug+release
- **Repro**: `cargo test --lib core::scene::scene_text_ownership_tests::test_push_text_with_backgrounds_unauthorized_panics`
- **Failure**: `note: test did not panic as expected`
- **Cause**: Same as #5 — push_text_with_backgrounds no longer panics on unauthorized access
- **Owner**: `core::scene`

### 7. test_font_id_consistency_with_font_manager
- **Status**: debug+release
- **Repro**: `cargo test --lib platform::font_manager_text_engine::tests::test_font_id_consistency_with_font_manager`
- **Failure**: `FontManagerTextEngine font_id (6049838923615361909) must match FontManager font_id (10005720396136556007)`
- **Cause**: Two font ID computation paths produce different hashes for the same font data
- **Owner**: `platform::font_manager_text_engine`

### 8. test_font_identity_from_font_data
- **Status**: debug+release
- **Repro**: `cargo test --lib platform::font_manager_text_engine::tests::test_font_identity_from_font_data`
- **Failure**: `left: "Inter Variable" / right: "Inter"`
- **Cause**: Font family name extraction returns variable font name instead of base family name
- **Owner**: `platform::font_manager_text_engine`

### 9. multi_surface_contract_is_current_contract
- **Status**: debug+release
- **Repro**: `cargo test --lib renderer::authority_firewall_guard::tests::multi_surface_contract_is_current_contract`
- **Failure**: `left: "multi-surface-contract" / right: "multi-surface"`
- **Cause**: Contract name constant mismatch — test expects "multi-surface" but code uses "multi-surface-contract"
- **Owner**: `renderer::authority_firewall_guard`

### 10. test_SPEC_r004_stage15_path_color_from_scene_node
- **Status**: debug+release
- **Repro**: `cargo test --lib renderer::batcher::tests::test_SPEC_r004_stage15_path_color_from_scene_node`
- **Failure**: `color.r mismatch: 0.033104762 vs 0.2`
- **Cause**: sRGB-to-linear conversion applied to color; test expects linear input, pipeline converts
- **Owner**: `renderer::batcher`

### 11. test_SPEC_r004_stage15_path_with_precomputed_mesh_color
- **Status**: debug+release
- **Repro**: `cargo test --lib renderer::batcher::tests::test_SPEC_r004_stage15_path_with_precomputed_mesh_color`
- **Failure**: `color[0] mismatch: 0.21404114 vs 0.5`
- **Cause**: Same sRGB-to-linear issue as #10
- **Owner**: `renderer::batcher`

### 12. test_SPEC_r004_stage15_scene_builder_push_path
- **Status**: debug+release
- **Repro**: `cargo test --lib renderer::batcher::tests::test_SPEC_r004_stage15_scene_builder_push_path`
- **Failure**: `color[0] mismatch: 0.07323897 vs 0.3`
- **Cause**: Same sRGB-to-linear issue as #10
- **Owner**: `renderer::batcher`

### 13. test_encode_draws_non_empty_batch
- **Status**: debug+release
- **Repro**: `cargo test --lib renderer::pipelines::path_pipeline::tests::test_encode_draws_non_empty_batch`
- **Failure**: `wgpu error: BindGroup expects 1 dynamic offset. However 0 dynamic offset were provided.`
- **Cause**: Test creates bind group but does not pass required dynamic offset when setting it
- **Owner**: `renderer::pipelines::path_pipeline`

---

## P1 — HierarchicalTreeSubstrate (20 tests)

All tests in `src/tests/hierarchical_substrate.rs`. Systematic pattern: visible_rows() returns wrong node set — typically missing root node (off-by-one at index 0) or incorrect count after collapse/expand. Likely a single root cause in HierarchicalTreeSubstrate projection logic.

### 14-31. hierarchical_substrate tests

| # | Test | Failure Excerpt |
|---|---|---|
| 14 | `all_expanded_shows_all_nodes` | `[1,2,3,4] vs [0,1,2,3,4]` — missing root |
| 15 | `collapse_hides_subtree` | no stdout |
| 16 | `collapse_reduces_windowed_row_count` | `4 vs 5` |
| 17 | `collapse_root_hides_all_descendants` | `[] vs [0]` — root missing |
| 18 | `deep_tree_all_visible_when_expanded` | `99 vs 100` |
| 19 | `deep_tree_collapse_root_hides_all` | `0 vs 1` |
| 20 | `expansion_state_survives_ancestor_collapse` | `[] vs [0]` |
| 21 | `fixed_height_zero_len_allowed` | no stdout |
| 22 | `multiple_roots` | no stdout |
| 23 | `node_id_stable_across_scroll` | no stdout |
| 24 | `re_expansion_restores_subtree` | no stdout |
| 25 | `replace_tree_data_resets_projection` | `4 vs 5` |
| 26 | `scroll_offset_shifts_visible_window` | `[3,4] vs [2,3,4]` |
| 27 | `set_tree_data_does_not_recreate_row_heights` | `1 vs 2` |
| 28 | `single_root_no_children` | no stdout |
| 29 | `toggle_by_id_works` | no stdout |
| 30 | `toggle_leaf_is_noop` | no stdout |
| 31 | `toggle_works` | no stdout |
| 32 | `viewport_limits_visible_rows` | no stdout |
| 33 | `visible_rows_carry_correct_metadata` | `depth left:1 vs right:0` |

- **Repro (all)**: `cargo test --lib tests::hierarchical_substrate`
- **Cause**: assert mismatch — systematic projection/windowing errors
- **Owner**: `src/tests/hierarchical_substrate.rs` tests + HierarchicalTreeSubstrate impl

---

## P1 — TreeView Smoke Tests (7 tests)

All tests in `src/tests/treeview_smoke.rs`. Depend on HierarchicalTreeSubstrate — likely downstream of the same projection bug.

### 34-40. treeview_smoke tests

| # | Test | Failure Excerpt |
|---|---|---|
| 34 | `test_hit_test_control_zone_uses_visible_index` | `1 vs 0` |
| 35 | `test_hit_test_deep_tree_with_scroll_offset` | `4 vs 3` |
| 36 | `test_treeview_collapse_deep_hides_subtree` | `1 vs 2` |
| 37 | `test_treeview_collapse_hides_children` | no stdout |
| 38 | `test_treeview_deep_tree_guide_metadata` | no stdout |
| 39 | `test_treeview_toggle_expand_collapse` | no stdout |
| 40 | `test_treeview_visible_rows_all_expanded` | no stdout |

- **Repro (all)**: `cargo test --lib tests::treeview_smoke`
- **Cause**: assert mismatch — downstream of HierarchicalTreeSubstrate projection issues
- **Owner**: `src/tests/treeview_smoke.rs` tests + TreeView/HTS impl

---

## P2 — Diagnostics / Dev Tooling

*(none identified — all failures are P0 or P1)*

---

## Summary by Owner Module

| Module | Count | Priority |
|---|---|---|
| `tests::hierarchical_substrate` (HTS) | 20 | P1 |
| `tests::treeview_smoke` (TreeView) | 7 | P1 |
| `renderer::batcher` (path color) | 3 | P1 |
| `core::scene` (text ownership) | 2 | P1 |
| `platform::font_manager_text_engine` | 2 | P1 |
| `widgets::tabular_view` | 2 | P0/P1 |
| `core::event_router` | 1 | P0 |
| `core::resize_settling` | 1 | P0 |
| `renderer::authority_firewall_guard` | 1 | P1 |
| `renderer::pipelines::path_pipeline` | 1 | P1 |
| **Total** | **40** | |
