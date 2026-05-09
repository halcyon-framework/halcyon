//! Top-level composition directive.
//!
//! A Directive contains one or more Tasks. Tasks execute
//! sequentially (strict_completion=true) or independently.
//! Each Task dispatches its Operations through the Dispatcher.

use crate::agent::orchestrator::{
    error::{DirectiveError, Outcome, State},
    id::CompositeId,
    operation::Dispatcher,
    task::{Task, TaskEvent},
};

/// Result of executing a directive.
#[derive(Debug, Clone)]
pub struct DirectiveResult {
    pub directive_id: u64,
    pub state: State,
    pub outcome: Outcome,
    pub task_events: Vec<TaskEvent>,
    pub tasks_succeeded: usize,
    pub tasks_failed: usize,
}

/// A directive: a complete composition plan.
#[derive(Debug, Clone)]
pub struct Directive {
    pub id: CompositeId,
    pub name: String,
    pub tasks: Vec<Task>,
    pub state: State,
    pub strict_completion: bool,
    pub outcome: Outcome,
}

impl Directive {
    pub fn new(id: CompositeId, name: String, strict_completion: bool) -> Self {
        Self {
            id,
            name,
            tasks: vec![],
            state: State::New,
            strict_completion,
            outcome: Outcome::None,
        }
    }

    pub fn add_task(&mut self, task: Task) {
        self.tasks.push(task);
    }

    /// Execute the entire directive.
    ///
    /// Tasks execute sequentially. Each task dispatches its
    /// operations through the provided Dispatcher.
    ///
    /// If `strict_completion` is true, the directive stops on
    /// the first task failure. Otherwise, all tasks execute
    /// and failures are collected.
    pub fn execute(&mut self, dispatcher: &dyn Dispatcher) -> DirectiveResult {
        if !self.state.is_new() {
            return DirectiveResult {
                directive_id: self.id.directive_id(),
                state: self.state,
                outcome: self.outcome.clone(),
                task_events: vec![],
                tasks_succeeded: 0,
                tasks_failed: 0,
            };
        }

        self.state = State::Running;
        let mut all_events = Vec::new();
        let mut tasks_succeeded = 0;
        let mut tasks_failed = 0;

        for task in &mut self.tasks {
            match task.execute(dispatcher) {
                Ok(events) => {
                    let task_ok = matches!(task.state, State::Completed);
                    if task_ok {
                        tasks_succeeded += 1;
                    } else {
                        tasks_failed += 1;
                    }
                    all_events.extend(events);

                    // Strict mode: abort on first failure
                    if !task_ok && self.strict_completion {
                        self.state = State::Failed;
                        self.outcome = Outcome::Failure(format!(
                            "Task '{}' failed in strict mode",
                            task.name
                        ));
                        return DirectiveResult {
                            directive_id: self.id.directive_id(),
                            state: self.state,
                            outcome: self.outcome.clone(),
                            task_events: all_events,
                            tasks_succeeded,
                            tasks_failed,
                        };
                    }
                }
                Err(e) => {
                    tasks_failed += 1;

                    if self.strict_completion {
                        self.state = State::Failed;
                        self.outcome = Outcome::Failure(e.to_string());
                        return DirectiveResult {
                            directive_id: self.id.directive_id(),
                            state: self.state,
                            outcome: self.outcome.clone(),
                            task_events: all_events,
                            tasks_succeeded,
                            tasks_failed,
                        };
                    }
                }
            }
        }

        // Final state
        if tasks_failed == 0 {
            self.state = State::Completed;
            self.outcome = Outcome::Success;
        } else if tasks_succeeded > 0 {
            self.state = State::PartiallyCompleted;
            self.outcome = Outcome::Failure(format!(
                "{}/{} tasks failed",
                tasks_failed,
                tasks_succeeded + tasks_failed
            ));
        } else {
            self.state = State::Failed;
            self.outcome = Outcome::Failure("All tasks failed".into());
        }

        DirectiveResult {
            directive_id: self.id.directive_id(),
            state: self.state,
            outcome: self.outcome.clone(),
            task_events: all_events,
            tasks_succeeded,
            tasks_failed,
        }
    }
}
