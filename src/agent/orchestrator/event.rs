use crate::agent::orchestrator::error::Outcome;
use crate::agent::orchestrator::id::CompositeId;
use chrono::{DateTime, Utc};

#[derive(Debug, Clone)]
pub enum DirectiveEvent {
    Started {
        directive_id: u64,
        timestamp: DateTime<Utc>,
    },

    TaskStarted {
        directive_id: u64,
        task_id: u64,
        name: String,
        timestamp: DateTime<Utc>,
    },

    TaskCompleted {
        directive_id: u64,
        task_id: u64,
        outcome: Outcome,
        timestamp: DateTime<Utc>,
    },

    TaskFailed {
        directive_id: u64,
        task_id: u64,
        reason: String,
        failed_operations: Vec<u64>,
        timestamp: DateTime<Utc>,
    },

    TaskPartiallyCompleted {
        directive_id: u64,
        task_id: u64,
        successful_operations: Vec<u64>,
        failed_operations: Vec<u64>,
        timestamp: DateTime<Utc>,
    },

    Cleanup {
        directive_id: u64,
        task_ids: Vec<u64>,
        reason: String,
        timestamp: DateTime<Utc>,
    },

    Cancelled {
        directive_id: u64,
        timestamp: DateTime<Utc>,
    },

    Failed {
        directive_id: u64,
        reason: String,
        failed_tasks: Vec<u64>,
        timestamp: DateTime<Utc>,
    },

    PartiallyCompleted {
        directive_id: u64,
        successful_tasks: Vec<u64>,
        failed_tasks: Vec<u64>,
        timestamp: DateTime<Utc>,
    },

    Completed {
        directive_id: u64,
        timestamp: DateTime<Utc>,
    },
}
