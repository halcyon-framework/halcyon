// SPEC-HAL-318: Tower — Agent Orchestration Daemon
//
// Bridges a running Halcyon app (via agent WebSocket) to a local LLM.
// Manages conversation state, JSON validation, retry logic, idle poke.
//
// INV-318-1: Communicates with Halcyon exclusively via agent WebSocket.
// FORBID-318-2: Validates all actions before forwarding to Halcyon.

use crate::agent::llm_client::LlmClient;
use crate::agent::orchestrator::{
    directive::Directive, dispatch::WsDispatcher, error::FailureMode, id::CompositeId,
    instruction::Instruction, operation::Operation, task::Task,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;
use tungstenite::Message;
use tungstenite::client::connect;
use tungstenite::stream::MaybeTlsStream;

/// Max total character budget for conversation history.
/// Roughly 3000-4000 tokens at ~4 chars/token.
const CONTEXT_CHAR_BUDGET: usize = 100_000;

/// Number of recent messages to keep when trimming.
/// System prompt (index 0) is always kept separately.
const CONTEXT_KEEP_RECENT: usize = 20;

/// SPEC-HAL-320 control protocol — request from external client (MCP Bridge,
/// designer, scripts) to the running Tower daemon. Line-delimited JSON.
#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
pub enum TowerCommand {
    /// Status query.
    #[serde(rename = "status")]
    Status {
        #[serde(default)]
        id: String,
    },

    /// Natural-language instruction. Tower translates to composition
    /// commands via the local LLM and dispatches to the wireframe.
    #[serde(rename = "instruct")]
    Instruct {
        #[serde(default)]
        id: String,
        text: String,
    },
}

/// SPEC-HAL-320 control protocol — response from Tower.
#[derive(Debug, Serialize)]
#[serde(tag = "type")]
pub enum TowerResponse {
    #[serde(rename = "status_response")]
    StatusResponse {
        id: String,
        model: String,
        connected: bool,
        idle: bool,
        widget_count: u32,
    },

    #[serde(rename = "response")]
    Response {
        id: String,
        status: String,
        actions_taken: u32,
        detail: String,
    },
}

/// Operating mode for the Tower daemon. Controls whether the autonomous
/// exploration loop runs, whether the playground composition loop runs, or
/// whether Tower simply parks waiting for control-channel instructions.
#[derive(Clone, Debug)]
pub enum TowerMode {
    /// Autonomous exploration of an existing UI (default — backwards
    /// compatible with SPEC-HAL-318 callers).
    Explore,
    /// No main loop; only the control-channel listener runs. tower-ctl /
    /// MCP Bridge can issue Instruct commands.
    Directed,
    /// Playground autonomous composition. Plan → compose → inspect → refine.
    Autonomous { objective: String },
    /// Playground collaborative composition. Read instruction from stdin,
    /// propose plan, ask for approval, execute.
    Collaborative,
}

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
    /// TCP control channel port (default: None = disabled).
    pub control_port: Option<u16>,
    /// Delay between actions in a Sequence (ms).
    pub sequence_delay_ms: u64,
    /// Operating mode. Default = Explore (current behavior).
    pub mode: TowerMode,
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
            control_port: Some(9318),
            sequence_delay_ms: 80,
            mode: TowerMode::Explore,
        }
    }
}

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::Mutex;

/// Shared state between the Tower main loop and the control listener.
pub(super) struct TowerState {
    pub(super) model_name: String,
    pub(super) wireframe_connected: bool,
    pub(super) processing: bool,
    pub(super) widget_count: u32,
}

impl TowerState {
    pub(super) fn new() -> Self {
        Self {
            model_name: String::new(),
            wireframe_connected: false,
            processing: false,
            widget_count: 0,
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

        let state = Arc::new(Mutex::new(TowerState::new()));

        // Verify LLM connection
        let llm = LlmClient::new(
            &self.config.llm_url,
            self.config.temperature,
            self.config.max_tokens,
        );

        let model_name = match llm.check_connection() {
            Ok(model) => {
                eprintln!("[Tower] LLM model: {}", model);
                model
            }
            Err(e) => {
                eprintln!("[Tower] {}", e);
                eprintln!("[Tower] Start LM Studio and load a model first.");
                return;
            }
        };

        if let Ok(mut s) = state.lock() {
            s.model_name = model_name.clone();
        }

        // Connect to Halcyon
        let ws_raw = match connect(&self.config.halcyon_ws) {
            Ok((conn, _)) => conn,
            Err(e) => {
                eprintln!("[Tower] Failed to connect to Halcyon: {}", e);
                return;
            }
        };
        eprintln!("[Tower] Connected to Halcyon");

        if let MaybeTlsStream::Plain(stream) = ws_raw.get_ref() {
            let _ = stream.set_read_timeout(Some(Duration::from_millis(50)));
        }

        if let Ok(mut s) = state.lock() {
            s.wireframe_connected = true;
        }

        let llm = Arc::new(llm);
        let ws: Arc<Mutex<tungstenite::WebSocket<MaybeTlsStream<std::net::TcpStream>>>> =
            Arc::new(Mutex::new(ws_raw));

        // SPEC-HAL-320: Spawn control channel listener (if configured).
        if let Some(port) = self.config.control_port {
            let state_c = state.clone();
            let llm_c = llm.clone();
            let ws_c = ws.clone();
            let system_prompt = self.config.system_prompt.clone();
            let max_tokens = self.config.max_tokens;
            let _ = thread::Builder::new()
                .name("tower-control".into())
                .spawn(move || {
                    run_control_listener(port, state_c, ws_c, llm_c, system_prompt, max_tokens);
                });
            eprintln!("[Tower] Control channel on localhost:{}", port);
        }

        // SPEC-PLAYGROUND: dispatch on mode. Explore falls through to the
        // legacy exploration loop below; the other modes run their own loop
        // and return early.
        match self.config.mode.clone() {
            TowerMode::Explore => {}
            TowerMode::Directed => {
                eprintln!("[Tower] Mode: Directed (control-channel only)");
                while !shutdown.load(Ordering::Relaxed) {
                    thread::sleep(Duration::from_millis(200));
                }
                eprintln!("[Tower] Shutting down.");
                let _ = ws.lock().map(|mut g| g.close(None));
                return;
            }
            TowerMode::Autonomous { objective } => {
                crate::agent::playground_loop::run_autonomous(
                    objective,
                    &shutdown,
                    &state,
                    &llm,
                    &ws,
                    self.config.max_exchanges,
                );
                eprintln!("[Tower] Shutting down.");
                let _ = ws.lock().map(|mut g| g.close(None));
                return;
            }
            TowerMode::Collaborative => {
                crate::agent::playground_loop::run_collaborative(&shutdown, &state, &llm, &ws);
                eprintln!("[Tower] Shutting down.");
                let _ = ws.lock().map(|mut g| g.close(None));
                return;
            }
        }

        // Conversation state
        let mut messages: Vec<Value> =
            vec![serde_json::json!({"role": "system", "content": self.config.system_prompt})];
        let mut idle_count: u32 = 0;
        let mut exchange_count: u32 = 0;

        // Let UI initialize
        thread::sleep(Duration::from_millis(500));

        // SPEC-HAL-317: Query the UI to build initial world model
        let ui_summary = {
            let mut g = ws.lock().expect("ws lock");
            self.query_ui_summary(&mut g)
        };
        eprintln!("[Tower] UI summary:\n{}", ui_summary);

        // Initial prompt
        let initial_with_context = format!(
            "{}\n\nCurrent UI state:\n{}",
            self.config.initial_prompt, ui_summary
        );
        messages.push(serde_json::json!({
            "role": "user",
            "content": initial_with_context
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

            // --- Send action(s) to Halcyon ---
            let send_ok = if action_json.contains("\"Sequence\"") {
                // Parse and send each sub-action with inter-action delays
                if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&action_json) {
                    if let Some(actions) = parsed.get("Sequence").and_then(|s| s.as_array()) {
                        let count = actions.len();
                        eprintln!("[Tower] Executing sequence of {} actions", count);
                        let mut ok = true;
                        for (i, sub_action) in actions.iter().enumerate() {
                            let sub_json = serde_json::to_string(sub_action).unwrap_or_default();
                            {
                                let mut g = ws.lock().expect("ws lock");
                                if g.send(Message::Text(sub_json.into())).is_err() {
                                    ok = false;
                                    break;
                                }
                            }
                            if i < count - 1 {
                                thread::sleep(Duration::from_millis(self.config.sequence_delay_ms));
                            }
                        }
                        ok
                    } else {
                        let mut g = ws.lock().expect("ws lock");
                        g.send(Message::Text(action_json.clone().into())).is_ok()
                    }
                } else {
                    let mut g = ws.lock().expect("ws lock");
                    g.send(Message::Text(action_json.clone().into())).is_ok()
                }
            } else {
                let mut g = ws.lock().expect("ws lock");
                g.send(Message::Text(action_json.clone().into())).is_ok()
            };

            if !send_ok {
                eprintln!("[Tower] Halcyon connection lost.");
                if let Ok(mut s) = state.lock() {
                    s.wireframe_connected = false;
                }
                break;
            }

            // --- Pipelined event collection ---
            // Grab immediate events (short window — don't wait for animations).
            // The LLM will think for ~2-3s, during which animations play and
            // more events accumulate. We drain those AFTER the LLM responds.
            thread::sleep(Duration::from_millis(50));
            let (immediate_events, focus_info) = {
                let mut g = ws.lock().expect("ws lock");
                let events = self.drain_events(&mut g);
                let focus = self
                    .query(&mut g, r#"{"query":"focus_state"}"#)
                    .map(|f| {
                        let fid = f.get("focused_widget").and_then(|v| v.as_u64());
                        let mode = f
                            .get("keyboard_mode")
                            .and_then(|v| v.as_str())
                            .unwrap_or("?");
                        format!(
                            "Focused: widget {} (mode: {})",
                            fid.map(|id| id.to_string()).unwrap_or("none".into()),
                            mode
                        )
                    })
                    .unwrap_or_default();
                (events, focus)
            };

            // Build context for LLM — immediate events + focus state
            if immediate_events.is_empty() {
                idle_count += 1;
                if idle_count >= self.config.idle_poke_threshold {
                    messages.push(serde_json::json!({
                        "role": "user",
                        "content": format!(
                            "No immediate UI response. {}. Try something different.",
                            focus_info
                        )
                    }));
                    idle_count = 0;
                } else {
                    messages.push(serde_json::json!({
                        "role": "user",
                        "content": format!(
                            "Action sent. {}. Continue.",
                            focus_info
                        )
                    }));
                }
            } else {
                idle_count = 0;
                let summary = immediate_events.join("\n");
                eprintln!("[Tower] {} events received", immediate_events.len());
                messages.push(serde_json::json!({
                    "role": "user",
                    "content": format!(
                        "Events:\n{}\n\n{}",
                        summary, focus_info
                    )
                }));
            }

            // NOTE: While the LLM is thinking (next iteration's call_with_retry),
            // animations and queued typing continue in the Halcyon app.
            // Any events generated during LLM inference will be caught by
            // the next iteration's drain_events call — they accumulate
            // in the WebSocket buffer and are not lost.

            // SPEC-HAL-318 §6.2: Trim context to prevent unbounded growth.
            trim_context(&mut messages);
        }

        eprintln!("[Tower] Shutting down.");
        let _ = ws.lock().map(|mut g| g.close(None));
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
    pub(super) fn extract_json(text: &str) -> Option<String> {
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
    pub(super) fn is_valid_action(json: &str) -> bool {
        let v: Value = match serde_json::from_str(json) {
            Ok(v) => v,
            Err(_) => return false,
        };
        // Sequence of actions
        if v.get("Sequence").and_then(|s| s.as_array()).is_some() {
            return true;
        }
        // Single action — must have exactly one known top-level key
        v.get("KeyPress").is_some()
            || v.get("TypeText").is_some()
            || v.get("Click").is_some()
            || v.get("DoubleClick").is_some()
            || v.get("Focus").is_some()
            || v.get("Scroll").is_some()
            // SPEC-HAL-319: Composition actions
            || v.get("AddWidget").is_some()
            || v.get("RemoveWidget").is_some()
            || v.get("ClearChildren").is_some()
            || v.get("MoveWidget").is_some()
            || v.get("ConfigureWidget").is_some()
            || v.get("SetHint").is_some()
            || v.get("Snapshot").is_some()
            // SPEC-HAL-321: Assembly composition actions
            || v.get("CreateTabLayout").is_some()
            || v.get("CreateSplitLayout").is_some()
            || v.get("CreateFormSection").is_some()
            || v.get("CreateWindowRegion").is_some()
            || v.get("Annotate").is_some()
            // SPEC-HAL-317: Queries
            || v.get("Query").is_some()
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

    /// Send a query via WebSocket and wait for the QueryResult response.
    fn query(
        &self,
        ws: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>,
        query_json: &str,
    ) -> Option<serde_json::Value> {
        let action = format!(r#"{{"Query":{}}}"#, query_json);
        if ws.send(Message::Text(action.into())).is_err() {
            return None;
        }

        // Read until we get a QueryResult (skip FrameRendered and other events)
        let deadline = std::time::Instant::now() + Duration::from_millis(500);
        while std::time::Instant::now() < deadline {
            match ws.read() {
                Ok(Message::Text(text)) => {
                    if text.contains("QueryResult") {
                        let parsed: serde_json::Value = serde_json::from_str(&text).ok()?;
                        return parsed
                            .get("kind")
                            .and_then(|k| k.get("QueryResult"))
                            .and_then(|qr| qr.get("data"))
                            .cloned();
                    }
                    // Other events — skip (don't lose them, but for now skip)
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
        None
    }

    /// Query visible widgets and format as a concise summary for the LLM.
    fn query_ui_summary(
        &self,
        ws: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>,
    ) -> String {
        let widgets = self.query(ws, r#"{"query":"visible_widgets"}"#);
        let focus = self.query(ws, r#"{"query":"focus_state"}"#);

        let mut summary = String::new();

        // Focus state
        if let Some(focus_data) = focus {
            let focused_id = focus_data.get("focused_widget").and_then(|v| v.as_u64());
            let mode = focus_data
                .get("keyboard_mode")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown");
            summary.push_str(&format!(
                "Focus: widget {} (mode: {})\n",
                focused_id.map(|id| id.to_string()).unwrap_or("none".into()),
                mode
            ));
        }

        // Widget list — concise, one line per widget
        if let Some(serde_json::Value::Array(widgets_arr)) = widgets {
            summary.push_str(&format!("Widgets ({}):\n", widgets_arr.len()));
            for w in &widgets_arr {
                let id = w.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
                let wtype = w.get("widget_type").and_then(|v| v.as_str()).unwrap_or("?");
                let focusable = w
                    .get("focusable")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let focused = w.get("focused").and_then(|v| v.as_bool()).unwrap_or(false);
                let hint = w.get("hint").and_then(|v| v.as_str()).unwrap_or("");
                let label = w.get("label").and_then(|v| v.as_str()).unwrap_or("");

                // Only show interactive or labeled widgets (skip structural noise)
                if focusable || !hint.is_empty() || !label.is_empty() {
                    let mut line = format!("  [{}] {} ", id, wtype);
                    if focused {
                        line.push_str("*FOCUSED* ");
                    }
                    if focusable {
                        line.push_str("(focusable) ");
                    }
                    if !label.is_empty() {
                        line.push_str(&format!("label=\"{}\" ", label));
                    }
                    if !hint.is_empty() {
                        line.push_str(&format!("hint=\"{}\" ", hint));
                    }
                    summary.push_str(line.trim_end());
                    summary.push('\n');
                }
            }
        }

        summary
    }
}

/// Trim conversation history to stay within context budget.
/// Keeps: system prompt (index 0) + last CONTEXT_KEEP_RECENT messages.
/// Drops everything in between.
fn trim_context(messages: &mut Vec<Value>) {
    let total_chars: usize = messages
        .iter()
        .map(|m| {
            m.get("content")
                .and_then(|c| c.as_str())
                .map(|s| s.len())
                .unwrap_or(0)
        })
        .sum();

    if total_chars <= CONTEXT_CHAR_BUDGET {
        return;
    }

    if messages.len() <= CONTEXT_KEEP_RECENT + 1 {
        return; // Not enough messages to trim
    }

    // Keep system prompt (index 0) + last CONTEXT_KEEP_RECENT messages
    let keep_from = messages.len() - CONTEXT_KEEP_RECENT;
    let kept_tail: Vec<Value> = messages.drain(keep_from..).collect();
    messages.truncate(1); // Keep only system prompt
    messages.extend(kept_tail);

    eprintln!(
        "[Tower] Context trimmed: {} messages, ~{} chars",
        messages.len(),
        messages
            .iter()
            .map(|m| m
                .get("content")
                .and_then(|c| c.as_str())
                .map(|s| s.len())
                .unwrap_or(0))
            .sum::<usize>()
    );
}

pub(super) type SharedWs = Arc<Mutex<tungstenite::WebSocket<MaybeTlsStream<std::net::TcpStream>>>>;

fn run_control_listener(
    port: u16,
    state: Arc<Mutex<TowerState>>,
    ws: SharedWs,
    llm: Arc<LlmClient>,
    system_prompt: String,
    max_tokens: u32,
) {
    let listener = match TcpListener::bind(format!("127.0.0.1:{}", port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[Tower] Control listener failed to bind :{}: {}", port, e);
            return;
        }
    };

    // Accept connections one at a time (control clients are short-lived).
    for stream in listener.incoming() {
        match stream {
            Ok(mut stream) => {
                let reader = match stream.try_clone() {
                    Ok(s) => BufReader::new(s),
                    Err(e) => {
                        eprintln!("[Tower] Control clone failed: {}", e);
                        continue;
                    }
                };
                for line in reader.lines() {
                    let line = match line {
                        Ok(l) => l,
                        Err(_) => break,
                    };

                    if line.trim().is_empty() {
                        continue;
                    }

                    let response = match serde_json::from_str::<TowerCommand>(&line) {
                        Ok(cmd) => handle_control_command(
                            cmd,
                            &state,
                            &ws,
                            &llm,
                            &system_prompt,
                            max_tokens,
                        ),
                        Err(e) => TowerResponse::Response {
                            id: String::new(),
                            status: "error".into(),
                            actions_taken: 0,
                            detail: format!("Invalid JSON: {}", e),
                        },
                    };

                    let json = serde_json::to_string(&response).unwrap_or_default();
                    if writeln!(stream, "{}", json).is_err() {
                        break;
                    }
                }
            }
            Err(e) => {
                eprintln!("[Tower] Control accept error: {}", e);
            }
        }
    }
}

fn handle_control_command(
    cmd: TowerCommand,
    state: &Arc<Mutex<TowerState>>,
    ws: &SharedWs,
    llm: &Arc<LlmClient>,
    system_prompt: &str,
    max_tokens: u32,
) -> TowerResponse {
    match cmd {
        TowerCommand::Status { id } => {
            let (model, connected, idle, mut widget_count) = match state.lock() {
                Ok(s) => (
                    s.model_name.clone(),
                    s.wireframe_connected,
                    !s.processing,
                    s.widget_count,
                ),
                Err(_) => (String::new(), false, true, 0),
            };

            // Refresh widget_count from wireframe if connected and idle.
            if connected && idle {
                if let Ok(mut g) = ws.lock() {
                    if let Some(data) =
                        query_blocking(&mut g, r#"{"query":"visible_widgets"}"#, 500)
                    {
                        if let Some(arr) = data.as_array() {
                            widget_count = arr.len() as u32;
                            if let Ok(mut s) = state.lock() {
                                s.widget_count = widget_count;
                            }
                        }
                    }
                }
            }

            TowerResponse::StatusResponse {
                id,
                model,
                connected,
                idle,
                widget_count,
            }
        }

        TowerCommand::Instruct { id, text } => {
            handle_instruct(id, text, state, ws, llm, system_prompt, max_tokens)
        }
    }
}

/// SPEC-HAL-320 instruction processing flow:
/// 1. Send compact Snapshot to wireframe, read tree.
/// 2. Build prompt = system_prompt + tree + instruction.
/// 3. Call LLM.
/// 4. Parse response as composition commands (single or Sequence).
/// 5. Send each command to wireframe, collect CompositionResult events.
/// 6. Return summary.
fn handle_instruct(
    id: String,
    text: String,
    state: &Arc<Mutex<TowerState>>,
    ws: &SharedWs,
    llm: &Arc<LlmClient>,
    system_prompt: &str,
    max_tokens: u32,
) -> TowerResponse {
    // Mark as processing.
    if let Ok(mut s) = state.lock() {
        s.processing = true;
    }

    let result = (|| -> Result<(u32, String), String> {
        // Edit 3: wireframe-not-connected guard.
        let connected = state.lock().map(|s| s.wireframe_connected).unwrap_or(false);
        if !connected {
            return Err("Wireframe not connected".into());
        }

        // 1. Send compact Snapshot, read response.
        let tree_text = {
            let mut g = ws.lock().map_err(|_| "WS lock poisoned".to_string())?;
            let action = r#"{"Snapshot":{"name":"ctx","format":"compact"}}"#;
            g.send(Message::Text(action.into()))
                .map_err(|e| format!("Wireframe send failed: {}", e))?;

            let data = read_event_blocking(&mut g, "BlueprintSnapshot", 3000)
                .ok_or_else(|| "Snapshot timeout — no response from wireframe".to_string())?;
            data.get("data")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_default()
        };

        // Update widget_count from tree (count newlines as a coarse proxy).
        let count = tree_text.lines().filter(|l| !l.trim().is_empty()).count() as u32;
        if let Ok(mut s) = state.lock() {
            s.widget_count = count;
        }

        // 3. Call LLM with retry (up to 3 attempts).
        let mut messages = vec![
            serde_json::json!({
                "role": "system",
                "content": COMPOSITION_SYSTEM_PROMPT
            }),
            serde_json::json!({
                "role": "user",
                "content": format!(
                    "Current UI:\n{}\n\nInstruction: {}\n\nRespond with JSON composition commands.",
                    tree_text, text
                )
            }),
        ];

        let cmd_json = {
            let mut result = None;
            for attempt in 0..3u32 {
                let response = llm
                    .chat(&messages)
                    .map_err(|e| format!("LLM call failed: {}", e))?;

                let trimmed = response.trim();
                messages.push(serde_json::json!({
                    "role": "assistant",
                    "content": trimmed
                }));

                if let Some(json) = Tower::extract_json(trimmed) {
                    if Tower::is_valid_action(&json) {
                        result = Some(json);
                        break;
                    } else {
                        eprintln!(
                            "[Tower] Instruct: invalid action schema (attempt {}): {}",
                            attempt + 1,
                            json
                        );
                        messages.push(serde_json::json!({
                            "role": "user",
                            "content": "Your response was not a valid composition command. Respond with ONLY a JSON object using AddWidget, ConfigureWidget, RemoveWidget, MoveWidget, ClearChildren, or a Sequence of these. No extra text."
                        }));
                    }
                } else if trimmed.is_empty() {
                    eprintln!("[Tower] Instruct: empty response (attempt {})", attempt + 1);
                    messages.push(serde_json::json!({
                        "role": "user",
                        "content": "You returned an empty response. Send a JSON composition command."
                    }));
                } else {
                    eprintln!(
                        "[Tower] Instruct: non-JSON response (attempt {}): {}",
                        attempt + 1,
                        trimmed
                    );
                    messages.push(serde_json::json!({
                        "role": "user",
                        "content": "Your response was not valid JSON. Respond with ONLY a raw JSON object. No markdown, no explanation, no code fences."
                    }));
                }
            }
            result.ok_or_else(|| {
                "LLM failed to produce valid composition commands after 3 attempts".to_string()
            })?
        };
        let parsed: Value = serde_json::from_str(&cmd_json)
            .map_err(|e| format!("LLM response parse error: {}", e))?;
        let cmd_list: Vec<Value> =
            if let Some(seq) = parsed.get("Sequence").and_then(|s| s.as_array()) {
                seq.clone()
            } else {
                vec![parsed.clone()]
            };

        // 5. Build orchestrator Directive from parsed commands.
        let directive_id = CompositeId::new_directive();
        let mut directive = Directive::new(
            directive_id,
            format!("instruct: {}", text),
            true, // strict_completion — stop on first failure
        );

        let mut task = Task::new(
            CompositeId::new_task(directive_id.directive_id()),
            "composition".to_string(),
            FailureMode::StopOnFirst,
        );

        let mut skipped = 0u32;
        for cmd in &cmd_list {
            if let Some(instruction) = value_to_instruction(cmd) {
                let op_id =
                    CompositeId::new_operation(directive_id.directive_id(), task.id.task_id());
                task.add_operation(Operation::new(op_id, instruction));
            } else {
                eprintln!("[Tower] Instruct: skipping unrecognized command: {}", cmd);
                skipped += 1;
            }
        }

        directive.add_task(task);

        // 6. Execute via orchestrator.
        let dispatcher = WsDispatcher::new(Arc::clone(ws), 3000);
        let result = directive.execute(&dispatcher);

        let actions_taken = result.tasks_succeeded as u32 + result.tasks_failed as u32;
        let ops_succeeded = directive
            .tasks
            .iter()
            .flat_map(|t| &t.operations)
            .filter(|op| matches!(op.state, crate::agent::orchestrator::State::Completed))
            .count() as u32;
        let ops_failed = directive
            .tasks
            .iter()
            .flat_map(|t| &t.operations)
            .filter(|op| matches!(op.state, crate::agent::orchestrator::State::Failed))
            .count() as u32;

        let detail = format!(
            "{}/{} operations succeeded{}",
            ops_succeeded,
            ops_succeeded + ops_failed,
            if skipped > 0 {
                format!(", {} commands skipped (unrecognized)", skipped)
            } else {
                String::new()
            }
        );

        let actions_taken = ops_succeeded + ops_failed;

        Ok((actions_taken, detail))
    })();

    if let Ok(mut s) = state.lock() {
        s.processing = false;
    }

    match result {
        Ok((actions_taken, detail)) => TowerResponse::Response {
            id,
            status: "ok".into(),
            actions_taken,
            detail,
        },
        Err(detail) => TowerResponse::Response {
            id,
            status: "error".into(),
            actions_taken: 0,
            detail,
        },
    }
}

/// Convert a parsed LLM command (AgentAction JSON Value) into an orchestrator Instruction.
pub(super) fn value_to_instruction(v: &Value) -> Option<Instruction> {
    if let Some(obj) = v.get("AddWidget") {
        return Some(Instruction::AddWidget {
            parent_id: obj.get("parent_id")?.as_u64()?,
            widget_type: obj.get("widget_type")?.as_str()?.to_string(),
            config: obj
                .get("config")
                .cloned()
                .unwrap_or(Value::Object(Default::default())),
            hint: obj.get("hint").and_then(|h| h.as_str()).map(String::from),
        });
    }
    if let Some(obj) = v.get("RemoveWidget") {
        return Some(Instruction::RemoveWidget {
            widget_id: obj.get("widget_id")?.as_u64()?,
        });
    }
    if let Some(obj) = v.get("ConfigureWidget") {
        return Some(Instruction::ConfigureWidget {
            widget_id: obj.get("widget_id")?.as_u64()?,
            config: obj.get("config")?.clone(),
        });
    }
    if let Some(obj) = v.get("MoveWidget") {
        return Some(Instruction::MoveWidget {
            widget_id: obj.get("widget_id")?.as_u64()?,
            new_parent_id: obj.get("new_parent_id")?.as_u64()?,
            index: obj
                .get("index")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize),
        });
    }
    if let Some(obj) = v.get("ClearChildren") {
        return Some(Instruction::ClearChildren {
            widget_id: obj.get("widget_id")?.as_u64()?,
        });
    }
    if let Some(obj) = v.get("SetHint") {
        return Some(Instruction::SetHint {
            widget_id: obj.get("widget_id")?.as_u64()?,
            hint: obj.get("hint")?.as_str()?.to_string(),
        });
    }
    if let Some(obj) = v.get("CreateTabLayout") {
        return Some(Instruction::CreateTabLayout {
            parent_id: obj.get("parent_id")?.as_u64()?,
            tabs: obj
                .get("tabs")?
                .as_array()?
                .iter()
                .filter_map(|t| t.as_str().map(String::from))
                .collect(),
            index: obj
                .get("index")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize),
        });
    }
    if let Some(obj) = v.get("CreateSplitLayout") {
        return Some(Instruction::CreateSplitLayout {
            parent_id: obj.get("parent_id")?.as_u64()?,
            orientation: obj
                .get("orientation")
                .and_then(|o| o.as_str())
                .unwrap_or("horizontal")
                .to_string(),
            ratio: obj.get("ratio").and_then(|r| r.as_f64()).map(|r| r as f32),
            index: obj
                .get("index")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize),
        });
    }
    if let Some(obj) = v.get("CreateFormSection") {
        return Some(Instruction::CreateFormSection {
            parent_id: obj.get("parent_id")?.as_u64()?,
            title: obj.get("title")?.as_str()?.to_string(),
            description: obj
                .get("description")
                .and_then(|d| d.as_str())
                .map(String::from),
            index: obj
                .get("index")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize),
        });
    }
    if let Some(obj) = v.get("CreateWindowRegion") {
        return Some(Instruction::CreateWindowRegion {
            parent_id: obj.get("parent_id")?.as_u64()?,
            title: obj.get("title")?.as_str()?.to_string(),
            width: obj.get("width").and_then(|w| w.as_f64()).map(|w| w as f32),
            height: obj.get("height").and_then(|h| h.as_f64()).map(|h| h as f32),
            index: obj
                .get("index")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize),
        });
    }
    if let Some(obj) = v.get("Annotate") {
        return Some(Instruction::Annotate {
            widget_id: obj.get("widget_id")?.as_u64()?,
            note: obj.get("note")?.as_str()?.to_string(),
        });
    }
    None
}

/// Read messages from the WebSocket until one whose `kind` contains `kind_key`
/// is found, ignoring others. Returns the inner object under `kind.<kind_key>`.
pub(super) fn read_event_blocking(
    ws: &mut tungstenite::WebSocket<MaybeTlsStream<std::net::TcpStream>>,
    kind_key: &str,
    timeout_ms: u64,
) -> Option<Value> {
    let deadline = std::time::Instant::now() + Duration::from_millis(timeout_ms);
    while std::time::Instant::now() < deadline {
        match ws.read() {
            Ok(Message::Text(text)) => {
                if !text.contains(kind_key) {
                    continue;
                }
                let parsed: Value = match serde_json::from_str(&text) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                if let Some(inner) = parsed.get("kind").and_then(|k| k.get(kind_key)) {
                    return Some(inner.clone());
                }
            }
            Ok(Message::Close(_)) => return None,
            Err(tungstenite::Error::Io(ref e))
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            Err(_) => return None,
            _ => {}
        }
    }
    None
}

/// Send a Query action and read until the QueryResult arrives. Returns the
/// `data` field of the QueryResult, or None on timeout/failure.
fn query_blocking(
    ws: &mut tungstenite::WebSocket<MaybeTlsStream<std::net::TcpStream>>,
    query_json: &str,
    timeout_ms: u64,
) -> Option<Value> {
    let action = format!(r#"{{"Query":{}}}"#, query_json);
    if ws.send(Message::Text(action.into())).is_err() {
        return None;
    }
    let inner = read_event_blocking(ws, "QueryResult", timeout_ms)?;
    inner.get("data").cloned()
}

const DEFAULT_SYSTEM_PROMPT: &str = r#"You are an autonomous agent exploring a Halcyon UI application via JSON commands.

You can send a SINGLE action or a SEQUENCE of multiple actions in one response.

Single action:
  {"KeyPress":{"key":"Tab","modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}

Sequence (multiple actions, executed in order with human-like delays):
  {"Sequence":[
    {"KeyPress":{"key":"Tab","modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}},
    {"KeyPress":{"key":{"Char":"i"},"modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}},
    {"TypeText":{"text":"hello world"}},
    {"KeyPress":{"key":"Escape","modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}
  ]}

Available actions:
  Tab:      {"KeyPress":{"key":"Tab","modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}
  Capture:  {"KeyPress":{"key":{"Char":"i"},"modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}
  Escape:   {"KeyPress":{"key":"Escape","modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}
  Enter:    {"KeyPress":{"key":"Enter","modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}
  Type:     {"TypeText":{"text":"your text"}}
  Arrows:   {"KeyPress":{"key":"Up"|"Down"|"Left"|"Right","modifiers":{...}}}
  Select all:  {"KeyPress":{"key":{"Char":"a"},"modifiers":{"ctrl":true,"shift":false,"alt":false,"meta":false}}}
  Backspace:   {"KeyPress":{"key":"Backspace","modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}
  Delete:      {"KeyPress":{"key":"Delete","modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}
  Home/End:    {"KeyPress":{"key":"Home"|"End","modifiers":{...}}}

IMPORTANT:
- Pressing {"Char":"i"} ENTERS capture mode. It does NOT type the letter 'i'.
- To type text, first enter capture mode, then use TypeText.
- To replace existing text: enter capture, Ctrl+A (select all), then TypeText.

Prefer Sequences for known multi-step workflows:
  Tab to field, type, and exit:
  {"Sequence":[
    {"KeyPress":{"key":"Tab","modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}},
    {"KeyPress":{"key":{"Char":"i"},"modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}},
    {"TypeText":{"text":"the text"}},
    {"KeyPress":{"key":"Escape","modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}
  ]}

  Replace text in focused field:
  {"Sequence":[
    {"KeyPress":{"key":{"Char":"i"},"modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}},
    {"KeyPress":{"key":{"Char":"a"},"modifiers":{"ctrl":true,"shift":false,"alt":false,"meta":false}}},
    {"TypeText":{"text":"new text"}},
    {"KeyPress":{"key":"Escape","modifiers":{"ctrl":false,"shift":false,"alt":false,"meta":false}}}
  ]}

You receive a UI summary with widget IDs, types, hints, and focus state.

CRITICAL: Respond with ONLY a raw JSON object. No markdown. No explanation."#;

pub(super) const COMPOSITION_SYSTEM_PROMPT: &str = r#"You are a UI composition agent for Halcyon. You receive the current widget tree and an instruction. You respond with JSON composition commands to modify the UI.

Available commands:

Add a widget:
  {"AddWidget":{"parent_id":2,"widget_type":"TextField","index":null,"config":{"placeholder":"Enter name"},"hint":"User's full name"}}

Configure an existing widget:
  {"ConfigureWidget":{"widget_id":15,"config":{"text":"Updated label","spacing":8.0}}}

Remove a widget:
  {"RemoveWidget":{"widget_id":15}}

Move a widget to a different parent:
  {"MoveWidget":{"widget_id":15,"new_parent_id":8,"index":0}}

Remove all children of a container:
  {"ClearChildren":{"widget_id":2}}

Multiple commands in one response:
  {"Sequence":[
    {"AddWidget":{"parent_id":2,"widget_type":"Label","index":null,"config":{"text":"Name"},"hint":null}},
    {"AddWidget":{"parent_id":2,"widget_type":"TextField","index":null,"config":{"placeholder":"Enter name"},"hint":"User name field"}}
  ]}

Available widget types:
  Layout: Flex, Container, GroupBox, ScrollArea
  Input: TextField, TextArea, ComboBox, Checkbox, Switch, Slider, SpinBox, RadioGroup, SegmentedControl, RangeSlider, TimePicker, DatePickerField, ColorPickerField
  Display: Label, AuxiliaryText, TextBlock, SectionHeader, ProgressBar, BusyIndicator, Gauge, LinearGauge, Sparkline, Divider
  Spacers: FixedSpacer, FlexSpacer
  Action: Button

Config keys by type:
  Flex: "direction" ("row"|"column"), "spacing" (number), "padding" (number)
  Label: "text" (string)
  AuxiliaryText: "text" (string)
  TextBlock: "text" (string), "font_size" (number), "align" ("left"|"center"|"right")
  SectionHeader: "text" (string), "secondary" (string, optional)
  TextField: "placeholder" (string)
  Button: "text" (string)
  GroupBox: "title" (string)
  Checkbox: "label" (string), "checked" (bool)
  Switch: "label" (string), "on" (bool)
  ComboBox: "options" (array of strings), "selected_index" (number)
  Slider: "min" (number), "max" (number), "value" (number)
  SpinBox: "min" (number), "max" (number), "step" (number), "value" (number), "label" (string)
  SegmentedControl: "options" (array of strings), "selected" (number, 0-indexed)
  RangeSlider: "min" (number), "max" (number), "low" (number), "high" (number), "label" (string)
  TimePicker: "hour" (number 0-23), "minute" (number 0-59), "show_seconds" (bool)
  DatePickerField: no config needed (opens date popup on click)
  ColorPickerField: no config needed (opens color popup on click)
  Gauge: "min" (number), "max" (number), "value" (number), "label" (string)
  LinearGauge: "min" (number), "max" (number), "value" (number), "label" (string)
  Sparkline: "data" (array of numbers)
  ProgressBar: "value" (number, 0.0-1.0)
  BusyIndicator: "label" (string, optional)
  FixedSpacer: "width" (number), "height" (number)
  Container: "width" (number), "height" (number)

Assembly actions (compound structures):
  CreateTabLayout: {"CreateTabLayout":{"parent_id":N,"tabs":["Tab1","Tab2","Tab3"]}}
    Creates a tabbed layout with SegmentedControl + N content regions.
    Returns assembly_id, tab_bar_id, content_ids (array, one per tab).
    Use content_ids as parent_id for subsequent AddWidget calls.

  CreateSplitLayout: {"CreateSplitLayout":{"parent_id":N,"orientation":"horizontal"}}
    Creates a two-panel resizable layout.
    Returns assembly_id, leading_id, trailing_id.
    orientation: "horizontal" (side-by-side) or "vertical" (top-bottom).

  CreateFormSection: {"CreateFormSection":{"parent_id":N,"title":"Network","description":"Configure connection"}}
    Creates a labeled GroupBox with content area.
    Returns assembly_id, content_id. Use content_id for form fields.

  CreateWindowRegion: {"CreateWindowRegion":{"parent_id":N,"title":"Settings","width":600,"height":400}}
    Creates a region representing a separate OS window (wireframe mode).
    Returns assembly_id, content_id.

  Annotate: {"Annotate":{"widget_id":N,"note":"This button opens Settings"}}
    Attach a design note to any widget. Visible in tree output.

Assembly examples:
  Tabbed settings panel:
    {"CreateTabLayout":{"parent_id":2,"tabs":["General","Network","Appearance"]}}
    Then populate each content_id:
    {"AddWidget":{"parent_id":CONTENT_ID_0,"widget_type":"TextField","config":{"placeholder":"Username"}}}

  Dashboard with sidebar:
    {"CreateSplitLayout":{"parent_id":2,"orientation":"horizontal"}}
    Then populate leading_id (sidebar) and trailing_id (main content).

  Form with sections:
    {"CreateFormSection":{"parent_id":2,"title":"Account","description":"Your login credentials"}}
    {"AddWidget":{"parent_id":CONTENT_ID,"widget_type":"TextField","config":{"placeholder":"Email"}}}
    {"AddWidget":{"parent_id":CONTENT_ID,"widget_type":"TextField","config":{"placeholder":"Password"}}}

CRITICAL: Respond with ONLY a raw JSON object. No markdown. No explanation. No code fences."#;
