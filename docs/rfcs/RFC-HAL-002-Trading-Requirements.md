RFC-UI-001: Halcyon UI Framework — Core Architecture (Trading-Ready)
**Part 2 — Trading-Oriented Design + Implementation Plan**

---

## 9. Trading-Oriented Requirements

Halcyon is not a generic toy GUI. Baseline requirements are defined by trading use:

1. High-density, always-on data:

    * Orderbooks updating tens–hundreds of times per second.
    * Multi-symbol watchlists.
    * Multiple charts (different symbols/timeframes) on screen.

2. Aggressive input usage:

    * Heavy keyboard use (hotkeys for order actions).
    * Precise mouse interactions on ladders/charts.
    * No hidden focus changes, no surprise re-layouts.

3. Multi-panel layouts:

    * Chart + orderbook + trades + positions + logs visible at once.
    * Dynamic resizing, docking, hiding, restoring.

4. Stability over hours/days:

    * No creeping allocations.
    * No non-deterministic behavior due to weird state sharing.
    * Solid focus model so hotkey-triggered actions hit the correct component.

Everything below is shaped assuming “screen full of trading stuff” as the main use case.

---

## 10. Layout & Windowing Model (Trading Screens)

### 10.1 Core Layout

Foundation: retained-mode widget tree + flex layout.

Baseline primitives:

* `Row` / `Column`:

    * Flexbox-style flex_grow / flex_shrink / basis.
    * Direction: horizontal/vertical.
    * Gap spacing and padding.

* `Split`:

    * Two-child splitter with draggable divider.
    * Vertical or horizontal.
    * Collapsible side.

Complex layouts are built by composing these.

Example: 3-column layout
Left: watchlist
Center: charts
Right: orderbook + trades

`Row(Split(Left, Split(Center, Right)))` etc.

### 10.2 Docking / Floating Windows (Later Phase, but planned)

Windowing model:

* Base is a single OS window with internal “docked” panels.
* Later: optional multiple OS windows (per monitor).

Docking requirements:

* Dock areas: top/bottom/left/right/center of main window.
* Tabs: multiple panels docked in same region, tabbed.
* Detach: panel → floating window (within app).
* Reattach: drag back to dock area.

This is Phase 5+ stuff, but the widget tree and layout system must not forbid it:

* Panels are just widgets with:

    * Title bar.
    * Close button.
    * Optional docking metadata.
* Layout engine is agnostic: it sees them as containers.

---

## 11. Data-Intensive Components (Trading-Specific)

These are not all implemented in Phase 1, but the framework must be designed to support them cleanly.

### 11.1 DataGrid (Blotter/Watchlist)

Used for:

* Open positions.
* Orders.
* Fills.
* Watchlists.

Requirements:

* Virtualized rows (only visible rows laid out/rendered).
* Column definitions:

    * Label.
    * Width (fixed, relative, auto).
    * Alignment.
    * Cell formatter (e.g., price, PnL, percentage).
* Sorting per column.
* Optional filtering (later).

Architecture:

* `DataGrid<T>`:

    * Props: `rows: &[T]`, `columns: &[Column<T>]`.
    * Internal state: scroll offset, sort state, selected row.

Rendering:

* Uses scene graph:

    * One rect per row background.
    * Text nodes per cell, batched.
* Hit testing:

    * Row-level and cell-level.

### 11.2 Orderbook / Ladder

Different widget from generic grid.

Key properties:

* Two halves: bids and asks.
* Center line: best bid/ask spread.
* Each row = price level.
* Dynamic colors for size, aggression, etc.

Requirements:

* Virtualization in price space.
* Smooth updates when depth data changes.
* Optional “center on mid” or “center on last traded price”.
* Click-actions:

    * Click price → place limit order.
    * Ctrl+click → reduce / cancel.
    * Hover → show depth info.

Architecture:

* Specialized widget:

    * Internal state: anchor price, zoom level (ticks per row).
    * Public API: set data snapshot (depth levels).

Rendering:

* Scene graph nodes:

    * Background heatmap band per row (size → color).
    * Text for price/size.
    * Lines / markers for best bid/ask, last trade.

### 11.3 Time & Sales (Tape)

Requirements:

* Append-only stream of trades.
* Variable row height (optional).
* Color-coded by side (buy/sell).
* Optional grouping by size.

Architecture:

* Similar to `DataGrid`, but optimized for append-only.
* Virtual scrolling in time dimension.

---

## 12. Chart Integration Hook

Halcyon must embed charts as widgets, but not hard-wire Babylon internals.

### 12.1 Chart as an External Widget

Define a generic “foreign surface” widget:

* `Canvas` or `CustomSurface`:

    * Provides:

        * Pixel rect (x, y, width, height).
        * Input events in that rect.
    * Delegates:

        * Rendering to client-supplied callback or integration object.

For Babylon chart:

* Chart engine runs in same process.
* Halcyon gives it:

    * Per frame: viewport rect, time spent, device handles if needed (or a texture).
* Input:

    * Mouse/key events restricted to chart rect get forwarded to Babylon input adapter.

This keeps Halcyon generic: any GPU-based component can be mounted here.

### 12.2 Shared Event and Focus Model

* Halcyon owns the global input loop.
* Chart is a “focusable widget”:

    * Gets focus on click.
    * Receives key events while focused.
* Chart-specific hotkeys (e.g., draw line, place order) are handled by chart code, not Halcyon.

---

## 13. Input System & Hotkey Model

For trading, hotkeys are not optional.

### 13.1 Global Key Handling

Levels:

1. **Global**: App-wide hotkeys (e.g., show settings, switch layout preset).
2. **Contextual**: Actions routed to focused widget (chart, orderbook, grid).
3. **Modal**: When a modal dialog is open, it captures keys until resolved.

Design:

* `KeyMap` per layer:

    * Global map.
    * Per-widget map.
* Key sequence representation:

    * Key + modifiers (Ctrl/Alt/Shift).
* Dispatcher:

    * On key event:

        * If modal open: route there.
        * Else: route to focused widget.
        * If not handled: try global map.

### 13.2 Safety for Trading Inputs

Rules:

* “Dangerous” actions (send/cancel/live orders) must:

    * Either require:

        * Confirmation, or
        * A mode toggle (e.g., “Trading hotkeys enabled”).
* Focus is explicit:

    * Borders / highlight around active trading component.
    * No invisible focus stealing.

Implementation hooks:

* Widgets can mark some actions as “high risk”.
* Application can choose policy:

    * Always confirm.
    * Confirm only if not in “armed” mode.
    * Or require specific double-key combos.

---

## 14. Performance & Latency Targets

### 14.1 Frame Budget

Targets on a decent machine:

* 120 FPS preferred, 60 FPS minimum.
* For a typical trading layout:

    * 1–3 charts.
    * 1 orderbook.
    * 2–3 data grids.
    * Misc controls.

Frame budget:

* Layout: < 1 ms for up to 2000 widgets.
* Scene build: < 1–2 ms typical.
* GPU submission: < 1 ms for static parts; more for big chart loads.

### 14.2 No-Allocation Steady State

Design:

* Initial setup allocates:

    * Widget tree.
    * Scene graph buffers.
    * GPU buffers.
* After warm-up:

    * No per-frame heap allocations for UI core.
    * Only explicit user actions may cause limited allocations (like pushing more rows in a grid).

Tools:

* Pre-allocate vertex/index buffers with headroom.
* Use arenas or slab allocators for scene nodes.

---

## 15. Extensibility Model

You will want to add custom widgets without modifying the core library constantly.

### 15.1 Custom Widgets

Ways to extend:

* Implement `Widget` trait:

    * `layout`, `paint`, `handle_event`.
* Use existing primitives:

    * Compose a control from Row, Column, Button, etc.

Example:

* `OrderTicket` widget:

    * Text fields, drop-downs, buttons, plus validation logic.

### 15.2 Custom Render Nodes

If a widget needs lower-level drawing:

* It calls scene builder with:

    * Custom shapes built from primitive rects/text.
* Or registers a “custom draw” callback that writes directly into a low-level draw list.

Core requirement: no special-case hacks in the main renderer for each domain widget.

---

## 16. Implementation Roadmap (Concrete Phases)

These phases are for Halcyon as a generic UI + future Babylon integration.

### Phase 1 — Core Engine

Goal: Basic window + layout + a few simple widgets.

Tasks:

1. Define `Widget` trait and core context (`UiContext`).
2. Implement widget tree storage:

    * Stable IDs.
    * Internal state slots.
3. Implement layout system:

    * Flex-style Row/Column.
    * Size constraints.
4. Implement minimal scene graph:

    * Rect, Text.
5. Implement renderer:

    * wgpu init.
    * Rect pipeline.
    * Text pipeline (via glyphon or similar).
6. Implement base widgets:

    * Container.
    * Row / Column.
    * Label.
    * Button.

Success: Render a simple form with a button that reacts to clicks.

---

### Phase 2 — Input, Focus, Basic Controls

Goal: Full event routing and interactive controls.

Tasks:

1. Implement hit testing using scene graph or widget layout bounds.
2. Implement event routing:

    * Pointer and key events.
    * Focus model.
3. Implement `TextField`:

    * Cursor, selection, text input, IME stub.
4. Implement `ScrollArea`:

    * Vertical scrolling.
5. Implement `Checkbox` / `Toggle` / `Slider`.

Success: Scrollable panel with text fields and buttons, full keyboard navigation.

---

### Phase 3 — Theming & Skinning

Goal: Visual polish and centralized style configuration.

Tasks:

1. Define `Theme` struct.
2. Inject theme into widgets (via `UiContext` or `ThemeHandle`).
3. Implement basic theme loading (Toml/JSON).
4. Apply theme to:

    * Button.
    * Label.
    * TextField.
    * ScrollArea.

Success: Change theme config and see entire UI restyled without code changes.

---

### Phase 4 — Data Grids & Virtualization

Goal: Trading-friendly data tables.

Tasks:

1. Implement `DataGrid<T>`:

    * Column definitions.
    * Row virtualization.
2. Implement sorting.
3. Implement selection (single/multi).
4. Ensure 10k+ rows perform smoothly.

Success: Large watchlist grid at 60–120 FPS, smooth scrolling.

---

### Phase 5 — Layout for Trading Dashboards

Goal: Multi-panel layouts.

Tasks:

1. Implement `Split` (horizontal/vertical resizing).
2. Implement basic “panel” widget with title bar.
3. Implement layout presets (save/restore).
4. Optional: simple tabbed panes.

Success: User can manually assemble a dashboard layout with multiple panels and save it.

---

### Phase 6 — Canvas/CustomSurface for Charts

Goal: Plug Babylon chart renderer into Halcyon.

Tasks:

1. Implement `Canvas` widget:

    * Gives area + events to external code.
2. Define integration contract for external renderer:

    * `on_render(surface: &SurfaceInfo, ... )`.
    * `on_event(Event)`.
3. Build example: single chart panel mounted in Halcyon window.

Success: Babylon chart runs as a widget inside Halcyon.

---

### Phase 7 — Trading-Specific Widgets (Later)

Goal: Specialized trading components.

Tasks:

1. Implement orderbook widget.
2. Implement time & sales widget.
3. Implement PnL/positions blotter using DataGrid.
4. Implement hotkey system with safe-mode toggling.

Success: Near-complete trading terminal UI fully powered by Halcyon.

---

## 17. Initial Crate and Module Layout

Top-level crate: `halcyon_ui`

Modules:

* `widget`:

    * Trait definitions.
    * Core widgets.
* `tree`:

    * Widget tree storage.
    * ID management.
    * State slots.
* `layout`:

    * Flex layout engine.
    * Constraints.
* `scene`:

    * Node definitions.
    * Scene builder.
* `render`:

    * wgpu backend.
    * Pipelines.
* `event`:

    * Event types.
    * Routing logic.
* `theme`:

    * Theme definitions.
    * Loader.
* `widgets`:

    * Concrete widgets (Button, Label, TextField, etc).
* `controls` (later):

    * DataGrid, Split, Panel, etc.
* `canvas`:

    * External renderer embedding.

This keeps trading-specific stuff out of Halcyon core. Babylon will live in its own crate, using Halcyon as the UI foundation.

---

## 18. Open Questions (To Decide Later While Implementing)

1. Text engine:

    * `glyphon` vs custom shaping cache.
2. Layout engine source:

    * Own flexbox vs binding to `taffy` or similar.
3. Threading:

    * Keep UI entirely single-threaded and feed it data via channels from async world (engine).
4. Serialization:

    * Format for layout presets (JSON/TOML/custom).
5. Multi-window:

    * Same process multi-window now or later.

---

This is enough to start building Halcyon as a serious, trading-ready retained-mode UI framework and later embed your charting stack into it without regrets.
