// SPEC-PLAYGROUND: Agent Playground — one binary, one launch.
//
// A blank GPU-rendered Halcyon canvas with an embedded Tower agent that
// can compose, modify, and iterate on UIs through natural language,
// autonomous exploration, or external direction.
//
// Modes:
//   * Directed     (default)   — Tower waits for instructions on the
//                                control channel (tower-ctl, MCP Bridge,
//                                future UI). No autonomous activity.
//   * Autonomous   (--auto)    — Tower plans, composes, inspects, refines.
//   * Collaborative (--collab) — Tower proposes, human approves, executes.
//   * No-tower     (--no-tower) — wireframe only, agent server still up.
//
// Usage:
//   cargo run --bin playground
//   cargo run --bin playground -- --auto "Design a settings screen"
//   cargo run --bin playground -- --collab
//   cargo run --bin playground -- --no-tower
//   cargo run --bin playground -- --load blueprint.json
//   cargo run --bin playground -- --port 9417 --control 9418

use halcyon::agent::{TowerConfig, TowerMode};
use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::widget::Widget;
use halcyon::prelude::*;

const DEFAULT_AGENT_PORT: u16 = 9317;
const DEFAULT_CONTROL_PORT: u16 = 9318;
const DEFAULT_LLM_URL: &str = "http://localhost:1234/v1/chat/completions";

struct Args {
    load_path: Option<String>,
    mode: TowerMode,
    no_tower: bool,
    llm_url: String,
    agent_port: u16,
    control_port: u16,
}

impl Args {
    fn parse() -> Result<Self, String> {
        let raw: Vec<String> = std::env::args().collect();
        let mut load_path: Option<String> = None;
        let mut auto_objective: Option<String> = None;
        let mut collab = false;
        let mut no_tower = false;
        let mut llm_url: Option<String> = None;
        let mut agent_port: u16 = DEFAULT_AGENT_PORT;
        let mut control_port: u16 = DEFAULT_CONTROL_PORT;

        let mut i = 1;
        while i < raw.len() {
            let arg = &raw[i];
            match arg.as_str() {
                "--load" => {
                    load_path = Some(value_for(&raw, &mut i, "--load")?);
                }
                "--auto" => {
                    auto_objective = Some(value_for(&raw, &mut i, "--auto")?);
                }
                "--collab" => {
                    collab = true;
                    i += 1;
                }
                "--no-tower" => {
                    no_tower = true;
                    i += 1;
                }
                "--llm-url" => {
                    llm_url = Some(normalize_llm_url(&value_for(&raw, &mut i, "--llm-url")?));
                }
                "--port" => {
                    let v = value_for(&raw, &mut i, "--port")?;
                    agent_port = v.parse::<u16>().map_err(|e| format!("--port: {}", e))?;
                }
                "--control" => {
                    let v = value_for(&raw, &mut i, "--control")?;
                    control_port = v.parse::<u16>().map_err(|e| format!("--control: {}", e))?;
                }
                "-h" | "--help" => {
                    print_usage();
                    std::process::exit(0);
                }
                other => {
                    return Err(format!("Unknown argument: {}", other));
                }
            }
        }

        if auto_objective.is_some() && collab {
            return Err("--auto and --collab are mutually exclusive".into());
        }
        if no_tower && (auto_objective.is_some() || collab) {
            return Err("--no-tower cannot be combined with --auto or --collab".into());
        }

        let mode = if let Some(obj) = auto_objective {
            TowerMode::Autonomous { objective: obj }
        } else if collab {
            TowerMode::Collaborative
        } else {
            TowerMode::Directed
        };

        Ok(Self {
            load_path,
            mode,
            no_tower,
            llm_url: llm_url.unwrap_or_else(|| DEFAULT_LLM_URL.into()),
            agent_port,
            control_port,
        })
    }
}

fn value_for(raw: &[String], i: &mut usize, flag: &str) -> Result<String, String> {
    let next = raw
        .get(*i + 1)
        .ok_or_else(|| format!("{} requires a value", flag))?
        .clone();
    *i += 2;
    Ok(next)
}

/// Accept either a full URL or a `host:port` shorthand and return a
/// chat-completions endpoint URL.
fn normalize_llm_url(raw: &str) -> String {
    if raw.starts_with("http://") || raw.starts_with("https://") {
        raw.to_string()
    } else {
        format!("http://{}/v1/chat/completions", raw)
    }
}

fn print_usage() {
    println!("playground [OPTIONS]");
    println!();
    println!("Options:");
    println!("  --load <file>       Load a BlueprintSnapshot as starting state");
    println!("  --auto <objective>  Run in autonomous mode with given objective");
    println!("  --collab            Run in collaborative mode");
    println!("  --no-tower          Launch wireframe only (no embedded agent)");
    println!(
        "  --llm-url <url>     Override LLM endpoint (default: {})",
        DEFAULT_LLM_URL
    );
    println!(
        "  --port <port>       Override agent WebSocket port (default: {})",
        DEFAULT_AGENT_PORT
    );
    println!(
        "  --control <port>    Override control channel port (default: {})",
        DEFAULT_CONTROL_PORT
    );
    println!("  -h, --help          Show this help");
}

fn main() {
    let args = match Args::parse() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("Error: {}", e);
            eprintln!();
            print_usage();
            std::process::exit(2);
        }
    };

    println!("=== Agent Playground ===");
    println!(
        "Blank design surface. Connect via ws://localhost:{}",
        args.agent_port
    );
    match &args.mode {
        TowerMode::Autonomous { objective } => {
            println!("Mode: Autonomous — objective: {}", objective);
        }
        TowerMode::Collaborative => {
            println!("Mode: Collaborative — instructions read from stdin");
        }
        TowerMode::Directed => {
            if args.no_tower {
                println!("Mode: No-tower (agent server only)");
            } else {
                println!(
                    "Mode: Directed — control channel on tcp://localhost:{}",
                    args.control_port
                );
            }
        }
        TowerMode::Explore => {
            println!("Mode: Explore");
        }
    }

    if let Some(path) = args.load_path.clone() {
        let port = args.agent_port;
        std::thread::spawn(move || {
            // Give the agent server a moment to bind.
            std::thread::sleep(std::time::Duration::from_millis(800));
            load_blueprint(&path, port);
        });
    }

    let mut config = AppConfig::new("Playground").with_size(1200.0, 800.0);

    if args.no_tower {
        config = config.with_agent_server(args.agent_port);
    } else {
        let halcyon_ws = format!("ws://localhost:{}", args.agent_port);
        let tower = TowerConfig {
            llm_url: args.llm_url.clone(),
            halcyon_ws,
            control_port: Some(args.control_port),
            mode: args.mode.clone(),
            ..TowerConfig::default()
        };
        config = config.with_agent_server(args.agent_port).with_tower(tower);
    }

    let app = App::new(config);
    app.run(PlaygroundScreen::new());
}

// ---- screen -------------------------------------------------------------

struct PlaygroundScreen {
    needs_rebuild: bool,
    placeholder: Label,
}

impl PlaygroundScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for PlaygroundScreen {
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
            .set_agent_hint(root, "Playground root. Add widgets here.");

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

// ---- blueprint loader (parity with src/bin/wireframe.rs) ----------------

fn load_blueprint(path: &str, agent_port: u16) {
    eprintln!("[Playground] Loading blueprint from {}", path);
    let json = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[Playground] Cannot read {}: {}", path, e);
            return;
        }
    };
    let blueprint: serde_json::Value = match serde_json::from_str(&json) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("[Playground] Blueprint parse error: {}", e);
            return;
        }
    };

    let children = match blueprint
        .pointer("/root/children/0/children/0/children")
        .or_else(|| blueprint.pointer("/root/children"))
        .and_then(|v| v.as_array())
    {
        Some(c) => c.clone(),
        None => {
            eprintln!("[Playground] Blueprint has no children to load");
            return;
        }
    };

    let url = format!("ws://127.0.0.1:{}", agent_port);
    let (mut ws, _) = match tungstenite::client::connect(&url) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("[Playground] Cannot connect to agent server: {}", e);
            return;
        }
    };

    let root_id: u64 = 3; // Flex column root in PlaygroundScreen
    let n = children.len();
    materialize_blueprint(&children, root_id, &mut ws);
    eprintln!("[Playground] Blueprint loaded: {} top-level node(s)", n);
}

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

        // Skip structural types that are part of the playground scaffold.
        if widget_type == "ScreenHost" || widget_type == "ScrollArea" {
            if let Some(kids) = child.get("children").and_then(|v| v.as_array()) {
                materialize_blueprint(kids, parent_id, ws);
            }
            continue;
        }

        let mut config = serde_json::json!({});
        if let Some(label) = child.get("label").and_then(|v| v.as_str()) {
            config["text"] = serde_json::json!(label);
        }

        let mut action = serde_json::json!({
            "AddWidget": {
                "parent_id": parent_id,
                "widget_type": widget_type,
                "config": config,
            }
        });
        if let Some(h) = child.get("hint").and_then(|v| v.as_str()) {
            action["AddWidget"]["hint"] = serde_json::json!(h);
        }

        let action_str = serde_json::to_string(&action).unwrap_or_default();
        if ws.send(Message::Text(action_str.into())).is_err() {
            eprintln!("[Playground] Send failed during blueprint load");
            return;
        }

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

        if let (Some(id), Some(kids)) = (new_id, child.get("children").and_then(|v| v.as_array())) {
            if !kids.is_empty() {
                materialize_blueprint(kids, id, ws);
            }
        }
    }
}
