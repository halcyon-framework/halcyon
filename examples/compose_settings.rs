// SPEC-HAL-319: Settings screen composition script.
//
// Connects to a running wireframe app and builds a Settings screen
// entirely through agent composition commands.
//
// Usage:
//   Terminal 1: cargo run --example wireframe
//   Terminal 2: cargo run --example compose_settings

use std::time::Duration;
use tungstenite::Message;
use tungstenite::client::connect;
use tungstenite::stream::MaybeTlsStream;

const WS_URL: &str = "ws://localhost:9317";

fn main() {
    println!("=== Settings Screen Composer (SPEC-HAL-319) ===");

    let (mut ws, _) = connect(WS_URL).expect("Failed to connect to Halcyon wireframe");
    println!("[Composer] Connected to wireframe");

    if let MaybeTlsStream::Plain(stream) = ws.get_ref() {
        let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    }

    // Give wireframe a moment to initialize
    std::thread::sleep(Duration::from_millis(300));

    // Step 1: Query current tree to find root widget ID
    let root_id = query_root_id(&mut ws);
    println!("[Composer] Root container ID: {}", root_id);

    // Step 2: Build the Settings screen
    println!("[Composer] Composing Settings screen...");

    // Title
    let _title_id = add_widget(
        &mut ws,
        root_id,
        "Label",
        r#"{"text":"Settings"}"#,
        Some("Screen title."),
    );

    // Spacer after title
    add_widget(&mut ws, root_id, "FixedSpacer", r#"{"height":4.0}"#, None);

    // === User Profile Section ===
    let profile = add_widget(
        &mut ws,
        root_id,
        "GroupBox",
        r#"{"title":"User Profile"}"#,
        Some("Identity and presentation settings."),
    );

    // First name + Last name side-by-side
    let names_row = add_widget(
        &mut ws,
        profile,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        Some("Name fields row."),
    );
    add_labeled_field_row(
        &mut ws,
        names_row,
        "First name",
        "TextField",
        r#"{}"#,
        "User's first name.",
    );
    add_labeled_field_row(
        &mut ws,
        names_row,
        "Last name",
        "TextField",
        r#"{}"#,
        "User's last name.",
    );

    // Email
    add_labeled_field(
        &mut ws,
        profile,
        "Email address",
        "TextField",
        r#"{"placeholder":"user@example.com"}"#,
        "Contact email. Used for account recovery.",
    );

    // Display name
    add_labeled_field(
        &mut ws,
        profile,
        "Display name",
        "TextField",
        r#"{"placeholder":"How others see you"}"#,
        "Public-facing display name shown to other users.",
    );

    // Language + Time zone side-by-side
    let locale_row = add_widget(
        &mut ws,
        profile,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        Some("Locale fields row."),
    );
    add_labeled_field_row(
        &mut ws,
        locale_row,
        "Language",
        "ComboBox",
        r#"{"options":["English","Russian","Latvian","German","French","Spanish"]}"#,
        "Interface language selection.",
    );
    add_labeled_field_row(
        &mut ws,
        locale_row,
        "Time zone",
        "ComboBox",
        r#"{"options":["UTC","UTC+1","UTC+2","UTC+3","UTC-5","UTC-8"]}"#,
        "User's local time zone.",
    );

    // Profile checkbox row
    let profile_checks = add_widget(
        &mut ws,
        profile,
        "Flex",
        r#"{"direction":"row","spacing":16.0}"#,
        Some("Profile visibility flags."),
    );
    add_widget(
        &mut ws,
        profile_checks,
        "Checkbox",
        r#"{"label":"Show online status"}"#,
        Some("Whether other users see your online status."),
    );
    add_widget(
        &mut ws,
        profile_checks,
        "Checkbox",
        r#"{"label":"Allow notifications"}"#,
        Some("Receive notifications from the application."),
    );

    // === Network Section ===
    let network = add_widget(
        &mut ws,
        root_id,
        "GroupBox",
        r#"{"title":"Network"}"#,
        Some("Network and connectivity settings."),
    );

    add_labeled_field(
        &mut ws,
        network,
        "Server address",
        "TextField",
        r#"{"placeholder":"hostname or IP"}"#,
        "Remote server hostname or IP address.",
    );

    // Port + Timeout + Protocol three-way row
    let net_row = add_widget(
        &mut ws,
        network,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        Some("Port / timeout / protocol row."),
    );
    add_labeled_field_row_with_grow(
        &mut ws,
        net_row,
        "Port",
        "SpinBox",
        r#"{}"#,
        "Server port number (1-65535).",
        0.0, // No grow — fixed-width SpinBox
    );
    add_labeled_field_row_with_grow(
        &mut ws,
        net_row,
        "Timeout (seconds)",
        "Slider",
        r#"{"min":1.0,"max":120.0,"value":30.0,"show_value":true}"#,
        "Connection timeout in seconds.",
        2.0,
    );
    add_labeled_field_row_with_grow(
        &mut ws,
        net_row,
        "Protocol",
        "ComboBox",
        r#"{"options":["TCP","UDP","WebSocket"]}"#,
        "Transport protocol used for connections.",
        2.0,
    );

    // Network checkbox row (3 across)
    let net_checks = add_widget(
        &mut ws,
        network,
        "Flex",
        r#"{"direction":"row","spacing":16.0}"#,
        Some("Network security flags."),
    );
    add_widget(
        &mut ws,
        net_checks,
        "Checkbox",
        r#"{"label":"Use TLS encryption"}"#,
        Some("Enable TLS for secure server communication."),
    );
    add_widget(
        &mut ws,
        net_checks,
        "Checkbox",
        r#"{"label":"Verify certificates"}"#,
        Some("Reject connections with invalid TLS certificates."),
    );
    add_widget(
        &mut ws,
        net_checks,
        "Checkbox",
        r#"{"label":"Enable compression"}"#,
        Some("Compress payloads in transit."),
    );

    add_labeled_field(
        &mut ws,
        network,
        "Proxy address",
        "TextField",
        r#"{"placeholder":"proxy:port (optional)"}"#,
        "Optional outbound proxy in host:port form.",
    );
    add_labeled_field(
        &mut ws,
        network,
        "Max retries",
        "SpinBox",
        r#"{}"#,
        "Maximum number of connection retry attempts before giving up.",
    );

    // === Appearance Section ===
    let appearance = add_widget(
        &mut ws,
        root_id,
        "GroupBox",
        r#"{"title":"Appearance"}"#,
        Some("Visual presentation settings."),
    );

    // Theme + Font size side-by-side
    let theme_row = add_widget(
        &mut ws,
        appearance,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        Some("Theme and font size row."),
    );
    add_labeled_field_row_with_grow(
        &mut ws,
        theme_row,
        "Theme",
        "ComboBox",
        r#"{"options":["System","Light","Dark","High Contrast"]}"#,
        "Color scheme for the interface.",
        4.0,
    );
    add_labeled_field_row_with_grow(
        &mut ws,
        theme_row,
        "Font size",
        "SpinBox",
        r#"{}"#,
        "Base UI font size in points.",
        0.0,
    );

    // Sidebar width + Opacity side-by-side
    let metrics_row = add_widget(
        &mut ws,
        appearance,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        Some("Sidebar / opacity row."),
    );
    add_labeled_field_row(
        &mut ws,
        metrics_row,
        "Sidebar width",
        "Slider",
        r#"{"min":150.0,"max":400.0,"value":250.0,"show_value":true}"#,
        "Width of the application sidebar in pixels.",
    );
    add_labeled_field_row(
        &mut ws,
        metrics_row,
        "Opacity",
        "Slider",
        r#"{"min":0.5,"max":1.0,"value":1.0,"show_value":true}"#,
        "Window opacity, from semi-transparent to fully opaque.",
    );

    // Appearance checkbox row (3 across)
    let appearance_checks = add_widget(
        &mut ws,
        appearance,
        "Flex",
        r#"{"direction":"row","spacing":16.0}"#,
        Some("Chrome visibility flags."),
    );
    add_widget(
        &mut ws,
        appearance_checks,
        "Checkbox",
        r#"{"label":"Show toolbar"}"#,
        Some("Display the top toolbar."),
    );
    add_widget(
        &mut ws,
        appearance_checks,
        "Checkbox",
        r#"{"label":"Show status bar"}"#,
        Some("Display the bottom status bar."),
    );
    add_widget(
        &mut ws,
        appearance_checks,
        "Checkbox",
        r#"{"label":"Compact mode"}"#,
        Some("Use tighter spacing throughout the UI."),
    );

    add_widget(
        &mut ws,
        appearance,
        "Switch",
        r#"{"label":"Enable animations"}"#,
        Some("Master switch for UI animations."),
    );

    // === Advanced Section ===
    let advanced = add_widget(
        &mut ws,
        root_id,
        "GroupBox",
        r#"{"title":"Advanced"}"#,
        Some("Advanced and diagnostic settings."),
    );

    add_labeled_field(
        &mut ws,
        advanced,
        "Log level",
        "ComboBox",
        r#"{"options":["Error","Warning","Info","Debug","Trace"]}"#,
        "Log verbosity level.",
    );

    // Cache size + Thread count side-by-side
    let perf_row = add_widget(
        &mut ws,
        advanced,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        Some("Cache and thread count row."),
    );
    add_labeled_field_row(
        &mut ws,
        perf_row,
        "Cache size (MB)",
        "SpinBox",
        r#"{}"#,
        "In-memory cache size in megabytes.",
    );
    add_labeled_field_row(
        &mut ws,
        perf_row,
        "Thread count",
        "SpinBox",
        r#"{}"#,
        "Number of worker threads for background processing.",
    );

    // Advanced checkbox row
    let advanced_checks = add_widget(
        &mut ws,
        advanced,
        "Flex",
        r#"{"direction":"row","spacing":16.0}"#,
        Some("Diagnostic flags."),
    );
    add_widget(
        &mut ws,
        advanced_checks,
        "Checkbox",
        r#"{"label":"Enable telemetry"}"#,
        Some("Send anonymous usage telemetry."),
    );
    add_widget(
        &mut ws,
        advanced_checks,
        "Checkbox",
        r#"{"label":"Performance profiling"}"#,
        Some("Collect performance metrics. May impact performance."),
    );

    add_widget(
        &mut ws,
        advanced,
        "Switch",
        r#"{"label":"Developer mode"}"#,
        Some("Show developer tools and diagnostics panel."),
    );
    add_widget(
        &mut ws,
        advanced,
        "Switch",
        r#"{"label":"Experimental features"}"#,
        Some("Opt in to unstable features under active development."),
    );

    // === Button Row (with Divider above) ===
    add_widget(&mut ws, root_id, "FixedSpacer", r#"{"height":8.0}"#, None);
    add_widget(
        &mut ws,
        root_id,
        "Divider",
        r#"{}"#,
        Some("Separator above action buttons."),
    );
    add_widget(&mut ws, root_id, "FixedSpacer", r#"{"height":8.0}"#, None);

    let button_row = add_widget(
        &mut ws,
        root_id,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        Some("Action buttons."),
    );

    add_widget(&mut ws, button_row, "FlexSpacer", r#"{"grow":1.0}"#, None);

    add_widget(
        &mut ws,
        button_row,
        "Button",
        r#"{"text":"Reset Defaults"}"#,
        Some("Restore all settings to their default values."),
    );

    add_widget(
        &mut ws,
        button_row,
        "Button",
        r#"{"text":"Cancel"}"#,
        Some("Discard changes and close."),
    );

    add_widget(
        &mut ws,
        button_row,
        "Button",
        r#"{"text":"Save"}"#,
        Some("Apply and save all settings."),
    );

    println!("[Composer] Composition complete.");

    // Step 3: Query the full widget tree
    println!("\n[Composer] Querying widget tree...");
    let tree = query(&mut ws, r#"{"query":"visible_widgets"}"#);
    if let Some(serde_json::Value::Array(widgets)) = tree {
        println!("[Composer] {} widgets in tree:", widgets.len());
        for w in &widgets {
            let id = w.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
            let wtype = w.get("widget_type").and_then(|v| v.as_str()).unwrap_or("?");
            let hint = w.get("hint").and_then(|v| v.as_str()).unwrap_or("");
            let label = w.get("label").and_then(|v| v.as_str()).unwrap_or("");
            let focusable = w
                .get("focusable")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);

            if !hint.is_empty() || !label.is_empty() || focusable {
                let mut line = format!("  [{}] {}", id, wtype);
                if focusable {
                    line.push_str(" (focusable)");
                }
                if !label.is_empty() {
                    line.push_str(&format!(" label=\"{}\"", label));
                }
                if !hint.is_empty() {
                    line.push_str(&format!(" hint=\"{}\"", hint));
                }
                println!("{}", line);
            }
        }
    }

    // Step 4: Take a blueprint snapshot
    println!("\n[Composer] Taking blueprint snapshot...");
    send(&mut ws, r#"{"Snapshot":{"name":"settings_v1"}}"#);
    std::thread::sleep(Duration::from_millis(200));

    // Read the blueprint response
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while std::time::Instant::now() < deadline {
        match ws.read() {
            Ok(Message::Text(text)) => {
                if text.contains("BlueprintSnapshot") {
                    if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
                        println!("[Composer] Blueprint captured:");
                        println!("{}", serde_json::to_string_pretty(&value).unwrap());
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
            _ => break,
        }
    }

    println!("\n[Composer] Done. Check the wireframe window.");
    let _ = ws.close(None);
}

/// Send a raw JSON message.
fn send(
    ws: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>,
    json: &str,
) {
    ws.send(Message::Text(json.to_string().into()))
        .expect("send failed");
}

/// Send a query and wait for QueryResult.
fn query(
    ws: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>,
    query_json: &str,
) -> Option<serde_json::Value> {
    let action = format!(r#"{{"Query":{}}}"#, query_json);
    send(ws, &action);

    let deadline = std::time::Instant::now() + Duration::from_secs(2);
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

/// Query the root container ID (first Flex under ScreenHost).
fn query_root_id(
    ws: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>,
) -> u64 {
    let tree = query(ws, r#"{"query":"visible_widgets"}"#);
    if let Some(serde_json::Value::Array(widgets)) = tree {
        // Find the first Flex — that's the wireframe root
        for w in &widgets {
            let wtype = w.get("widget_type").and_then(|v| v.as_str()).unwrap_or("");
            if wtype == "Flex" {
                return w.get("id").and_then(|v| v.as_u64()).unwrap_or(2);
            }
        }
    }
    2 // fallback
}

/// Add a widget and return its ID.
fn add_widget(
    ws: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>,
    parent_id: u64,
    widget_type: &str,
    config_json: &str,
    hint: Option<&str>,
) -> u64 {
    let config: serde_json::Value = serde_json::from_str(config_json).unwrap_or_default();
    let hint_json = hint
        .map(|h| format!(r#","hint":"{}""#, h))
        .unwrap_or_default();

    let action = format!(
        r#"{{"AddWidget":{{"parent_id":{},"widget_type":"{}","config":{}{}}} }}"#,
        parent_id,
        widget_type,
        serde_json::to_string(&config).unwrap(),
        hint_json,
    );

    send(ws, &action);

    // Wait for CompositionResult and extract widget_id
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while std::time::Instant::now() < deadline {
        match ws.read() {
            Ok(Message::Text(text)) => {
                if text.contains("CompositionResult") {
                    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&text) {
                        let widget_id = parsed
                            .get("kind")
                            .and_then(|k| k.get("CompositionResult"))
                            .and_then(|cr| cr.get("widget_id"))
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0);

                        let success = parsed
                            .get("kind")
                            .and_then(|k| k.get("CompositionResult"))
                            .and_then(|cr| cr.get("success"))
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);

                        if success {
                            let label = hint.unwrap_or(widget_type);
                            println!("  + [{}] {} — {}", widget_id, widget_type, label);
                        } else {
                            let msg = parsed
                                .get("kind")
                                .and_then(|k| k.get("CompositionResult"))
                                .and_then(|cr| cr.get("message"))
                                .and_then(|v| v.as_str())
                                .unwrap_or("unknown error");
                            eprintln!("  ! FAILED: {} — {}", widget_type, msg);
                        }

                        return widget_id;
                    }
                }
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

    eprintln!("  ! TIMEOUT: {} — no response", widget_type);
    0
}

/// Add a vertical Flex(column, spacing=2) holding a Label and an input
/// widget. Returns the inner widget ID (the input).
fn add_labeled_field(
    ws: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>,
    parent_id: u64,
    label_text: &str,
    widget_type: &str,
    config_json: &str,
    hint: &str,
) -> u64 {
    let col = add_widget(
        ws,
        parent_id,
        "Flex",
        r#"{"direction":"column","spacing":2.0,"align_items":"stretch"}"#,
        None,
    );
    add_widget(
        ws,
        col,
        "Label",
        &format!(r#"{{"text":"{}"}}"#, label_text),
        None,
    );
    add_widget(ws, col, widget_type, config_json, Some(hint))
}

/// Same as `add_labeled_field` but sets `grow=1.0` on the column so it
/// expands proportionally inside a horizontal row Flex parent.
fn add_labeled_field_row(
    ws: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>,
    parent_id: u64,
    label_text: &str,
    widget_type: &str,
    config_json: &str,
    hint: &str,
) -> u64 {
    add_labeled_field_row_with_grow(
        ws,
        parent_id,
        label_text,
        widget_type,
        config_json,
        hint,
        1.0,
    )
}

/// Same as `add_labeled_field_row` but lets the caller specify the column's
/// grow factor for non-uniform row layouts.
fn add_labeled_field_row_with_grow(
    ws: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>,
    parent_id: u64,
    label_text: &str,
    widget_type: &str,
    config_json: &str,
    hint: &str,
    grow: f32,
) -> u64 {
    let col = add_widget(
        ws,
        parent_id,
        "Flex",
        &format!(
            r#"{{"direction":"column","spacing":2.0,"grow":{},"align_items":"stretch"}}"#,
            grow
        ),
        None,
    );
    add_widget(
        ws,
        col,
        "Label",
        &format!(r#"{{"text":"{}"}}"#, label_text),
        None,
    );
    add_widget(ws, col, widget_type, config_json, Some(hint))
}
