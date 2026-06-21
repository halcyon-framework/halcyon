// SPEC-HAL-319: Halcyon Designer REPL — interactive composition.
//
// Connects to a running wireframe (or any halcyon app started with
// `with_agent_server(...)`) and sends AddWidget / ConfigureWidget /
// RemoveWidget / SetHint / Snapshot commands from the terminal.
// Changes appear instantly in the wireframe window.
//
// Usage:

#![allow(unused_assignments)]
//   Terminal 1: cargo run --example wireframe
//   Terminal 2 (optional seed): cargo run --example compose_settings
//   Terminal 3: cargo run --example designer

use serde_json::json;
use std::io::{self, BufRead, Write};
use std::time::{Duration, Instant};
use tungstenite::Message;
use tungstenite::client::connect;
use tungstenite::stream::MaybeTlsStream;

fn main() {
    let url = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "ws://localhost:9317".into());
    println!("=== Halcyon Designer REPL ===");
    println!("Connecting to {}...", url);

    let (mut ws, _) = connect(&url).expect("Failed to connect");
    // Per-iteration read timeout so the response loop can re-check the
    // 3-second overall deadline instead of blocking forever waiting on
    // the next agent event.
    if let MaybeTlsStream::Plain(stream) = ws.get_ref() {
        let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    }
    println!("Connected. Type 'help' for commands.\n");

    let stdin = io::stdin();
    loop {
        print!("> ");
        io::stdout().flush().unwrap();

        let mut line = String::new();
        if stdin.lock().read_line(&mut line).unwrap() == 0 {
            break;
        }
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let msg = match parse_command(line) {
            Some(msg) => msg,
            None => {
                if line == "help" {
                    print_help();
                    continue;
                }
                if line == "quit" || line == "q" {
                    break;
                }
                eprintln!("  Unknown command. Type 'help'.");
                continue;
            }
        };

        if let Err(e) = ws.send(Message::Text(msg.into())) {
            eprintln!("  Send error: {}", e);
            continue;
        }

        // Read responses, accepting only known composition responses
        // (whitelist — there are too many noise events to blacklist).
        // SPEC-HAL-319: A batch of compositions emits one or more
        // CompositionResult/BlueprintSnapshot events followed by a single
        // CompositionDiff. Keep reading until the diff arrives (or deadline).
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut got_diff = false;
        loop {
            if Instant::now() > deadline {
                if !got_diff {
                    eprintln!("  (no composition response within 3s)");
                }
                break;
            }
            match ws.read() {
                Ok(Message::Text(resp_bytes)) => {
                    let resp: String = resp_bytes.to_string();
                    if !is_composition_response(&resp) {
                        continue; // Skip all non-composition events
                    }
                    if resp.contains("CompositionDiff") {
                        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&resp) {
                            if let Some(diff_text) = parsed
                                .get("kind")
                                .and_then(|k| k.get("CompositionDiff"))
                                .and_then(|d| d.get("diff"))
                                .and_then(|s| s.as_str())
                            {
                                for diff_line in diff_text.lines() {
                                    println!("  {}", diff_line);
                                }
                                got_diff = true;
                                break;
                            }
                        }
                        println!("  {}", resp);
                        got_diff = true;
                        break;
                    }
                    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&resp) {
                        println!(
                            "  ← {}",
                            serde_json::to_string_pretty(&parsed).unwrap_or(resp)
                        );
                    } else {
                        println!("  ← {}", resp);
                    }
                }
                Ok(Message::Close(_)) => {
                    eprintln!("  Connection closed");
                    break;
                }
                Ok(_) => continue,
                Err(tungstenite::Error::Io(ref e))
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    // Per-read timeout — keep polling until deadline.
                    continue;
                }
                Err(e) => {
                    eprintln!("  Error: {}", e);
                    break;
                }
            }
        }
    }

    let _ = ws.close(None);
    println!("Disconnected.");
}

/// Composition response kinds we care about. Match by substring on the
/// raw text frame so we don't have to parse JSON just to filter.
fn is_composition_response(msg: &str) -> bool {
    msg.contains("CompositionResult")
        || msg.contains("BlueprintSnapshot")
        || msg.contains("CompositionDiff")
        || msg.contains("CompositionError")
}

fn parse_command(line: &str) -> Option<String> {
    let parts: Vec<&str> = line.splitn(3, ' ').collect();
    match parts.first().copied()? {
        "add" => {
            // add <parent_id> <type> <config_json>
            let parts: Vec<&str> = line.splitn(4, ' ').collect();
            let parent_id: u64 = parts.get(1)?.parse().ok()?;
            let widget_type = *parts.get(2)?;
            let config: serde_json::Value = if let Some(cfg) = parts.get(3) {
                serde_json::from_str(cfg).unwrap_or(json!({}))
            } else {
                json!({})
            };
            Some(
                serde_json::to_string(&json!({
                    "AddWidget": {
                        "parent_id": parent_id,
                        "widget_type": widget_type,
                        "config": config
                    }
                }))
                .unwrap(),
            )
        }
        "cfg" => {
            // cfg <widget_id> <config_json>
            let widget_id: u64 = parts.get(1)?.parse().ok()?;
            let config: serde_json::Value = serde_json::from_str(parts.get(2)?).ok()?;
            Some(
                serde_json::to_string(&json!({
                    "ConfigureWidget": {
                        "widget_id": widget_id,
                        "config": config
                    }
                }))
                .unwrap(),
            )
        }
        "rm" => {
            let widget_id: u64 = parts.get(1)?.parse().ok()?;
            Some(
                serde_json::to_string(&json!({
                    "RemoveWidget": { "widget_id": widget_id }
                }))
                .unwrap(),
            )
        }
        "hint" => {
            let parts: Vec<&str> = line.splitn(3, ' ').collect();
            let widget_id: u64 = parts.get(1)?.parse().ok()?;
            let text = *parts.get(2)?;
            Some(
                serde_json::to_string(&json!({
                    "SetHint": { "widget_id": widget_id, "hint": text }
                }))
                .unwrap(),
            )
        }
        "tree" => Some(
            serde_json::to_string(&json!({
                "Snapshot": { "name": "designer" }
            }))
            .unwrap(),
        ),
        "ctree" => Some(
            serde_json::to_string(&json!({
                "Snapshot": { "name": "compact", "format": "compact" }
            }))
            .unwrap(),
        ),
        _ => None,
    }
}

fn print_help() {
    println!("  Commands:");
    println!("    add <parent_id> <type> <config>   Add a widget");
    println!("    cfg <widget_id> <config>          Configure a widget");
    println!("    rm <widget_id>                    Remove a widget");
    println!("    hint <widget_id> <text>           Set agent hint");
    println!("    tree                              Print full widget tree (JSON)");
    println!("    ctree                             Print compact tree (~200 tokens)");
    println!("    help                              Show this help");
    println!("    quit / q                          Exit");
    println!();
    println!("  Examples:");
    println!("    add 3 Label {{\"text\":\"Hello\"}}");
    println!("    cfg 5 {{\"grow\":1.0}}");
    println!("    cfg 8 {{\"spacing\":12.0}}");
    println!("    cfg 10 {{\"text\":\"New Label\"}}");
    println!("    rm 7");
    println!("    tree");
}
