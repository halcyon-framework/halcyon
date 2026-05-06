// SPEC-HAL-317: LM Studio Agent Bridge
//
// Bridges Halcyon's agent WebSocket to a local LLM via the
// OpenAI-compatible API. Receives UI events, asks the model
// what to do, sends actions back.
//
// Usage:
//   1. Start LM Studio with a model loaded (localhost:1234)
//   2. Start Halcyon: cargo run --example agent_demo
//   3. Run this bridge: cargo run --example agent_lm_bridge
//
// The model navigates the UI autonomously.

use std::io::{BufRead, BufReader};
use std::time::Duration;
use tungstenite::client::connect;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::Message;

const LM_STUDIO_URL: &str = "http://localhost:1234/v1/chat/completions";
const HALCYON_WS: &str = "ws://localhost:9317";

const SYSTEM_PROMPT: &str = r#"You are an agent controlling a Halcyon UI application via JSON commands.

You receive UI events as user messages. Respond with exactly ONE JSON action per message, nothing else.

Available actions:
{"KeyPress":{"key":"Tab","modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}
{"KeyPress":{"key":"Enter","modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}
{"KeyPress":{"key":"Escape","modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}
{"KeyPress":{"key":{"Char":"i"},"modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}
{"KeyPress":{"key":"Up","modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}
{"KeyPress":{"key":"Down","modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}
{"TypeText":{"text":"your text here"}}
{"Click":{"widget_id":42}}
{"Focus":{"widget_id":42}}

Keyboard navigation: Tab moves focus between widgets. 'i' or Enter enters edit/capture mode. Escape exits capture. Type text while in capture mode.

Current task: Navigate the UI. Tab to the first text field, enter capture mode with 'i', type "Hello from LLM!", then press Escape to exit capture, Tab to the next field, enter capture, type "World!", Escape.

Respond ONLY with a JSON action. No explanation. No markdown. Just the raw JSON object."#;

fn main() {
    println!("=== LM Studio Agent Bridge (SPEC-HAL-317) ===");
    println!("LM Studio: {}", LM_STUDIO_URL);
    println!("Halcyon:   {}", HALCYON_WS);
    println!();

    // Verify LM Studio is running
    match ureq::get("http://localhost:1234/v1/models").call() {
        Ok(mut resp) => {
            let body: serde_json::Value = resp.body_mut().read_json().unwrap_or_default();
            if let Some(models) = body.get("data").and_then(|d| d.as_array()) {
                if let Some(model) = models.first() {
                    let id = model.get("id").and_then(|v| v.as_str()).unwrap_or("unknown");
                    println!("[BRIDGE] LM Studio model: {}", id);
                }
            }
        }
        Err(e) => {
            eprintln!("[BRIDGE] Cannot reach LM Studio at localhost:1234: {}", e);
            eprintln!("[BRIDGE] Start LM Studio and load a model first.");
            std::process::exit(1);
        }
    }

    // Connect to Halcyon
    let (mut ws, _) = connect(HALCYON_WS).expect("Failed to connect to Halcyon agent server");
    println!("[BRIDGE] Connected to Halcyon");

    if let MaybeTlsStream::Plain(stream) = ws.get_ref() {
        let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    }

    // Conversation history for stateful LLM interaction
    let mut messages: Vec<serde_json::Value> = vec![
        serde_json::json!({"role": "system", "content": SYSTEM_PROMPT}),
    ];

    // Give the UI a moment to initialize
    std::thread::sleep(Duration::from_secs(1));

    // Initial prompt — tell the model to start
    messages.push(serde_json::json!({
        "role": "user",
        "content": "The application is ready. Begin your task. Send your first action."
    }));

    println!("[BRIDGE] Sending initial prompt to LLM...");

    loop {
        // Call LLM
        let action_text = match call_llm(&messages) {
            Some(text) => text,
            None => {
                eprintln!("[BRIDGE] LLM returned no response. Stopping.");
                break;
            }
        };

        println!("[BRIDGE] LLM says: {}", action_text.trim());

        // Add assistant response to history
        messages.push(serde_json::json!({
            "role": "assistant",
            "content": action_text.trim()
        }));

        // Try to parse as an agent action and send to Halcyon
        let trimmed = action_text.trim();
        // Strip markdown code fences if present
        let json_str = if trimmed.starts_with("```") {
            trimmed
                .trim_start_matches("```json")
                .trim_start_matches("```")
                .trim_end_matches("```")
                .trim()
        } else {
            trimmed
        };

        if json_str.starts_with('{') {
            println!("[BRIDGE] Sending action to Halcyon: {}", json_str);
            if ws.send(Message::Text(json_str.to_string().into())).is_err() {
                eprintln!("[BRIDGE] Halcyon connection lost.");
                break;
            }
        } else {
            println!("[BRIDGE] Not a JSON action, skipping: {}", json_str);
        }

        // Wait for UI to process the action
        std::thread::sleep(Duration::from_millis(500));

        // Collect events from Halcyon
        let mut events = Vec::new();
        let drain_deadline = std::time::Instant::now() + Duration::from_millis(300);
        while std::time::Instant::now() < drain_deadline {
            match ws.read() {
                Ok(Message::Text(text)) => {
                    // Filter noise
                    if !text.contains("FrameRendered") {
                        events.push(text.to_string());
                    }
                }
                Ok(Message::Close(_)) => {
                    println!("[BRIDGE] Halcyon closed connection.");
                    return;
                }
                Err(tungstenite::Error::Io(ref e))
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut => {
                    break; // No more events right now
                }
                Err(_) => break,
                _ => {}
            }
        }

        if events.is_empty() {
            // No events — tell the model
            messages.push(serde_json::json!({
                "role": "user",
                "content": "No events received. The action may not have had a visible effect. Continue with your next action."
            }));
        } else {
            // Send events to LLM as context
            let event_summary = events.join("\n");
            println!("[BRIDGE] {} events received, forwarding to LLM", events.len());
            messages.push(serde_json::json!({
                "role": "user",
                "content": format!("Events from UI:\n{}", event_summary)
            }));
        }

        // Simple stop condition: after 20 exchanges, stop
        if messages.len() > 42 {
            println!("[BRIDGE] Reached exchange limit. Stopping.");
            break;
        }
    }

    println!("[BRIDGE] Done.");
    let _ = ws.close(None);
}

/// Call LM Studio's OpenAI-compatible chat completions API.
/// Returns the assistant's response text, or None on error.
fn call_llm(messages: &[serde_json::Value]) -> Option<String> {
    let body = serde_json::json!({
        "messages": messages,
        "temperature": 0.1,
        "max_tokens": 200,
        "stream": false,
    });

    match ureq::post(LM_STUDIO_URL)
        .header("Content-Type", "application/json")
        .send_json(&body)
    {
        Ok(mut resp) => {
            let json: serde_json::Value = resp.body_mut().read_json().ok()?;
            json.get("choices")?
                .get(0)?
                .get("message")?
                .get("content")?
                .as_str()
                .map(|s| s.to_string())
        }
        Err(e) => {
            eprintln!("[BRIDGE] LLM API error: {}", e);
            None
        }
    }
}
