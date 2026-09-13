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
