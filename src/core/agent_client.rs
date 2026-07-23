// SPEC-HAL-317: bounded external Agent client for development verification.

use crate::core::agent::{AgentAction, AgentQuery, AgentWidgetInfo};
use serde_json::Value;
use std::net::TcpStream;
use std::time::{Duration, Instant};
use tungstenite::client::connect;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

type AgentSocket = WebSocket<MaybeTlsStream<TcpStream>>;

#[derive(Debug, thiserror::Error)]
pub enum AgentClientError {
    #[error("Agent WebSocket error: {0}")]
    WebSocket(#[from] tungstenite::Error),
    #[error("Agent JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Agent I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Agent server rejected {action}: {message}")]
    Rejected { action: String, message: String },
    #[error("Agent server response timed out")]
    Timeout,
}

/// Typed, context-bounded client for a development Agent server.
pub struct AgentClient {
    socket: AgentSocket,
    response_timeout: Duration,
}

impl AgentClient {
    pub fn connect(url: &str) -> Result<Self, AgentClientError> {
        let (socket, _) = connect(url)?;
        if let MaybeTlsStream::Plain(stream) = socket.get_ref() {
            stream.set_read_timeout(Some(Duration::from_millis(100)))?;
        }
        Ok(Self {
            socket,
            response_timeout: Duration::from_secs(2),
        })
    }

    pub fn with_response_timeout(mut self, timeout: Duration) -> Self {
        self.response_timeout = timeout;
        self
    }

    /// Queue one profile-admitted action. Acceptance does not bypass normal
    /// widget routing or guarantee that the target widget handles the input.
    pub fn perform(&mut self, action: AgentAction) -> Result<(), AgentClientError> {
        self.send_action(&action)?;
        self.wait_for_acceptance()
    }

    pub fn query(&mut self, query: AgentQuery) -> Result<Value, AgentClientError> {
        self.send_action(&AgentAction::Query(query))?;
        self.wait_for_acceptance()?;
        self.wait_for_query_result()
    }

    pub fn find_widgets(
        &mut self,
        widget_type: Option<String>,
        label_contains: Option<String>,
        limit: usize,
    ) -> Result<Vec<AgentWidgetInfo>, AgentClientError> {
        let data = self.query(AgentQuery::FindWidgets {
            widget_type,
            label_contains,
            limit: Some(limit),
        })?;
        Ok(serde_json::from_value(data)?)
    }

    pub fn widget_state(&mut self, widget_id: u64) -> Result<Value, AgentClientError> {
        self.query(AgentQuery::WidgetState { widget_id })
    }

    pub fn focus_state(&mut self) -> Result<Value, AgentClientError> {
        self.query(AgentQuery::FocusState)
    }

    fn send_action(&mut self, action: &AgentAction) -> Result<(), AgentClientError> {
        let json = serde_json::to_string(action)?;
        self.socket.send(Message::Text(json.into()))?;
        Ok(())
    }

    fn wait_for_acceptance(&mut self) -> Result<(), AgentClientError> {
        let deadline = Instant::now() + self.response_timeout;
        loop {
            let value = self.read_json(deadline)?;
            if value.get("type").and_then(Value::as_str) != Some("action_result") {
                continue;
            }
            if value
                .get("accepted")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                return Ok(());
            }
            return Err(AgentClientError::Rejected {
                action: value
                    .get("action")
                    .and_then(Value::as_str)
                    .unwrap_or("action")
                    .to_string(),
                message: value
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("request rejected")
                    .to_string(),
            });
        }
    }

    fn wait_for_query_result(&mut self) -> Result<Value, AgentClientError> {
        let deadline = Instant::now() + self.response_timeout;
        loop {
            let value = self.read_json(deadline)?;
            if let Some(data) = value
                .get("kind")
                .and_then(|kind| kind.get("QueryResult"))
                .and_then(|result| result.get("data"))
            {
                return Ok(data.clone());
            }
        }
    }

    fn read_json(&mut self, deadline: Instant) -> Result<Value, AgentClientError> {
        loop {
            if Instant::now() >= deadline {
                return Err(AgentClientError::Timeout);
            }
            match self.socket.read() {
                Ok(Message::Text(text)) => return Ok(serde_json::from_str(&text)?),
                Ok(Message::Ping(data)) => self.socket.send(Message::Pong(data))?,
                Ok(Message::Close(_)) => {
                    return Err(AgentClientError::WebSocket(
                        tungstenite::Error::ConnectionClosed,
                    ));
                }
                Ok(_) => {}
                Err(tungstenite::Error::Io(error))
                    if error.kind() == std::io::ErrorKind::WouldBlock
                        || error.kind() == std::io::ErrorKind::TimedOut => {}
                Err(error) => return Err(AgentClientError::WebSocket(error)),
            }
        }
    }
}
