// SPEC-PLAYGROUND: Composition loops for the Agent Playground.
//
// Two cooperative drivers that share Tower's connection setup:
//
//   * `run_autonomous`     — plan/compose/inspect/refine cycle.
//                            Given an objective, breaks it into screens
//                            and iterates until each section is "DONE"
//                            or the exchange budget is exhausted.
//
//   * `run_collaborative`  — read instruction from stdin, propose a plan,
//                            ask the human for approval, execute.
//
// Both loops reuse Tower's control-channel-grade primitives:
//   - LlmClient for chat completions
//   - WsDispatcher + Directive/Task/Operation for execution
//   - read_event_blocking + Snapshot for tree inspection
//   - value_to_instruction for AgentAction → Instruction conversion
//   - extract_json + is_valid_action for response sanitisation

use crate::agent::llm_client::LlmClient;
use crate::agent::orchestrator::{
    State, directive::Directive, dispatch::WsDispatcher, error::FailureMode, id::CompositeId,
    operation::Operation, task::Task,
};
use crate::agent::tower::{
    COMPOSITION_SYSTEM_PROMPT, SharedWs, Tower, TowerState, read_event_blocking,
    value_to_instruction,
};
use serde_json::Value;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tungstenite::Message;

const PLAN_SYSTEM_PROMPT: &str = r#"You are planning the structure of a UI for a given objective.

Break the objective into screens or major sections. Respond with JSON ONLY:

{"screens":["short description of screen 1","short description of screen 2"]}

Rules:
- Maximum 6 screens.
- Each description under 80 characters.
- No markdown, no preamble, no explanation.
- Raw JSON object only."#;

const REFINE_SYSTEM_PROMPT: &str = r#"You are reviewing a partially built Halcyon UI section against its target description.

You receive:
- The current widget tree (compact format).
- The target description for this section.

Decide if the section is complete. Respond with EXACTLY one of:

  {"status":"DONE"}

  {"status":"REFINE","commands":<JSON>}

Where <JSON> is either a single composition action object
(AddWidget, ConfigureWidget, RemoveWidget, MoveWidget, ClearChildren,
CreateTabLayout, CreateSplitLayout, CreateFormSection, CreateWindowRegion,
Annotate) or a {"Sequence":[...]} of those actions.

Raw JSON only. No markdown. No explanation."#;

const MAX_REFINE_ITERATIONS: u32 = 4;
const PLAN_MAX_ATTEMPTS: u32 = 3;
const COMPOSE_MAX_ATTEMPTS: u32 = 3;

/// Result of a single inspect-and-refine round.
enum InspectOutcome {
    Done,
    Refined { ok: u32, total: u32 },
}

/// Plan → Compose → Inspect → Refine cycle for a given objective.
///
/// Stops when:
///   - all planned screens are processed and marked DONE, OR
///   - `max_exchanges` LLM calls have been made (compose + each refine
///     count as one exchange each), OR
///   - shutdown is signalled.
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

    // Brief pause so the UI can finish initial layout.
    thread::sleep(Duration::from_millis(500));

    // 1. Plan phase.
    let screens = match plan_screens(llm, &objective) {
        Some(s) if !s.is_empty() => s,
        _ => {
            eprintln!("[Playground] Planning failed or returned no screens. Stopping.");
            return;
        }
    };

    eprintln!("[Playground] Plan: {} screen(s)", screens.len());
    for (i, s) in screens.iter().enumerate() {
        eprintln!("[Playground]   {}. {}", i + 1, s);
    }

    let mut total_exchanges: u32 = 1; // plan counted as one exchange

    // 2. For each screen: compose, inspect, refine.
    for (i, screen) in screens.iter().enumerate() {
        if shutdown.load(Ordering::Relaxed) {
            break;
        }
        if total_exchanges >= max_exchanges {
            eprintln!(
                "[Playground] Exchange budget reached ({}/{}). Stopping.",
                total_exchanges, max_exchanges
            );
            break;
        }

        eprintln!();
        eprintln!(
            "[Playground] Screen {}/{}: {}",
            i + 1,
            screens.len(),
            screen
        );

        // Compose.
        if let Ok(mut s) = state.lock() {
            s.processing = true;
        }
        let compose_result = compose_section(llm, ws, state, screen);
        if let Ok(mut s) = state.lock() {
            s.processing = false;
        }
        total_exchanges += 1;

        match compose_result {
            Ok((ok, total)) => eprintln!(
                "[Playground]   Composed: {}/{} operation(s) succeeded",
                ok, total
            ),
            Err(e) => {
                eprintln!("[Playground]   Compose error: {}", e);
                continue;
            }
        }

        // Inspect + refine.
        for refine_iter in 0..MAX_REFINE_ITERATIONS {
            if shutdown.load(Ordering::Relaxed) {
                break;
            }
            if total_exchanges >= max_exchanges {
                eprintln!("[Playground]   Exchange budget reached during refinement.");
                break;
            }

            if let Ok(mut s) = state.lock() {
                s.processing = true;
            }
            let outcome = inspect_and_refine(llm, ws, state, screen);
            if let Ok(mut s) = state.lock() {
                s.processing = false;
            }
            total_exchanges += 1;

            match outcome {
                Ok(InspectOutcome::Done) => {
                    eprintln!("[Playground]   Section DONE");
                    break;
                }
                Ok(InspectOutcome::Refined { ok, total }) => {
                    eprintln!(
                        "[Playground]   Refine {}/{}: {}/{} operation(s) succeeded",
                        refine_iter + 1,
                        MAX_REFINE_ITERATIONS,
                        ok,
                        total
                    );
                }
                Err(e) => {
                    eprintln!("[Playground]   Inspect error: {}", e);
                    break;
                }
            }
        }
    }

    eprintln!();
    eprintln!(
        "[Playground] Autonomous run complete. {} LLM exchange(s) used.",
        total_exchanges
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

// ---- shared helpers -----------------------------------------------------

/// Ask the LLM to break the objective into screens. Returns the screen
/// descriptions, or None on parse / network failure.
fn plan_screens(llm: &LlmClient, objective: &str) -> Option<Vec<String>> {
    let mut messages = vec![
        serde_json::json!({
            "role": "system",
            "content": PLAN_SYSTEM_PROMPT,
        }),
        serde_json::json!({
            "role": "user",
            "content": format!("Objective:\n{}", objective),
        }),
    ];

    for attempt in 0..PLAN_MAX_ATTEMPTS {
        let response = match llm.chat(&messages) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("[Playground] Plan LLM call failed: {}", e);
                return None;
            }
        };
        let trimmed = response.trim();
        messages.push(serde_json::json!({"role": "assistant", "content": trimmed}));

        if let Some(json) = Tower::extract_json(trimmed) {
            if let Ok(parsed) = serde_json::from_str::<Value>(&json) {
                if let Some(arr) = parsed.get("screens").and_then(|v| v.as_array()) {
                    let screens: Vec<String> = arr
                        .iter()
                        .filter_map(|v| v.as_str().map(|s| s.trim().to_string()))
                        .filter(|s| !s.is_empty())
                        .collect();
                    if !screens.is_empty() {
                        return Some(screens);
                    }
                }
            }
        }

        eprintln!(
            "[Playground] Plan response invalid (attempt {}/{}): {}",
            attempt + 1,
            PLAN_MAX_ATTEMPTS,
            trimmed
        );
        messages.push(serde_json::json!({
            "role": "user",
            "content":
                "Respond with ONLY the JSON object {\"screens\":[\"...\"]}. No prose, no markdown.",
        }));
    }
    None
}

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

/// Build composition commands for a screen description and execute them.
fn compose_section(
    llm: &LlmClient,
    ws: &SharedWs,
    state: &Arc<Mutex<TowerState>>,
    screen: &str,
) -> Result<(u32, u32), String> {
    let tree = snapshot_tree(ws).ok_or_else(|| "snapshot failed".to_string())?;
    update_widget_count(state, &tree);

    let mut messages = vec![
        serde_json::json!({
            "role": "system",
            "content": COMPOSITION_SYSTEM_PROMPT,
        }),
        serde_json::json!({
            "role": "user",
            "content": format!(
                "Current UI:\n{}\n\nBuild this section:\n{}\n\nRespond with JSON composition commands (use Sequence for multiple).",
                tree, screen
            ),
        }),
    ];

    let cmd_json = call_with_validation(llm, &mut messages, COMPOSE_MAX_ATTEMPTS)
        .ok_or_else(|| "LLM did not produce valid composition commands".to_string())?;

    execute_commands(ws, &cmd_json, screen)
}

/// One round of inspect + (optional) refine. Returns Done if the LLM is
/// satisfied, Refined with execution counts otherwise.
fn inspect_and_refine(
    llm: &LlmClient,
    ws: &SharedWs,
    state: &Arc<Mutex<TowerState>>,
    screen: &str,
) -> Result<InspectOutcome, String> {
    let tree = snapshot_tree(ws).ok_or_else(|| "snapshot failed".to_string())?;
    update_widget_count(state, &tree);

    let messages = vec![
        serde_json::json!({
            "role": "system",
            "content": REFINE_SYSTEM_PROMPT,
        }),
        serde_json::json!({
            "role": "user",
            "content": format!(
                "Current UI:\n{}\n\nTarget for this section:\n{}",
                tree, screen
            ),
        }),
    ];

    let response = llm
        .chat(&messages)
        .map_err(|e| format!("LLM call failed: {}", e))?;
    let trimmed = response.trim();
    let json = Tower::extract_json(trimmed).ok_or_else(|| "no JSON in response".to_string())?;
    let parsed: Value = serde_json::from_str(&json).map_err(|e| format!("parse error: {}", e))?;

    let status = parsed.get("status").and_then(|v| v.as_str()).unwrap_or("");

    if status.eq_ignore_ascii_case("DONE") {
        return Ok(InspectOutcome::Done);
    }
    if !status.eq_ignore_ascii_case("REFINE") {
        // Treat unknown status as DONE to avoid runaway loops.
        return Ok(InspectOutcome::Done);
    }

    let commands = parsed
        .get("commands")
        .ok_or_else(|| "REFINE response missing 'commands'".to_string())?;
    let commands_str = serde_json::to_string(commands).unwrap_or_default();

    if !Tower::is_valid_action(&commands_str) {
        return Err(format!("REFINE commands invalid: {}", commands_str));
    }

    let (ok, total) = execute_commands(ws, &commands_str, screen)?;
    Ok(InspectOutcome::Refined { ok, total })
}

/// Build a composition plan for an instruction without executing it.
/// Used by collaborative mode.
fn propose_composition(llm: &LlmClient, tree: &str, instruction: &str) -> Option<String> {
    let mut messages = vec![
        serde_json::json!({
            "role": "system",
            "content": COMPOSITION_SYSTEM_PROMPT,
        }),
        serde_json::json!({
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
        messages.push(serde_json::json!({"role": "assistant", "content": trimmed}));

        if let Some(json) = Tower::extract_json(trimmed) {
            if Tower::is_valid_action(&json) {
                return Some(json);
            }
            eprintln!(
                "[Playground] Invalid action (attempt {}/{}): {}",
                attempt + 1,
                max_attempts,
                json
            );
            messages.push(serde_json::json!({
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
            messages.push(serde_json::json!({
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
            messages.push(serde_json::json!({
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
