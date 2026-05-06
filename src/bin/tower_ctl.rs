// SPEC-HAL-318: Tower control CLI.
//
// Connects to a running Tower daemon's control channel,
// sends a command, prints the response, exits.
//
// Usage:
//   cargo run --bin tower-ctl -- status
//   cargo run --bin tower-ctl -- findings
//   cargo run --bin tower-ctl -- objective "test keyboard nav"
//   cargo run --bin tower-ctl -- shutdown

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.is_empty() {
        eprintln!("Usage: tower-ctl <command> [args]");
        eprintln!("Commands: status, findings, objective <text>, report <id>, shutdown");
        std::process::exit(1);
    }

    let port = std::env::var("TOWER_PORT")
        .ok()
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(9318);

    let cmd_json = match args[0].as_str() {
        "status" => r#"{"cmd":"status"}"#.to_string(),
        "findings" => r#"{"cmd":"findings"}"#.to_string(),
        "shutdown" => r#"{"cmd":"shutdown"}"#.to_string(),
        "objective" => {
            let text = args.get(1).map(|s| s.as_str()).unwrap_or("explore freely");
            format!(
                r#"{{"cmd":"objective","instruction":"{}"}}"#,
                text.replace('"', r#"\""#)
            )
        }
        "report" => {
            let id = args.get(1).map(|s| s.as_str()).unwrap_or("unknown");
            format!(r#"{{"cmd":"report","id":"{}"}}"#, id)
        }
        "query" => {
            let query_type = args.get(1).map(|s| s.as_str()).unwrap_or("visible_widgets");
            match query_type {
                "widgets" | "visible_widgets" => {
                    r#"{"cmd":"query","query_json":"{\"query\":\"visible_widgets\"}"}"#.to_string()
                }
                "focus" | "focus_state" => {
                    r#"{"cmd":"query","query_json":"{\"query\":\"focus_state\"}"}"#.to_string()
                }
                "tab" | "tab_order" => {
                    r#"{"cmd":"query","query_json":"{\"query\":\"tab_order\"}"}"#.to_string()
                }
                "tree" | "widget_tree" => {
                    r#"{"cmd":"query","query_json":"{\"query\":\"widget_tree\"}"}"#.to_string()
                }
                _ => {
                    eprintln!("Unknown query: {}", query_type);
                    std::process::exit(1);
                }
            }
        }
        other => {
            eprintln!("Unknown command: {}", other);
            std::process::exit(1);
        }
    };

    let mut stream = match TcpStream::connect(format!("127.0.0.1:{}", port)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Cannot connect to Tower on port {}: {}", port, e);
            eprintln!("Is Tower running? Start it with: cargo run --example tower_embedded_demo");
            std::process::exit(1);
        }
    };

    // Send command
    writeln!(stream, "{}", cmd_json).expect("Failed to send command");

    // Read response
    let reader = BufReader::new(stream);
    for line in reader.lines() {
        match line {
            Ok(line) => {
                if line.trim().is_empty() {
                    continue;
                }
                // Pretty-print JSON
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(&line) {
                    println!("{}", serde_json::to_string_pretty(&value).unwrap());
                } else {
                    println!("{}", line);
                }
                break; // One response per command
            }
            Err(_) => break,
        }
    }
}
