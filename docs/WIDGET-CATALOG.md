# Halcyon — Architecture Overview

**What it is:** GPU-first, retained-mode UI framework in Rust.
General-purpose professional desktop UI. Not a trading app —
a framework for building professional software.

**Renderer:** wgpu. Cross-platform (macOS, Linux, Windows).
**Text:** HarfBuzz shaping, native font backends, glyph atlas,
pixel-stable metrics.
**Layout:** Flexbox-like constraint system with density modes.

---

## 1. The Frame Loop

Every frame executes six phases in strict order. No phase may
mutate data owned by another phase (SPEC-HAL-002 §5).

```
Phase 1: OS Event Intake        — Raw pointer/keyboard events captured
Phase 2: Deferred Mutations     — Navigation, tree edits, state changes applied
Phase 3: Rebuild                — Widgets rebuilt from AppState + props
Phase 4: Layout                 — Sizes, positions, constraints computed
Phase 5: Scene Build            — Draw commands, text runs, shapes emitted
Phase 6: GPU Render             — Scene graph consumed by renderer
```

**Rules:**
- No mutation during layout or paint
- No mutation during event routing
- All mutations go through the deferred mutation queue
- AppState mutated only via `cx.update(|state| { ... })`

---

## 2. Widget Tree

Halcyon maintains a persistent widget tree owned by a single
root. All relationships use integer IDs, never references.

```rust
// Widgets identified by WidgetId (integer)
// No parent pointers, no sibling pointers
// No persistent &mut or & references across frames
// WidgetTree is the sole owner of all widget instances
```

**Widget trait** — every UI element implements:

```rust
pub trait Widget {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult;
    fn paint(&self, cx: &mut PaintContext, rect: RectF, children: &[NodeId]);
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool;
    fn id(&self) -> WidgetInternalId;
    fn focusable(&self) -> bool;
    fn hit_testable(&self) -> bool;
    fn debug_type_name(&self) -> &'static str;
    // ... optional: update(), on_focus(), on_blur(), wants_scroll(), etc.
}
```

**External implementation:** The Widget trait is public. You
can implement widgets outside of Halcyon. All context types
(PaintContext, LayoutContext, EventContext) are public.

---

## 3. App + Screen Pattern

```rust
// App is the root — owns global state, navigation, frame loop
let app = App::new(AppConfig::new("My App").with_size(800.0, 600.0));
app.run(MyScreen::new());

// Screen is a top-level view
impl Screen for MyScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        // Build widget tree here
        let root = cx.mount_child(Box::new(Flex::column()));
        cx.tree.add_child(root, Box::new(Label::new("Hello")), None, 0);
        cx.tree.add_child(root, Box::new(Button::new("Click")), None, 1);
        &mut self.placeholder
    }

    fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        false // Framework owns Escape for capture release
    }
}
```

Navigation is stack-based: `Push(Screen)`, `Pop`, `Replace`.
Screens are rebuilt fresh from state when navigated to.

---

## 4. Layout System

Flexbox-like model. Two primary containers:

```rust
Flex::column()              // Vertical stack
Flex::row()                 // Horizontal stack
    .with_spacing(8.0)      // Gap between children
    .with_alignment(Align::Center)
```

**Constraints** flow top-down (parent tells child min/max size).
**LayoutResult** flows bottom-up (child reports its size).

**Density modes:** Compact (dense data views), Regular
(standard), Comfortable (touch-friendly). Affects all geometry
tokens (row height, padding, control size).

**Key layout widgets:**
- `Flex` — row/column with spacing, alignment, flex weights
- `SplitPane` — two-panel resizable (horizontal or vertical)
- `ScrollArea` — scrollable container (vertical/horizontal)
- `FixedSpacer` / `FlexSpacer` — whitespace management
- `Container` — box with optional background/border
- `Panel` — elevated surface with chrome

---

## 5. Rendering Pipeline

```
Widget.paint()
    ↓
PaintSink (trait) → SceneBuilder (impl)
    ↓
SceneNode tree (immutable per frame)
    ↓
Batcher (flattens scene → draw batches)
    ↓
GPU render passes (wgpu)
```

**PaintSink primitives** — what widgets can draw:

```rust
cx.scene.push_rect(rect, color, z_index, key);
cx.scene.push_rounded_rect(rect, color, corners, z_index, key);
cx.scene.push_border_rect(rect, color, border_width, z_index, key);
cx.scene.push_gradient_rect(rect, radius, &gradient, z_index, key);
cx.scene.push_shadow(shape_rect, radius, mode, offset, spread, blur, color, z_index, key);
cx.scene.push_path(path, color, z_index, key);       // Filled vector path
cx.scene.push_radial_gauge(rect, fill, thickness, track, fill_color, z_index, key);
cx.scene.push_icon(definition, x, y, size, color, z_index);
```

**Text rendering:**

```rust
let run = cx.text_engine.shape("Hello", font_size);
cx.text_engine.draw(&run, x, y, color, z_index, cx.scene);
let (width, height) = cx.text_engine.measure("Hello", font_size);
let metrics = cx.text_engine.font_metrics(font_size);
```

**Path (vector graphics):**

```rust
let mut path = Path::new();
path.move_to(0.0, 0.0);
path.line_to(100.0, 50.0);
path.cubic_to(cx1, cy1, cx2, cy2, x, y);
path.close();
cx.scene.push_path(path, color, z_index, None);
```

---

## 6. Theme System

Hierarchical semantic color tokens (SPEC-HAL-096):

```rust
cx.theme.colors.surfaces.base0      // Main background
cx.theme.colors.surfaces.content    // Text fields, lists
cx.theme.colors.surfaces.level1     // Sidebars, panels
cx.theme.colors.surfaces.level2     // Hover, selected rows
cx.theme.colors.surfaces.level3     // Dropdowns, tooltips

cx.theme.colors.typography.primary  // Body text
cx.theme.colors.typography.secondary // Hints, metadata
cx.theme.colors.typography.muted    // Disabled text

cx.theme.colors.accents.primary     // Interactive highlight
cx.theme.colors.semantic.success    // Green
cx.theme.colors.semantic.error      // Red

cx.theme.colors.list.row_hover      // List hover background
cx.theme.colors.list.row_selected   // List selection background
cx.theme.colors.list.row_background_alt // Zebra stripe

cx.theme.typography.font_size       // 13.0 (Compact default)
cx.theme.typography.line_height     // 20.0

cx.theme.geometry.button.height     // Button height for current density
cx.theme.list_geom.row_height      // List row height
cx.theme.list_geom.padding_x       // List horizontal padding
```

Dark theme is default. Color values are sRGB. Use
`Color::from_hex(0xRRGGBB)` or `Color::from_srgb(r, g, b, a)`.

---

## 7. Event System

Events flow: OS → InputFusion → EventRouter → Widgets.

```rust
fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
    match event {
        Event::Pointer(pe) => match pe.kind {
            PointerEventKind::Down { button } => { /* ... */ true }
            PointerEventKind::Move => { /* ... */ false }
            PointerEventKind::Up { button } => { /* ... */ true }
            _ => false,
        },
        Event::Key(ke) if ke.is_down => match ke.key_code {
            KeyCode::Enter => { /* activate */ true }
            KeyCode::Space => { /* action */ true }
            _ => false,
        },
        _ => false,
    }
}
```

**Return `true`** = event consumed (stops propagation).
**Return `false`** = event continues to next handler.

**Focus:** `focusable() -> true` to receive keyboard events.
**Capture:** `capture_eligible() -> true` for pointer capture
(drag operations).

---

## 8. Cross-Thread Data (Channels)

The pattern for live data from background threads:

```rust
// Widget side:
let (widget, tx) = MyWidget::new().with_update_channel();
// Returns (widget, crossbeam_channel::Sender<Update>)

// Background thread:
std::thread::spawn(move || {
    loop {
        tx.send(Update::NewData(data)).ok();
        std::thread::sleep(Duration::from_millis(100));
    }
});

// Widget drains channel in update():
fn update(&mut self, cx: &mut UpdateContext) {
    while let Ok(msg) = self.rx.try_recv() {
        match msg {
            Update::NewData(data) => self.apply(data),
        }
    }
}
```

Plot, OrderBook, and other live widgets use this pattern.

---

## 9. Plot Subsystem

The Plot widget renders into its own offscreen texture with its
own GPU pipeline. It is visually isolated from the widget tree.

```rust
let plot = Plot::new()
    .with_gpu_resources(gpu.clone())
    .with_render_pool(pool.clone())
    .with_candles(candles)
    .with_label_config(LabelConfig::default())
    .with_chart_info(vec!["BTCUSDT · M1".into()])
    .with_color_scheme(PlotColorScheme::dark())
    .auto_scale_y();
```

**Series types:** CandleSeries, LineSeries, AreaSeries,
BarSeries, HistogramSeries, DepthBarSeries.

**Overlays:** PriceLevel (draggable lines), PlotTag (positioned
labels), PlotRegion (world-coordinate rectangles).

**Live data:** `plot.with_data_channel()` returns a Sender for
DataUpdate messages (AppendCandle, UpdateLastCandle,
ReplaceLinePoints, etc.).

**Multi-panel:** `AxisAuthority` + `with_shared_x()` syncs
multiple Plots on the same time axis. `Probe` shares crosshair
position across plots.

Plot owns its own color scheme (`PlotColorScheme`) independent
of the widget theme. Default is dark.

---

## 10. File Structure

```
src/
├── core/           # Framework internals
│   ├── app.rs      # App, Screen, AppConfig
│   ├── widget/     # Widget trait, contexts
│   ├── layout/     # Constraints, LayoutResult
│   ├── paint.rs    # PaintSink trait, Color, primitives
│   ├── scene/      # SceneNode, SceneBuilder
│   ├── event/      # Event types, routing
│   ├── theme.rs    # ColorSpec, TypographySpec, GeometrySpec
│   ├── math.rs     # RectF, Point, Size
│   └── ...
├── widgets/        # All public widgets (75+ modules)
│   ├── mod.rs      # Widget inventory (authoritative)
│   ├── button.rs
│   ├── label.rs
│   ├── flex.rs
│   ├── list_view/  # ListView (columnar, virtualized)
│   ├── combo_box/  # ComboBox (resolver-driven)
│   ├── scroll_area.rs
│   ├── split_pane.rs
│   ├── sparkline.rs
│   ├── order_book.rs
│   └── ...
├── plot/           # Chart subsystem
│   ├── mod.rs      # Plot widget
│   ├── renderer.rs # PlotRenderer (GPU)
│   ├── color_scheme.rs
│   ├── series/     # CandleSeries, LineSeries, etc.
│   ├── grid.rs     # Tick calculation, grid lines
│   └── ...
├── renderer/       # GPU rendering engine
│   ├── wgpu_renderer.rs
│   ├── batcher.rs  # Scene → draw batches
│   ├── path.rs     # Vector path tessellation
│   └── ...
├── platform/       # OS integration (macOS, etc.)
├── model/          # Shared data types (order_book, etc.)
└── utils/          # ID generation, helpers
```

`src/widgets/mod.rs` is the authoritative widget inventory.
Read it to know what exists. Never guess.

---

## 11. Key Types Quick Reference

```
Color               — RGBA color. from_hex(0xRRGGBB), from_srgb(r,g,b,a)
RectF               — Rectangle (x, y, width, height)
Size                — (width, height)
Point               — (x, y)
WidgetInternalId    — Widget identity (integer)
NodeId              — Widget tree node identity
Constraints         — Layout constraints (min/max width/height)
LayoutResult        — Widget's computed size
SceneNodeKey        — Optional identity for scene diff
ZIndex              — u32 draw order
Path                — Vector path (move_to, line_to, cubic_to, close)
GlyphRun            — Shaped text ready to draw
DensityMode         — Compact | Regular | Comfortable
```

---

## 12. Constitutional Rules (SPEC-HAL-002)

These are non-negotiable. Violating any of them is a bug.

1. **No cross-widget references.** IDs only, never &T or &mut T.
2. **No mutation during layout or paint.** Pure functions.
3. **Deferred mutation only.** All state changes queued.
4. **Navigation via events.** NavEvent::Push/Pop/Replace.
5. **Ephemeral layout products.** Text runs, geometry — rebuilt each frame.
6. **Snapshot-based rendering.** Scene graph immutable once built.
7. **WidgetTree is sole owner.** No external widget storage.
8. **No async UI mutation.** Cross-thread via channel + drain in update().

---

## 13. Tabular Subsystem

`ListView`, `TreeView`, and any future column-oriented consumer
(Grid, PropertyEditor) are projections over a single shared
foundation: `TabularSubstrate`. The substrate owns geometry,
selection, focus, navigation, and sort affordances. Consumers
add their own rendering and consumer-specific lifecycle.

### Authority map

```
DataSource (consumer impl, FROZEN trait)
  owns row identity, cell values, invalidation events
        │
        ▼
DataAdapter<S>  (SPEC-HAL-188)
  integration seam, drains invalidations, manages epochs
        │
        ▼
TabularSubstrate  (SPEC-HAL-164–178, SEALED)
  column model, geometry, row projection, selection,
  focus, navigation, sort, intent policy
        │
        ▼
ListView / TreeView / ...  (composite widgets)
  wires substrate to header / body / footer / scroll;
  installs CellPainter, optional row widget factory
```

**INV-164-2:** Header, Body, and Footer MUST NOT compute
column widths independently. All three consume one resolved
geometry from the substrate. Violations produce "header
doesn't line up with rows" — a structural failure, not a
styling one.

### Data contract

```rust
pub trait DataSource {
    fn row_ids(&self) -> &[RowId];
    fn extent(&self) -> Extent;     // Exact(n), Streaming, Unknown, ...
    fn mode(&self) -> UniverseMode; // Snapshot | Live
    fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue>;
    fn capabilities(&self, row: RowId, column: ColumnId) -> CellCapabilities;
    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent>;
}
```

`CellValue` is a frozen sum type:
`Null | Bool(bool) | Int(i64) | Float(f64) | String(String)`.
Variants may be added; existing variants are stable.

Row identity is owned by the data source. Consumers MUST NOT
synthesize indices, cache visible-row lists across frames, or
expose index-based access (SPEC-HAL-187 INV-ROW-INDEX-EPHEMERAL).

### Column model

```rust
let col = Column::new(preferred_width)
    .with_min_width(60.0)
    .with_max_width(400.0)
    .with_flex(1.0)
    .with_scroll_domain(ColumnScrollDomain::PinnedLeft) // or Scrollable (default)
    .with_resizable(false)   // default true
    .with_reorderable(false); // default true

let column_id = list_view.add_column_raw("Title", col);
// short form (defaults for everything else):
let column_id = list_view.add_column("Title", 120.0);
```

### Rendering paths (two, gated by `ExpansionPolicy`)

**1. Collapsed cells → `CellPainter` (paint-time delegate).**
For each realized row, the body iterates substrate column slots
and calls `cell_painter.paint_cell(cx, rect, row_id, column_id,
value, ...)` per cell. `DefaultCellPainter` renders text from
`CellValue`. A custom painter dispatches on `ColumnId` and may
paint anything via primitive scene calls (`push_rect`,
`push_rounded_rect`, `push_text_with_backgrounds`, etc.).
SPEC-HAL-310.

**2. Expanded rows → widget subtree.** Set via
`set_row_widget_factory(Fn(RowId) -> Box<dyn Widget>)`. The
factory is invoked once per row when the row expands
(SPEC-HAL-313 §3.5); the produced widget lives until the row
collapses. `ExpandableRowHost` manages the subtree.

**Foot-gun.** `RowHost` (SPEC-HAL-189) and `CellHost`
(SPEC-HAL-189) exist but are **lifecycle-tracking placeholders,
not widget storage**. Comments in
`src/widgets/list_view/row_host.rs:44-47` and
`src/widgets/tabular_view/cell_lifecycle.rs:41-44` state:
*"placeholder for actual widget reference. In a full
implementation, this would hold actual child widget references.
For the current implementation, we track existence and dirty
state only."* They track identity by `RowId` / `(RowId,
ColumnId)` and dirty flags across scroll, reorder, and value
updates — they do not store widget instances. The "Cell widget
hosting" claim in `src/widgets/list_view/mod.rs` describes
design intent; the implementation is paint-only via
`CellPainter`.

Consequence: a collapsed cell cannot host an arbitrary widget
like `LinearGauge`. To draw a bar gauge in a collapsed cell,
paint it from a custom `CellPainter` using scene primitives. To
host a full widget per row, expand the row and use the row
widget factory.

### Custom CellPainter pattern (production reference: `src/widgets/event_log/severity_painter.rs`)

```rust
pub struct MyCellPainter {
    important_column: ColumnId,
    text_column_a: ColumnId,
    text_column_b: ColumnId,
    source: Rc<RefCell<MyDataSource>>, // optional, for aux reads
    default: DefaultCellPainter,        // fallback for un-customized columns
}

impl CellPainter for MyCellPainter {
    fn paint_cell(&self, cx: &mut PaintContext, rect: RectF,
                  row_id: RowId, column_id: ColumnId,
                  value: ValueState<CellValue>, selected: bool,
                  font_size: f32, text_padding: f32) {
        if column_id == self.important_column {
            // custom paint: scene primitives. Read aux data from
            // self.source.borrow() if needed.
        } else {
            self.default.paint_cell(cx, rect, row_id, column_id,
                                    value, selected, font_size, text_padding);
        }
    }
}

list_view.set_cell_painter(Box::new(MyCellPainter::new(...)));
```

The existing codebase does not extract "indicator widget"
abstractions — painters call scene primitives directly. If two
painters need to share visuals, extract a free function taking
`(cx, rect, params)` and call it from both painters and any
matching widget's `paint` method.

### Virtualization

`substrate.body().realized_rows()` returns the rows that need
painting this frame. The substrate decides which based on
viewport. The 10,000-row demo at `examples/listview.rs`
realizes ~34 rows.

Identity survives scroll, reorder, value and policy
invalidation. Hosts clear only on `BaseOrderReplaced`
(SPEC-HAL-189 INV-189-RECREATION). Scroll-based eviction,
visibility-based eviction, and index-keyed pooling are
forbidden.

### Intent policy and focused-row observation

ListView exposes its existing `TabularIntentPolicy` as the
consumer configuration surface. The single-selection preset
selects and focuses on primary click and uses click activation.
The public surface is:

```rust
pub fn set_intent_policy(&mut self, policy: TabularIntentPolicy) -> bool
pub fn intent_policy(&self) -> TabularIntentPolicy
pub fn focused_row(&self) -> Option<RowId>
pub fn set_focused_row_callback<F: Fn(Option<RowId>) + 'static>(&mut self, callback: F)
```

Intent policy configuration is accepted before the first routed row
interaction and returns `false` for a different policy after the
ordered-selection interaction-model lock is active.

The focused-row callback receives identity-authoritative
`Option<RowId>` after ListView commits a pointer or keyboard
focus change and releases its internal borrows. It is distinct
from `set_activation_callback`: focus follows row navigation;
activation remains an explicit open/run/invoke semantic.
Consumers use the callback to enqueue a pending application action
or event. Direct mutation of WidgetTree, other widgets, layout,
navigation, or Halcyon `AppState` from the callback is forbidden.

### Canonical wiring (order-sensitive)

Body and footer widgets share `Rc` state with `ListView` and
must be created from it BEFORE `ListView` is moved into the
tree.

```rust
let source = MyDataSource::new();
let mut list_view = ListView::new(source);

let col_a = list_view.add_column("A", 100.0);
let col_b = list_view.add_column("B", 200.0);
list_view.adapter_mut().source_mut().set_columns(col_a, col_b);

list_view.set_cell_painter(Box::new(MyCellPainter::new(col_a, col_b)));
list_view.set_footer_height(24.0);

// Horizontal-scroll link binds header/footer to body scroll.
let hscroll_link = HorizontalScrollLink::new();
let hscroll_freeze = Rc::new(Cell::new(false));
list_view.set_horizontal_scroll_link(hscroll_link.clone(), hscroll_freeze.clone());

// Create body and footer BEFORE moving list_view.
let body_widget = list_view.create_body_widget();
let footer_widget = list_view.create_footer_widget();

// Tree:
//   root (Flex column)
//     └─ ListView (flexible 1.0)
//          ├─ ScrollArea (unwired, h-scrollbar on, link wired)
//          │     └─ ListViewBody  ← scroll_area.wire_content(body_id)
//          └─ ListViewFooter
let lv_id = cx.tree.add_child(root, Box::new(list_view), None, 0);
cx.tree.set_flex(lv_id, FlexParams::flexible(1.0));

let scroll_area = ScrollArea::new_unwired()
    .enable_horizontal_scrollbar(true)
    .with_horizontal_scroll_link(hscroll_link)
    .with_horizontal_freeze(hscroll_freeze);
let sa_id = cx.tree.add_child(lv_id, Box::new(scroll_area), None, 0);
let body_id = cx.tree.add_child(sa_id, Box::new(body_widget), None, 0);
if let Some(node) = cx.tree.node_mut(sa_id) {
    if let Some(sa) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
        sa.wire_content(body_id);
    }
}
cx.tree.add_child(lv_id, Box::new(footer_widget), None, 0);
```

### TreeView

`TreeView` (SPEC-HAL-259) uses `HierarchicalTabularSubstrate` —
a hierarchical projection over the same column primitives that
adds disclosure toggles and parent/child topology. Same
authority model, same `DataSource` contract, same column
geometry sharing. Available for direct use;
`examples/treeview.rs` is the reference demo.

### Reference reading

- `examples/listview.rs` — canonical 5-column, 10,000-row demo. Horizontal scroll, pinned column, column resize.
- `examples/treeview.rs` — TreeView demo.
- `src/widgets/event_log/severity_painter.rs` — production custom `CellPainter` (text columns + colored indicator column).
- `src/widgets/list_view/list_view.rs` — public API surface.
- `src/widgets/list_view/cell_painter.rs` — `CellPainter` trait, `DefaultCellPainter`.
- `src/widgets/tabular_view/mod.rs` — substrate root, SPEC index 164–178.
- `src/widgets/tabular_view/data_adapter.rs` — `DataSource`, `CellValue`, `ValueState`, invalidation events.

### SPEC index

- SPEC-HAL-164 — Root abstraction and invariants
- SPEC-HAL-165 — Column model and geometry resolution
- SPEC-HAL-166 — Header domain
- SPEC-HAL-167 — Body domain and row projection
- SPEC-HAL-168 — Horizontal geometry resolution
- SPEC-HAL-169 — Column resize interaction contract
- SPEC-HAL-170 — Column separators and visual guides
- SPEC-HAL-171 — Sort and header affordances
- SPEC-HAL-172 — Tree projection
- SPEC-HAL-173 — Cell content projection contract
- SPEC-HAL-174 / 174A — Inline editing lifecycle
- SPEC-HAL-175 — Cell focus and navigation semantics
- SPEC-HAL-177 — Deferred intent queue semantics
- SPEC-HAL-178 — Row selection semantics
- SPEC-HAL-187 / 188 / 189 — ListView data, host, lifecycle contracts
- SPEC-HAL-179 / 179A — ListView authoritative demo
- SPEC-HAL-259 — Hierarchical substrate / TreeView
- SPEC-HAL-310 — CellPainter delegate
- SPEC-HAL-312 / 312A — EventLog (custom painter consumer)
- SPEC-HAL-313 — Expandable rows / widget factory
- SPEC-HAL-347 — ListView focused-row observation / intent-policy consumer API
