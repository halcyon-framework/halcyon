use std::fmt::{Display, Formatter};

#[derive(Debug, Clone)]
pub enum DirectiveError {
    /// A task or operation failed.
    OperationFailed { details: String },

    /// Directive has no tasks.
    Empty,

    /// Generic error.
    Other(String),
}

impl Display for DirectiveError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OperationFailed { details } => write!(f, "Operation failed: {}", details),
            Self::Empty => write!(f, "Directive has no tasks"),
            Self::Other(msg) => write!(f, "{}", msg),
        }
    }
}

impl std::error::Error for DirectiveError {}

/// Execution state.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub enum State {
    #[default]
    New,
    Running,
    Completed,
    PartiallyCompleted,
    Failed,
    Aborted,
}

impl State {
    pub fn is_new(&self) -> bool {
        matches!(self, Self::New)
    }
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::Completed | Self::PartiallyCompleted | Self::Failed | Self::Aborted
        )
    }
}

/// Execution outcome.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum Outcome {
    #[default]
    None,
    Success,
    Failure(String),
    Cancelled,
}

/// Failure handling policy.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub enum FailureMode {
    /// Stop on first failure, clean up completed operations.
    #[default]
    StopOnFirst,

    /// Continue executing remaining operations.
    ContinueOnFailure,
}
