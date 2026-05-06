// SPEC-HAL-317: Agent WebSocket test client (Rust).
//
// 1. Start the agent_demo example first.
// 2. Run this client: cargo run --example agent_test_client
// 3. Click on a TextField in the demo window.
// 4. After 2 seconds, this client types "Hello from Rust agent!"

use std::net::TcpStream;
use std::time::Duration;
use tungstenite::Message;
use tungstenite::client::connect;
use tungstenite::stream::MaybeTlsStream;

fn main() {
    println!("=== Agent Test Client (SPEC-HAL-317) ===");
    println!("Connecting to ws://localhost:9317...");

    let (mut ws, _) = connect("ws://localhost:9317").expect("Failed to connect");
    println!("[CONNECTED]");

    // Read timeout so we can interleave reading and writing
    if let MaybeTlsStream::Plain(stream) = ws.get_ref() {
        let _ = stream.set_read_timeout(Some(Duration::from_millis(100)));
    }
    let _: Option<&TcpStream> = None;

    // Wait, then send an action
    println!("[AGENT] Will type in 2 seconds...");
    std::thread::sleep(Duration::from_secs(2));

    let action = r#"{"TypeText":{"text":"Hello from Rust agent!"}}"#;
    println!("[AGENT] Sending: {}", action);
    ws.send(Message::Text(action.into())).expect("send failed");

    // Read events for 5 seconds
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while std::time::Instant::now() < deadline {
        match ws.read() {
            Ok(Message::Text(text)) => {
                // Skip FrameRendered spam
                if !text.contains("FrameRendered") {
                    println!("[EVENT] {}", text);
                }
            }
            Ok(Message::Close(_)) => {
                println!("[CLOSED]");
                return;
            }
            Err(tungstenite::Error::Io(ref e))
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut => {}
            Err(e) => {
                println!("[ERROR] {}", e);
                return;
            }
            _ => {}
        }
    }

    println!("[AGENT] Done. Closing.");
    let _ = ws.close(None);
}
