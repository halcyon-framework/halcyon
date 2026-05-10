//! Concrete Dispatcher implementation for Tower.
//!
//! Sends Instructions as AgentAction JSON over a WebSocket
//! connection to the Wireframe, reads the response.

use crate::agent::orchestrator::{
    error::DirectiveError, instruction::Instruction, operation::Dispatcher,
};
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tungstenite::Message;
use tungstenite::stream::MaybeTlsStream;

type SharedWs = Arc<Mutex<tungstenite::WebSocket<MaybeTlsStream<std::net::TcpStream>>>>;

/// Dispatcher that sends Instructions over a WebSocket to the Wireframe.
pub struct WsDispatcher {
    ws: SharedWs,
    timeout_ms: u64,
}

impl WsDispatcher {
    pub fn new(ws: SharedWs, timeout_ms: u64) -> Self {
        Self { ws, timeout_ms }
    }
}

impl Dispatcher for WsDispatcher {
    fn dispatch(&self, instruction: &Instruction) -> Result<Value, DirectiveError> {
        let json_str = instruction_to_json(instruction);

        let mut ws = self
            .ws
            .lock()
            .map_err(|_| DirectiveError::OperationFailed {
                details: "WebSocket lock poisoned".into(),
            })?;

        // Send the action
        ws.send(Message::Text(json_str.into()))
            .map_err(|e| DirectiveError::OperationFailed {
                details: format!("WebSocket send failed: {}", e),
            })?;

        // Read until CompositionResult or AssemblyResult arrives
        let deadline = std::time::Instant::now() + Duration::from_millis(self.timeout_ms);
        while std::time::Instant::now() < deadline {
            match ws.read() {
                Ok(Message::Text(text)) => {
                    // Fast check: does this contain a result kind?
                    if !text.contains("CompositionResult") && !text.contains("AssemblyResult") {
                        continue; // Skip non-result events (diffs, input events, etc.)
                    }

                    let parsed: Value = match serde_json::from_str(&text) {
                        Ok(v) => v,
                        Err(_) => continue,
                    };

                    // Check for CompositionResult or AssemblyResult
                    if parsed.pointer("/kind/CompositionResult").is_some()
                        || parsed.pointer("/kind/AssemblyResult").is_some()
                    {
                        return Ok(parsed);
                    }
                }
                Ok(Message::Close(_)) => {
                    return Err(DirectiveError::OperationFailed {
                        details: "WebSocket closed by peer".into(),
                    });
                }
                Err(tungstenite::Error::Io(ref e))
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    continue;
                }
                Err(e) => {
                    return Err(DirectiveError::OperationFailed {
                        details: format!("WebSocket read error: {}", e),
                    });
                }
                _ => {}
            }
        }

        Err(DirectiveError::OperationFailed {
            details: "Timeout waiting for composition result".into(),
        })
    }
}

/// Convert an Instruction to AgentAction JSON.
fn instruction_to_json(instruction: &Instruction) -> String {
    let value: Value = match instruction {
        Instruction::AddWidget {
            parent_id,
            widget_type,
            config,
            hint,
        } => {
            let mut obj = serde_json::json!({
                "AddWidget": {
                    "parent_id": parent_id,
                    "widget_type": widget_type,
                    "config": config,
                }
            });
            if let Some(h) = hint {
                obj["AddWidget"]["hint"] = serde_json::json!(h);
            }
            obj
        }

        Instruction::RemoveWidget { widget_id } => {
            serde_json::json!({"RemoveWidget": {"widget_id": widget_id}})
        }

        Instruction::ConfigureWidget { widget_id, config } => {
            serde_json::json!({"ConfigureWidget": {"widget_id": widget_id, "config": config}})
        }

        Instruction::MoveWidget {
            widget_id,
            new_parent_id,
            index,
        } => {
            let mut obj = serde_json::json!({
                "MoveWidget": {
                    "widget_id": widget_id,
                    "new_parent_id": new_parent_id,
                }
            });
            if let Some(i) = index {
                obj["MoveWidget"]["index"] = serde_json::json!(i);
            }
            obj
        }

        Instruction::ClearChildren { widget_id } => {
            serde_json::json!({"ClearChildren": {"widget_id": widget_id}})
        }

        Instruction::SetHint { widget_id, hint } => {
            serde_json::json!({"SetHint": {"widget_id": widget_id, "hint": hint}})
        }

        Instruction::CreateTabLayout {
            parent_id,
            tabs,
            index,
        } => {
            let mut obj = serde_json::json!({
                "CreateTabLayout": {
                    "parent_id": parent_id,
                    "tabs": tabs,
                }
            });
            if let Some(i) = index {
                obj["CreateTabLayout"]["index"] = serde_json::json!(i);
            }
            obj
        }

        Instruction::CreateSplitLayout {
            parent_id,
            orientation,
            ratio,
            index,
        } => {
            let mut obj = serde_json::json!({
                "CreateSplitLayout": {
                    "parent_id": parent_id,
                    "orientation": orientation,
                }
            });
            if let Some(r) = ratio {
                obj["CreateSplitLayout"]["ratio"] = serde_json::json!(r);
            }
            if let Some(i) = index {
                obj["CreateSplitLayout"]["index"] = serde_json::json!(i);
            }
            obj
        }

        Instruction::CreateFormSection {
            parent_id,
            title,
            description,
            index,
        } => {
            let mut obj = serde_json::json!({
                "CreateFormSection": {
                    "parent_id": parent_id,
                    "title": title,
                }
            });
            if let Some(d) = description {
                obj["CreateFormSection"]["description"] = serde_json::json!(d);
            }
            if let Some(i) = index {
                obj["CreateFormSection"]["index"] = serde_json::json!(i);
            }
            obj
        }

        Instruction::CreateWindowRegion {
            parent_id,
            title,
            width,
            height,
            index,
        } => {
            let mut obj = serde_json::json!({
                "CreateWindowRegion": {
                    "parent_id": parent_id,
                    "title": title,
                }
            });
            if let Some(w) = width {
                obj["CreateWindowRegion"]["width"] = serde_json::json!(w);
            }
            if let Some(h) = height {
                obj["CreateWindowRegion"]["height"] = serde_json::json!(h);
            }
            if let Some(i) = index {
                obj["CreateWindowRegion"]["index"] = serde_json::json!(i);
            }
            obj
        }

        Instruction::Annotate { widget_id, note } => {
            serde_json::json!({"Annotate": {"widget_id": widget_id, "note": note}})
        }

        Instruction::Snapshot { name } => {
            serde_json::json!({"Snapshot": {"name": name, "format": "compact"}})
        }

        Instruction::SetWindowSize { width, height } => {
            serde_json::json!({"SetWindowSize": {"width": width, "height": height}})
        }

        Instruction::GetWindowSize => {
            serde_json::json!({"GetWindowSize": {}})
        }

        Instruction::SetResizable { resizable } => {
            serde_json::json!({"SetResizable": {"resizable": resizable}})
        }
    };

    serde_json::to_string(&value).unwrap_or_default()
}
