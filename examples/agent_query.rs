// SPEC-HAL-317: Agent query tool.
//
// Connects to a running Halcyon app and sends a UI query.
//
// Usage:
//   cargo run --example agent_demo          (terminal 1)
//   cargo run --example agent_query -- widgets   (terminal 2)
//   cargo run --example agent_query -- focus
//   cargo run --example agent_query -- tab
//   cargo run --example agent_query -- tree

use std::time::Duration;
use tungstenite::Message;
use tungstenite::client::connect;
use tungstenite::stream::MaybeTlsStream;

fn main() {
    let query_type = std::env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: agent_query <widgets|focus|tab|tree>");
        std::process::exit(1);
    });

    let query_json = match query_type.as_str() {
        "widgets" => r#"{"Query":{"query":"visible_widgets"}}"#,
        "focus" => r#"{"Query":{"query":"focus_state"}}"#,
        "tab" => r#"{"Query":{"query":"tab_order"}}"#,
        "tree" => r#"{"Query":{"query":"widget_tree"}}"#,
        other => {
            eprintln!("Unknown query: {}. Use: widgets, focus, tab, tree", other);
            std::process::exit(1);
        }
    };

    let (mut ws, _) = connect("ws://localhost:9317").expect("Failed to connect");

    if let MaybeTlsStream::Plain(stream) = ws.get_ref() {
        let _ = stream.set_read_timeout(Some(Duration::from_millis(2000)));
    }

    ws.send(Message::Text(query_json.into()))
        .expect("send failed");

    // Read responses, print QueryResult, skip FrameRendered
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while std::time::Instant::now() < deadline {
        match ws.read() {
            Ok(Message::Text(text)) => {
                if text.contains("QueryResult") {
                    if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
                        println!("{}", serde_json::to_string_pretty(&value).unwrap());
                    } else {
                        println!("{}", text);
                    }
                    break;
                }
            }
            Err(tungstenite::Error::Io(ref e))
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            _ => {}
        }
    }

    let _ = ws.close(None);
}
