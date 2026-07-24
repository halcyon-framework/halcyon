---
doc-id: halcyon-guide-examples-index
class: first-class
authority: explanatory-non-binding
halcyon-revision: b3be05fcbd6bbb11d6750520991a1bacd3c1ccde
verified-at: 2026-07-24
governing-specs:
  - SPEC-HAL-000
  - SPEC-HAL-309
---

# Examples Index

Navigation over `examples/` at revision
`b3be05fcbd6bbb11d6750520991a1bacd3c1ccde`: 99 top-level example files plus
two directory examples (`showcase/`, `rfc018_demo/`) — inventory taken from
the live file listing, complete at this revision.

How to run any of them:

```text
cargo run --example <name>          # e.g. cargo run --example checkbox
cargo run --example showcase        # the tabbed showcase app
```

Honesty rules for this index:

- **Grouping is by filename.** Names below are verbatim from disk; the
  grouping is a navigation aid, not a verified purpose statement. Only
  entries marked ✓ had their source read in this unit.
- Per-example purpose lines and API usage will be extracted mechanically
  into `generated/api-quick-reference.md`'s companion inventory
  (SPEC-HAL-309 §11 step 9); until then, treat unmarked purposes as
  `unknown`.
- Build status: verified 2026-07-24 at a clean checkout of this revision
  — 99 of 101 example targets build (`cargo build --examples
  --keep-going`); the two failures are `navigation_host` (E0382) and
  `shape_primitives` (E0004); full record in
  `audits/implementation-status.md` §3.
- `examples/showcase/tab_plot.rs` is **dirty in the current working tree**
  (part of the unsettled market-detail unit) — excluded from all claims.
- Examples demonstrate intended use; they do not prove general behavior
  [authority: binding — SPEC-HAL-309 §2.6].

## Verified Entries (✓ source read this unit)

- ✓ `checkbox.rs` — the canonical App/Screen consumer pattern; basis of
  `getting-started.md` (`examples/checkbox.rs:1-119`; SPEC-HAL-111/208/018
  cited in its header).
- ✓ `showcase/` — single-screen tabbed demo app ("tabbed navigation,
  breadcrumbs, and status bar", `examples/showcase/main.rs:1-3`) with tab
  modules: console, data, display, event_log, inputs, layout, list_view,
  live_data, navigator, node_graph, order_book, overlays, plot (dirty),
  plot_grids, property_editor, tree_view, workbench, plus `menu.rs`,
  `tip.rs`.
- ✓ `plot.rs` — standalone winit-driven harness with its own `App` struct
  (`resumed`/`window_event`, `examples/plot.rs:103-579`); not the
  App/Screen pattern.

## Family Listing (names verbatim; purposes unverified)

**Application shell / navigation:** compose_dashboard, compose_settings,
designer, multi_window, navigation_host, navigator, node_graph,
theme_toggle, tutorial, wireframe, card, depth.

**Widget basics:** breadcrumbs, busy_indicator, button_hover_animation,
checkbox ✓, collapsible_section, color_picker, color_picker_field,
combo_box, context_menu, date_picker, dialog, divider, dropdown_menu,
gauge, icon_gallery, keybind_editor, linear_gauge, notification,
popup_menu, progress_bar, radio_button, range_slider, section_header,
section_surfaces, segmented_control, shortcut, slider, sparkline,
spin_box, split_pane, switch, tab_bar, tag_input, toast, tooltip.

**Text:** console, eventlog, shaping, text_area, text_field,
text_placement_benchmark, text_quality_test, textblock_showcase.

**Layout:** flow_grid_groupbox, flow_grid_layouts, flow_grid_megatest,
flow_grid_stress_test, layout_transition_basic, list.

**Tabular / data:** listview, order_book, property_editor, signal_dialog,
signals, span_tree, treeview.

**Plot / temporal:** plot ✓, plot_dashboard, plot_live, plot_quad,
scatter, timeline_bound, timeline_strip, track_display_styles.

**Rendering / GPU probes:** animated_rect, border_focus, boundary_test,
compositor_single_surface, compositor_surface_order, gradient,
image_pipeline, min_hit_test, renderer_alpha_probe,
renderer_border_ring_invariant, renderer_opacity_reference,
renderer_path_rect_parity, rounded_rect_clip_guard, shadow,
shape_primitives.

**Input:** drag_drop, input_fusion_debug.

**Agent / Tower:** agent, agent_lm_bridge, agent_query, agent_test_client,
tower_embedded (see `agent-and-remote-control.md`).

**Directory examples:** rfc018_demo, showcase ✓.

## Conventions

Every major feature needs a runnable example in `examples/`
[authority: SPEC-HAL-000 §11 (:322-324)]. Example code never consumes
Escape — the framework owns it (Demo Law, DAEDALUS.md §Laws).
