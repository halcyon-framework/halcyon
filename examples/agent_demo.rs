// SPEC-HAL-317: Agent WebSocket Demo
//
// Runs the demo with the built-in agent WebSocket server. External
// agents (e.g. examples/agent_test_client) connect and observe
// events / inject actions over JSON.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::widget::Widget;
use halcyon::prelude::*;

fn main() {
    println!("=== Agent WebSocket Demo (SPEC-HAL-317) ===");
    println!("WebSocket server on ws://localhost:9317");
    println!("Run: cargo run --example agent_test_client");
    println!("Close window to exit.");

    let app = App::new(
        AppConfig::new("Agent Demo")
            .with_size(600.0, 400.0)
            .with_agent_server(9317),
    );
    app.run(AgentDemoScreen::new());
}

struct AgentDemoScreen {
    needs_rebuild: bool,
    placeholder: Label,
}

impl AgentDemoScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for AgentDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let root = cx.mount_child(Box::new(
            Flex::column()
                .with_spacing(8.0)
                .with_background(cx.app.theme.colors.surfaces.level1),
        ));

        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(16.0)), None, 0);

        let label = cx.tree.add_child(
            root,
            Box::new(Label::new("Type something, click around, press Tab:")),
            None,
            1,
        );
        cx.tree
            .set_agent_hint(label, "Instructions label. Not interactive.");

        let field1 = cx.tree.add_child(
            root,
            Box::new(TextField::new().with_placeholder("First field")),
            None,
            2,
        );
        cx.tree.set_agent_hint(
            field1,
            "Primary text input. Enter any text to test agent interaction.",
        );

        let field2 = cx.tree.add_child(
            root,
            Box::new(TextField::new().with_placeholder("Second field")),
            None,
            3,
        );
        cx.tree.set_agent_hint(
            field2,
            "Secondary text input. Test Tab navigation between fields.",
        );

        let click_label = cx
            .tree
            .add_child(root, Box::new(Label::new("Click Me")), None, 4);
        cx.tree
            .set_agent_hint(click_label, "Click target. Tests pointer interaction.");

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
