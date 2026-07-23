// SPEC-HAL-317: Agent WebSocket Server
//
// Bridges crossbeam agent channels to external agents via JSON/WebSocket.
// One dedicated thread, sync only. No async runtime.
// INV-317-3: Never blocks the render loop.

use crate::core::agent::{
    AgentAction, AgentActionSender, AgentEventReceiver, AgentQuery, DEFAULT_AGENT_FIND_LIMIT,
    MAX_AGENT_FIND_LIMIT,
};
use serde::Serialize;
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;
use tungstenite::Message;
use tungstenite::accept;

const MAX_AGENT_FILTER_BYTES: usize = 256;
const MAX_AGENT_TEXT_INPUT_BYTES: usize = 16_384;

/// Capability boundary enforced by the external Agent WebSocket server.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AgentServerProfile {
    /// Unrestricted Wireframe/Tower profile retained for Halcyon composition tools.
    #[default]
    Full,
    /// Debug-only consumer-app inspection and ordinary fused-input control.
    DevelopmentUiControl,
}

impl AgentServerProfile {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::DevelopmentUiControl => "development_ui_control",
        }
    }

    /// Authorize and normalize one action before it can enter the engine channel.
    pub fn authorize_action(self, action: &mut AgentAction) -> Result<(), AgentActionRejection> {
        if self == Self::Full {
            return Ok(());
        }

        match action {
            AgentAction::Click { .. }
            | AgentAction::DoubleClick { .. }
            | AgentAction::Focus { .. } => Ok(()),
            AgentAction::Scroll { delta_y, .. } if delta_y.is_finite() => Ok(()),
            AgentAction::Scroll { .. } => {
                Err(AgentActionRejection::invalid("scroll delta must be finite"))
            }
            AgentAction::KeyPress {
                key: crate::core::agent::KeyCode::F(number),
                ..
            } if !(1..=12).contains(number) => Err(AgentActionRejection::invalid(
                "function key must be in the F1-F12 range",
            )),
            AgentAction::KeyPress { .. } => Ok(()),
            AgentAction::TypeText { text } if text.len() <= MAX_AGENT_TEXT_INPUT_BYTES => Ok(()),
            AgentAction::TypeText { .. } => Err(AgentActionRejection::invalid(
                "text input exceeds the development profile bound",
            )),
            AgentAction::Query(query) => authorize_development_query(query),
            AgentAction::Sequence(_) => Err(AgentActionRejection::denied(
                "sequences are not admitted because the engine does not execute them atomically",
            )),
            _ => Err(AgentActionRejection::denied(
                "action is outside bounded inspection and ordinary fused input",
            )),
        }
    }
}

fn authorize_development_query(query: &mut AgentQuery) -> Result<(), AgentActionRejection> {
    match query {
        AgentQuery::FocusState | AgentQuery::WidgetState { .. } => Ok(()),
        AgentQuery::FindWidgets {
            widget_type,
            label_contains,
            limit,
        } => {
            let has_type = widget_type
                .as_ref()
                .is_some_and(|value| !value.trim().is_empty());
            let has_label = label_contains
                .as_ref()
                .is_some_and(|value| !value.trim().is_empty());
            if !has_type && !has_label {
                return Err(AgentActionRejection::invalid(
                    "find_widgets requires a widget type or label filter",
                ));
            }
            if widget_type
                .as_ref()
                .is_some_and(|value| value.len() > MAX_AGENT_FILTER_BYTES)
                || label_contains
                    .as_ref()
                    .is_some_and(|value| value.len() > MAX_AGENT_FILTER_BYTES)
            {
                return Err(AgentActionRejection::invalid(
                    "find_widgets filter exceeds the development profile bound",
                ));
            }

            let requested = limit.unwrap_or(DEFAULT_AGENT_FIND_LIMIT);
            if requested == 0 {
                return Err(AgentActionRejection::invalid(
                    "find_widgets limit must be greater than zero",
                ));
            }
            *limit = Some(requested.min(MAX_AGENT_FIND_LIMIT));
            Ok(())
        }
        AgentQuery::VisibleWidgets | AgentQuery::TabOrder | AgentQuery::WidgetTree => {
            Err(AgentActionRejection::denied(
                "unbounded structural query is not admitted by the development profile",
            ))
        }
    }
}

/// Fail-closed reason returned before an external action reaches the engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentActionRejection {
    pub code: &'static str,
    pub message: &'static str,
}

impl AgentActionRejection {
    const fn denied(message: &'static str) -> Self {
        Self {
            code: "capability_denied",
            message,
        }
    }

    const fn invalid(message: &'static str) -> Self {
        Self {
            code: "invalid_action",
            message,
        }
    }
}

/// Failure to admit an external action into the engine channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentForwardError {
    Rejected(AgentActionRejection),
    QueueUnavailable,
}

/// Apply the server profile before enqueuing an external action.
pub fn try_forward_agent_action(
    profile: AgentServerProfile,
    mut action: AgentAction,
    action_tx: &AgentActionSender,
) -> Result<&'static str, AgentForwardError> {
    profile
        .authorize_action(&mut action)
        .map_err(AgentForwardError::Rejected)?;
    let name = action_name(&action);
    action_tx
        .try_send(action)
        .map_err(|_| AgentForwardError::QueueUnavailable)?;
    Ok(name)
}

fn action_name(action: &AgentAction) -> &'static str {
    match action {
        AgentAction::Click { .. } => "Click",
        AgentAction::DoubleClick { .. } => "DoubleClick",
        AgentAction::TypeText { .. } => "TypeText",
        AgentAction::KeyPress { .. } => "KeyPress",
        AgentAction::Focus { .. } => "Focus",
        AgentAction::Scroll { .. } => "Scroll",
        AgentAction::Sequence(_) => "Sequence",
        AgentAction::AddWidget { .. } => "AddWidget",
        AgentAction::RemoveWidget { .. } => "RemoveWidget",
        AgentAction::ClearChildren { .. } => "ClearChildren",
        AgentAction::MoveWidget { .. } => "MoveWidget",
        AgentAction::ConfigureWidget { .. } => "ConfigureWidget",
        AgentAction::SetHint { .. } => "SetHint",
        AgentAction::Snapshot { .. } => "Snapshot",
        AgentAction::CreateTabLayout { .. } => "CreateTabLayout",
        AgentAction::CreateSplitLayout { .. } => "CreateSplitLayout",
        AgentAction::CreateFormSection { .. } => "CreateFormSection",
        AgentAction::CreateWindowRegion { .. } => "CreateWindowRegion",
        AgentAction::Annotate { .. } => "Annotate",
        AgentAction::SetWindowSize { .. } => "SetWindowSize",
        AgentAction::GetWindowSize {} => "GetWindowSize",
        AgentAction::SetResizable { .. } => "SetResizable",
        AgentAction::MeasureText { .. } => "MeasureText",
        AgentAction::Query(_) => "Query",
    }
}

#[derive(Serialize)]
struct AgentActionResult<'a> {
    #[serde(rename = "type")]
    message_type: &'static str,
    accepted: bool,
    action: &'a str,
    profile: &'static str,
    code: Option<&'static str>,
    message: Option<&'static str>,
}

/// Handle for the running agent server. Drop to shut down.
pub struct AgentServerHandle {
    shutdown: Arc<AtomicBool>,
    _thread: thread::JoinHandle<()>,
}

impl Drop for AgentServerHandle {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
    }
}

/// Start the agent WebSocket server on a dedicated thread.
pub fn start_agent_server(
    port: u16,
    event_rx: AgentEventReceiver,
    action_tx: AgentActionSender,
    wake_fn: Arc<dyn Fn() + Send + Sync>,
) -> AgentServerHandle {
    start_agent_server_with_profile(port, event_rx, action_tx, wake_fn, AgentServerProfile::Full)
}

/// Start an Agent WebSocket server with an explicit capability profile.
pub fn start_agent_server_with_profile(
    port: u16,
    event_rx: AgentEventReceiver,
    action_tx: AgentActionSender,
    wake_fn: Arc<dyn Fn() + Send + Sync>,
    profile: AgentServerProfile,
) -> AgentServerHandle {
    assert!(
        profile != AgentServerProfile::DevelopmentUiControl || cfg!(debug_assertions),
        "development Agent server is unavailable in release builds"
    );
    let shutdown = Arc::new(AtomicBool::new(false));
    let shutdown_clone = shutdown.clone();

    let thread = thread::Builder::new()
        .name("halcyon-agent-server".into())
        .spawn(move || {
            run_server(port, event_rx, action_tx, shutdown_clone, wake_fn, profile);
        })
        .expect("failed to spawn agent server thread");

    eprintln!(
        "[AgentServer] Listening on ws://localhost:{} ({})",
        port,
        profile.name()
    );

    AgentServerHandle {
        shutdown,
        _thread: thread,
    }
}

fn run_server(
    port: u16,
    event_rx: AgentEventReceiver,
    action_tx: AgentActionSender,
    shutdown: Arc<AtomicBool>,
    wake_fn: Arc<dyn Fn() + Send + Sync>,
    profile: AgentServerProfile,
) {
    let listener = match TcpListener::bind(format!("127.0.0.1:{}", port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[AgentServer] Failed to bind port {}: {}", port, e);
            return;
        }
    };

    listener
        .set_nonblocking(true)
        .expect("Cannot set non-blocking");

    while !shutdown.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, addr)) => {
                eprintln!("[AgentServer] Client connected: {}", addr);
                stream.set_nonblocking(false).ok();
                stream
                    .set_read_timeout(Some(Duration::from_millis(50)))
                    .ok();
                handle_client(stream, &event_rx, &action_tx, &shutdown, &wake_fn, profile);
                eprintln!("[AgentServer] Client disconnected: {}", addr);
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(50));
            }
            Err(e) => {
                eprintln!("[AgentServer] Accept error: {}", e);
                thread::sleep(Duration::from_millis(100));
            }
        }
    }

    eprintln!("[AgentServer] Shut down.");
}

fn handle_client(
    stream: std::net::TcpStream,
    event_rx: &AgentEventReceiver,
    action_tx: &AgentActionSender,
    shutdown: &Arc<AtomicBool>,
    wake_fn: &Arc<dyn Fn() + Send + Sync>,
    profile: AgentServerProfile,
) {
    let mut ws = match accept(stream) {
        Ok(ws) => ws,
        Err(e) => {
            eprintln!("[AgentServer] Handshake failed: {}", e);
            return;
        }
    };

    ws.get_ref()
        .set_read_timeout(Some(Duration::from_millis(20)))
        .ok();

    while !shutdown.load(Ordering::Relaxed) {
        // Events → client
        while let Ok(event) = event_rx.try_recv() {
            if let Ok(json) = serde_json::to_string(&event) {
                if ws.send(Message::Text(json.into())).is_err() {
                    return;
                }
            }
        }

        // Client → actions
        match ws.read() {
            Ok(Message::Text(text)) => {
                eprintln!("[AgentServer] Received: {}", &text[..text.len().min(200)]);
                match serde_json::from_str::<AgentAction>(&text) {
                    Ok(action) => {
                        let action_label = action_name(&action);
                        let result = try_forward_agent_action(profile, action, action_tx);
                        let receipt = match result {
                            Ok(action) => {
                                (wake_fn)();
                                AgentActionResult {
                                    message_type: "action_result",
                                    accepted: true,
                                    action,
                                    profile: profile.name(),
                                    code: None,
                                    message: None,
                                }
                            }
                            Err(AgentForwardError::Rejected(rejection)) => AgentActionResult {
                                message_type: "action_result",
                                accepted: false,
                                action: action_label,
                                profile: profile.name(),
                                code: Some(rejection.code),
                                message: Some(rejection.message),
                            },
                            Err(AgentForwardError::QueueUnavailable) => AgentActionResult {
                                message_type: "action_result",
                                accepted: false,
                                action: action_label,
                                profile: profile.name(),
                                code: Some("queue_unavailable"),
                                message: Some("agent action queue is full or disconnected"),
                            },
                        };
                        if let Ok(json) = serde_json::to_string(&receipt) {
                            if ws.send(Message::Text(json.into())).is_err() {
                                return;
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("[AgentServer] Parse FAILED: {}", e);
                        let err = serde_json::json!({
                            "type": "action_result",
                            "accepted": false,
                            "profile": profile.name(),
                            "code": "invalid_json",
                            "message": e.to_string(),
                        });
                        let _ = ws.send(Message::Text(err.to_string().into()));
                    }
                }
            }
            Ok(Message::Close(_)) => return,
            Ok(Message::Ping(data)) => {
                let _ = ws.send(Message::Pong(data));
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(ref e))
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                // Normal timeout, continue loop
            }
            Err(_) => return,
        }
    }
}
