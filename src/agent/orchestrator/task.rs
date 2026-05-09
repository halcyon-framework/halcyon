//! A group of composition operations.

use crate::agent::orchestrator::{
    error::{DirectiveError, FailureMode, Outcome, State},
    id::CompositeId,
    operation::Operation,
};

/// Events emitted by a task.
#[derive(Debug, Clone)]
pub enum TaskEvent {
    Started { task_id: u64, directive_id: u64 },
    OperationStarted { task_id: u64, operation_id: u64 },
    OperationCompleted { task_id: u64, operation_id: u64, outcome: Outcome },
    OperationFailed { task_id: u64, operation_id: u64, error: String },
    Completed { task_id: u64 },
    Failed { task_id: u64, reason: String },
}

/// A task: an ordered group of operations.
#[derive(Debug, Clone)]
pub struct Task {
    pub id: CompositeId,
    pub name: String,
    pub operations: Vec<Operation>,
    pub state: State,
    pub failure_mode: FailureMode,
    pub outcome: Outcome,
}

impl Task {
    pub fn new(id: CompositeId, name: String, failure_mode: FailureMode) -> Self {
        Self {
            id,
            name,
            operations: vec![],
            state: State::New,
            failure_mode,
            outcome: Outcome::None,
        }
    }

    pub fn add_operation(&mut self, operation: Operation) {
        self.operations.push(operation);
    }
}
