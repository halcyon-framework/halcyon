// RFC-HAL-228: NavigationHost — Navigation State Authority & Resolution
// Policy/orchestration layer only — no UI, no rendering, no timing.
//
// Binding invariants (mechanically true):
// INV-228-A1: Single navigation authority
// INV-228-A2: Controls are stateless
// INV-228-B1: Explicit intent input
// INV-228-B2: Deterministic resolution
// INV-228-C1: Push, not pull
// INV-228-C2: No widget querying
// INV-228-D1: All navigation controls are projections
// INV-228-D2: No partial updates

/// Identifies a navigation node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NavigationNodeId(pub u32);

/// Navigation intent emitted by controls (INV-228-B1).
/// Controls emit these; they never mutate navigation state directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationIntent {
    /// Navigate to a specific node.
    NavigateTo(NavigationNodeId),
    /// Navigate back one level in the path.
    NavigateBack,
}

/// Authoritative navigation state (INV-228-A1, D2).
/// Atomically updated. Controls project from this, never mutate it.
#[derive(Debug, Clone)]
pub struct NavigationState {
    /// The current active node.
    pub current: NavigationNodeId,
    /// The full path from root to current node (inclusive).
    pub path: Vec<NavigationNodeId>,
}

/// Single source of truth for navigation state (INV-228-A1).
/// No IO, no timing, no widget references (INV-228-C2).
pub struct NavigationHost {
    state: NavigationState,
}

impl NavigationHost {
    /// Create a host with a root node.
    pub fn new(root: NavigationNodeId) -> Self {
        Self {
            state: NavigationState {
                current: root,
                path: vec![root],
            },
        }
    }

    /// Apply a navigation intent (INV-228-B1, B2).
    /// Deterministic: same state + same intent → same result.
    /// Returns the new state for projections to consume (INV-228-C1).
    pub fn apply(&mut self, intent: NavigationIntent) -> &NavigationState {
        match intent {
            NavigationIntent::NavigateTo(id) => {
                if let Some(pos) = self.state.path.iter().position(|n| *n == id) {
                    // Ancestor: truncate path to that node
                    self.state.path.truncate(pos + 1);
                } else {
                    // New node: append to path
                    self.state.path.push(id);
                }
                self.state.current = id;
            }
            NavigationIntent::NavigateBack => {
                if self.state.path.len() > 1 {
                    self.state.path.pop();
                    self.state.current = *self.state.path.last().unwrap();
                }
            }
        }
        &self.state
    }

    /// Read-only access to current navigation state (INV-228-C1).
    pub fn state(&self) -> &NavigationState {
        &self.state
    }

    /// Current active node.
    pub fn current(&self) -> NavigationNodeId {
        self.state.current
    }

    /// Current path (root to current, inclusive).
    pub fn path(&self) -> &[NavigationNodeId] {
        &self.state.path
    }
}
