//! A single composition operation.

use crate::agent::orchestrator::{
    error::{DirectiveError, Outcome, State},
    id::CompositeId,
    instruction::Instruction,
};

/// A single executable composition operation.
#[derive(Debug, Clone)]
pub struct Operation {
    pub id: CompositeId,
    pub instruction: Instruction,
    pub state: State,
    pub outcome: Outcome,
}

impl Operation {
    pub fn new(id: CompositeId, instruction: Instruction) -> Self {
        Self {
            id,
            instruction,
            state: State::New,
            outcome: Outcome::None,
        }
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
