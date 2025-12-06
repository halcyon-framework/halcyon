# RFC-HAL-001: Halcyon UI Framework — Core Architecture

**Author:** Daedalus
**Date:** 2025-11-16
**Status:** Draft
**Scope:** Core architecture for the Halcyon UI framework (layout, widgets, rendering, state model, event loop, theming).
**Primary Use-Case:** High-end trading frontends (multi-panel dashboards, charts, order entry, heatmaps, tools).

---

## 1. Purpose

Halcyon is a **GPU-accelerated, retained-mode UI framework built on `wgpu`**, designed to be:

* Generic enough for any desktop-class tool (IDE-like apps, dashboards, node editors, forms).
* Strong enough to drive a complex **trading workstation UI**:

    * Many panels (charts, ladders, order grids, blotters).
    * High-frequency updates (quotes, order states).
    * Dense data visualization (heatmaps, volume profiles).

This RFC defines the architecture *once*, so we don’t rebuild this stack again.

---

## 2. Non-Goals

* No web stack (no HTML/CSS/DOM, no WebView core).
* No immediate-mode UI (no egui/react style diff-each-call spam).
* No MVVM/XAML/JSX.
* No multi-backend bloat (Halcyon is **desktop, `wgpu`-first**).
* No mobile UI (for now).
* No auto “binding graphs” or magic observers.

---

## 3. Design Principles (Pillars)

### Pillar A — Retained Mode

* There is a **persistent widget tree** in memory.
* Each widget has identity, internal state, and children.
* Frames **reuse** that structure; we only update what changed.

### Pillar B — Scene Graph

* There is a separate **scene graph** that represents GPU-ready drawables:

    * Rect, RoundedRect, BorderRect
    * TextRun
    * Image
    * ClipNode
    * LayerNode (offscreen layers for effects / compositing)
* Widgets **paint** into a `SceneBuilder` which builds this graph.

### Pillar C — Declarative Props, Explicit State Changes

* App defines a plain `AppState` struct.
* Each frame:

    * Events mutate `AppState` and widget internal state.
    * UI is built from `AppState` (props).
* No implicit observable graph, no two-way binding tangle.
* “Bindings” are just closures that get `&mut AppState`.

### Pillar D — Unified Layout System (Flexbox)

* Layout is **flexbox-like**, Yoga-style:

    * Rows, Columns, wrapping, alignment, justification.
    * Min/max widths, grow/shrink, flex basis.
* The layout engine is deterministic and independent of rendering.

### Pillar E — Skinnable Rendering Pipeline

* Visuals are **theme-driven**: fonts, radii, shadows, colors.
* No hardcoded magic constants inside widgets.
* Theme can be swapped at runtime.

### Pillar F — Strict Event Routing

* Input events go through:

    1. **Hit test** → target widget.
    2. **Capture → Target → Bubble** phases.
    3. Widgets can stop propagation explicitly.
* Predictable, deterministic.

### Pillar G — High Performance

* All rendering batched by primitive type & material.
* Persistent GPU buffers; no per-frame allocations in steady state.
* Scene graph diffing (reuse nodes where possible).
* Text shaping cached.

---

## 4. High-Level Architecture

Data flow:

```text
AppState --------------+
                       |
                       v
                +------------------+
                |   Widget Tree    |  (retained, stateful)
                +------------------+
                       | layout + paint
                       v
                +------------------+
                |   Scene Graph    |  (draw primitives)
                +------------------+
                       | render
                       v
                      GPU
```

Event flow:

```text
OS / Window → Event Loop → Hit Test → Event Routing → Widgets → AppState
```

Modules (conceptual):

* `halcyon_core` — widget traits, layout engine, scene graph, event system.
* `halcyon_wgpu` — renderer (wgpu pipelines, GPU resources).
* `halcyon_widgets` — standard widgets (Button, TextField, ListView, etc.).
* `halcyon_theme` — theme system, skinning.
* `halcyon_app` — app shell, main loop, platform glue (winit).

---

## 5. Concurrency & State Model

* UI runs on a **single main thread**:

    * `AppState` is a plain Rust struct, not `Arc<Mutex<_>>`.
    * All widget state and layout happens on this thread.
* Background tasks (networking, trading engine, etc.):

    * Communicate via channels, message queues, or snapshot swaps.
    * They **do not touch widgets** directly.
* You can have:

    * Trading engine in separate process or thread.
    * Halcyon just pulls **snapshots** (orders, positions, prices) and renders.

This is aligned with your trading stack: engine and backends are separate; Halcyon is the presentation layer.

---

## 6. Widget Tree

Widgets are retained objects:

```rust
pub trait Widget {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints) -> Size;
    fn paint(&self, cx: &mut PaintContext);
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event);
}
```

Each widget owns:

* **Props** – inputs from `AppState` (values, labels, flags).
* **Internal state** – cursor, scroll offsets, selection, focus flags.
* **Children** – for composites (Column, Row, Panel, etc.).

Widget tree:

* Stored in stable structures (e.g. arenas, IDs).
* Reused every frame; not recreated wholesale.
* Rebuild step:

    * Uses some builder DSL to wire children based on `AppState`.
    * Internal state is kept by stable IDs/slots.

---

## 7. Layout Engine (Flexbox Baseline)

Halcyon uses **flexbox** as the primary layout system:

* `Row` and `Column` as primary layout containers.
* Properties:

    * `flex_grow`, `flex_shrink`, `flex_basis`
    * `justify_content`, `align_items`, `align_self`
    * `padding`, `margin`, `gap`
* Flow:

    1. Root widget receives available size.
    2. Layout walks widget tree:

        * Each widget chooses size within constraints.
        * Flexbox containers distribute remaining space.

This covers typical trading UI layouts:

* Horizontal strip with:

    * left: instrument tree
    * center: charts
    * right: ladder/order panel
* Vertical stacks of modules.
* Resizable split panes (later via SplitView widget).

Future: we can add constraint layout for complex editors, but flexbox is the baseline.

---

## 8. Scene Graph & Rendering

### 8.1 Scene Graph Nodes

Primitives:

* `Rect` — solid rect.
* `BorderRect` — rect with stroke.
* `RoundedRect` — rect with border radius.
* `TextRun` — layouted glyph run.
* `Image` — textured quad.
* `ClipNode` — define clip region for children.
* `LayerNode` — offscreen layer (for shadows, blur, composition).

The **scene graph** is a tree of these nodes plus z-order and materials.

### 8.2 Pipelines (wgpu)

Renderer has a small number of pipelines:

* Rect / RoundedRect pipeline
* Border-only pipeline or merged with rect pipeline
* Text pipeline (via `glyphon` or custom shaping)
* Image pipeline
* Layer/clip pipeline

Rendering pass:

1. Traverse scene graph.
2. Group draw calls by pipeline/material.
3. Upload vertices/instances (using persistent buffers).
4. Submit draw commands in z-order.

Trading-specific guarantee:
Rendering must handle **many small primitives** (grids, highlights, small text) at **120 FPS** without choking.

---

## 9. Event System

### 9.1 Event Types

Core events:

* Pointer:

    * `PointerDown`, `PointerUp`, `PointerMove`
    * `PointerEnter`, `PointerLeave`
    * `Scroll`
* Keyboard:

    * `KeyDown`, `KeyUp`
    * `TextInput` (for IME / text fields)
* Focus:

    * `Focus`, `Blur`
* Window:

    * `Resize`, `CloseRequested`

### 9.2 Hit-Testing

* Scene graph stores bounding boxes for nodes.
* Hit test walks **topmost nodes first** (reverse z-order).
* Returns the widget ID under the pointer.

Supports:

* interactive candles (chart)
* draggable splitters
* scrollable regions
* draggable windows (if implemented later)
* any widget that draws something and registers hit regions

### 9.3 Routing: Capture → Target → Bubble

Event dispatch phases:

1. **Capture**:

    * From root down to target.
    * Parents can “intercept” (e.g. global overlay, modal).
2. **Target**:

    * Event reaches the actual widget under the pointer / focus.
3. **Bubble**:

    * Event moves back up the tree to parents.

Each handler can:

* `stop_propagation()` → stops further bubble.
* `stop_immediate_propagation()` → stops all phases.

This is important for trading UI where some controls must **consume** events (e.g. ladder scroll vs panel scroll) deterministically.

---

## 10. State & Programming Model

### 10.1 AppState

Your app defines a single `AppState` struct (or hierarchy of structs):

```rust
pub struct AppState {
    pub username: String,
    pub balance: f64,
    pub connection_status: ConnectionStatus,
    pub selected_account: Option<AccountId>,
    pub active_symbol: Option<SymbolId>,
    pub layout_config: LayoutConfig,
    // trading specific:
    pub orders: Vec<Order>,
    pub positions: Vec<Position>,
    pub quotes: QuoteBookSnapshot,
}
```

### 10.2 Frame Loop

Typical loop:

1. Pull OS events (winit).
2. For each event:

    * Route through widget tree.
    * Widgets may mutate:

        * Their internal state.
        * `AppState` (via callbacks).
3. After event batch:

    * Rebuild widget tree *props* from `AppState` snapshot.
    * Run layout pass.
    * Run paint pass → scene graph.
    * Render via `wgpu`.

### 10.3 “Binding” Model

There is no magical binding graph. Instead:

* Widgets accept **borrowed values** to display:

  ```rust
  TextField::new()
      .value(&state.username)
  ```

* And accept closures to update state:

  ```rust
  .on_change(|new_value, app: &mut AppState| {
      app.username = new_value;
  })
  ```

You can think of this as **one-way data down, explicit callbacks up**.

---

## 11. Widget API Examples

### 11.1 Builder Style

```rust
// RFC-HAL-011 v2.0: Uses Flex::column() and Flex::row() for layout
fn build_ui(app: &AppState) -> impl Widget {
    Flex::column()
        .with_spacing(8.0)
        .child(
            Flex::row()
                .with_spacing(4.0)
                .child(Label::new("User:"))
                .child(
                    TextField::new()
                        .value(&app.username)
                        .on_change(|v, app| app.username = v)
                )
        )
        .child(
            Button::new("Connect")
                .enabled(!app.connection_status.is_connected())
                .on_click(|app| {
                    app.connection_status = ConnectionStatus::Connecting;
                })
        )
}
```

Internal state (cursor, focus) is stored inside the widget tree, not in `AppState`.

---

## 12. Internal Widget State

Example: `TextFieldState`:

```rust
pub struct TextFieldState {
    pub cursor: usize,
    pub selection: Option<std::ops::Range<usize>>,
    pub scroll_x: f32,
    pub has_focus: bool,
}
```

The framework manages a stable mapping from “widget identity” to its state:

* Identity can be:

    * Builder keys (`key("main_username")`)
    * Positional indices if stable
* The tree reuses state slots based on identity across frames.

---

## 13. Theming & Skinning

### 13.1 Theme Struct

Core theme:

```rust
pub struct Theme {
    pub colors: Colors,
    pub radius: Radius,
    pub text: TextSizes,
    pub shadows: ShadowSet,
    pub paddings: PaddingSet,
    pub button: ButtonStyle,
    pub text_field: TextFieldStyle,
    // etc.
}
```

Example TOML:

```toml
[colors]
background = "#1e1e1e"
foreground = "#ffffff"
primary = "#5bc0ff"
border = "#505050"
danger = "#ff4d4f"
success = "#4caf50"

[radius]
small = 3
medium = 6
large = 12

[text]
size_small = 11
size_normal = 13
size_large = 16
```

* Theme is injected at the root and passed down via a `ThemeRef`.
* Widgets query theme for styles instead of hardcoding.

For trading UI, you will need:

* Color semantics:

    * up / down / neutral
    * bid / ask
    * PnL positive/negative
* Emphasis for alerts, errors, etc.

These are just extra entries in `Theme`.

---

## 14. Essential Widgets (Baseline Set)

Phase 1 goal: Minimal set that already allows building usable trading tools.

**Tier 1 (Foundation):**

1. `Container` (generic wrapper).
2. `Row`, `Column` (flex layout).
3. `Label` / `Text`.
4. `Button`.
5. `Panel` (rect background + border + padding).

**Tier 2 (Interaction/Core):**

6. `TextField` (with cursor, selection, IME).
7. `Checkbox` / `Toggle`.
8. `Slider`.
9. `ScrollArea`.
10. `SplitView` (resizable splitter for panels).

**Tier 3 (Data Views):**

11. `ListView` (virtualizable).
12. `TreeView`.
13. `Dropdown` / `ComboBox`.
14. `TabView`.

Trading-specific components (later RFCs):

* `OrderGrid` (open orders table).
* `PositionGrid`.
* `LadderView` / `DOM` (price ladder).
* `SymbolSearch` with autocomplete.
* Chart widgets (your candle renderer becomes just another Halcyon widget).

---

## 15. Rendering Primitives (Required)

To support all above widgets plus trading UIs:

* Filled rects (with rounded corners).
* Borders (stroke width, color, corner radius).
* Text runs (with font family, size, weight).
* Clip rects for scroll and nested containers.
* Layers (offscreen buffers) for:

    * drop shadows
    * overlays
    * modal dimming

These primitives are enough to build windows, panels, forms, and dense grids.

---

## 16. Implementation Phases

### Phase 1 — Core Engine

* Widget trait + widget tree storage.
* Flexbox layout engine.
* Scene graph structures + `SceneBuilder`.
* Basic wgpu renderer with:

    * Rect / RoundedRect / Border
    * Text (glyphon or equivalent)
* Event routing + hit-testing.

### Phase 2 — Basic Widgets

* `Row`, `Column`, `Container`, `Panel`.
* `Label`, `Button`.
* Static layout demos.
* Theme struct + basic theme.

### Phase 3 — Input Widgets

* `TextField` with:

    * cursor movement
    * selection
    * IME input
    * horizontal scrolling
* `Checkbox`, `Toggle`, `Slider`.
* Focus management and tab navigation.

### Phase 4 — Scrolling & Lists

* `ScrollArea`.
* `ListView` with virtualization.
* `TreeView` (lazy).

### Phase 5 — Layout & Split Views

* `SplitView` (horizontal & vertical splitters).
* Persistent panel sizes.
* Dock-like layout if desired.

### Phase 6 — Advanced Theming

* Full theme dictionary.
* Theme switching at runtime.
* High-contrast mode (for long trading sessions).

### Phase 7 — Trading Components (Separate RFC)

* Charts (your candle renderer embedded as widget).
* LadderView / DOM.
* Order / Position grids.
* Alert panels.

---

## 17. Performance & Trading Requirements

Halcyon must be able to:

* Run **120 FPS** on a modern GPU with:

    * multiple charts
    * multiple grids
    * continuous updates of quotes and orders.
* Handle **thousands of visible cells** (grids) and primitives.
* Avoid allocations in steady-state (after initial layout).
* Ensure:

    * Layout pass for ~2000 widgets < 1 ms.
    * Scene graph build < 1–2 ms.
    * GPU render bound, not CPU bound.

For trading, we assume:

* Engine sends snapshots at some rate (e.g. 10–60 Hz).
* Halcyon applies those snapshots between frames without locking.
* UI never blocks on network / engine.

---

## 18. Safety & Licensing

* Design is based on **generic UI concepts**:

    * retained widget tree
    * scene graph
    * flexbox
    * themed widgets
* No copying from proprietary code.
* API shapes and type names are original (Halcyon).
* Flexbox is standardized, open.
* Scene graphs are a generic pattern.

There is no realistic IP risk implementing this as your own codebase.
