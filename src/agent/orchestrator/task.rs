//! A group of composition operations.
//!
//! Operations execute sequentially. Each operation can access
//! results from prior operations (e.g., parent IDs from assemblies).

use crate::agent::orchestrator::{
    error::{DirectiveError, FailureMode, Outcome, State},
    id::CompositeId,
    operation::{Dispatcher, Operation},
};

/// Events emitted by a task.
#[derive(Debug, Clone)]
pub enum TaskEvent {
    Started {
        task_id: u64,
        directive_id: u64,
    },
    OperationStarted {
        task_id: u64,
        operation_id: u64,
    },
    OperationCompleted {
        task_id: u64,
        operation_id: u64,
        outcome: Outcome,
    },
    OperationFailed {
        task_id: u64,
        operation_id: u64,
        error: String,
    },
    Completed {
        task_id: u64,
    },
    Failed {
        task_id: u64,
        reason: String,
        failed_operations: Vec<u64>,
    },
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

    /// Execute all operations sequentially via the given dispatcher.
    /// Returns a list of TaskEvents for the caller to process.
    pub fn execute(
        &mut self,
        dispatcher: &dyn Dispatcher,
    ) -> Result<Vec<TaskEvent>, DirectiveError> {
        if !self.state.is_new() {
            return Ok(vec![]);
        }

        self.state = State::Running;
        let mut events = Vec::new();
        let mut failed_ops = Vec::new();

        events.push(TaskEvent::Started {
            task_id: self.id.task_id() as u64,
            directive_id: self.id.directive_id(),
        });

        for op in &mut self.operations {
            let op_id: u64 = op.id.operation_id() as u64;

            events.push(TaskEvent::OperationStarted {
                task_id: self.id.task_id() as u64,
                operation_id: op_id,
            });

            match op.execute(dispatcher) {
                Ok(()) => {
                    events.push(TaskEvent::OperationCompleted {
                        task_id: self.id.task_id() as u64,
                        operation_id: op_id,
                        outcome: op.outcome.clone(),
                    });
                }
                Err(e) => {
                    failed_ops.push(op_id);
                    events.push(TaskEvent::OperationFailed {
                        task_id: self.id.task_id() as u64,
                        operation_id: op_id,
                        error: e.to_string(),
                    });

                    if matches!(self.failure_mode, FailureMode::StopOnFirst) {
                        self.state = State::Failed;
                        self.outcome = Outcome::Failure(e.to_string());
                        events.push(TaskEvent::Failed {
                            task_id: self.id.task_id() as u64,
                            reason: e.to_string(),
                            failed_operations: failed_ops,
                        });
                        return Err(e);
                    }
                }
            }
        }

        if failed_ops.is_empty() {
            self.state = State::Completed;
            self.outcome = Outcome::Success;
            events.push(TaskEvent::Completed {
                task_id: self.id.task_id() as u64,
            });
        } else {
            self.state = State::PartiallyCompleted;
            self.outcome = Outcome::Failure(format!(
                "{} operations failed",
                failed_ops.len()
            ));
            events.push(TaskEvent::Failed {
                task_id: self.id.task_id() as u64,
                reason: format!("{} operations failed", failed_ops.len()),
                failed_operations: failed_ops,
            });
        }

        Ok(events)
    }
}
