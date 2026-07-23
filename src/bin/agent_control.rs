// SPEC-HAL-317: bounded development Agent control client.

use halcyon::core::agent::{AgentAction, AgentModifiers, KeyCode};
use halcyon::core::agent_client::AgentClient;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut url =
        std::env::var("HALCYON_AGENT_WS").unwrap_or_else(|_| "ws://127.0.0.1:9317".to_string());
    if args.first().is_some_and(|arg| arg == "--url") {
        if args.len() < 2 {
            return usage("missing URL after --url");
        }
        url = args.remove(1);
        args.remove(0);
    }

    let command = args.first().map(String::as_str).unwrap_or("");
    let mut client = AgentClient::connect(&url)?;
    match command {
        "find" => {
            let mut widget_type = None;
            let mut label = None;
            let mut limit = 32usize;
            let mut index = 1;
            while index < args.len() {
                match args[index].as_str() {
                    "--type" if index + 1 < args.len() => {
                        widget_type = Some(args[index + 1].clone());
                        index += 2;
                    }
                    "--label" if index + 1 < args.len() => {
                        label = Some(args[index + 1].clone());
                        index += 2;
                    }
                    "--limit" if index + 1 < args.len() => {
                        limit = args[index + 1].parse()?;
                        index += 2;
                    }
                    other => return usage(&format!("unknown find argument: {other}")),
                }
            }
            if widget_type.is_none() && label.is_none() {
                return usage("find requires --type or --label");
            }
            let result = client.find_widgets(widget_type, label, limit)?;
            println!("{}", serde_json::to_string_pretty(&result)?);
        }
        "state" => {
            let widget_id = required_u64(&args, 1, "state requires WIDGET_ID")?;
            println!(
                "{}",
                serde_json::to_string_pretty(&client.widget_state(widget_id)?)?
            );
        }
        "focus-state" => {
            println!("{}", serde_json::to_string_pretty(&client.focus_state()?)?);
        }
        "click" => {
            let widget_id = required_u64(&args, 1, "click requires WIDGET_ID")?;
            client.perform(AgentAction::Click { widget_id })?;
            println!("accepted");
        }
        "double-click" => {
            let widget_id = required_u64(&args, 1, "double-click requires WIDGET_ID")?;
            client.perform(AgentAction::DoubleClick { widget_id })?;
            println!("accepted");
        }
        "focus" => {
            let widget_id = required_u64(&args, 1, "focus requires WIDGET_ID")?;
            client.perform(AgentAction::Focus { widget_id })?;
            println!("accepted");
        }
        "scroll" => {
            let widget_id = required_u64(&args, 1, "scroll requires WIDGET_ID and DELTA_Y")?;
            let delta_y: f32 = args
                .get(2)
                .ok_or_else(|| invalid_input("scroll requires DELTA_Y"))?
                .parse()?;
            client.perform(AgentAction::Scroll { widget_id, delta_y })?;
            println!("accepted");
        }
        "key" => {
            let key = args
                .get(1)
                .ok_or_else(|| invalid_input("key requires KEY"))?;
            let modifiers = AgentModifiers {
                ctrl: args.iter().any(|arg| arg == "--ctrl"),
                shift: args.iter().any(|arg| arg == "--shift"),
                alt: args.iter().any(|arg| arg == "--alt"),
                meta: args.iter().any(|arg| arg == "--meta"),
            };
            client.perform(AgentAction::KeyPress {
                key: parse_key(key)?,
                modifiers,
            })?;
            println!("accepted");
        }
        "type-text" => {
            if args.len() < 2 {
                return usage("type-text requires TEXT");
            }
            client.perform(AgentAction::TypeText {
                text: args[1..].join(" "),
            })?;
            println!("accepted");
        }
        _ => return usage("unknown or missing command"),
    }

    Ok(())
}

fn required_u64(
    args: &[String],
    index: usize,
    message: &str,
) -> Result<u64, Box<dyn std::error::Error>> {
    Ok(args
        .get(index)
        .ok_or_else(|| invalid_input(message))?
        .parse()?)
}

fn parse_key(value: &str) -> Result<KeyCode, Box<dyn std::error::Error>> {
    let key = match value.to_ascii_lowercase().as_str() {
        "enter" => KeyCode::Enter,
        "escape" | "esc" => KeyCode::Escape,
        "tab" => KeyCode::Tab,
        "backspace" => KeyCode::Backspace,
        "delete" => KeyCode::Delete,
        "up" => KeyCode::Up,
        "down" => KeyCode::Down,
        "left" => KeyCode::Left,
        "right" => KeyCode::Right,
        "home" => KeyCode::Home,
        "end" => KeyCode::End,
        "pageup" => KeyCode::PageUp,
        "pagedown" => KeyCode::PageDown,
        "space" => KeyCode::Space,
        function if function.starts_with('f') => KeyCode::F(function[1..].parse()?),
        character if character.chars().count() == 1 => {
            KeyCode::Char(character.chars().next().unwrap())
        }
        _ => return Err(invalid_input(&format!("unsupported key: {value}")).into()),
    };
    Ok(key)
}

fn usage<T>(message: &str) -> Result<T, Box<dyn std::error::Error>> {
    Err(Box::new(invalid_input(&format!(
        "{message}\nusage: agent_control [--url URL] <find|state|focus-state|click|double-click|focus|scroll|key|type-text> ..."
    ))))
}

fn invalid_input(message: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidInput, message)
}
