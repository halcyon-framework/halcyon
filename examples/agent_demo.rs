// SPEC-HAL-317: Agent Event + Action Channel demo
//
// Creates an App with the agent channels enabled, spawns an agent
// thread that observes events and acts after a delay. Console
// prints agent events for every focus change, click, keystroke,
// text input, and frame render.

use halcyon::core::agent::{AgentActionSender, AgentEventReceiver};
use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::widget::Widget;
use halcyon::prelude::*;
use std::thread;

fn main() {
    println!("=== Agent Event + Action Demo (SPEC-HAL-317) ===");
    println!("Agent will type 'Hello from Agent!' after 2 seconds.");
    println!("Close window to exit.");

    let config = AppConfig::new("Agent Demo").with_size(600.0, 400.0);
    let (config, agent_rx, agent_tx) = config.with_agent_channel();

    // Spawn agent thread: observe events, act after delay
    thread::spawn(move || {
        agent_worker(agent_rx, agent_tx);
    });

    let app = App::new(config);
    app.run(AgentDemoScreen::new());
}

fn agent_worker(rx: AgentEventReceiver, tx: AgentActionSender) {
    use halcyon::core::agent::AgentAction;

    // Wait 2 seconds, then type into the focused widget
    std::thread::sleep(std::time::Duration::from_secs(2));

    println!("[AGENT] Sending: TypeText 'Hello from Agent!'");
    let _ = tx.send(AgentAction::TypeText {
        text: "Hello from Agent!".into(),
    });

    // Continue logging events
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
