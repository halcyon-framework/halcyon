// SPEC-HAL-319: Wireframe — blank design surface for agent composition.
//
// Start this, then connect an agent (Tower, WebSocket client, or
// agent_query) to compose UI layouts at runtime.
//
// Usage:
//   cargo run --example wireframe
//   # Then send composition commands via WebSocket on :9317

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::widget::Widget;
use halcyon::prelude::*;

fn main() {
    println!("=== Wireframe (SPEC-HAL-319) ===");
    println!("Blank design surface. Connect via ws://localhost:9317");
    println!("Send AddWidget commands to compose the UI.");

    let app = App::new(
        AppConfig::new("Wireframe")
            .with_size(1200.0, 800.0)
            .with_agent_server(9317),
    );
    app.run(WireframeScreen::new());
}

struct WireframeScreen {
    needs_rebuild: bool,
    placeholder: Label,
}

impl WireframeScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for WireframeScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let scroll_id = cx.mount_child(Box::new(
            halcyon::widgets::scroll_area::ScrollArea::new_unwired(),
        ));

        let root = cx.tree.add_child(
            scroll_id,
            Box::new(
                Flex::column()
                    .with_spacing(8.0)
                    .with_padding(EdgeInsets::all(8.0))
                    .with_background(cx.app.theme.colors.surfaces.base0),
            ),
            None,
            0,
        );

        if let Some(node) = cx.tree.node_mut(scroll_id) {
            if let Some(sa) = node
                .widget_mut()
                .as_any_mut()
                .downcast_mut::<halcyon::widgets::scroll_area::ScrollArea>()
            {
                sa.wire_content(root);
            }
        }

        cx.tree
            .set_agent_hint(root, "Wireframe root. Add widgets here.");

        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}
