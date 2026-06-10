// SPEC-HAL-320: Halcyon MCP Bridge
//
// Speaks MCP (Model Context Protocol) over stdio (JSON-RPC 2.0 with
// Content-Length framing). Internally bridges to:
//   - Tower TCP control channel (default: localhost:9318)
//   - Wireframe WebSocket agent server (default: ws://127.0.0.1:9317)
//
// Phase 1 tools:
//   - halcyon_status         — Tower + Wireframe connection status
//   - halcyon_view_tree      — compact tree of current Wireframe UI
//   - halcyon_add_widget     — add widget via composition action
//   - halcyon_configure_widget — update widget config
//   - halcyon_instruct_agent — natural-language instruction to Tower
//
// All diagnostic output goes to stderr. stdout is reserved for MCP
// protocol messages exclusively.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::time::Duration;

use serde_json::{Value, json};
use tungstenite::Message;
use tungstenite::client::connect;
use tungstenite::stream::MaybeTlsStream;

// ---------- MCP transport (newline-delimited JSON) -----------------------

fn read_message<R: BufRead>(reader: &mut R) -> Option<Value> {
    let mut line = String::new();
    let n = reader.read_line(&mut line).ok()?;
    if n == 0 {
        return None; // EOF
    }
    serde_json::from_str::<Value>(line.trim()).ok()
}

fn write_message<W: Write>(writer: &mut W, msg: &Value) {
    let body = serde_json::to_string(msg).expect("serialize MCP message");
    let _ = writer.write_all(body.as_bytes());
    let _ = writer.write_all(b"\n");
    let _ = writer.flush();
}

// ---------- Tool registry -----------------------------------------------

fn tool_definitions() -> Value {
    json!({
        "tools": [
            {
                "name": "halcyon_status",
                "description": "Query Tower agent and Wireframe connection status. Returns model name, connection state, widget count.",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
                }
            },
            {
                "name": "halcyon_view_tree",
                "description": "Get compact tree representation of the current Wireframe UI.",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
                }
            },
            {
                "name": "halcyon_add_widget",
                "description": "Add a widget to the Wireframe. Sends an AddWidget composition action.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "parent_id": { "type": "number" },
                        "widget_type": { "type": "string" },
                        "config": { "type": "object" }
                    },
                    "required": ["parent_id", "widget_type"]
                }
            },
            {
                "name": "halcyon_configure_widget",
                "description": "Update widget configuration. Sends a ConfigureWidget composition action.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "widget_id": { "type": "number" },
                        "config": { "type": "object" }
                    },
                    "required": ["widget_id", "config"]
                }
            },
            {
                "name": "halcyon_instruct_agent",
                "description": "Send a natural language instruction to Tower. Tower translates via local LLM and executes composition commands.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "instruction": { "type": "string" }
                    },
                    "required": ["instruction"]
                }
            },
            {
                "name": "halcyon_remove_widget",
                "description": "Remove a widget and its subtree from the Wireframe.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "widget_id": { "type": "number" }
                    },
                    "required": ["widget_id"]
                }
            },
            {
                "name": "halcyon_move_widget",
                "description": "Reparent a widget under a different parent at a specified index.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "widget_id": { "type": "number" },
                        "new_parent_id": { "type": "number" },
                        "index": { "type": "number" }
                    },
                    "required": ["widget_id", "new_parent_id"]
                }
            },
            {
                "name": "halcyon_clear_children",
                "description": "Remove all children of a container widget. Useful for resetting a section.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "widget_id": { "type": "number" }
                    },
                    "required": ["widget_id"]
                }
            },
            {
                "name": "halcyon_widget_catalog",
                "description": "List all available widget types with config keys. Call once to learn the composition vocabulary.",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
                }
            },
            {
                "name": "halcyon_set_window_size",
                "description": "Set the wireframe window dimensions.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "width": { "type": "number", "description": "Window width in logical pixels" },
                        "height": { "type": "number", "description": "Window height in logical pixels" }
                    },
                    "required": ["width", "height"]
                }
            },
            {
                "name": "halcyon_get_window_size",
                "description": "Get the current wireframe window dimensions.",
                "inputSchema": {
                    "type": "object",
                    "properties": {}
                }
            },
            {
                "name": "halcyon_measure_text",
                "description": "Measure text width and height at the theme font size. Use to compute minimum widget widths from content (e.g., widest ComboBox option).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "text": {
                            "type": "string",
                            "description": "Text to measure"
                        },
                        "size": {
                            "type": "number",
                            "description": "Optional font size override (default: theme font size)"
                        }
                    },
                    "required": ["text"]
                }
            },
            {
                "name": "halcyon_create_tab_layout",
                "description": "SPEC-HAL-321: Create a tabbed layout with N content regions. Returns assembly_id, tab_bar_id, content_ids.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "parent_id": { "type": "number" },
                        "tabs": { "type": "array", "items": { "type": "string" } }
                    },
                    "required": ["parent_id", "tabs"]
                }
            },
            {
                "name": "halcyon_create_split_layout",
                "description": "SPEC-HAL-321: Create a resizable two-panel layout. Returns assembly_id, leading_id, trailing_id.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "parent_id": { "type": "number" },
                        "orientation": { "type": "string", "enum": ["horizontal", "vertical"] },
                        "ratio": { "type": "number" }
                    },
                    "required": ["parent_id"]
                }
            },
            {
                "name": "halcyon_create_form_section",
                "description": "SPEC-HAL-321: Create a labeled form section (GroupBox + content area). Returns assembly_id, content_id.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "parent_id": { "type": "number" },
                        "title": { "type": "string" },
                        "description": { "type": "string" }
                    },
                    "required": ["parent_id", "title"]
                }
            },
            {
                "name": "halcyon_create_window_region",
                "description": "SPEC-HAL-321: Create a window region (wireframe placeholder for a separate OS window). Returns assembly_id, content_id.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "parent_id": { "type": "number" },
                        "title": { "type": "string" },
                        "width": { "type": "number" },
                        "height": { "type": "number" }
                    },
                    "required": ["parent_id", "title"]
                }
            },
            {
                "name": "halcyon_annotate",
                "description": "SPEC-HAL-321: Attach a design-intent annotation to a widget. Visible in tree output as [hint].",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "widget_id": { "type": "number" },
                        "note": { "type": "string" }
                    },
                    "required": ["widget_id", "note"]
                }
            },
            {
                "name": "halcyon_compose",
                "description": "Compose an entire widget tree from a declarative spec. No IDs needed — parent-child relationships are resolved from the tree structure. Returns the full ID map of created widgets. Use this instead of multiple halcyon_add_widget calls.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "parent_id": {
                            "type": "number",
                            "description": "Root parent to attach the tree to (usually 3 for wireframe root)"
                        },
                        "children": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "widget_type": { "type": "string" },
                                    "config": { "type": "object" },
                                    "hint": { "type": "string" },
                                    "children": {
                                        "type": "array",
                                        "description": "Nested children (recursive)"
                                    }
                                },
                                "required": ["widget_type"]
                            }
                        }
                    },
                    "required": ["parent_id", "children"]
                }
            }
        ]
    })
}

// ---------- Tool result helpers -----------------------------------------

fn ok_text(text: impl Into<String>) -> Value {
    json!({
        "content": [{ "type": "text", "text": text.into() }],
        "isError": false
    })
}

fn err_text(text: impl Into<String>) -> Value {
    json!({
        "content": [{ "type": "text", "text": text.into() }],
        "isError": true
    })
}

// ---------- Tower TCP helpers -------------------------------------------

fn tower_call(port: u16, request: &str, read_timeout: Duration) -> Result<String, String> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .map_err(|e| format!("Tower not reachable on port {}: {}", port, e))?;
    stream
        .set_read_timeout(Some(read_timeout))
        .map_err(|e| format!("set_read_timeout: {}", e))?;
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| format!("set_write_timeout: {}", e))?;

    let mut line = String::new();
    line.push_str(request);
    if !line.ends_with('\n') {
        line.push('\n');
    }
    stream
        .write_all(line.as_bytes())
        .map_err(|e| format!("Tower write failed: {}", e))?;
    stream
        .flush()
        .map_err(|e| format!("Tower flush failed: {}", e))?;

    let mut reader = BufReader::new(stream);
    let mut response = String::new();
    reader
        .read_line(&mut response)
        .map_err(|e| format!("Tower read failed: {}", e))?;
    Ok(response.trim().to_string())
}

// ---------- Wireframe WebSocket helpers ------------------------------------

type WireframeWs = tungstenite::WebSocket<MaybeTlsStream<std::net::TcpStream>>;

fn wireframe_connect(url: &str) -> Result<WireframeWs, String> {
    let (ws, _resp) =
        connect(url).map_err(|e| format!("Wireframe not reachable on {}: {}", url, e))?;
    if let MaybeTlsStream::Plain(stream) = ws.get_ref() {
        let _ = stream.set_read_timeout(Some(Duration::from_millis(100)));
    }
    Ok(ws)
}

fn wireframe_send(ws: &mut WireframeWs, action: &str) -> Result<(), String> {
    ws.send(Message::Text(action.into()))
        .map_err(|e| format!("Wireframe send failed: {}", e))
}

fn wireframe_read_until(
    ws: &mut WireframeWs,
    needle: &str,
    timeout: Duration,
) -> Result<Value, String> {
    let deadline = std::time::Instant::now() + timeout;
    while std::time::Instant::now() < deadline {
        match ws.read() {
            Ok(Message::Text(text)) => {
                if text.contains(needle) {
                    return serde_json::from_str::<Value>(&text)
                        .map_err(|e| format!("Wireframe response parse error: {}", e));
                }
            }
            Ok(Message::Close(_)) => return Err("Wireframe closed connection".into()),
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            Err(e) => return Err(format!("Wireframe read failed: {}", e)),
        }
    }
    Err(format!("Timeout waiting for {} from Wireframe", needle))
}

fn send_and_read(wireframe_ws: &str, action_str: &str, expected_event: &str) -> Value {
    let mut ws = match wireframe_connect(wireframe_ws) {
        Ok(w) => w,
        Err(e) => return err_text(e),
    };
    if let Err(e) = wireframe_send(&mut ws, action_str) {
        return err_text(e);
    }
    let response = match wireframe_read_until(&mut ws, expected_event, Duration::from_secs(5)) {
        Ok(v) => v,
        Err(e) => return err_text(e),
    };
    ok_text(response.to_string())
}

// ---------- Tool handlers -----------------------------------------------

fn handle_status(tower_port: u16) -> Value {
    match tower_call(
        tower_port,
        r#"{"type":"status","id":"mcp-1"}"#,
        Duration::from_secs(5),
    ) {
        Ok(line) => ok_text(line),
        Err(e) => {
            let body = json!({ "connected": false, "error": e });
            ok_text(body.to_string())
        }
    }
}

fn handle_view_tree(wireframe_ws: &str) -> Value {
    let mut ws = match wireframe_connect(wireframe_ws) {
        Ok(w) => w,
        Err(e) => return err_text(e),
    };
    let action = r#"{"Snapshot":{"name":"mcp","format":"compact"}}"#;
    if let Err(e) = wireframe_send(&mut ws, action) {
        return err_text(e);
    }
    let response = match wireframe_read_until(&mut ws, "BlueprintSnapshot", Duration::from_secs(5))
    {
        Ok(v) => v,
        Err(e) => return err_text(e),
    };
    let _ = ws.close(None);
    let tree = response
        .pointer("/kind/BlueprintSnapshot/data")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    ok_text(tree)
}

fn handle_add_widget(wireframe_ws: &str, args: &Value) -> Value {
    let parent_id = match args.get("parent_id").and_then(|v| v.as_u64()) {
        Some(n) => n,
        None => return err_text("missing or invalid parent_id"),
    };
    let widget_type = match args.get("widget_type").and_then(|v| v.as_str()) {
        Some(s) => s.to_string(),
        None => return err_text("missing or invalid widget_type"),
    };
    let config = args.get("config").cloned().unwrap_or_else(|| json!({}));

    let action = json!({
        "AddWidget": {
            "parent_id": parent_id,
            "widget_type": widget_type,
            "index": null,
            "config": config,
            "hint": null
        }
    });
    send_and_read(wireframe_ws, &action.to_string(), "CompositionResult")
}

fn handle_configure_widget(wireframe_ws: &str, args: &Value) -> Value {
    let widget_id = match args.get("widget_id").and_then(|v| v.as_u64()) {
        Some(n) => n,
        None => return err_text("missing or invalid widget_id"),
    };
    let config = match args.get("config") {
        Some(v) => v.clone(),
        None => return err_text("missing config"),
    };

    let action = json!({
        "ConfigureWidget": {
            "widget_id": widget_id,
            "config": config
        }
    });
    send_and_read(wireframe_ws, &action.to_string(), "CompositionResult")
}

fn handle_instruct_agent(tower_port: u16, args: &Value) -> Value {
    let instruction = match args.get("instruction").and_then(|v| v.as_str()) {
        Some(s) => s.to_string(),
        None => return err_text("missing or invalid instruction"),
    };

    let request = json!({
        "type": "instruct",
        "id": "mcp-inst",
        "text": instruction
    });
    let req_str = request.to_string();

    match tower_call(tower_port, &req_str, Duration::from_secs(30)) {
        Ok(line) => {
            // Extract `detail` if present, else return raw line.
            if let Ok(parsed) = serde_json::from_str::<Value>(&line) {
                if let Some(detail) = parsed.get("detail").and_then(|v| v.as_str()) {
                    return ok_text(detail.to_string());
                }
            }
            ok_text(line)
        }
        Err(e) => err_text(e),
    }
}

fn handle_remove_widget(wireframe_ws: &str, args: &Value) -> Value {
    let widget_id = args.get("widget_id").and_then(|v| v.as_u64()).unwrap_or(0);

    let action = json!({"RemoveWidget": {"widget_id": widget_id}});
    let action_str = action.to_string();

    let mut ws = match wireframe_connect(wireframe_ws) {
        Ok(w) => w,
        Err(e) => return err_text(e),
    };
    if let Err(e) = wireframe_send(&mut ws, &action_str) {
        return err_text(e);
    }
    let response = match wireframe_read_until(&mut ws, "CompositionResult", Duration::from_secs(2))
    {
        Ok(v) => v,
        Err(e) => return err_text(e),
    };
    let _ = ws.close(None);

    let success = response
        .get("success")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let message = response
        .get("message")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if success {
        ok_text(format!("Removed widget {}: {}", widget_id, message))
    } else {
        err_text(format!(
            "Failed to remove widget {}: {}",
            widget_id, message
        ))
    }
}

fn handle_move_widget(wireframe_ws: &str, args: &Value) -> Value {
    let widget_id = args.get("widget_id").and_then(|v| v.as_u64()).unwrap_or(0);
    let new_parent_id = args
        .get("new_parent_id")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let index = args
        .get("index")
        .and_then(|v| v.as_u64())
        .map(|i| i as usize);

    let action = json!({"MoveWidget": {
        "widget_id": widget_id,
        "new_parent_id": new_parent_id,
        "index": index
    }});
    let action_str = action.to_string();

    let mut ws = match wireframe_connect(wireframe_ws) {
        Ok(w) => w,
        Err(e) => return err_text(e),
    };
    if let Err(e) = wireframe_send(&mut ws, &action_str) {
        return err_text(e);
    }
    let response = match wireframe_read_until(&mut ws, "CompositionResult", Duration::from_secs(2))
    {
        Ok(v) => v,
        Err(e) => return err_text(e),
    };
    let _ = ws.close(None);

    let success = response
        .get("success")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let message = response
        .get("message")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if success {
        ok_text(format!("Moved widget {}: {}", widget_id, message))
    } else {
        err_text(format!("Failed to move widget {}: {}", widget_id, message))
    }
}

fn handle_clear_children(wireframe_ws: &str, args: &Value) -> Value {
    let widget_id = args.get("widget_id").and_then(|v| v.as_u64()).unwrap_or(0);

    let action = json!({"ClearChildren": {"widget_id": widget_id}});
    let action_str = action.to_string();

    let mut ws = match wireframe_connect(wireframe_ws) {
        Ok(w) => w,
        Err(e) => return err_text(e),
    };
    if let Err(e) = wireframe_send(&mut ws, &action_str) {
        return err_text(e);
    }
    let response = match wireframe_read_until(&mut ws, "CompositionResult", Duration::from_secs(2))
    {
        Ok(v) => v,
        Err(e) => return err_text(e),
    };
    let _ = ws.close(None);

    let success = response
        .get("success")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let message = response
        .get("message")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if success {
        ok_text(format!(
            "Cleared children of widget {}: {}",
            widget_id, message
        ))
    } else {
        err_text(format!("Failed to clear children: {}", message))
    }
}

// ---------- Widget catalog ----------------------------------------------

const WIDGET_CATALOG: &str = r#"HALCYON WIDGET CATALOG (30 types)

LAYOUT
  Flex         — direction ("row"|"column"), spacing (px), padding (px)
  Container    — width (px), height (px)
  GroupBox     — title (string)
  Card         — title (string), radius (px, default 2)
  ScrollArea   — (no config)

INPUT
  Button              — text (string)
  TextField           — placeholder (string)
  TextArea            — (no config)
  ComboBox            — options ([strings]), selected_index (number)
  Checkbox            — label (string), checked (bool)
  Switch              — label (string), on (bool)
  Slider              — min, max, value (numbers)
  SpinBox             — min, max, step, value (numbers), label (string)
  RadioGroup          — (no config)
  SegmentedControl    — options ([strings]), selected (0-indexed)
  RangeSlider         — min, max, low, high (numbers), label (string)
  TimePicker          — hour (0-23), minute (0-59), show_seconds (bool)
  DatePickerField     — (no config)
  ColorPickerField    — (no config)

DISPLAY
  Label          — text (string)
  AuxiliaryText  — text (string)
  TextBlock      — text (string), font_size (px), align ("left"|"center"|"right")
  SectionHeader  — text (string), secondary (string)
  ProgressBar    — value (0.0-1.0)
  BusyIndicator  — label (string)
  Gauge          — min, max, value (numbers), label (string)
  LinearGauge    — min, max, value (numbers), label (string)
  Sparkline      — data ([numbers])
  Divider        — (no config)

SPACERS
  FixedSpacer  — width (px), height (px)
  FlexSpacer   — (no config)

ASSEMBLIES (SPEC-HAL-321)
  CreateTabLayout      — parent_id, tabs ([strings])
  CreateSplitLayout    — parent_id, orientation ("horizontal"|"vertical"), ratio (0.0-1.0)
  CreateFormSection    — parent_id, title, description
  CreateWindowRegion   — parent_id, title, width, height
  Annotate             — widget_id, note
"#;

fn handle_set_window_size(wireframe_ws: &str, args: &Value) -> Value {
    let width = args.get("width").and_then(|v| v.as_f64()).unwrap_or(800.0);
    let height = args.get("height").and_then(|v| v.as_f64()).unwrap_or(600.0);

    let action = json!({"SetWindowSize": {"width": width, "height": height}});
    let action_str = action.to_string();

    let mut ws = match wireframe_connect(wireframe_ws) {
        Ok(w) => w,
        Err(e) => return err_text(e),
    };
    if let Err(e) = wireframe_send(&mut ws, &action_str) {
        return err_text(e);
    }
    let response = match wireframe_read_until(&mut ws, "CompositionResult", Duration::from_secs(2))
    {
        Ok(v) => v,
        Err(e) => return err_text(e),
    };
    let _ = ws.close(None);

    let success = response
        .pointer("/kind/CompositionResult/success")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let message = response
        .pointer("/kind/CompositionResult/message")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if success {
        ok_text(format!(
            "Window resized to {}x{}: {}",
            width, height, message
        ))
    } else {
        err_text(format!("Failed to resize window: {}", message))
    }
}

fn handle_get_window_size(wireframe_ws: &str) -> Value {
    let action = json!({"GetWindowSize": {}});
    let action_str = action.to_string();

    let mut ws = match wireframe_connect(wireframe_ws) {
        Ok(w) => w,
        Err(e) => return err_text(e),
    };
    if let Err(e) = wireframe_send(&mut ws, &action_str) {
        return err_text(e);
    }
    let response = match wireframe_read_until(&mut ws, "CompositionResult", Duration::from_secs(2))
    {
        Ok(v) => v,
        Err(e) => return err_text(e),
    };
    let _ = ws.close(None);

    let success = response
        .pointer("/kind/CompositionResult/success")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let message = response
        .pointer("/kind/CompositionResult/message")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if success {
        ok_text(message.to_string())
    } else {
        err_text(format!("Failed to get window size: {}", message))
    }
}

fn handle_widget_catalog() -> Value {
    ok_text(WIDGET_CATALOG)
}

fn handle_measure_text(wireframe_ws: &str, args: &Value) -> Value {
    let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("");
    let size = args.get("size").and_then(|v| v.as_f64());

    let mut action = json!({"MeasureText": {"text": text}});
    if let Some(s) = size {
        action["MeasureText"]["size"] = json!(s);
    }

    let action_str = action.to_string();
    let mut ws = match wireframe_connect(wireframe_ws) {
        Ok(w) => w,
        Err(e) => return err_text(e),
    };
    if let Err(e) = wireframe_send(&mut ws, &action_str) {
        return err_text(e);
    }
    let response = match wireframe_read_until(&mut ws, "CompositionResult", Duration::from_secs(2))
    {
        Ok(v) => v,
        Err(e) => return err_text(e),
    };
    let _ = ws.close(None);

    let message = response
        .pointer("/kind/CompositionResult/message")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    ok_text(message.to_string())
}

// ---------- Assembly handlers (SPEC-HAL-321) ----------------------------

fn handle_create_tab_layout(wireframe_ws: &str, args: &Value) -> Value {
    let parent_id = match args.get("parent_id").and_then(|v| v.as_u64()) {
        Some(n) => n,
        None => return err_text("missing parent_id"),
    };
    let tabs: Vec<String> = args
        .get("tabs")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    if tabs.is_empty() {
        return err_text("tabs array is empty");
    }

    let action = json!({"CreateTabLayout": {"parent_id": parent_id, "tabs": tabs}});
    send_and_read(wireframe_ws, &action.to_string(), "AssemblyResult")
}

fn handle_create_split_layout(wireframe_ws: &str, args: &Value) -> Value {
    let parent_id = match args.get("parent_id").and_then(|v| v.as_u64()) {
        Some(n) => n,
        None => return err_text("missing parent_id"),
    };
    let orientation = args
        .get("orientation")
        .and_then(|v| v.as_str())
        .unwrap_or("horizontal");
    let ratio = args.get("ratio").and_then(|v| v.as_f64()).map(|r| r as f32);

    let action = json!({"CreateSplitLayout": {
        "parent_id": parent_id,
        "orientation": orientation,
        "ratio": ratio
    }});
    send_and_read(wireframe_ws, &action.to_string(), "AssemblyResult")
}

fn handle_create_form_section(wireframe_ws: &str, args: &Value) -> Value {
    let parent_id = match args.get("parent_id").and_then(|v| v.as_u64()) {
        Some(n) => n,
        None => return err_text("missing parent_id"),
    };
    let title = args
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("Section");
    let description = args.get("description").and_then(|v| v.as_str());

    let mut action_data = json!({"parent_id": parent_id, "title": title});
    if let Some(desc) = description {
        action_data["description"] = json!(desc);
    }
    let action = json!({"CreateFormSection": action_data});
    send_and_read(wireframe_ws, &action.to_string(), "AssemblyResult")
}

fn handle_create_window_region(wireframe_ws: &str, args: &Value) -> Value {
    let parent_id = match args.get("parent_id").and_then(|v| v.as_u64()) {
        Some(n) => n,
        None => return err_text("missing parent_id"),
    };
    let title = args
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("Window");
    let width = args.get("width").and_then(|v| v.as_f64()).map(|w| w as f32);
    let height = args
        .get("height")
        .and_then(|v| v.as_f64())
        .map(|h| h as f32);

    let action = json!({"CreateWindowRegion": {
        "parent_id": parent_id,
        "title": title,
        "width": width,
        "height": height
    }});
    send_and_read(wireframe_ws, &action.to_string(), "AssemblyResult")
}

fn handle_annotate(wireframe_ws: &str, args: &Value) -> Value {
    let widget_id = match args.get("widget_id").and_then(|v| v.as_u64()) {
        Some(n) => n,
        None => return err_text("missing widget_id"),
    };
    let note = args.get("note").and_then(|v| v.as_str()).unwrap_or("");

    let action = json!({"Annotate": {"widget_id": widget_id, "note": note}});
    send_and_read(wireframe_ws, &action.to_string(), "CompositionResult")
}

fn handle_compose(wireframe_ws: &str, args: &Value) -> Value {
    let parent_id = match args.get("parent_id").and_then(|v| v.as_u64()) {
        Some(n) => n,
        None => return err_text("missing parent_id"),
    };
    let children = match args.get("children").and_then(|v| v.as_array()) {
        Some(arr) => arr.clone(),
        None => return err_text("missing children array"),
    };

    let mut ws = match wireframe_connect(wireframe_ws) {
        Ok(w) => w,
        Err(e) => return err_text(e),
    };

    let mut created: Vec<Value> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let mut refs: std::collections::HashMap<String, u64> = std::collections::HashMap::new();
    let mut composed: Vec<(u64, Value)> = Vec::new();

    compose_recursive(
        &mut ws,
        parent_id,
        &children,
        &mut created,
        &mut errors,
        &mut refs,
        &mut composed,
    );

    // Resolve "for" references: every composed widget whose config has a
    // "for" field that names a known ref gets a follow-up ConfigureWidget
    // with for_widget_id = target. Unknown refs are silently ignored.
    let mut refs_resolved: usize = 0;
    for (widget_id, spec) in &composed {
        let for_ref = spec
            .get("config")
            .and_then(|c| c.get("for"))
            .and_then(|v| v.as_str());
        let target_id = match for_ref.and_then(|name| refs.get(name)) {
            Some(id) => *id,
            None => continue,
        };
        let action = serde_json::json!({
            "ConfigureWidget": {
                "widget_id": widget_id,
                "config": { "for_widget_id": target_id }
            }
        });
        if wireframe_send(&mut ws, &action.to_string()).is_err() {
            errors.push(format!(
                "ref resolution: send failed for widget {}",
                widget_id
            ));
            continue;
        }
        match wireframe_read_until(&mut ws, "CompositionResult", Duration::from_secs(2)) {
            Ok(_) => refs_resolved += 1,
            Err(e) => errors.push(format!(
                "ref resolution: read failed for widget {}: {}",
                widget_id, e
            )),
        }
    }

    let summary = serde_json::json!({
        "widgets_created": created.len(),
        "errors": errors.len(),
        "refs_resolved": refs_resolved,
        "created": created,
        "error_details": errors,
    });

    ok_text(summary.to_string())
}

fn compose_recursive(
    ws: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>,
    parent_id: u64,
    children: &[Value],
    created: &mut Vec<Value>,
    errors: &mut Vec<String>,
    refs: &mut std::collections::HashMap<String, u64>,
    composed: &mut Vec<(u64, Value)>,
) {
    for child in children {
        let widget_type = match child.get("widget_type").and_then(|v| v.as_str()) {
            Some(t) => t,
            None => {
                errors.push("child missing widget_type".into());
                continue;
            }
        };
        let config = child
            .get("config")
            .cloned()
            .unwrap_or(Value::Object(Default::default()));
        let hint = child.get("hint").and_then(|v| v.as_str());
        let nested = child.get("children").and_then(|v| v.as_array());
        let ref_name = child.get("ref").and_then(|v| v.as_str());

        // SPEC-HAL-321: TabLayout is an assembly, not a normal widget. The
        // engine creates the tab bar + N content areas; the compose tree
        // populates each content area via tab_children: { "<label>": [...] }.
        if widget_type == "TabLayout" {
            let tabs: Vec<String> = config
                .get("tabs")
                .and_then(|t| t.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();

            let action = serde_json::json!({
                "CreateTabLayout": { "parent_id": parent_id, "tabs": tabs }
            });
            let action_str = action.to_string();
            if let Err(e) = wireframe_send(ws, &action_str) {
                errors.push(format!("send failed for TabLayout: {}", e));
                return;
            }

            match wireframe_read_until(ws, "AssemblyResult", Duration::from_secs(5)) {
                Ok(response) => {
                    let success = response
                        .pointer("/kind/AssemblyResult/success")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let assembly_id = response
                        .pointer("/kind/AssemblyResult/assembly_id")
                        .and_then(|v| v.as_u64());
                    let content_ids: Vec<u64> = response
                        .pointer("/kind/AssemblyResult/ids/content_ids")
                        .and_then(|v| v.as_array())
                        .map(|arr| arr.iter().filter_map(|id| id.as_u64()).collect())
                        .unwrap_or_default();

                    if success {
                        let entry = serde_json::json!({
                            "widget_type": "TabLayout",
                            "widget_id": assembly_id,
                            "parent_id": parent_id,
                            "content_ids": content_ids,
                        });
                        created.push(entry);

                        if let Some(id) = assembly_id {
                            composed.push((id, child.clone()));
                            if let Some(name) = ref_name {
                                refs.insert(name.to_string(), id);
                                // Also expose per-tab content area refs as
                                // "<ref>:<tab_label>" so siblings can target
                                // a specific tab's content slot.
                                for (i, tab_label) in tabs.iter().enumerate() {
                                    if let Some(content_id) = content_ids.get(i) {
                                        refs.insert(format!("{}:{}", name, tab_label), *content_id);
                                    }
                                }
                            }
                        }

                        // Populate each tab's content area from tab_children.
                        if let Some(tab_children) =
                            child.get("tab_children").and_then(|v| v.as_object())
                        {
                            for (i, tab_label) in tabs.iter().enumerate() {
                                let content_id = match content_ids.get(i) {
                                    Some(id) => *id,
                                    None => continue,
                                };
                                if let Some(kids) =
                                    tab_children.get(tab_label).and_then(|v| v.as_array())
                                {
                                    if !kids.is_empty() {
                                        compose_recursive(
                                            ws, content_id, kids, created, errors, refs, composed,
                                        );
                                    }
                                }
                            }
                        }
                    } else {
                        let msg = response
                            .pointer("/kind/AssemblyResult/message")
                            .and_then(|v| v.as_str())
                            .unwrap_or("unknown");
                        errors.push(format!("TabLayout: {}", msg));
                    }
                }
                Err(e) => {
                    errors.push(format!("read failed for TabLayout: {}", e));
                    return;
                }
            }
            continue;
        }

        // Build the action JSON
        let mut action = serde_json::json!({
            "AddWidget": {
                "parent_id": parent_id,
                "widget_type": widget_type,
                "config": config,
            }
        });
        if let Some(h) = hint {
            action["AddWidget"]["hint"] = Value::String(h.to_string());
        }

        // Send and read result
        let action_str = serde_json::to_string(&action).unwrap_or_default();
        if let Err(e) = wireframe_send(ws, &action_str) {
            errors.push(format!("send failed for {}: {}", widget_type, e));
            return; // Connection lost, stop
        }

        match wireframe_read_until(ws, "CompositionResult", Duration::from_secs(3)) {
            Ok(response) => {
                let success = response
                    .pointer("/kind/CompositionResult/success")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let new_id = response
                    .pointer("/kind/CompositionResult/widget_id")
                    .and_then(|v| v.as_u64());

                if success {
                    let entry = serde_json::json!({
                        "widget_type": widget_type,
                        "widget_id": new_id,
                        "parent_id": parent_id,
                    });
                    created.push(entry);

                    if let Some(id) = new_id {
                        composed.push((id, child.clone()));
                        if let Some(name) = ref_name {
                            refs.insert(name.to_string(), id);
                        }
                    }

                    // Recurse into nested children using the new widget's ID
                    if let (Some(id), Some(kids)) = (new_id, nested) {
                        if !kids.is_empty() {
                            compose_recursive(ws, id, kids, created, errors, refs, composed);
                        }
                    }
                } else {
                    let msg = response
                        .pointer("/kind/CompositionResult/message")
                        .and_then(|v| v.as_str())
                        .unwrap_or("unknown");
                    errors.push(format!("{}: {}", widget_type, msg));
                }
            }
            Err(e) => {
                errors.push(format!("read failed for {}: {}", widget_type, e));
                return; // Connection lost, stop
            }
        }
    }
}

// ---------- Main loop ---------------------------------------------------

fn main() {
    let wireframe_ws =
        std::env::var("HALCYON_WIREFRAME_WS").unwrap_or_else(|_| "ws://127.0.0.1:9317".into());
    let tower_port: u16 = std::env::var("TOWER_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(9318);

    eprintln!("[MCP Bridge] Starting Halcyon MCP Bridge v0.1.0");
    eprintln!("[MCP Bridge] Wireframe: {}", wireframe_ws);
    eprintln!("[MCP Bridge] Tower: localhost:{}", tower_port);

    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut reader = BufReader::new(stdin.lock());
    let mut writer = stdout.lock();

    loop {
        let msg = match read_message(&mut reader) {
            Some(m) => m,
            None => break, // stdin closed
        };

        let id = msg.get("id").cloned();
        let method = msg
            .get("method")
            .and_then(|m| m.as_str())
            .unwrap_or("")
            .to_string();

        match method.as_str() {
            "initialize" => {
                if let Some(id) = id {
                    let resp = json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": {
                            "protocolVersion": "2024-11-05",
                            "capabilities": { "tools": {} },
                            "serverInfo": {
                                "name": "halcyon-mcp-bridge",
                                "version": "0.1.0"
                            }
                        }
                    });
                    write_message(&mut writer, &resp);
                }
            }
            "notifications/initialized" => {
                continue;
            }
            "tools/list" => {
                if let Some(id) = id {
                    let resp = json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": tool_definitions()
                    });
                    write_message(&mut writer, &resp);
                }
            }
            "tools/call" => {
                let id = match id {
                    Some(i) => i,
                    None => continue,
                };
                let params = msg.get("params").cloned().unwrap_or_else(|| json!({}));
                let name = params
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let arguments = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));

                eprintln!("[MCP Bridge] tools/call: {}", name);

                let result = match name.as_str() {
                    "halcyon_status" => handle_status(tower_port),
                    "halcyon_view_tree" => handle_view_tree(&wireframe_ws),
                    "halcyon_add_widget" => handle_add_widget(&wireframe_ws, &arguments),
                    "halcyon_configure_widget" => {
                        handle_configure_widget(&wireframe_ws, &arguments)
                    }
                    "halcyon_instruct_agent" => handle_instruct_agent(tower_port, &arguments),
                    "halcyon_remove_widget" => handle_remove_widget(&wireframe_ws, &arguments),
                    "halcyon_move_widget" => handle_move_widget(&wireframe_ws, &arguments),
                    "halcyon_clear_children" => handle_clear_children(&wireframe_ws, &arguments),
                    "halcyon_widget_catalog" => handle_widget_catalog(),
                    "halcyon_measure_text" => handle_measure_text(&wireframe_ws, &arguments),
                    "halcyon_set_window_size" => handle_set_window_size(&wireframe_ws, &arguments),
                    "halcyon_get_window_size" => handle_get_window_size(&wireframe_ws),
                    "halcyon_create_tab_layout" => {
                        handle_create_tab_layout(&wireframe_ws, &arguments)
                    }
                    "halcyon_create_split_layout" => {
                        handle_create_split_layout(&wireframe_ws, &arguments)
                    }
                    "halcyon_create_form_section" => {
                        handle_create_form_section(&wireframe_ws, &arguments)
                    }
                    "halcyon_create_window_region" => {
                        handle_create_window_region(&wireframe_ws, &arguments)
                    }
                    "halcyon_annotate" => handle_annotate(&wireframe_ws, &arguments),
                    "halcyon_compose" => handle_compose(&wireframe_ws, &arguments),
                    other => err_text(format!("Unknown tool: {}", other)),
                };

                let resp = json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": result
                });
                write_message(&mut writer, &resp);
            }
            "ping" => {
                if let Some(id) = id {
                    let resp = json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": {}
                    });
                    write_message(&mut writer, &resp);
                }
            }
            _ => {
                eprintln!("[MCP Bridge] Unknown method: {}", method);
                if let Some(id) = id {
                    let resp = json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": {
                            "code": -32601,
                            "message": format!("Method not found: {}", method)
                        }
                    });
                    write_message(&mut writer, &resp);
                }
            }
        }
    }

    eprintln!("[MCP Bridge] Shutting down.");
}
