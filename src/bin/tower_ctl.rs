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
        eprintln!("Commands: status, instruct <text>");
        std::process::exit(1);
    }

    let port = std::env::var("TOWER_PORT")
        .ok()
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(9318);

    let cmd_json = match args[0].as_str() {
        "status" => r#"{"type":"status","id":"ctl-1"}"#.to_string(),
        "objective" | "instruct" => {
            let text = args.get(1).map(|s| s.as_str()).unwrap_or("explore freely");
            format!(
                r#"{{"type":"instruct","id":"ctl-2","text":"{}"}}"#,
                text.replace('"', r#"\""#)
            )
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
