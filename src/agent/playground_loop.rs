// SPEC-PLAYGROUND: Composition loops for the Agent Playground.
//
// Two cooperative drivers that share Tower's connection setup:
//
//   * `run_autonomous`     — micro-step pipeline. The LLM never writes
//                            composition JSON; it answers three simple
//                            questions per section (which sections, which
//                            widgets, what layout). Tower compiles the
//                            answers into a widget-spec tree and dispatches
//                            it as AddWidget calls over the agent WebSocket.
//
//   * `run_collaborative`  — read instruction from stdin, propose a plan,
//                            ask the human for approval, execute.
//
// Both loops reuse Tower's control-channel-grade primitives:
//   - LlmClient for chat completions
//   - WsDispatcher + Directive/Task/Operation for execution (collab)
//   - read_event_blocking + Snapshot for tree inspection
//   - value_to_instruction for AgentAction → Instruction conversion
//   - extract_json + is_valid_action for response sanitisation (collab)

use crate::agent::llm_client::LlmClient;
use crate::agent::orchestrator::{
    State, directive::Directive, dispatch::WsDispatcher, error::FailureMode, id::CompositeId,
    operation::Operation, task::Task,
};
use crate::agent::tower::{
    COMPOSITION_SYSTEM_PROMPT, SharedWs, Tower, TowerState, read_event_blocking,
    value_to_instruction,
};
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tungstenite::Message;

const COMPOSE_MAX_ATTEMPTS: u32 = 3;

/// Wireframe root id used by both PlaygroundScreen and WireframeScreen.
const ROOT_ID: u64 = 3;

/// One widget entry returned by the LLM in the section-widget step.
#[derive(Debug, Clone)]
struct WidgetEntry {
    type_: String,
    label: String,
}

/// Micro-step autonomous mode.
///
/// Per session, Tower asks the LLM:
///   1. Which sections does this objective need? → JSON array of names
///   2. (per section) What widgets does '<section>' need?
///                   → JSON array of {type, label}
///   3. (per section) How should they be laid out?
///                   → one of row | column | grid-2 | grid-3 | grid-4
///
/// Tower compiles each answer into a widget-spec tree and dispatches it
/// over the agent WebSocket. The LLM never writes AddWidget JSON.
pub(super) fn run_autonomous(
    objective: String,
    shutdown: &Arc<AtomicBool>,
    state: &Arc<Mutex<TowerState>>,
    llm: &Arc<LlmClient>,
    ws: &SharedWs,
    max_exchanges: u32,
) {
    eprintln!("[Playground] Mode: AUTONOMOUS");
    eprintln!("[Playground] Objective: {}", objective);

    if shutdown.load(Ordering::Relaxed) {
        return;
    }

    thread::sleep(Duration::from_millis(500));

    // Step 1: Plan sections.
    if let Ok(mut s) = state.lock() {
        s.processing = true;
    }
    let sections = ask_for_sections(llm, &objective);
    if let Ok(mut s) = state.lock() {
        s.processing = false;
    }
    let sections = match sections {
        Some(s) if !s.is_empty() => s,
        _ => {
            eprintln!("[Playground] Planning failed. Stopping.");
            return;
        }
    };

    eprintln!("[Playground] Plan: {} section(s)", sections.len());
    for (i, s) in sections.iter().enumerate() {
        eprintln!("[Playground]   {}. {}", i + 1, s);
    }

    // Add a title up-front (no LLM exchange).
    send_add_widget(ws, ROOT_ID, "SectionHeader", &json!({ "text": objective }));

    let mut exchange_count: u32 = 1;

    // Steps 2–5: per section.
    for section_name in &sections {
        if shutdown.load(Ordering::Relaxed) {
            break;
        }
        if exchange_count >= max_exchanges {
            eprintln!(
                "[Playground] Exchange budget reached ({}/{}). Stopping.",
                exchange_count, max_exchanges
            );
            break;
        }

        eprintln!();
        eprintln!("[Playground] Building: {}", section_name);

        // Step 2: which widgets.
        if let Ok(mut s) = state.lock() {
            s.processing = true;
        }
        let widgets = ask_for_widgets(llm, section_name);
        if let Ok(mut s) = state.lock() {
            s.processing = false;
        }
        exchange_count += 1;

        let widgets = match widgets {
            Some(w) if !w.is_empty() => w,
            _ => {
                eprintln!("[Playground]   No widgets returned, skipping section");
                continue;
            }
        };

        eprintln!(
            "[Playground]   Widgets: {}",
            widgets
                .iter()
                .map(|w| format!("{}({})", w.type_, w.label))
                .collect::<Vec<_>>()
                .join(", ")
        );

        // Step 3: layout.
        if let Ok(mut s) = state.lock() {
            s.processing = true;
        }
        let layout = ask_for_layout(llm, section_name, &widgets).unwrap_or_else(|| "column".into());
        if let Ok(mut s) = state.lock() {
            s.processing = false;
        }
        exchange_count += 1;

        eprintln!("[Playground]   Layout: {}", layout);

        // Step 4: Tower compiles. No LLM.
        let children = compile_section(section_name, &widgets, &layout);

        // Step 5: dispatch via single WebSocket call. No LLM.
        let section_spec = json!({
            "widget_type": "GroupBox",
            "config": { "title": section_name },
            "children": children,
        });

        match send_compose(ws, ROOT_ID, &[section_spec]) {
            Ok(count) => eprintln!("[Playground]   Created {} widget(s)", count),
            Err(e) => eprintln!("[Playground]   Compose error: {}", e),
        }
    }

    // Action bar at the bottom — fixed, no LLM.
    let action_bar = vec![
        json!({ "widget_type": "Divider" }),
        json!({
            "widget_type": "Flex",
            "config": { "direction": "row", "spacing": 8 },
            "children": [
                { "widget_type": "FlexSpacer" },
                { "widget_type": "Button", "config": { "text": "Refresh" } },
                { "widget_type": "Button", "config": { "text": "Export" } },
                { "widget_type": "Button", "config": { "text": "Settings" } },
            ],
        }),
    ];
    if let Err(e) = send_compose(ws, ROOT_ID, &action_bar) {
        eprintln!("[Playground] Action bar error: {}", e);
    }

    eprintln!();
    eprintln!(
        "[Playground] Done. {} LLM exchange(s) used.",
        exchange_count
    );
}

/// Read an instruction from stdin, propose a composition plan, ask the
/// human to approve before executing. Loop until shutdown or `q` / EOF.
pub(super) fn run_collaborative(
    shutdown: &Arc<AtomicBool>,
    state: &Arc<Mutex<TowerState>>,
    llm: &Arc<LlmClient>,
    ws: &SharedWs,
) {
    eprintln!("[Playground] Mode: COLLABORATIVE");
    eprintln!("[Playground] Type instructions at the prompt. 'q' or empty EOF to quit.");

    let stdin = io::stdin();
    let mut input = String::new();

    while !shutdown.load(Ordering::Relaxed) {
        eprintln!();
        eprint!("[playground]> ");
        let _ = io::stderr().flush();

        input.clear();
        let read_n = match stdin.lock().read_line(&mut input) {
            Ok(n) => n,
            Err(_) => break,
        };
        if read_n == 0 {
            break;
        }
        let instruction = input.trim().to_string();
        if instruction.is_empty() {
            continue;
        }
        if instruction.eq_ignore_ascii_case("q") || instruction.eq_ignore_ascii_case("quit") {
            break;
        }

        let tree = match snapshot_tree(ws) {
            Some(t) => t,
            None => {
                eprintln!("[Playground] Failed to snapshot tree.");
                continue;
            }
        };

        let cmd_json = match propose_composition(llm, &tree, &instruction) {
            Some(j) => j,
            None => {
                eprintln!("[Playground] LLM did not produce valid commands.");
                continue;
            }
        };

        eprintln!();
        eprintln!("[Playground] Proposed plan:");
        eprintln!("{}", pretty_print_actions(&cmd_json));
        eprint!("[Playground] Apply? [y/N]: ");
        let _ = io::stderr().flush();

        input.clear();
        if stdin.lock().read_line(&mut input).is_err() {
            break;
        }
        let answer = input.trim().to_lowercase();
        if answer != "y" && answer != "yes" {
            eprintln!("[Playground] Skipped.");
            continue;
        }

        if let Ok(mut s) = state.lock() {
            s.processing = true;
        }
        let exec_result = execute_commands(ws, &cmd_json, &instruction);
        if let Ok(mut s) = state.lock() {
            s.processing = false;
        }

        match exec_result {
            Ok((ok, total)) => eprintln!(
                "[Playground] Executed: {}/{} operation(s) succeeded",
                ok, total
            ),
            Err(e) => eprintln!("[Playground] Execute error: {}", e),
        }
    }

    eprintln!("[Playground] Collaborative session ended.");
}

// ---- micro-step LLM helpers (autonomous mode) ---------------------------

/// Step 1: Ask LLM for section names. Plain JSON array of strings.
fn ask_for_sections(llm: &Arc<LlmClient>, objective: &str) -> Option<Vec<String>> {
    let prompt = format!(
        "I'm building: {}\n\
         List the sections this UI should have.\n\
         Respond with ONLY a JSON array of section name strings. Nothing else.\n\
         Example: [\"User Profile\", \"Settings\", \"Dashboard\"]",
        objective
    );

    let messages = vec![json!({ "role": "user", "content": prompt })];
    let response = llm.chat(&messages).ok()?;
    let trimmed = response.trim();
    eprintln!("[Playground] LLM sections response: {}", trimmed);

    let json_str = extract_json_array(trimmed)?;
    let arr: Vec<Value> = serde_json::from_str(&json_str).ok()?;

    let strings: Vec<String> = arr
        .iter()
        .filter_map(|v| v.as_str().map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .collect();

    Some(strings)
}

/// Step 2: Ask LLM what widgets a section needs. JSON array of {type,label}.
fn ask_for_widgets(llm: &Arc<LlmClient>, section_name: &str) -> Option<Vec<WidgetEntry>> {
    let prompt = format!(
        "The section '{}' needs widgets.\n\
         List what should go in it.\n\
         Respond with ONLY a JSON array. Each item: {{\"type\": \"WidgetType\", \"label\": \"Display label\"}}\n\
         Available types: Label, AuxiliaryText, TextField, TextArea, Checkbox, Switch, Slider, SpinBox, ComboBox, Button, \
         Gauge, LinearGauge, Sparkline, ProgressBar, BusyIndicator, Divider.\n\
         Example: [{{\"type\": \"TextField\", \"label\": \"Username\"}}, {{\"type\": \"Checkbox\", \"label\": \"Remember me\"}}]",
        section_name
    );

    let messages = vec![json!({ "role": "user", "content": prompt })];
    let response = llm.chat(&messages).ok()?;
    let trimmed = response.trim();
    eprintln!("[Playground] LLM widgets response: {}", trimmed);

    let json_str = extract_json_array(trimmed);
    if let Some(ref js) = json_str {
        let arr: Vec<Value> = serde_json::from_str(js).ok()?;
        let widgets: Vec<WidgetEntry> = arr
            .iter()
            .filter_map(|v| {
                Some(WidgetEntry {
                    type_: v.get("type")?.as_str()?.to_string(),
                    label: v.get("label")?.as_str()?.to_string(),
                })
            })
            .collect();
        if !widgets.is_empty() {
            return Some(widgets);
        }
    }

    // Fallback: parse plain text
    eprintln!("[Playground] JSON parse failed, trying plain text fallback");
    parse_widget_entries_fallback(trimmed)
}

/// Step 3: Ask LLM for layout choice. Single keyword answer.
fn ask_for_layout(
    llm: &Arc<LlmClient>,
    section_name: &str,
    widgets: &[WidgetEntry],
) -> Option<String> {
    let widget_list = widgets
        .iter()
        .map(|w| format!("{} ({})", w.label, w.type_))
        .collect::<Vec<_>>()
        .join(", ");

    let prompt = format!(
        "Section '{}' has these widgets: {}\n\
         How should they be arranged?\n\
         Respond with ONLY one word: row, column, grid-2, grid-3, or grid-4\n\
         (grid-N means N items per row)",
        section_name, widget_list
    );

    let messages = vec![json!({ "role": "user", "content": prompt })];
    let response = llm.chat(&messages).ok()?;
    let trimmed = response.trim().to_lowercase();
    eprintln!("[Playground] LLM layout response: {}", trimmed);

    let layout = if trimmed.contains("grid-4") {
        "grid-4"
    } else if trimmed.contains("grid-3") {
        "grid-3"
    } else if trimmed.contains("grid-2") {
        "grid-2"
    } else if trimmed.contains("row") {
        "row"
    } else {
        "column"
    };

    Some(layout.to_string())
}

fn extract_json_array(text: &str) -> Option<String> {
    // 1. Try raw parse
    if text.starts_with('[') {
        if serde_json::from_str::<Vec<Value>>(text).is_ok() {
            return Some(text.to_string());
        }
    }

    // 2. Strip markdown fences
    let stripped = text
        .replace("```json", "")
        .replace("```", "")
        .trim()
        .to_string();
    if stripped.starts_with('[') {
        if serde_json::from_str::<Vec<Value>>(&stripped).is_ok() {
            return Some(stripped);
        }
    }

    // 3. Find first [ and last ] anywhere in text
    if let (Some(start), Some(end)) = (text.find('['), text.rfind(']')) {
        if end > start {
            let candidate = &text[start..=end];
            if serde_json::from_str::<Vec<Value>>(candidate).is_ok() {
                return Some(candidate.to_string());
            }
        }
    }

    // 4. Fallback: try to parse as comma-separated or newline-separated plain text
    // and wrap into a JSON array of strings
    let lines: Vec<&str> = text
        .lines()
        .map(|l| l.trim())
        .map(|l| {
            l.trim_start_matches(|c: char| {
                c.is_numeric() || c == '.' || c == ')' || c == '-' || c == '*'
            })
        })
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .filter(|l| !l.starts_with("```"))
        .filter(|l| l.len() > 1) // Skip single chars
        .collect();

    if !lines.is_empty() {
        let arr: Vec<Value> = lines.iter().map(|l| Value::String(l.to_string())).collect();
        eprintln!(
            "[Playground] Fallback: parsed {} lines as plain text sections",
            arr.len()
        );
        return Some(serde_json::to_string(&arr).ok()?);
    }

    None
}

/// Try to extract widget entries from LLM text that might not be valid JSON.
/// Handles cases like "Gauge: CPU Usage" or "- TextField for Username"
fn parse_widget_entries_fallback(text: &str) -> Option<Vec<WidgetEntry>> {
    let valid_types = [
        "Label",
        "AuxiliaryText",
        "TextField",
        "TextArea",
        "Checkbox",
        "Switch",
        "Slider",
        "SpinBox",
        "ComboBox",
        "Button",
        "Gauge",
        "LinearGauge",
        "Sparkline",
        "ProgressBar",
        "BusyIndicator",
        "Divider",
        "SectionHeader",
    ];

    let mut entries = Vec::new();

    for line in text.lines() {
        let clean = line
            .trim()
            .trim_start_matches(|c: char| {
                c.is_numeric() || c == '.' || c == ')' || c == '-' || c == '*'
            })
            .trim();

        if clean.is_empty() {
            continue;
        }

        // Try "Type: Label" or "Type - Label" format
        for vt in &valid_types {
            if clean.contains(vt) {
                let label = clean
                    .replace(vt, "")
                    .replace([':', '-', '–', '—'], "")
                    .trim()
                    .trim_matches('"')
                    .to_string();
                let label = if label.is_empty() {
                    clean.to_string()
                } else {
                    label
                };
                entries.push(WidgetEntry {
                    type_: vt.to_string(),
                    label,
                });
                break;
            }
        }
    }

    if entries.is_empty() {
        None
    } else {
        Some(entries)
    }
}

// ---- Tower-side compiler ------------------------------------------------

/// Compile a section's widget list and layout choice into a widget-spec
/// tree (children of the section's GroupBox).
fn compile_section(_name: &str, widgets: &[WidgetEntry], layout: &str) -> Vec<Value> {
    let mut children: Vec<Value> = Vec::new();

    match layout {
        "row" => {
            let row_children: Vec<Value> = widgets.iter().map(compile_widget).collect();
            children.push(json!({
                "widget_type": "Flex",
                "config": { "direction": "row", "spacing": 8 },
                "children": row_children,
            }));
        }
        "grid-2" | "grid-3" | "grid-4" => {
            let cols: usize = layout.strip_prefix("grid-").unwrap().parse().unwrap_or(2);
            for chunk in widgets.chunks(cols) {
                let row_children: Vec<Value> = chunk.iter().map(compile_widget).collect();
                children.push(json!({
                    "widget_type": "Flex",
                    "config": { "direction": "row", "spacing": 8 },
                    "children": row_children,
                }));
            }
        }
        _ => {
            // column (default): each widget stacked.
            for w in widgets {
                children.push(compile_widget(w));
            }
        }
    }

    children
}

/// Build a single widget spec, wrapping display widgets with a Label.
fn compile_widget(w: &WidgetEntry) -> Value {
    let label = &w.label;
    let wtype = &w.type_;

    let config: Value = match wtype.as_str() {
        "Gauge" => json!({ "label": label, "min": 0, "max": 100, "value": 50 }),
        "LinearGauge" => json!({ "label": label, "min": 0, "max": 100, "value": 50 }),
        "Sparkline" => json!({ "data": [10, 20, 30, 40, 50, 60, 70, 80] }),
        "ProgressBar" => json!({ "value": 0.5 }),
        "TextField" => json!({ "placeholder": label }),
        "TextArea" => json!({ "placeholder": label }),
        "Checkbox" | "Switch" => json!({ "label": label }),
        "Slider" => json!({ "min": 0, "max": 100, "value": 50 }),
        "SpinBox" => json!({ "min": 0, "max": 100, "value": 0, "label": label }),
        "ComboBox" => json!({ "options": ["Option 1", "Option 2", "Option 3"] }),
        "Button" => json!({ "text": label }),
        "Label" | "AuxiliaryText" | "SectionHeader" => json!({ "text": label }),
        "Divider" => json!({}),
        "BusyIndicator" => json!({ "label": label }),
        _ => json!({ "text": label }),
    };

    let needs_label_wrapper = matches!(
        wtype.as_str(),
        "Gauge"
            | "LinearGauge"
            | "Sparkline"
            | "ProgressBar"
            | "Slider"
            | "SpinBox"
            | "TextField"
            | "TextArea"
            | "ComboBox"
    );

    if needs_label_wrapper {
        json!({
            "widget_type": "Flex",
            "config": { "direction": "column" },
            "children": [
                { "widget_type": "Label", "config": { "text": label } },
                { "widget_type": wtype, "config": config },
            ],
        })
    } else {
        json!({
            "widget_type": wtype,
            "config": config,
        })
    }
}

// ---- WebSocket send helpers ---------------------------------------------

/// Send a single AddWidget command and return the new widget_id.
fn send_add_widget(
    ws: &SharedWs,
    parent_id: u64,
    widget_type: &str,
    config: &Value,
) -> Option<u64> {
    let mut g = ws.lock().ok()?;
    let action = json!({
        "AddWidget": {
            "parent_id": parent_id,
            "widget_type": widget_type,
            "config": config,
        }
    });
    g.send(Message::Text(serde_json::to_string(&action).ok()?.into()))
        .ok()?;
    let resp = read_event_blocking(&mut g, "CompositionResult", 3000)?;
    resp.get("widget_id").and_then(|v| v.as_u64())
}

/// Send a batch of widget specs as children of `parent_id`. Returns the
/// number of widgets created (recursively).
fn send_compose(ws: &SharedWs, parent_id: u64, specs: &[Value]) -> Result<usize, String> {
    let mut g = ws.lock().map_err(|_| "WS lock poisoned".to_string())?;
    let mut created = 0usize;
    for spec in specs {
        created += compose_spec_recursive(&mut g, parent_id, spec)?;
    }
    Ok(created)
}

/// Recursively materialise one widget-spec node and its children.
fn compose_spec_recursive(
    ws: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>,
    parent_id: u64,
    spec: &Value,
) -> Result<usize, String> {
    let widget_type = spec
        .get("widget_type")
        .and_then(|v| v.as_str())
        .ok_or("missing widget_type")?;
    let config = spec.get("config").cloned().unwrap_or_else(|| json!({}));
    let children = spec.get("children").and_then(|v| v.as_array());

    let mut action = json!({
        "AddWidget": {
            "parent_id": parent_id,
            "widget_type": widget_type,
            "config": config,
        }
    });
    if let Some(hint) = spec.get("hint").and_then(|v| v.as_str()) {
        action["AddWidget"]["hint"] = json!(hint);
    }

    ws.send(Message::Text(
        serde_json::to_string(&action).unwrap().into(),
    ))
    .map_err(|e| format!("send: {}", e))?;

    let resp = read_event_blocking(ws, "CompositionResult", 3000)
        .ok_or("timeout reading CompositionResult")?;
    let new_id = resp
        .get("widget_id")
        .and_then(|v| v.as_u64())
        .ok_or("no widget_id in response")?;

    let mut count = 1;
    if let Some(kids) = children {
        for kid in kids {
            count += compose_spec_recursive(ws, new_id, kid)?;
        }
    }

    Ok(count)
}

// ---- collaborative-mode helpers (kept) ----------------------------------

/// Snapshot the wireframe widget tree (compact format). Returns the tree
/// text or None on failure / timeout.
fn snapshot_tree(ws: &SharedWs) -> Option<String> {
    let mut g = ws.lock().ok()?;
    let action = r#"{"Snapshot":{"name":"playground","format":"compact"}}"#;
    g.send(Message::Text(action.into())).ok()?;
    let inner = read_event_blocking(&mut g, "BlueprintSnapshot", 3000)?;
    inner
        .get("data")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

/// Build a composition plan for an instruction without executing it.
/// Used by collaborative mode.
fn propose_composition(llm: &LlmClient, tree: &str, instruction: &str) -> Option<String> {
    let mut messages = vec![
        json!({ "role": "system", "content": COMPOSITION_SYSTEM_PROMPT }),
        json!({
            "role": "user",
            "content": format!(
                "Current UI:\n{}\n\nInstruction: {}\n\nRespond with JSON composition commands.",
                tree, instruction
            ),
        }),
    ];
    call_with_validation(llm, &mut messages, COMPOSE_MAX_ATTEMPTS)
}

/// Run the LLM with retry until it produces a JSON action that passes
/// `Tower::is_valid_action`. Returns the action JSON, or None if all
/// attempts fail.
fn call_with_validation(
    llm: &LlmClient,
    messages: &mut Vec<Value>,
    max_attempts: u32,
) -> Option<String> {
    for attempt in 0..max_attempts {
        let response = match llm.chat(messages) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("[Playground] LLM call failed: {}", e);
                return None;
            }
        };
        let trimmed = response.trim();
        messages.push(json!({ "role": "assistant", "content": trimmed }));

        if let Some(j) = Tower::extract_json(trimmed) {
            if Tower::is_valid_action(&j) {
                return Some(j);
            }
            eprintln!(
                "[Playground] Invalid action (attempt {}/{}): {}",
                attempt + 1,
                max_attempts,
                j
            );
            messages.push(json!({
                "role": "user",
                "content":
                    "Your response was not a valid composition command. Respond with ONLY a JSON object using AddWidget, ConfigureWidget, RemoveWidget, MoveWidget, ClearChildren, CreateTabLayout, CreateSplitLayout, CreateFormSection, CreateWindowRegion, Annotate, or a {\"Sequence\":[...]} of those.",
            }));
        } else if trimmed.is_empty() {
            eprintln!(
                "[Playground] Empty response (attempt {}/{})",
                attempt + 1,
                max_attempts
            );
            messages.push(json!({
                "role": "user",
                "content": "You returned an empty response. Send a JSON composition command.",
            }));
        } else {
            eprintln!(
                "[Playground] Non-JSON response (attempt {}/{}): {}",
                attempt + 1,
                max_attempts,
                trimmed
            );
            messages.push(json!({
                "role": "user",
                "content": "Your response was not valid JSON. Respond with ONLY a raw JSON object. No markdown.",
            }));
        }
    }
    None
}

/// Convert a (possibly Sequence-wrapped) command JSON into orchestrator
/// instructions and execute them through `WsDispatcher`. Returns
/// `(ops_succeeded, ops_total)`.
fn execute_commands(ws: &SharedWs, cmd_json: &str, label: &str) -> Result<(u32, u32), String> {
    let parsed: Value = serde_json::from_str(cmd_json).map_err(|e| format!("parse: {}", e))?;
    let cmd_list: Vec<Value> = if let Some(seq) = parsed.get("Sequence").and_then(|s| s.as_array())
    {
        seq.clone()
    } else {
        vec![parsed.clone()]
    };

    let directive_id = CompositeId::new_directive();
    let mut directive = Directive::new(directive_id, format!("playground: {}", label), true);
    let mut task = Task::new(
        CompositeId::new_task(directive_id.directive_id()),
        "composition".to_string(),
        FailureMode::StopOnFirst,
    );

    let mut skipped = 0u32;
    for cmd in &cmd_list {
        if let Some(instruction) = value_to_instruction(cmd) {
            let op_id = CompositeId::new_operation(directive_id.directive_id(), task.id.task_id());
            task.add_operation(Operation::new(op_id, instruction));
        } else {
            skipped += 1;
        }
    }
    directive.add_task(task);

    let dispatcher = WsDispatcher::new(Arc::clone(ws), 3000);
    let _result = directive.execute(&dispatcher);

    let ops_succeeded = directive
        .tasks
        .iter()
        .flat_map(|t| &t.operations)
        .filter(|op| matches!(op.state, State::Completed))
        .count() as u32;
    let ops_failed = directive
        .tasks
        .iter()
        .flat_map(|t| &t.operations)
        .filter(|op| matches!(op.state, State::Failed))
        .count() as u32;

    if skipped > 0 {
        eprintln!(
            "[Playground]   ({} command(s) skipped — unrecognized)",
            skipped
        );
    }

    Ok((ops_succeeded, ops_succeeded + ops_failed))
}

#[allow(dead_code)]
fn update_widget_count(state: &Arc<Mutex<TowerState>>, tree: &str) {
    let count = tree.lines().filter(|l| !l.trim().is_empty()).count() as u32;
    if let Ok(mut s) = state.lock() {
        s.widget_count = count;
    }
}

/// Render a composition plan in a human-readable form for the
/// collaborative-mode prompt.
fn pretty_print_actions(cmd_json: &str) -> String {
    let parsed: Value = match serde_json::from_str(cmd_json) {
        Ok(v) => v,
        Err(_) => return cmd_json.to_string(),
    };

    let cmd_list: Vec<Value> = if let Some(seq) = parsed.get("Sequence").and_then(|s| s.as_array())
    {
        seq.clone()
    } else {
        vec![parsed.clone()]
    };

    let mut out = String::new();
    for (i, cmd) in cmd_list.iter().enumerate() {
        if let Some(obj) = cmd.as_object() {
            for (key, val) in obj {
                let mut line = format!("  {}. {}", i + 1, key);
                if let Some(parent) = val.get("parent_id").and_then(|v| v.as_u64()) {
                    line.push_str(&format!(" parent={}", parent));
                }
                if let Some(wtype) = val.get("widget_type").and_then(|v| v.as_str()) {
                    line.push_str(&format!(" type={}", wtype));
                }
                if let Some(wid) = val.get("widget_id").and_then(|v| v.as_u64()) {
                    line.push_str(&format!(" id={}", wid));
                }
                if let Some(text) = val
                    .get("config")
                    .and_then(|c| c.get("text"))
                    .and_then(|v| v.as_str())
                {
                    line.push_str(&format!(" text=\"{}\"", text));
                }
                if let Some(ph) = val
                    .get("config")
                    .and_then(|c| c.get("placeholder"))
                    .and_then(|v| v.as_str())
                {
                    line.push_str(&format!(" placeholder=\"{}\"", ph));
                }
                if let Some(title) = val.get("title").and_then(|v| v.as_str()) {
                    line.push_str(&format!(" title=\"{}\"", title));
                }
                if let Some(tabs) = val.get("tabs").and_then(|v| v.as_array()) {
                    let names: Vec<&str> = tabs.iter().filter_map(|t| t.as_str()).collect();
                    line.push_str(&format!(" tabs={:?}", names));
                }
                out.push_str(&line);
                out.push('\n');
            }
        }
    }
    if out.is_empty() {
        out.push_str(cmd_json);
    }
    out
}
