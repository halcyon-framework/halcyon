//! Top-level composition directive.

use crate::agent::orchestrator::{
    error::{DirectiveError, Outcome, State},
    event::DirectiveEvent,
    id::CompositeId,
    task::Task,
};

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
}
