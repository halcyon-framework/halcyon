# SPEC-HAL-284: **Infinite Canvas — Pannable Zoomable Coordinate Space**

### *Foundation Primitive for Node Editors, Whiteboards, Diagram Tools, and Map-Style UIs*

**Author:** JC
**Status:** Draft (Binding upon adoption)
**Depends on:**

* SPEC-HAL-002 (Constitution & Architectural Invariants)
* SPEC-HAL-176 (Focus & Capture Protocol)
* SPEC-PM-006 (Rendering Pre-Flight Checklist)

---

# 1. Purpose

Define a pannable, zoomable, infinite 2D coordinate space widget. This is the base primitive that node graph editors, whiteboards, diagram tools, mind maps, circuit designers, and map-style UIs all sit on top of.

The canvas is NOT a node editor. It is a generic coordinate space that child items paint into. The node editor (SPEC-294) is one consumer.

---

# 2. Coordinate Model

```rust
/// World-space point (infinite canvas coordinates).
#[derive(Debug, Clone, Copy)]
pub struct WorldPoint {
    pub x: f64,
    pub y: f64,
}

/// View transform: maps world space → screen space.
#[derive(Debug, Clone, Copy)]
pub struct CanvasTransform {
    /// Pan offset (world-space origin in screen pixels).
    pub offset_x: f64,
    pub offset_y: f64,
    /// Zoom factor (1.0 = 100%, 2.0 = 200%, 0.5 = 50%).
    pub zoom: f64,
}
```

### Invariants

**INV-284-C1: World → Screen**
```
screen_x = (world_x - offset_x) * zoom
screen_y = (world_y - offset_y) * zoom
```

**INV-284-C2: Screen → World**
```
world_x = screen_x / zoom + offset_x
world_y = screen_y / zoom + offset_y
```

**INV-284-C3: f64 Precision**
World coordinates use `f64` for precision at extreme zoom levels. Screen coordinates are `f32` (passed to the renderer as logical coordinates).

**INV-284-C4: Zoom Range**
Zoom is clamped to `[min_zoom, max_zoom]`. Default: `[0.1, 10.0]` (10% to 1000%). Configurable via builder.

**INV-284-C5: Zoom Center**
Zoom always centers on the cursor position (or viewport center for keyboard zoom). The world point under the cursor stays fixed.

---

# 3. Widget Architecture

```rust
pub struct InfiniteCanvas {
    id: WidgetInternalId,
    transform: CanvasTransform,
    /// Zoom limits.
    min_zoom: f64,
    max_zoom: f64,
    /// Grid configuration.
    grid: CanvasGrid,
    /// Background style.
    background: CanvasBackground,
    /// Interaction state.
    panning: bool,
    pan_anchor: Option<(f64, f64)>,  // screen coords at drag start
    focused: bool,
    in_capture: bool,
    /// Viewport rect (screen space, set by layout).
    viewport: RectF,
    /// Items on the canvas (opaque — managed by consumers via CanvasItemList).
    items: CanvasItemList,
    /// Callbacks.
    on_viewport_change: Option<Box<dyn FnMut(&CanvasTransform)>>,
    on_empty_click: Option<Box<dyn FnMut(WorldPoint)>>,
    on_empty_right_click: Option<Box<dyn FnMut(WorldPoint)>>,
}
```

### Grid

```rust
#[derive(Debug, Clone)]
pub struct CanvasGrid {
    pub enabled: bool,
    pub base_spacing: f64,       // world-space grid spacing at zoom=1.0
    pub subdivisions: u32,       // minor grid lines per major line (default 5)
    pub snap_enabled: bool,      // items snap to grid when moved
    pub color_major: Color,
    pub color_minor: Color,
}
```

**INV-284-G1: Adaptive Grid**
Grid spacing adapts to zoom level. At high zoom, fine grid is visible. At low zoom, only major grid lines show. The grid never becomes too dense or too sparse.

**INV-284-G2: Grid Is Cosmetic**
Grid lines are rendered but NOT part of the scene graph. They are painted directly in the canvas's `paint()` pass at the lowest z-order.

### Background

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasBackground {
    Solid,        // flat color from theme
    Dots,         // dot pattern at grid intersections
    Lines,        // grid lines
    CrossDots,    // dots with crosshair at grid intersections
}
```

---

# 4. Interaction

### Pan

**INV-284-P1: Middle-Click Pan**
Middle mouse button drag pans the canvas. `PointerDown(Middle)` → set `panning = true`, record anchor → `PointerMove` → update `offset` by delta → `PointerUp(Middle)` → end pan.

**INV-284-P2: Space+Drag Pan**
Space key held + left-click drag pans. Same mechanics as middle-click.

**INV-284-P3: Two-Finger Pan (Future)**
Touch: two-finger drag pans. Deferred to touch SPEC.

### Zoom

**INV-284-Z1: Ctrl+Scroll Zoom**
`Ctrl + ScrollWheel` zooms in/out centered on cursor. Zoom factor changes multiplicatively (e.g., ×1.1 per scroll tick).

**INV-284-Z2: Pinch Zoom (Future)**
Touch: pinch gesture zooms. Deferred to touch SPEC.

**INV-284-Z3: Keyboard Zoom**
`+` / `=` zooms in, `-` zooms out (centered on viewport center). `0` or `Home` resets to zoom=1.0 and offset=(0,0).

**INV-284-Z4: Zoom-to-Fit**
`F` key or API call `zoom_to_fit()`: calculates bounding box of all items, sets zoom and offset to fit them in the viewport with padding.

**INV-284-Z5: Smooth Zoom Animation**
Zoom changes animate with a short ease-out (50-100ms). Not instant jump.

### Selection Rectangle

**INV-284-S1: Rubber Band**
Left-click drag on empty canvas space draws a selection rectangle. On release, all items intersecting the rectangle are selected. The canvas reports the selection rectangle in world coordinates; the consumer (node editor) decides what "selected" means.

### Pointer Passthrough

**INV-284-PT1: Item Hit Testing**
Pointer events are transformed to world coordinates and dispatched to items (see SPEC-285). If no item is hit, the canvas handles the event (pan, selection rectangle, right-click).

---

# 5. Minimap

**INV-284-MM1: Optional Minimap**
A small inset rectangle (configurable corner, default bottom-right) showing the full world extent with a highlighted viewport indicator.

**INV-284-MM2: Minimap Interaction**
Click/drag on the minimap repositions the viewport.

**INV-284-MM3: Minimap Rendering**
The minimap renders simplified item representations (filled rectangles, no text). It does NOT re-render the full scene.

---

# 6. Rendering

**INV-284-R1: Transform Integration**
The canvas modifies the `view_proj` matrix (or applies a pre-transform) to convert world-space coordinates to screen-space before passing to the existing render pipeline. All existing paint primitives (`push_rect`, `push_text_with_backgrounds`, path pipeline) work in world-space coordinates once the transform is applied.

**INV-284-R2: Viewport Culling**
Only items whose world-space bounds intersect the visible viewport are painted. Items fully outside the viewport are skipped entirely. This is critical for performance with thousands of items.

**INV-284-R3: Level-of-Detail**
At low zoom levels (zoomed out far), items below a screen-space size threshold render as simplified representations (colored rectangles, no text). This prevents rendering thousands of unreadable text labels.

**INV-284-R4: Pipeline Safety**
The canvas background and grid use `push_rect` only. Items paint using whatever primitives they need within their own paint methods. Per SPEC-PM-006.

---

# 7. API

### Builders

```rust
InfiniteCanvas::new()
    .with_grid(CanvasGrid { enabled: true, base_spacing: 20.0, .. })
    .with_background(CanvasBackground::Dots)
    .with_zoom_range(0.1, 10.0)
    .on_viewport_change(|transform| { ... })
    .on_empty_click(|world_pos| { ... })
    .on_empty_right_click(|world_pos| { ... })
```

### Programmatic Control

```rust
canvas.pan_to(WorldPoint::new(100.0, 200.0));
canvas.zoom_to(2.0);  // 200%
canvas.zoom_to_fit();
canvas.reset_view();   // zoom=1.0, offset=(0,0)
canvas.world_to_screen(world_point) -> (f32, f32);
canvas.screen_to_world(screen_x, screen_y) -> WorldPoint;
```

---

# 8. Acceptance Criteria

- Middle-click drag pans the canvas smoothly
- Ctrl+Scroll zooms centered on cursor
- Zoom stays within configured range
- Grid adapts to zoom level (fine at high zoom, coarse at low zoom)
- `zoom_to_fit()` frames all items in the viewport
- Rubber band selection works on empty space
- Pointer events pass through to items in world coordinates
- Viewport culling: items outside viewport are not painted
- Minimap shows viewport position (optional)
- Smooth zoom animation (not instant jump)

---

# 9. Non-Goals

- 3D perspective (this is 2D only)
- Rotation (pan + zoom only, no canvas rotation)
- Tile-based rendering (future optimization for very large canvases)
- Multi-canvas synchronization (application concern)
- Touch gestures (deferred to touch SPEC)
