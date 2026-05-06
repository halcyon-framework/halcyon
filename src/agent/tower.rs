// SPEC-HAL-318: Tower — Agent Orchestration Daemon
//
// Bridges a running Halcyon app (via agent WebSocket) to a local LLM.
// Manages conversation state, JSON validation, retry logic, idle poke.
//
// INV-318-1: Communicates with Halcyon exclusively via agent WebSocket.
// FORBID-318-2: Validates all actions before forwarding to Halcyon.

use crate::agent::llm_client::LlmClient;
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;
use tungstenite::Message;
use tungstenite::client::connect;
use tungstenite::stream::MaybeTlsStream;

/// Configuration for the Tower daemon.
pub struct TowerConfig {
    /// LM Studio (or compatible) API endpoint.
    pub llm_url: String,
    /// Halcyon agent WebSocket URL.
    pub halcyon_ws: String,
    /// Temperature for LLM calls.
    pub temperature: f32,
    /// Max tokens per LLM response.
    pub max_tokens: u32,
    /// Delay between actions (ms). Human-like pacing.
    pub action_delay_ms: u64,
    /// Event drain window after each action (ms).
    pub drain_window_ms: u64,
    /// Max exchanges before stopping.
    pub max_exchanges: u32,
    /// Idle poke after N consecutive empty rounds.
    pub idle_poke_threshold: u32,
    /// Max retries for malformed LLM responses per exchange.
    pub max_retries: u32,
    /// System prompt. Describes available actions and the objective.
    pub system_prompt: String,
    /// Initial user message to kick off the conversation.
    pub initial_prompt: String,
}

impl Default for TowerConfig {
    fn default() -> Self {
        Self {
            llm_url: "http://localhost:1234/v1/chat/completions".into(),
            halcyon_ws: "ws://localhost:9317".into(),
            temperature: 0.1,
            max_tokens: 200,
            action_delay_ms: 120,
            drain_window_ms: 150,
            max_exchanges: 50,
            idle_poke_threshold: 3,
            max_retries: 3,
            system_prompt: DEFAULT_SYSTEM_PROMPT.into(),
            initial_prompt: "The application is ready. Begin exploring. Send your first action."
                .into(),
        }
    }
}

/// Handle for a running Tower. Drop to shut down.
pub struct TowerHandle {
    shutdown: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}

impl TowerHandle {
    /// Signal Tower to stop after current exchange completes.
    pub fn stop(&self) {
        self.shutdown.store(true, Ordering::Relaxed);
    }

    /// Check if Tower is still running.
    pub fn is_running(&self) -> bool {
        self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }
}

impl Drop for TowerHandle {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The Tower orchestrator.
pub struct Tower {
    config: TowerConfig,
}

impl Tower {
    pub fn new(config: TowerConfig) -> Self {
        Self { config }
    }

    /// Spawn Tower on a dedicated thread. Returns a handle.
    pub fn spawn(self) -> TowerHandle {
        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_clone = shutdown.clone();

        let thread = thread::Builder::new()
            .name("halcyon-tower".into())
            .spawn(move || {
                self.run(shutdown_clone);
            })
            .expect("failed to spawn Tower thread");

        TowerHandle {
            shutdown,
            thread: Some(thread),
        }
    }

    /// Run the Tower loop. Blocks until shutdown or max exchanges.
    fn run(self, shutdown: Arc<AtomicBool>) {
        eprintln!("[Tower] Starting...");
        eprintln!("[Tower] LLM: {}", self.config.llm_url);
        eprintln!("[Tower] Halcyon: {}", self.config.halcyon_ws);

        // Verify LLM connection
        let llm = LlmClient::new(
            &self.config.llm_url,
            self.config.temperature,
            self.config.max_tokens,
        );

        match llm.check_connection() {
            Ok(model) => eprintln!("[Tower] LLM model: {}", model),
            Err(e) => {
                eprintln!("[Tower] {}", e);
                eprintln!("[Tower] Start LM Studio and load a model first.");
                return;
            }
        }

        // Connect to Halcyon
        let (mut ws, _) = match connect(&self.config.halcyon_ws) {
            Ok(conn) => conn,
            Err(e) => {
                eprintln!("[Tower] Failed to connect to Halcyon: {}", e);
                return;
            }
        };
        eprintln!("[Tower] Connected to Halcyon");

        if let MaybeTlsStream::Plain(stream) = ws.get_ref() {
            let _ = stream.set_read_timeout(Some(Duration::from_millis(50)));
        }

        // Conversation state
        let mut messages: Vec<Value> =
            vec![serde_json::json!({"role": "system", "content": self.config.system_prompt})];
        let mut idle_count: u32 = 0;
        let mut exchange_count: u32 = 0;

        // Let UI initialize
        thread::sleep(Duration::from_millis(500));

        // Initial prompt
        messages.push(serde_json::json!({
            "role": "user",
            "content": self.config.initial_prompt
        }));

        eprintln!("[Tower] Sending initial prompt to LLM...");

        while !shutdown.load(Ordering::Relaxed) {
            exchange_count += 1;
            if exchange_count > self.config.max_exchanges {
                eprintln!(
                    "[Tower] Reached exchange limit ({}). Stopping.",
                    self.config.max_exchanges
                );
                break;
            }

            // Call LLM (with retry for malformed responses)
            let action_json = match self.call_with_retry(&llm, &mut messages) {
                Some(json) => json,
                None => {
                    eprintln!(
                        "[Tower] LLM failed after {} retries. Stopping.",
                        self.config.max_retries
                    );
                    break;
                }
            };

            eprintln!("[Tower] Action: {}", action_json);

            // Send to Halcyon
            if ws.send(Message::Text(action_json.clone().into())).is_err() {
                eprintln!("[Tower] Halcyon connection lost.");
                break;
            }

            // Human-like delay
            thread::sleep(Duration::from_millis(self.config.action_delay_ms));

            // Drain events
            let events = self.drain_events(&mut ws);

            // Feed events back to LLM
            if events.is_empty() {
                idle_count += 1;
                if idle_count >= self.config.idle_poke_threshold {
                    messages.push(serde_json::json!({
                        "role": "user",
                        "content": "You've been idle for a while. Try something different — navigate to a widget you haven't tried, type a different value, or explore a new area. Send your next action."
                    }));
                    idle_count = 0;
                } else {
                    messages.push(serde_json::json!({
                        "role": "user",
                        "content": "No events received. Continue exploring. Send your next action."
                    }));
                }
            } else {
                idle_count = 0;
                let summary = events.join("\n");
                eprintln!("[Tower] {} events received", events.len());
                messages.push(serde_json::json!({
                    "role": "user",
                    "content": format!("Events from UI:\n{}", summary)
                }));
            }
        }

        eprintln!("[Tower] Shutting down.");
        let _ = ws.close(None);
    }

    /// Call the LLM, validate JSON, retry on failure.
    fn call_with_retry(&self, llm: &LlmClient, messages: &mut Vec<Value>) -> Option<String> {
        for attempt in 0..self.config.max_retries {
            let response = match llm.chat(messages) {
                Ok(text) => text,
                Err(e) => {
                    eprintln!("[Tower] LLM error: {}", e);
                    return None;
                }
            };

            let trimmed = response.trim();

            // Add to history
            messages.push(serde_json::json!({
                "role": "assistant",
                "content": trimmed
            }));

            // Extract JSON from response
            let json_str = Self::extract_json(trimmed);

            if let Some(json) = json_str {
                // FORBID-318-2: Validate it's a known action
                if Self::is_valid_action(&json) {
                    return Some(json);
                } else {
                    eprintln!(
                        "[Tower] Invalid action schema (attempt {}): {}",
                        attempt + 1,
                        json
                    );
                    messages.push(serde_json::json!({
                        "role": "user",
                        "content": "Your response was not a valid action. Respond with ONLY a JSON object matching one of the available action formats. No extra text."
                    }));
                }
            } else if trimmed.is_empty() {
                eprintln!("[Tower] Empty response (attempt {})", attempt + 1);
                messages.push(serde_json::json!({
                    "role": "user",
                    "content": "You returned an empty response. Send a JSON action."
                }));
            } else {
                eprintln!(
                    "[Tower] Non-JSON response (attempt {}): {}",
                    attempt + 1,
                    trimmed
                );
                messages.push(serde_json::json!({
                    "role": "user",
                    "content": "Your response was not valid JSON. Respond with ONLY a raw JSON object. No markdown, no explanation, no code fences."
                }));
            }
        }
        None
    }

    /// Extract JSON from a response that might have markdown fences or preamble.
    fn extract_json(text: &str) -> Option<String> {
        let text = text.trim();

        // Direct JSON
        if text.starts_with('{') && text.ends_with('}') {
            return Some(text.to_string());
        }

        // Markdown code fence
        if text.contains("```") {
            let stripped = text
                .trim_start_matches("```json")
                .trim_start_matches("```")
                .trim_end_matches("```")
                .trim();
            if stripped.starts_with('{') && stripped.ends_with('}') {
                return Some(stripped.to_string());
            }
        }

        // JSON embedded in text — find first { and last }
        if let (Some(start), Some(end)) = (text.find('{'), text.rfind('}')) {
            if start < end {
                let candidate = &text[start..=end];
                if serde_json::from_str::<Value>(candidate).is_ok() {
                    return Some(candidate.to_string());
                }
            }
        }

        None
    }

    /// Validate that a JSON string is a known AgentAction.
    fn is_valid_action(json: &str) -> bool {
        let v: Value = match serde_json::from_str(json) {
            Ok(v) => v,
            Err(_) => return false,
        };
        // Must be an object with exactly one known action key
        v.get("KeyPress").is_some()
            || v.get("TypeText").is_some()
            || v.get("Click").is_some()
            || v.get("DoubleClick").is_some()
            || v.get("Focus").is_some()
            || v.get("Scroll").is_some()
    }

    /// Drain events from the Halcyon WebSocket. Filters FrameRendered noise.
    fn drain_events(
        &self,
        ws: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>,
    ) -> Vec<String> {
        let mut events = Vec::new();
        let deadline =
            std::time::Instant::now() + Duration::from_millis(self.config.drain_window_ms);

        while std::time::Instant::now() < deadline {
            match ws.read() {
                Ok(Message::Text(text)) => {
                    if !text.contains("FrameRendered") {
                        events.push(text.to_string());
                    }
                }
                Ok(Message::Close(_)) => break,
                Err(tungstenite::Error::Io(ref e))
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    break;
                }
                Err(_) => break,
                _ => {}
            }
        }
        events
    }
}

const DEFAULT_SYSTEM_PROMPT: &str = r#"You are an autonomous agent exploring a Halcyon UI application via JSON commands.

Available actions (respond with exactly ONE JSON action, nothing else):

Navigation:
  {"KeyPress":{"key":"Tab","modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}
  {"KeyPress":{"key":{"Char":"i"},"modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}
  {"KeyPress":{"key":"Enter","modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}
  {"KeyPress":{"key":"Escape","modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}
  {"KeyPress":{"key":"Up","modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}
  {"KeyPress":{"key":"Down","modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}

Text input (only in capture mode):
  {"TypeText":{"text":"your text here"}}

Workflow: Tab to a widget → 'i' to enter capture → type or interact → Escape to exit → Tab to next.

Your mission: Explore the UI freely. Try every interactive element. Navigate between fields, type different values, test what happens. When idle, try something new.

CRITICAL: Respond with ONLY a raw JSON action object. No markdown. No explanation. No commentary."#;
