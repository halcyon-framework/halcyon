# Halcyon Showcase

Showcase has 19 native tabs and 16 WASM tabs demonstrating Halcyon's widgets and application mechanics
through an ordinary App and Screen.

From the Halcyon source root:

```sh
cargo run --locked -p halcyon-rs --example showcase
```

See the [Web Showcase](../web_showcase/README.md) for the browser variant and
its platform boundaries.

## Source map

The original source map was checked against Halcyon
`0.230.3-beta`, revision `2781438a361874ed52068ec859a7ef29c2e9d0e0`.
The map is explanatory, not a framework specification. Current behavior
follows the source and governing specifications.

| Showcase tab | Rust implementation |
| --- | --- |
| Inputs and Controls | [tab_inputs.rs](tab_inputs.rs) uses shared composition for the outer ScrollArea, the GroupBoxes and the captioned Stage, Apply and Rollback buttons. |
| Gauges | [tab_display.rs](tab_display.rs) uses shared composition for the vertical scroll area, four tinted groups, System Metrics cards and System Status bars, with typed live updates. |
| Plot | [tab_plot.rs](tab_plot.rs) |
| Plot x4 | [tab_plot_grids.rs](tab_plot_grids.rs) |
| Plot x20 | [tab_plot_grids.rs](tab_plot_grids.rs) |
| Property Editor | [tab_property_editor.rs](tab_property_editor.rs), shared PropertyEditor recipe |
| Tree View | [tab_tree_view.rs](tab_tree_view.rs), standard TreeView recipe with inline service Owner editing |
| List View | [tab_list_view.rs](tab_list_view.rs) |
| Event Log | [tab_event_log.rs](tab_event_log.rs), configured EventLog handoff with the shared ListView recipe |
| Console | [tab_console.rs](tab_console.rs), shared Console recipe with typed live line updates |
| Navigator | [tab_navigator.rs](tab_navigator.rs) mounts the existing asset grid through the shared vertical ScrollArea recipe. |
| Overlays and Windows | [tab_overlays.rs](tab_overlays.rs) mounts the outer ScrollArea through shared composition and uses typed mounts for the live status grid and context-menu button anchor. |
| HF Data | [tab_live_data.rs](tab_live_data.rs), consumed ListView and TreeView recipes with typed live updates |
| Workbench | [tab_workbench.rs](tab_workbench.rs), one nested recipe for the four splits, with shared recipes for the Source, Preset and Pipeline tables, the Inspector and the transform wall’s scroll area and tinted groups |
| Node Graph | [tab_node_graph.rs](tab_node_graph.rs) |
| Viewport 3D | [tab_viewport_3d.rs](tab_viewport_3d.rs) mounts and updates the live diagnostic readouts through typed handles. |
| Bound Timeline | [temporal_demos/bound.rs](../temporal_demos/bound.rs) |
| Timeline Strip | [temporal_demos/strip.rs](../temporal_demos/strip.rs) |
| SpanTree | [temporal_demos/span_tree.rs](../temporal_demos/span_tree.rs) |

Run the standalone [`order_book` example](../order_book.rs) for the ladder demo.

The three temporal tabs share their synthetic demonstrations with the standalone
`timeline_bound`, `timeline_strip` and `span_tree` examples. Bound Timeline pairs
the Task tree with a bound timeline. Timeline Strip runs the free-mode release
train, and SpanTree shows one level of a synthetic trace with immediate frame
fit on drill-in and zoom-out. Bound Timeline's Space+drag hand tool is available
in the standalone `timeline_bound` example only. In Showcase, Space activates
the focused control.

## Composed Showcase

An application including `main.rs` can construct `ShowcaseScreen::new_hosted()`
and call `mount(cx, parent)` during its ordinary Screen build. The including
Screen keeps the live composition in its application tree and delegates the
Showcase's Screen hooks. The host supplies the available area and its App theme.

Hosted mode has 15 tabs on both targets. The three Plot tabs are native-only.
Viewport 3D is available in Standalone and Dedicated on both targets. An including
Screen can use `ShowcaseScreen::new_dedicated()` with the same `mount(cx, parent)`
seam for the same 19 native or 16 WASM tabs. It starts on Inputs and Controls and
follows the platform boundaries of the standalone entries.

Both composed modes wrap headers and status values within the available width.
Bound Timeline and Workbench can scroll horizontally at their existing section
geometry. The parent owns the subtree's removal and delegates the Showcase hooks
only while it is live. Process metrics and native child-window launch report
unavailable in these modes, and the parent App owns its main menu.

## Existing integration examples

- [main.rs](main.rs): application lifecycle, tab placement/switching and status
  values; start here to follow how a tab is mounted and updated.
- [chrome.rs](chrome.rs): mounted tab strip and status readout handles, status
  row composition, and retained projection.
- [menu.rs](menu.rs): Showcase `MenuModel` and Action System binding.
  [tab_overlays.rs](tab_overlays.rs): modals, toasts, context menus and windows.
- [tab_workbench.rs](tab_workbench.rs): composition of `SplitPane`,
  `ListView`, `TreeView` and `PropertyEditor`.
- [tab_live_data.rs](tab_live_data.rs): `DataSource` and retained refresh;
  [tab_event_log.rs](tab_event_log.rs): expandable `EventLog`;
  [tab_console.rs](tab_console.rs): `Console` and generated streaming demo lines.
- [tip.rs](tip.rs): shared `TooltipHost` alias used by the Showcase.

Showcase's gauge and sparkline values, market data, event entries and generated
console logs are demonstration data.

The status bar contains different kinds of readings. **screen updates/s**
counts calls to `ShowcaseScreen::update`, averaged over sample intervals of at
least 0.5 seconds; it does not count rendered or presented frames. **uptime**
is elapsed time since the Showcase's data engine was created. Standalone native
CPU and memory values are sampled from the current process through `sysinfo`;
they show placeholders until a sample is ready. Process metrics are unavailable
in Hosted and Dedicated compositions and in the browser. **GPU: active** is a
fixed caption, not a GPU utilization reading.

These readouts do not establish device smoothness or benchmark results. A demo
or screenshot does not establish a new framework contract or conformance.
