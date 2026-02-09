// RFC-HAL-228: NavigationHost — Navigation State Authority & Resolution
// RFC-HAL-231: Application Navigation Guard and Resolution Override
// RFC-HAL-232: Authority Bridge — NavigationHost ↔ SurfaceStack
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
// INV-BRIDGE-01: All surface mutations pass through NavigationHost
// INV-BRIDGE-02: No SurfaceHandle exists before Allow
// INV-BRIDGE-03: Deny performs zero surface mutation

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

// ---------------------------------------------------------------------------
// Surface authority types (RFC-HAL-232 bridge)
// ---------------------------------------------------------------------------

/// Opaque surface identifier. Assigned by NavigationHost only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SurfaceId(u64);

/// Projected surface entry in the navigation surface stack.
#[derive(Debug, Clone)]
pub struct SurfaceEntry {
    /// Surface identifier (unique, monotonically assigned).
    pub id: SurfaceId,
    /// Navigation node this surface projects.
    pub node: NavigationNodeId,
}

/// Handle to a projected surface. Only obtainable through `NavigationHost::request()`.
/// Proof that the surface was created or activated through proper authority (INV-BRIDGE-02).
#[derive(Debug, Clone)]
pub struct SurfaceHandle {
    /// Surface identifier.
    pub id: SurfaceId,
    /// Navigation node this surface projects.
    pub node: NavigationNodeId,
}

/// Result of a navigation surface request through NavigationHost.
/// Single choke point between NavigationHost and SurfaceStack (INV-BRIDGE-01).
#[derive(Debug)]
pub enum NavigationDecision {
    /// Surface operation approved and executed.
    Allow(SurfaceHandle),
    /// Surface operation denied. No state mutation. No surface mutation (INV-BRIDGE-03).
    Deny,
    /// Original intent was redirected by guard. Final surface corresponds to redirected target.
    Redirect(SurfaceHandle),
}

/// Navigation surface stack (RFC-HAL-228, 232).
/// Surfaces may only be created, activated, replaced, or terminated through NavigationHost.
///
/// All mutation methods are module-private. External code has read-only access.
/// This is the structural enforcement of INV-BRIDGE-01: Rust module privacy makes
/// bypass mechanically impossible from outside this module.
pub struct SurfaceStack {
    entries: Vec<SurfaceEntry>,
    next_id: u64,
}

impl SurfaceStack {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
            next_id: 1,
        }
    }

    /// Push a new surface for the given node. Module-private (INV-BRIDGE-01).
    fn push(&mut self, node: NavigationNodeId) -> SurfaceHandle {
        let id = SurfaceId(self.next_id);
        self.next_id += 1;
        self.entries.push(SurfaceEntry { id, node });
        SurfaceHandle { id, node }
    }

    /// Pop the top surface. Returns the removed entry. Module-private (INV-BRIDGE-01).
    /// Does not pop the root surface.
    fn pop(&mut self) {
        if self.entries.len() > 1 {
            self.entries.pop();
        }
    }

    /// Truncate the stack to the entry matching `node`. Module-private (INV-BRIDGE-01).
    fn truncate_to(&mut self, node: NavigationNodeId) {
        if let Some(pos) = self.entries.iter().position(|e| e.node == node) {
            self.entries.truncate(pos + 1);
        }
    }

    /// Handle for the current top-of-stack surface.
    fn current_handle(&self) -> SurfaceHandle {
        let entry = self
            .entries
            .last()
            .expect("SurfaceStack must never be empty");
        SurfaceHandle {
            id: entry.id,
            node: entry.node,
        }
    }

    /// Read-only: current active surface.
    pub fn current(&self) -> Option<&SurfaceEntry> {
        self.entries.last()
    }

    /// Read-only: all surface entries.
    pub fn entries(&self) -> &[SurfaceEntry] {
        &self.entries
    }

    /// Read-only: number of surfaces.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Read-only: is the stack empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

// ---------------------------------------------------------------------------
// NavigationHost
// ---------------------------------------------------------------------------

/// Single source of truth for navigation state (INV-228-A1).
/// No IO, no timing, no widget references (INV-228-C2).
/// No "back disabled" flags, counters, or special stacks (INV-NG-231-09).
/// Sole authority for surface creation, activation, and termination (INV-BRIDGE-01).
pub struct NavigationHost {
    state: NavigationState,
    guard: Option<Box<dyn NavigationGuard>>,
    surfaces: SurfaceStack,
}

/// Maximum ReplaceWith re-entry depth before fail-safe deny.
/// Recursion protection, not policy (RFC-HAL-231 §3.2).
const MAX_REPLACE_DEPTH: u32 = 8;

impl NavigationHost {
    /// Create a host with a root node. The root surface is created immediately.
    pub fn new(root: NavigationNodeId) -> Self {
        let mut surfaces = SurfaceStack::new();
        surfaces.push(root);
        Self {
            state: NavigationState {
                current: root,
                path: vec![root],
            },
            guard: None,
            surfaces,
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

    // -----------------------------------------------------------------------
    // Navigation-state-only API (RFC-HAL-228/231, backward compatible)
    // -----------------------------------------------------------------------

    /// Apply a navigation intent (INV-228-B1, B2).
    /// Guard-gated: all execution passes through the guard seam (INV-NG-231-07).
    /// Deterministic: same state + same intent + same guard → same result.
    /// NOTE: This mutates navigation state only. For surface-gated execution, use `request()`.
    pub fn apply(&mut self, intent: NavigationIntent) -> &NavigationState {
        self.apply_guarded(intent, None)
    }

    /// Apply a navigation intent with an opaque application context payload.
    /// Guard-gated: all execution passes through the guard seam (INV-NG-231-07).
    /// NOTE: This mutates navigation state only. For surface-gated execution, use `request_with_context()`.
    pub fn apply_with_context(
        &mut self,
        intent: NavigationIntent,
        context: &dyn Any,
    ) -> &NavigationState {
        self.apply_guarded(intent, Some(context))
    }

    /// Single choke point for navigation-state-only execution (INV-NG-231-07).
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

    // -----------------------------------------------------------------------
    // Surface-gated API (RFC-HAL-232 authority bridge)
    // -----------------------------------------------------------------------

    /// Request a navigation surface operation (INV-BRIDGE-01).
    /// Single choke point for all surface creation, activation, and termination.
    /// Returns `NavigationDecision` indicating outcome. No `SurfaceHandle` exists before `Allow`.
    pub fn request(&mut self, intent: NavigationIntent) -> NavigationDecision {
        self.request_guarded(intent, None)
    }

    /// Request with opaque application context.
    pub fn request_with_context(
        &mut self,
        intent: NavigationIntent,
        context: &dyn Any,
    ) -> NavigationDecision {
        self.request_guarded(intent, Some(context))
    }

    /// Single choke point for surface-gated navigation execution (INV-BRIDGE-01).
    /// After resolution and guard approval: mutates navigation state AND surface stack atomically.
    /// Deny or safety-cap: zero mutation on both navigation state and surface stack (INV-BRIDGE-03).
    fn request_guarded(
        &mut self,
        intent: NavigationIntent,
        context: Option<&dyn Any>,
    ) -> NavigationDecision {
        let initial_surface_count = self.surfaces.len();
        let mut current_intent = intent;
        let mut was_redirected = false;

        for _ in 0..MAX_REPLACE_DEPTH {
            let candidate = self.resolve(&current_intent);

            let decision = match &self.guard {
                Some(guard) => guard.evaluate(&current_intent, &self.state, &candidate, context),
                None => GuardDecision::Allow,
            };

            match decision {
                GuardDecision::Allow => {
                    let old_path = self.state.path.clone();
                    self.state = candidate;
                    let handle = self.apply_surface_change(&old_path, &current_intent);
                    return if was_redirected {
                        NavigationDecision::Redirect(handle)
                    } else {
                        NavigationDecision::Allow(handle)
                    };
                }
                GuardDecision::Deny => {
                    debug_assert_eq!(
                        self.surfaces.len(),
                        initial_surface_count,
                        "BUG: SurfaceStack mutated during denied navigation request"
                    );
                    return NavigationDecision::Deny;
                }
                GuardDecision::ReplaceWith(new_intent) => {
                    current_intent = new_intent;
                    was_redirected = true;
                }
            }
        }

        // Safety cap: deny — zero mutation.
        debug_assert_eq!(
            self.surfaces.len(),
            initial_surface_count,
            "BUG: SurfaceStack mutated during safety-capped navigation request"
        );
        NavigationDecision::Deny
    }

    /// Apply surface stack changes corresponding to a navigation state transition.
    /// Called only after guard approval (INV-BRIDGE-02).
    fn apply_surface_change(
        &mut self,
        old_path: &[NavigationNodeId],
        intent: &NavigationIntent,
    ) -> SurfaceHandle {
        match intent {
            NavigationIntent::NavigateTo(id) => {
                if old_path.contains(id) {
                    // Ancestor navigation: truncate surface stack to match
                    self.surfaces.truncate_to(*id);
                    self.surfaces.current_handle()
                } else {
                    // New node: push new surface
                    self.surfaces.push(*id)
                }
            }
            NavigationIntent::NavigateBack => {
                self.surfaces.pop();
                self.surfaces.current_handle()
            }
        }
    }

    // -----------------------------------------------------------------------
    // Read-only accessors
    // -----------------------------------------------------------------------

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

    /// Read-only access to the surface stack.
    pub fn surfaces(&self) -> &SurfaceStack {
        &self.surfaces
    }
}
