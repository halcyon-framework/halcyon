// RFC-HAL-228: NavigationHost — Navigation State Authority & Resolution
// RFC-HAL-231: Application Navigation Guard and Resolution Override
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
// INV-NG-231-07: Guard consulted for every navigation execution
// INV-NG-231-04: Deny stops execution, no state mutation
// INV-NG-231-06: ReplaceWith re-enters resolution and re-consults guard
// INV-NG-231-08: No guard installed = Allow (identical to previous behavior)
// INV-NG-231-09: No "back disabled" state in NavigationHost

use std::any::Any;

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

/// Guard decision for a resolved navigation transition (RFC-HAL-231 §3.2).
/// Exactly one of: Allow, Deny, ReplaceWith.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardDecision {
    /// Execute the resolved candidate transition.
    Allow,
    /// Do not execute. No state mutation. No history mutation (INV-NG-231-04).
    Deny,
    /// Discard original intent, re-resolve with this new intent, re-consult guard (INV-NG-231-06).
    ReplaceWith(NavigationIntent),
}

/// Application-owned navigation guard (RFC-HAL-231 §3).
/// Consulted before every navigation execution (INV-NG-231-07).
/// The guard MUST NOT execute navigation or mutate NavigationHost directly (INV-NG-231-03).
pub trait NavigationGuard {
    /// Evaluate a resolved navigation transition.
    /// `intent`: the navigation intent being evaluated.
    /// `from`: current navigation state.
    /// `to`: resolved candidate state.
    /// `context`: optional opaque application-owned payload.
    fn evaluate(
        &self,
        intent: &NavigationIntent,
        from: &NavigationState,
        to: &NavigationState,
        context: Option<&dyn Any>,
    ) -> GuardDecision;
}

/// Single source of truth for navigation state (INV-228-A1).
/// No IO, no timing, no widget references (INV-228-C2).
/// No "back disabled" flags, counters, or special stacks (INV-NG-231-09).
pub struct NavigationHost {
    state: NavigationState,
    guard: Option<Box<dyn NavigationGuard>>,
}

/// Maximum ReplaceWith re-entry depth before fail-safe deny.
/// Recursion protection, not policy (RFC-HAL-231 §3.2).
const MAX_REPLACE_DEPTH: u32 = 8;

impl NavigationHost {
    /// Create a host with a root node.
    pub fn new(root: NavigationNodeId) -> Self {
        Self {
            state: NavigationState {
                current: root,
                path: vec![root],
            },
            guard: None,
        }
    }

    /// Install a navigation guard (RFC-HAL-231).
    /// The guard is consulted for every navigation execution (INV-NG-231-07).
    pub fn set_guard(&mut self, guard: Box<dyn NavigationGuard>) {
        self.guard = Some(guard);
    }

    /// Remove the installed guard. Behavior reverts to default Allow (INV-NG-231-08).
    pub fn clear_guard(&mut self) {
        self.guard = None;
    }

    /// Apply a navigation intent (INV-228-B1, B2).
    /// Guard-gated: all execution passes through the guard seam (INV-NG-231-07).
    /// Deterministic: same state + same intent + same guard → same result.
    pub fn apply(&mut self, intent: NavigationIntent) -> &NavigationState {
        self.apply_guarded(intent, None)
    }

    /// Apply a navigation intent with an opaque application context payload.
    /// Guard-gated: all execution passes through the guard seam (INV-NG-231-07).
    pub fn apply_with_context(
        &mut self,
        intent: NavigationIntent,
        context: &dyn Any,
    ) -> &NavigationState {
        self.apply_guarded(intent, Some(context))
    }

    /// Single choke point for all navigation execution (INV-NG-231-07).
    /// After resolution, before any state mutation: consult the guard.
    /// ReplaceWith re-enters resolution and re-consults guard (INV-NG-231-06).
    /// Safety cap prevents infinite ReplaceWith ping-pong.
    fn apply_guarded(
        &mut self,
        intent: NavigationIntent,
        context: Option<&dyn Any>,
    ) -> &NavigationState {
        let mut current_intent = intent;

        for _ in 0..MAX_REPLACE_DEPTH {
            let candidate = self.resolve(&current_intent);

            let decision = match &self.guard {
                Some(guard) => guard.evaluate(&current_intent, &self.state, &candidate, context),
                None => GuardDecision::Allow,
            };

            match decision {
                GuardDecision::Allow => {
                    self.state = candidate;
                    return &self.state;
                }
                GuardDecision::Deny => return &self.state,
                GuardDecision::ReplaceWith(new_intent) => {
                    current_intent = new_intent;
                }
            }
        }

        // Safety cap reached: fail safe by denying (no state mutation).
        &self.state
    }

    /// Deterministic resolution: compute candidate state without mutation (INV-228-B2).
    /// Pure function of current state + intent.
    fn resolve(&self, intent: &NavigationIntent) -> NavigationState {
        let mut candidate = self.state.clone();
        match intent {
            NavigationIntent::NavigateTo(id) => {
                if let Some(pos) = candidate.path.iter().position(|n| *n == *id) {
                    // Ancestor: truncate path to that node
                    candidate.path.truncate(pos + 1);
                } else {
                    // New node: append to path
                    candidate.path.push(*id);
                }
                candidate.current = *id;
            }
            NavigationIntent::NavigateBack => {
                if candidate.path.len() > 1 {
                    candidate.path.pop();
                    candidate.current = *candidate.path.last().unwrap();
                }
            }
        }
        candidate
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
