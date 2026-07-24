---
doc-id: halcyon-guide-getting-started
class: first-class
authority: explanatory-non-binding
halcyon-revision: b3be05fcbd6bbb11d6750520991a1bacd3c1ccde
verified-at: 2026-07-24
governing-specs:
  - SPEC-HAL-001
  - SPEC-HAL-002
  - SPEC-HAL-018
---

# Getting Started

The canonical consumer pattern at revision
`b3be05fcbd6bbb11d6750520991a1bacd3c1ccde`, taken from a live example in
this repository — not invented for this guide. Run it directly:

```text
cargo run --example checkbox
```

Escape exits — the framework owns Escape; application/demo code must not
consume it (Demo Law, DAEDALUS.md §Laws).

## 1. The Minimal Application

Complete and compilable (SPEC-HAL-309 §9.2 / INV-309-1); derived from
`examples/checkbox.rs:1-141`, which remains the fuller in-tree
authority. Compile-verified 2026-07-24: dropped into `examples/` in a
clean scratch-worktree checkout of this revision and built with
`cargo build --example guide_getting_started` — success, zero errors.

```rust
use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::widget::Widget;
use halcyon::prelude::*;
use halcyon::widgets::checkbox::Checkbox;
use std::cell::RefCell;
use std::rc::Rc;

fn main() {
    let app = App::new(AppConfig::new("Checkbox Demo").with_size(400.0, 300.0));
    app.run(CheckboxDemoScreen::new());
}

struct CheckboxDemoScreen {
    needs_rebuild: bool,
    placeholder: Label,
    toggle_count: Rc<RefCell<u32>>,
}

impl CheckboxDemoScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
            toggle_count: Rc::new(RefCell::new(0)),
        }
    }
}

impl Screen for CheckboxDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let root = cx.mount_child(Box::new(Flex::column().with_spacing(16.0)));

        cx.tree
            .add_child(root, Box::new(Label::new("Checkbox Demo")), None, 1);

        let content_col =
            cx.tree
                .add_child(root, Box::new(Flex::column().with_spacing(8.0)), None, 3);

        let toggle_count = self.toggle_count.clone();
        let checkbox = Checkbox::new()
            .with_label("Enable feature")
            .on_toggle_changed(move |checked| {
                *toggle_count.borrow_mut() += 1;
                println!("[CALLBACK] checked={checked}");
            });
        cx.tree.add_child(content_col, Box::new(checkbox), None, 0);

        &mut self.placeholder
    }

    fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        if let FusedInputEvent::KeyDown { key_code, .. } = event {
            if matches!(key_code, KeyCode::Escape) {
                cx.request_exit();
                return true;
            }
        }
        false
    }

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}
```

[implementation: implemented — `examples/checkbox.rs:5-140`; every line
above appears there in fuller form.]

## 2. What Each Piece Is

**`AppConfig`** [implementation: implemented — `src/core/app.rs:7108-7190`]:
`title`, `width`, `height` (logical px), `theme`, plus the agent seam
(`agent_tx`, `agent_action_rx`, `agent_server_port`,
`agent_server_profile`, `tower_config` — see
`agent-and-remote-control.md`). Defaults: "Halcyon App", 800×600,
`Theme::default()` (light — `theming-and-density.md` §1), no agent
channels, `AgentServerProfile::Full`. Builders: `AppConfig::new(title)`,
`.with_size(w, h)`, `.with_theme(theme)`, `.with_agent_channel()`.

**`App::new(config).run(screen)`** — blocking; builds the entire engine
(window, renderer, widget tree, event routing, frame loop) and runs until
the window closes [implementation: implemented —
`src/core/app.rs:9060-9074`, `:9115+`; the assembly is documented in
`overview.md` §The Engine Assembly].

**`Screen::build`** [implementation: implemented — trait at
`src/core/app.rs:4785-4909`; consumer shape at `examples/checkbox.rs:47`]:

- You receive `ScreenFrameContext` — it carries `app` (the `AppContext`),
  `tree` (the `WidgetTree`), and the parent node
  (`src/core/app.rs:5647-5651`).
- Mount exactly one root with `cx.mount_child(Box::new(widget))` — the
  engine asserts this ("INV-REBUILD-ROOT: Screen::build must mount exactly
  one root widget", `src/core/app.rs:5664-5668`).
- Compose children with
  `cx.tree.add_child(parent, Box::new(widget), key, z_order)`
  (`src/core/widget_tree.rs:365-371`).
- The returned `&mut dyn Widget` must point into screen-owned state; the
  live examples return a placeholder field — mounting happens through the
  context, not through the return value (`examples/checkbox.rs:32`,
  `:118`).
- Navigation is forbidden inside `build()` (trait doc).

**Rebuild control** — default `take_rebuild_flag()` returns `true`, so a
screen rebuilds every frame unless it overrides `mark_rebuild`/
`take_rebuild_flag` to track its own `needs_rebuild`
(`src/core/app.rs:4785-4909` trait doc; the example carries the flag field
at `examples/checkbox.rs:31`). Rebuild-or-not, `Screen::update(tree)` runs
every frame for retained value updates
(`runtime-and-frame-lifecycle.md` §2).

## 3. Making It Do Things

- **Callbacks** — widget builders take closures
  (`on_toggle_changed(move |checked| …)`); share state via
  `Rc<RefCell<…>>` inside one screen (`examples/checkbox.rs:68-93`). All
  real mutation still flows through Halcyon's phases — no direct UI
  mutation from callbacks [authority: binding — SPEC-HAL-002 §3.7].
- **Keyboard** — implement `Screen::handle_input(&FusedInputEvent, cx)`
  for screen-level keys; prefer the action system for anything
  binding-shaped (`input-events-focus-and-actions.md` §6).
- **Widget action sinks** — poll them in
  `Screen::flush_pending_actions(cx)`, never in `handle_input`
  (`data-and-update-patterns.md` §2).
- **Live data** — drive values from `Screen::update` /
  `Widget::update` with the narrowest invalidation
  (`data-and-update-patterns.md` §1-§2).

## 4. Where To Go Next

`overview.md` (architecture) → `runtime-and-frame-lifecycle.md` (who owns
each frame decision) → `examples-index.md` (what exists to copy from) →
subsystem guides per the `index.md` reading paths.

## 5. Honesty Notes

- This unit did not build or run the examples: the working tree carries
  four dirty market-detail files, so execution evidence would not be
  attributable to the pinned revision (SPEC-HAL-309 §7). The code above is
  source-cited, not execution-verified; `cargo run --example checkbox` is
  the standard way to verify it locally.
- One live example intentionally bypasses the App/Screen pattern:
  `examples/plot.rs` drives winit directly with its own `App` struct
  (`resumed`/`window_event` handlers, `examples/plot.rs:103-579`) — it is
  a renderer-level harness, not the consumer pattern to copy for
  applications.
