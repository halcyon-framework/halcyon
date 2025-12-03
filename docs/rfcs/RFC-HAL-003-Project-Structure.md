**RFC-HAL-003: Halcyon — Module & File Layout + Core Skeleton**

**Author:** Daedalus
**Date:** 2025-11-16
**Status:** Draft
**Scope:** Repo layout, core modules, and minimal in-crate skeleton for Halcyon.
**Primary Use-Case:** Basis for a trading-grade UI stack (later: charts, ladders, blotters, etc.).

---

## 1. Repository Layout

Single crate for now, clean and simple:

```text
halcyon/
  Cargo.toml
  rust-toolchain.toml        (optional, but recommended)
  .rustfmt.toml

  src/
    lib.rs

    app.rs                   // App trait & runner glue
    widget.rs                // Widget trait + widget IDs
    layout.rs                // Constraints, Size, layout context
    scene.rs                 // Scene graph primitives + SceneBuilder
    event.rs                 // Events, input routing, widget IDs
    theme.rs                 // Theme structs, colors, typography
    renderer_wgpu.rs         // WGPU renderer (wgpu-facing)
    platform_winit.rs        // Winit integration, event loop

    // later:
    // widgets/
    //   mod.rs
    //   button.rs
    //   label.rs
    //   container.rs
    //   row.rs
    //   column.rs

  examples/
    minimal.rs               // Minimal “Hello, Halcyon” app
```

Later, if you want multiple crates, this becomes a workspace. For now: one crate = less friction.

---

## 2. Cargo.toml (Baseline)

Minimal, no lies, no unused fluff. Rendering and platform glue will be added when you’re actually wiring them.

```toml
[package]
name = "halcyon"
version = "0.1.0"
edition = "2024"
license = "MIT"
authors = ["JC <you@example.com>"]

[lib]
name = "halcyon"
path = "src/lib.rs"

[dependencies]
# Core types only for now – no wgpu/winit yet in the RFC skeleton.
# You'll add wgpu + winit when you wire renderer_wgpu.rs + platform_winit.rs.
```

If you want to lock toolchain:

```toml
# rust-toolchain.toml
[toolchain]
channel = "nightly"
components = ["rustfmt", "clippy"]
```

`.rustfmt.toml` (same idea you used for chart project):

```toml
max_width = 120
struct_field_align_threshold = 200
fn_call_width = 200
match_arm_blocks = false
edition = "2024"
```

---

## 3. `src/lib.rs`

Single re-export point. No logic, just wiring:

```rust
pub mod app;
pub mod event;
pub mod layout;
pub mod scene;
pub mod theme;
pub mod widget;

// Renderer + platform glue – implemented later
pub mod renderer_wgpu;
pub mod platform_winit;

pub use app::{App, AppRunner};
pub use event::{Event, PointerEvent, KeyEvent, WidgetId};
pub use layout::{Constraints, LayoutContext, Size};
pub use scene::{Scene, SceneBuilder};
pub use theme::Theme;
pub use widget::Widget;
```

---

## 4. Core Types — `widget.rs`

Widget trait + IDs. This is the backbone; everything else builds on this.

```rust
// src/widget.rs

use crate::{event::Event, layout::{Constraints, LayoutContext, Size}, scene::SceneBuilder};

/// Stable identity for widgets within a single UI tree.
///
/// For now it's just a usize. Later you can switch to a more sophisticated ID
/// (e.g. index + generation) without changing the trait surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WidgetId(pub usize);

/// Base trait for all widgets in Halcyon.
///
/// Widgets are retained objects: they own internal state and children.
/// They are responsible for layout, painting, and event handling.
pub trait Widget {
    /// Layout yourself within given constraints.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints) -> Size;

    /// Paint yourself into the scene graph.
    fn paint(&self, builder: &mut SceneBuilder);

    /// Handle an input/event.
    fn handle_event(&mut self, event: &Event);
}
```

You will later add:

* child iteration
* focus handling hooks
* optional `fn debug_name(&self) -> &'static str`.

For now: minimal.

---

## 5. Layout Core — `layout.rs`

Constraints + Size + layout context. This is the deterministic layout backbone.

```rust
// src/layout.rs

/// Logical size in UI space (points / pixels, your choice).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

impl Size {
    pub const ZERO: Size = Size { width: 0.0, height: 0.0 };
}

/// Constraints for a widget's layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Constraints {
    pub min_width: f32,
    pub max_width: f32,
    pub min_height: f32,
    pub max_height: f32,
}

impl Constraints {
    pub fn tight(size: Size) -> Self {
        Self {
            min_width: size.width,
            max_width: size.width,
            min_height: size.height,
            max_height: size.height,
        }
    }

    pub fn loose(max: Size) -> Self {
        Self {
            min_width: 0.0,
            max_width: max.width,
            min_height: 0.0,
            max_height: max.height,
        }
    }
}

/// Layout context.
/// Later you can add:
/// - access to theme
/// - text measurement APIs
/// - DPI / scale factor
pub struct LayoutContext {
    // Placeholder for now – will hold references to layout engine state.
}

impl LayoutContext {
    pub fn new() -> Self {
        Self {}
    }
}
```

Flexbox implementation and full layout engine will be another RFC; this is the shared type layer.

---

## 6. Scene Graph Skeleton — `scene.rs`

Minimal representation of primitives + a builder that widgets use.

```rust
// src/scene.rs

use crate::layout::Size;

/// Basic color – RGBA in linear or sRGB (you decide later).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const TRANSPARENT: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };
}

/// Primitive draw commands.
/// This will be extended as needed.
#[derive(Debug, Clone)]
pub enum Primitive {
    Rect {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        color: Color,
        radius: f32,
    },
    Text {
        x: f32,
        y: f32,
        content: String,
        size: f32,
        color: Color,
    },
    // Later: Image, Clip, Layer, etc.
}

/// Full scene for a frame.
#[derive(Debug, Default)]
pub struct Scene {
    pub primitives: Vec<Primitive>,
}

impl Scene {
    pub fn new() -> Self {
        Self { primitives: Vec::new() }
    }
}

/// Helper used by widgets to paint into a Scene.
pub struct SceneBuilder<'a> {
    scene: &'a mut Scene,
}

impl<'a> SceneBuilder<'a> {
    pub fn new(scene: &'a mut Scene) -> Self {
        Self { scene }
    }

    pub fn rect(&mut self, x: f32, y: f32, width: f32, height: f32, color: Color, radius: f32) {
        self.scene.primitives.push(Primitive::Rect {
            x,
            y,
            width,
            height,
            color,
            radius,
        });
    }

    pub fn text(&mut self, x: f32, y: f32, content: impl Into<String>, size: f32, color: Color) {
        self.scene.primitives.push(Primitive::Text {
            x,
            y,
            content: content.into(),
            size,
            color,
        });
    }

    pub fn finish(self) {}
}
```

Later, this becomes more structured (nodes, z-order, layers). For now, flat vector is fine.

---

## 7. Events & WidgetId — `event.rs`

Basic event types and shared `WidgetId`.

```rust
// src/event.rs

use crate::widget::WidgetId;

/// High-level UI event.
#[derive(Debug, Clone)]
pub enum Event {
    Pointer(PointerEvent),
    Key(KeyEvent),
    // Window resize, focus, etc. later.
}

#[derive(Debug, Clone)]
pub struct PointerEvent {
    pub position: (f32, f32),
    pub kind: PointerEventKind,
    pub button: Option<PointerButton>,
}

#[derive(Debug, Clone, Copy)]
pub enum PointerEventKind {
    Down,
    Up,
    Move,
    Scroll { delta_x: f32, delta_y: f32 },
}

#[derive(Debug, Clone, Copy)]
pub enum PointerButton {
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone)]
pub struct KeyEvent {
    pub key_code: KeyCode,
    pub is_down: bool,
    pub text: Option<String>, // for TextInput style events
}

#[derive(Debug, Clone, Copy)]
pub enum KeyCode {
    Enter,
    Escape,
    Tab,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Character(char),
}
```

Hit-testing, routing, and capture/bubble phases will be added in a later RFC. This file just defines the shared event types.

---

## 8. Theme Skeleton — `theme.rs`

Minimal theme struct, enough to start:

```rust
// src/theme.rs

use crate::scene::Color;

#[derive(Debug, Clone)]
pub struct Colors {
    pub background: Color,
    pub foreground: Color,
    pub primary: Color,
    pub border: Color,
}

#[derive(Debug, Clone)]
pub struct TextSizes {
    pub small: f32,
    pub normal: f32,
    pub large: f32,
}

#[derive(Debug, Clone)]
pub struct Theme {
    pub colors: Colors,
    pub text: TextSizes,
}

impl Theme {
    pub fn dark_default() -> Self {
        Theme {
            colors: Colors {
                background: Color { r: 0.12, g: 0.12, b: 0.12, a: 1.0 },
                foreground: Color { r: 0.90, g: 0.90, b: 0.90, a: 1.0 },
                primary: Color { r: 0.36, g: 0.75, b: 1.0, a: 1.0 },
                border: Color { r: 0.30, g: 0.30, b: 0.30, a: 1.0 },
            },
            text: TextSizes {
                small: 11.0,
                normal: 13.0,
                large: 16.0,
            },
        }
    }
}
```

Later this grows with stateful styles: `ButtonStyle`, `TextFieldStyle`, etc.

---

## 9. App Trait & Runner Skeleton — `app.rs`

Defines how an application plugs into Halcyon.

```rust
// src/app.rs

use crate::{event::Event, scene::Scene, widget::Widget};

/// Application-level state and UI definition.
///
/// You implement this for each app that uses Halcyon.
pub trait App {
    /// Handle an incoming event.
    ///
    /// This can mutate your app state and/or the widget tree.
    fn handle_event(&mut self, event: &Event);

    /// Build or update the root widget based on current app state.
    ///
    /// For now we return a mutable reference to a root widget.
    /// Later we can introduce IDs and builder APIs.
    fn root_widget(&mut self) -> &mut dyn Widget;

    /// Called every frame to build the Scene from the root widget.
    fn build_scene(&mut self) -> Scene;
}

/// Runner that owns an App instance and runs the UI loop.
/// This is only a shell here. Real event loop + winit + wgpu
/// go into `platform_winit.rs` and `renderer_wgpu.rs`.
pub struct AppRunner<A: App> {
    pub app: A,
}

impl<A: App> AppRunner<A> {
    pub fn new(app: A) -> Self {
        Self { app }
    }

    /// Placeholder: in real implementation, this will:
    /// - create window
    /// - run event loop
    /// - dispatch events to app
    /// - call app.build_scene() and pass it to renderer
    pub fn run(self) {
        // Exact verified detail not available here intentionally:
        // this depends on winit + wgpu integration which is a later RFC.
        unimplemented!("AppRunner::run will be implemented with winit/wgpu later");
    }
}
```

You are not supposed to call `run()` yet. This is just the trait and structural contract.

---

## 10. Platform & Renderer Stubs

### 10.1 `renderer_wgpu.rs`

Stub only, no lies about implementation:

```rust
// src/renderer_wgpu.rs

use crate::scene::Scene;

/// WGPU renderer stub.
/// Later this will own:
/// - wgpu::Device, wgpu::Queue, swapchain/surface
/// - pipelines, buffers, textures
pub struct RendererWgpu {
    // device, queue, surface, etc.
}

impl RendererWgpu {
    pub fn new() -> Self {
        // Will be implemented when wgpu is wired in.
        unimplemented!("RendererWgpu::new not implemented yet");
    }

    pub fn render(&mut self, scene: &Scene) {
        // Will translate Scene primitives to wgpu draw calls.
        unimplemented!("RendererWgpu::render not implemented yet");
    }
}
```

### 10.2 `platform_winit.rs`

Same pattern: stub with explicit TODO.

```rust
// src/platform_winit.rs

use crate::{app::AppRunner, event::Event};

/// Winit integration + event loop stub.
///
/// This will:
/// - create window
/// - map winit events to Halcyon Event
/// - call AppRunner::app.handle_event()
/// - call AppRunner::app.build_scene()
/// - pass Scene to RendererWgpu
pub fn run_winit_loop<A>(mut runner: AppRunner<A>)
where
    A: crate::app::App + 'static,
{
    let _ = &mut runner;
    unimplemented!("run_winit_loop will be implemented with winit later");
}
```

This keeps the spec honest: no fake code pretending to compile and run.

---

## 11. Minimal Example Skeleton — `examples/minimal.rs`

This doesn’t run yet (because renderer/platform are unimplemented), but it shows how an app will look once wired.

```rust
// examples/minimal.rs

use halcyon::{
    app::{App, AppRunner},
    event::Event,
    layout::{Constraints, LayoutContext, Size},
    scene::{Color, Scene, SceneBuilder},
    widget::Widget,
};

struct MyApp {
    root: RootWidget,
}

impl App for MyApp {
    fn handle_event(&mut self, _event: &Event) {
        // Later: update state, pass to widgets, etc.
    }

    fn root_widget(&mut self) -> &mut dyn Widget {
        &mut self.root
    }

    fn build_scene(&mut self) -> Scene {
        let mut scene = Scene::new();
        let mut builder = SceneBuilder::new(&mut scene);
        self.root.paint(&mut builder);
        scene
    }
}

struct RootWidget;

impl Widget for RootWidget {
    fn layout(&mut self, _cx: &mut LayoutContext, _constraints: Constraints) -> Size {
        // For now, just pretend we take all available space
        Size { width: 800.0, height: 600.0 }
    }

    fn paint(&self, builder: &mut SceneBuilder) {
        builder.rect(0.0, 0.0, 800.0, 600.0, Color { r: 0.1, g: 0.1, b: 0.1, a: 1.0 }, 0.0);
        builder.text(20.0, 40.0, "Hello, Halcyon", 16.0, Color { r: 0.8, g: 0.8, b: 0.9, a: 1.0 });
    }

    fn handle_event(&mut self, _event: &Event) {}
}

fn main() {
    let app = MyApp { root: RootWidget };
    let runner = AppRunner::new(app);
    runner.run(); // will panic until platform_winit + renderer_wgpu are actually implemented
}
```

Again: this is **spec-level**; actual winit/wgpu binding comes later.

---

## 12. Next RFCs

You now have:

* Names.
* Modules.
* Core traits & structs.
* Clear separation between:

    * widget tree
    * scene graph
    * renderer
    * platform.

Next logical steps:

1. **RFC-HAL-008: Layout Engine & Flexbox Containers**

    * Define `Row`, `Column`, flex properties.
    * Define `LayoutContext` responsibilities.
    * Describe exact layout algorithm you want.

2. **RFC-HAL-009: Event Routing & Hit-Testing**

    * Hit tree, capture/target/bubble.
    * Focus model, tab order.
    * Interaction fit for trading widgets.

3. **RFC-HAL-004: WGPU/Winit Integration**

    * Exact wgpu + winit versions.
    * Swapchain, frame loop, timing model.
    * Mapping from `Scene` to GPU calls.
