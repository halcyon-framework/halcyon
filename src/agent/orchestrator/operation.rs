//! A single composition operation.
//!
//! An Operation wraps an Instruction and dispatches it through
//! a Dispatcher. The Operation tracks its own execution state
//! and outcome.

use crate::agent::orchestrator::{
    error::{DirectiveError, Outcome, State},
    id::CompositeId,
    instruction::Instruction,
};

/// Trait for dispatching composition instructions to the engine.
///
/// The dispatcher sends an Instruction, blocks until the engine
/// processes it, and returns the result JSON.
///
/// Tower implements this using the agent action/event channels.
/// MCP Bridge could implement it using direct WebSocket.
pub trait Dispatcher {
    /// Dispatch a single instruction. Returns the engine's response
    /// as a JSON Value, or an error if dispatch/processing failed.
    fn dispatch(&self, instruction: &Instruction) -> Result<serde_json::Value, DirectiveError>;
}

/// A single executable composition operation.
#[derive(Debug, Clone)]
pub struct Operation {
    pub id: CompositeId,
    pub instruction: Instruction,
    pub state: State,
    pub outcome: Outcome,
    /// The engine's response JSON (widget_id, content_ids, etc.)
    pub result: Option<serde_json::Value>,
}

impl Operation {
    pub fn new(id: CompositeId, instruction: Instruction) -> Self {
        Self {
            id,
            instruction,
            state: State::New,
            outcome: Outcome::None,
            result: None,
        }
    }

    /// Execute this operation via the given dispatcher.
    pub fn execute(&mut self, dispatcher: &dyn Dispatcher) -> Result<(), DirectiveError> {
        if !self.state.is_new() {
            return Ok(());
        }

        self.state = State::Running;

        match dispatcher.dispatch(&self.instruction) {
            Ok(response) => {
                // Check if the response indicates success
                let success = response
                    .pointer("/kind/CompositionResult/success")
                    .or_else(|| response.pointer("/kind/AssemblyResult/success"))
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);

                if success {
                    self.state = State::Completed;
                    self.outcome = Outcome::Success;
                    self.result = Some(response);
                    Ok(())
                } else {
                    let message = response
                        .pointer("/kind/CompositionResult/message")
                        .or_else(|| response.pointer("/kind/AssemblyResult/message"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("Unknown failure")
                        .to_string();
                    self.state = State::Failed;
                    self.outcome = Outcome::Failure(message.clone());
                    self.result = Some(response);
                    Err(DirectiveError::OperationFailed { details: message })
                }
            }
            Err(e) => {
                self.state = State::Failed;
                self.outcome = Outcome::Failure(e.to_string());
                Err(e)
            }
        }
    }

    /// Extract widget_id from a successful CompositionResult.
    pub fn widget_id(&self) -> Option<u64> {
        self.result
            .as_ref()?
            .pointer("/kind/CompositionResult/widget_id")
            .and_then(|v| v.as_u64())
    }

    /// Extract assembly IDs from a successful AssemblyResult.
    pub fn assembly_ids(&self) -> Option<&serde_json::Value> {
        self.result
            .as_ref()?
            .pointer("/kind/AssemblyResult/ids")
    }
}

/// Events emitted by an operation.
#[derive(Debug, Clone)]
pub enum OperationEvent {
    Started,
    Completed(Outcome),
    Failed { reason: String },
    Cancelled,
}
