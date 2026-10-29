// SPEC-HAL-319: Wireframe — blank design surface for agent composition.
//
// Start this, then connect an agent (Tower, WebSocket client, or
// agent_query) to compose UI layouts at runtime.
//
// Usage:
//   cargo run --bin wireframe
//   cargo run --bin wireframe -- --load blueprint.json
//   # Then send composition commands via WebSocket on :9317

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::widget::Widget;
use halcyon::prelude::*;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let load_path = args
        .iter()
        .position(|a| a == "--load")
        .and_then(|i| args.get(i + 1))
        .cloned();

    println!("=== Wireframe (SPEC-HAL-319) ===");
    println!("Blank design surface. Connect via ws://localhost:9317");
    println!("Send AddWidget commands to compose the UI.");

    if let Some(path) = load_path {
        std::thread::spawn(move || {
            // Give the agent server a moment to bind.
            std::thread::sleep(std::time::Duration::from_millis(800));
            eprintln!("[Wireframe] Loading blueprint from {}", path);
            match std::fs::read_to_string(&path) {
                Ok(json) => {
                    match serde_json::from_str::<serde_json::Value>(&json) {
                        Ok(blueprint) => {
                            // The blueprint has a "root" object with "children".
                            // Walk the tree and materialize each widget.
                            if let Some(children) = blueprint
                                .pointer("/root/children/0/children/0/children")
                                .or_else(|| blueprint.pointer("/root/children"))
                                .and_then(|v| v.as_array())
                            {
                                let root_id = 3; // Flex column root
                                match tungstenite::client::connect("ws://127.0.0.1:9317") {
                                    Ok((mut ws, _)) => {
                                        materialize_blueprint(children, root_id, &mut ws);
                                        eprintln!(
                                            "[Wireframe] Blueprint loaded: {} top-level nodes",
                                            children.len()
                                        );
                                    }
                                    Err(e) => eprintln!(
                                        "[Wireframe] Cannot connect to agent server: {}",
                                        e
                                    ),
                                }
                            } else {
                                eprintln!("[Wireframe] Blueprint has no children to load");
                            }
                        }
                        Err(e) => eprintln!("[Wireframe] Blueprint parse error: {}", e),
                    }
                }
                Err(e) => eprintln!("[Wireframe] Cannot read {}: {}", path, e),
            }
        });
    }

    let app = App::new(
        AppConfig::new("Wireframe")
            .with_size(1200.0, 800.0)
            .with_agent_server(9317),
    );
    app.run(WireframeScreen::new());
}

/// Recursively materialize a BlueprintSnapshot tree into the wireframe
/// by sending AddWidget commands through the agent WebSocket.
fn materialize_blueprint(
    children: &[serde_json::Value],
    parent_id: u64,
    ws: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>,
) {
    use tungstenite::Message;

    for child in children {
        let widget_type = match child.get("type").and_then(|v| v.as_str()) {
            Some(t) => t,
            None => continue,
        };

        // Skip structural types that are part of the wireframe scaffold
        if widget_type == "ScreenHost" || widget_type == "ScrollArea" {
            // Recurse into their children directly
            if let Some(kids) = child.get("children").and_then(|v| v.as_array()) {
                materialize_blueprint(kids, parent_id, ws);
            }
            continue;
        }

        // Build config from blueprint fields
        let mut config = serde_json::json!({});
        if let Some(label) = child.get("label").and_then(|v| v.as_str()) {
            config["text"] = serde_json::json!(label);
        }

        let action = serde_json::json!({
            "AddWidget": {
                "parent_id": parent_id,
                "widget_type": widget_type,
                "config": config,
            }
        });

        let hint = child.get("hint").and_then(|v| v.as_str());
        let mut action = action;
        if let Some(h) = hint {
            action["AddWidget"]["hint"] = serde_json::json!(h);
        }

        let action_str = serde_json::to_string(&action).unwrap_or_default();
        if ws.send(Message::Text(action_str.into())).is_err() {
            eprintln!("[Wireframe] Send failed during blueprint load");
            return;
        }

        // Read response to get the new widget_id
        let mut new_id: Option<u64> = None;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while std::time::Instant::now() < deadline {
            match ws.read() {
                Ok(Message::Text(text)) => {
                    if text.contains("CompositionResult") {
                        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&text) {
                            new_id = parsed
                                .pointer("/kind/CompositionResult/widget_id")
                                .and_then(|v| v.as_u64());
                            break;
                        }
                    }
                }
                Err(tungstenite::Error::Io(ref e))
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    continue;
                }
                _ => break,
            }
        }

        // Recurse into children
        if let (Some(id), Some(kids)) = (new_id, child.get("children").and_then(|v| v.as_array())) {
            if !kids.is_empty() {
                materialize_blueprint(kids, id, ws);
            }
        }
    }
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
