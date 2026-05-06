// SPEC-HAL-317: Agent Event Channel demo
//
// Creates an App with the agent channel enabled, spawns a logging
// thread, and runs a simple interactive screen. Console prints
// agent events for every focus change, click, keystroke, text
// input, and frame render.

use halcyon::core::agent::AgentEventReceiver;
use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::widget::Widget;
use halcyon::prelude::*;
use std::thread;

fn main() {
    println!("=== Agent Event Channel Demo (SPEC-HAL-317) ===");
    println!("Interact with the UI — agent events print to console.");
    println!("Close window to exit.");

    let config = AppConfig::new("Agent Demo").with_size(600.0, 400.0);
    let (config, agent_rx) = config.with_agent_channel();

    // Spawn agent observer thread
    thread::spawn(move || {
        agent_logger(agent_rx);
    });

    let app = App::new(config);
    app.run(AgentDemoScreen::new());
}

fn agent_logger(rx: AgentEventReceiver) {
    while let Ok(event) = rx.recv() {
        let elapsed = event.timestamp.elapsed();
        println!(
            "[AGENT {:>8.1}ms ago] {:?}",
            elapsed.as_secs_f64() * 1000.0,
            event.kind
        );
    }
    println!("[AGENT] Channel closed.");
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
        let root = cx.mount_child(Box::new(Flex::column().with_spacing(8.0)));

        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(16.0)), None, 0);

        cx.tree.add_child(
            root,
            Box::new(Label::new("Type something, click around, press Tab:")),
            None,
            1,
        );

        cx.tree.add_child(
            root,
            Box::new(TextField::new().with_placeholder("First field")),
            None,
            2,
        );

        cx.tree.add_child(
            root,
            Box::new(TextField::new().with_placeholder("Second field")),
            None,
            3,
        );

        cx.tree
            .add_child(root, Box::new(Label::new("Click Me")), None, 4);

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
