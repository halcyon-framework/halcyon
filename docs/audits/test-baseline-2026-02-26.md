# Test Failures Baseline Audit

## Commits

- **BASE**: `fd048c0` — Fix double-scroll on path-rendered primitives (P-001 contract)
- **HEAD**: `4bc0e0c` — Gate debug_assertions-dependent tests for release parity

## Extraction Rule

```
grep "^test .* FAILED$" <log> | sort
```

Test harness: `cargo test --lib --tests` (excludes examples, doc tests).

## Baseline Limitations

At BASE (`fd048c0`):
- **Debug `--lib`**: compiles and runs (40 failures)
- **Debug `--tests`**: fails to compile — integration tests in `tests/tabular_view/` access `pub(crate)` items (fixed in `b4d04f8`)
- **Release `--lib`**: fails to compile — 19 errors from `#[cfg(debug_assertions)]`-gated methods called unconditionally (fixed in `4bc0e0c`)
- **Release `--tests`**: fails to compile (both issues)

Comparison is therefore **BASE debug `--lib` (40) vs HEAD debug `--lib --tests` (40 post-fix)**.
Release has no valid BASE comparison; HEAD release shows 38 failures.

## Counts

| Metric | Debug | Release |
|---|---|---|
| HEAD failures (post-fix) | 40 | 38 |
| BASE failures (lib-only) | 40 | N/A (compile failure) |
| NEW (regressions) | 0 | N/A |
| FIXED (since BASE) | 0 | N/A |
| PERSIST (legacy) | 40 | 38 |
| Debug-only | 2 | — |
| Release-only | 0 | — |
| Both modes | 38 | 38 |

## Regression Fix Applied

**Test**: `renderer::batcher::tests::test_SPEC_r004_stage14_transform_preserved_through_batcher`

- Introduced in `9adbaf5` (PM-004 enforcement) with transform `[2.0, 0.5, 100.0, -0.5, 2.0, 200.0]`
- Assertion added in same commit asserts `transform[2]` and `transform[5]` must be near zero (PM-004 contract)
- Test was DOA: violated its own assertion from day one
- **Fix**: Changed transform to `[2.0, 0.5, 0.0, -0.5, 2.0, 0.0]` (scale+rotation, zero translation)
- Passes in both debug and release after fix

## Debug-Only Failures (2)

These fail in debug but pass in release:

1. `core::event_router::tests::test_local_pos_from_absolute_paint_rect`
2. `widgets::tabular_view::tests::test_update_visible_range_from_scroll_returns_changed`

## PERSIST — Debug+Release (38)

### core (4)

1. **`core::resize_settling::tests::test_surface_resize_state_basic`**
   - Type: assert mismatch
   - `assertion failed: !immediate` at resize_settling.rs:216

2. **`core::scene::scene_text_ownership_tests::test_push_text_unauthorized_panics`**
   - Type: panic expected vs not
   - `note: test did not panic as expected` at scene/mod.rs:2166

3. **`core::scene::scene_text_ownership_tests::test_push_text_with_backgrounds_unauthorized_panics`**
   - Type: panic expected vs not
   - `note: test did not panic as expected` at scene/mod.rs:2185

4. **`core::event_router::tests::test_local_pos_from_absolute_paint_rect`** *(debug-only)*
   - Type: invariant violation
   - `SPEC-079 VIOLATION: Operation requires Routing phase but current is None` at event_router.rs:188

### platform (2)

5. **`platform::font_manager_text_engine::tests::test_font_id_consistency_with_font_manager`**
   - Type: assert mismatch
   - `FontManagerTextEngine font_id (6049838923615361909) must match FontManager font_id (10005720396136556007)` at font_manager_text_engine.rs:694

6. **`platform::font_manager_text_engine::tests::test_font_identity_from_font_data`**
   - Type: assert mismatch
   - `left: "Inter Variable" / right: "Inter"` at font_manager_text_engine.rs:665

### renderer (5)

7. **`renderer::authority_firewall_guard::tests::multi_surface_contract_is_current_contract`**
   - Type: assert mismatch
   - `left: "multi-surface-contract" / right: "multi-surface"` at authority_firewall_guard.rs:272

8. **`renderer::batcher::tests::test_SPEC_r004_stage15_path_color_from_scene_node`**
   - Type: assert mismatch
   - `color.r mismatch: 0.033104762 vs 0.2` at batcher.rs:3211

9. **`renderer::batcher::tests::test_SPEC_r004_stage15_path_with_precomputed_mesh_color`**
   - Type: assert mismatch
   - `color[0] mismatch: 0.21404114 vs 0.5` at batcher.rs:3348

10. **`renderer::batcher::tests::test_SPEC_r004_stage15_scene_builder_push_path`**
    - Type: assert mismatch
    - `color[0] mismatch: 0.07323897 vs 0.3` at batcher.rs:3386

11. **`renderer::pipelines::path_pipeline::tests::test_encode_draws_non_empty_batch`**
    - Type: api removed/changed
    - `wgpu error: BindGroup expects 1 dynamic offset. However 0 dynamic offset were provided.`

### hierarchical_substrate (20)

All 20 fail with assert mismatches in `src/tests/hierarchical_substrate.rs`. The HierarchicalTreeSubstrate tests show systematic off-by-one or missing-root-node behavior:

12. **`all_expanded_shows_all_nodes`** — `left: [1,2,3,4] / right: [0,1,2,3,4]`
13. **`collapse_hides_subtree`** — no stdout captured (panic without message or assertion in subprocess)
14. **`collapse_reduces_windowed_row_count`** — `left: 4 / right: 5` at :288
15. **`collapse_root_hides_all_descendants`** — `left: [] / right: [0]` at :157
16. **`deep_tree_all_visible_when_expanded`** — `left: 99 / right: 100` at :498
17. **`deep_tree_collapse_root_hides_all`** — `left: 0 / right: 1` at :518
18. **`expansion_state_survives_ancestor_collapse`** — `left: [] / right: [0]` at :187
19. **`fixed_height_zero_len_allowed`** — no stdout captured
20. **`multiple_roots`** — no stdout captured
21. **`node_id_stable_across_scroll`** — no stdout captured
22. **`re_expansion_restores_subtree`** — no stdout captured
23. **`replace_tree_data_resets_projection`** — `left: 4 / right: 5` at :602
24. **`scroll_offset_shifts_visible_window`** — `left: [3,4] / right: [2,3,4]` at :252
25. **`set_tree_data_does_not_recreate_row_heights`** — `left: 1 / right: 2` at :436
26. **`single_root_no_children`** — no stdout captured
27. **`toggle_by_id_works`** — no stdout captured
28. **`toggle_leaf_is_noop`** — no stdout captured
29. **`toggle_works`** — no stdout captured
30. **`viewport_limits_visible_rows`** — no stdout captured
31. **`visible_rows_carry_correct_metadata`** — `left: 1 / right: 0` at :115

### treeview_smoke (7)

All fail with assert mismatches in `src/tests/treeview_smoke.rs`:

32. **`test_hit_test_control_zone_uses_visible_index`** — `left: 1 / right: 0` at :310
33. **`test_hit_test_deep_tree_with_scroll_offset`** — `left: 4 / right: 3` at :283
34. **`test_treeview_collapse_deep_hides_subtree`** — `left: 1 / right: 2` at :263
35. **`test_treeview_collapse_hides_children`** — no stdout captured
36. **`test_treeview_deep_tree_guide_metadata`** — no stdout captured
37. **`test_treeview_toggle_expand_collapse`** — no stdout captured
38. **`test_treeview_visible_rows_all_expanded`** — no stdout captured

### tabular_view (2)

39. **`widgets::tabular_view::tests::test_hit_test_after_scroll_targets_correct_row`**
    - Type: invariant violation
    - `SPEC-HAL-168 INVARIANT-6 VIOLATION: Geometry read before resolution` at column_geometry/mod.rs:593

40. **`widgets::tabular_view::tests::test_update_visible_range_from_scroll_returns_changed`** *(debug-only)*
    - Type: invariant violation
    - `INV-VZ-34: overwriting unconsumed VisibleRangeToken` at tabular_view/mod.rs:1140
