# Halcyon Showcase Visual Reference

JC's original Halcyon Showcase captures dated **2026-11-05** are retained as
account-persistent references in his personal ChatGPT Library. Use them together
with the existing Rust implementation when reusing Showcase controls and layouts
in consumer applications, including Runa Inspector. This is an explanatory,
non-binding source reference, **not a new UI specification or widget policy**.

The source map below was checked against Halcyon **0.230.3-beta**, revision
`2781438a361874ed52068ec859a7ef29c2e9d0e0`. Source can change; always inspect the
current implementation and governing accepted contracts before making code claims.

## Permanent Library collection

Exact personal Library folder:

`/WTL/References/Halcyon Showcase 2026-11-05/`

This is a **private ChatGPT Library location**, not a local Mac filesystem path
or public URL. JC's collection inventory supplied for this reference contains:

- **18 numbered, unchanged original PNG screenshots covering 17 tabs**; Console
  has two captures.
- `00-overview.png` — contact sheet for finding the relevant original capture.
- `README.md` — expanded human and assistant index in the Library collection.
- `manifest.json` — exact image filenames, dimensions/sizes and SHA-256 records.
- `Halcyon-Showcase-Reference-2026-11-05.zip` — portable reference archive.

The contact sheet is additional to the 18 originals. The table uses capture
numbers; consult the Library manifest for the exact numbered PNG filenames.

## Capture-to-source map

Capture numbers identify the reference collection, not internal Rust `TabId`
values. The current 17 tabs, their labels and ordering are defined by `Section`
in [main.rs](main.rs); its build dispatch selects the implementations below.

| Capture | Showcase tab | Existing Rust implementation |
| --- | --- | --- |
| 01 | Inputs and Controls | [tab_inputs.rs](tab_inputs.rs) |
| 02 | Gauges | [tab_display.rs](tab_display.rs) |
| 03 | Plot | [tab_plot.rs](tab_plot.rs) |
| 04 | Plot x4 | [tab_plot_grids.rs](tab_plot_grids.rs) |
| 05 | Plot x20 | [tab_plot_grids.rs](tab_plot_grids.rs) |
| 06 | Order Book | [tab_order_book.rs](tab_order_book.rs) |
| 07 | Property Editor | [tab_property_editor.rs](tab_property_editor.rs) |
| 08 | Tree View | [tab_tree_view.rs](tab_tree_view.rs) |
| 09 | List View | [tab_list_view.rs](tab_list_view.rs) |
| 10 | Event Log | [tab_event_log.rs](tab_event_log.rs) |
| 11, 12 | Console | [tab_console.rs](tab_console.rs) |
| 13 | Navigator | [tab_navigator.rs](tab_navigator.rs) |
| 14 | Overlays and Windows | [tab_overlays.rs](tab_overlays.rs) |
| 15 | HF Data | [tab_live_data.rs](tab_live_data.rs) |
| 16 | Workbench | [tab_workbench.rs](tab_workbench.rs) |
| 17 | Node Graph | [tab_node_graph.rs](tab_node_graph.rs) |
| 18 | Viewport 3D | [tab_viewport_3d.rs](tab_viewport_3d.rs) |

## Existing integration examples

- [main.rs](main.rs): application lifecycle, tab placement/switching and status
  bar; start here to follow how a tab is mounted and updated.
- [menu.rs](menu.rs): Showcase `MenuModel` and Action System binding.
  [tab_overlays.rs](tab_overlays.rs): modals, toasts, context menus and windows.
- [tab_workbench.rs](tab_workbench.rs): existing composition of `SplitPane`,
  `ListView`, `TreeView` and `PropertyEditor`.
- [tab_live_data.rs](tab_live_data.rs): `DataSource` and retained refresh;
  [tab_event_log.rs](tab_event_log.rs): expandable `EventLog`;
  [tab_console.rs](tab_console.rs): `Console` and generated streaming demo lines.
- [tip.rs](tip.rs): shared `TooltipHost` alias used by the Showcase.

## Use protocol for future assistants

1. **ChatGPT with personal Library access:** search for
   `Halcyon Showcase 2026-11-05`, open the collection's `README.md` and
   `manifest.json`, then open the relevant full-size original PNG. Use
   `00-overview.png` to navigate, not as a replacement for the full-size capture.
2. **Codex:** start with this `examples/showcase/` directory and read the actual
   mapped Rust module and its integration in `main.rs`. Personal ChatGPT Library
   access and PNG bytes are **not automatically available to Codex**, another
   chat or another project. This pointer grants no such access.
3. If the Library assets are unavailable, state that the images were not viewed.
   Use verified source facts; do not invent screenshot details or claim visual
   comparison. This repository contains the pointer, **not the screenshot bytes**.
4. Treat the images as historical **2026-11-05 visual treatment**. Rendering,
   behavior and API claims follow current source and accepted authority; a
   screenshot or demo does not establish a new framework contract or conformance.
5. Showcase metrics, market data, event entries and generated console logs are
   demonstration data, not real telemetry or performance evidence. Preserve the
   originals; this index neither duplicates image bytes nor generates or recreates
   screenshots, and it does not verify the private archive's bytes locally.
