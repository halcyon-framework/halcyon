//! Engine-owned window/domain lifecycle eligibility and retained tombstones (HAL-162).
//!
//! The registry records monotonic lifecycle state separately for window and domain IDs.
//! Closed entries are retained so those identities cannot be registered again in the same
//! registry (INV-LIFE-001). Closing is already ineligible for delivery (INV-LIFE-002/005).
//! The dispatcher checks eligibility at delivery time and retains broadcast-recipient,
//! drop, ordering and no-compensation responsibilities (INV-LIFE-003/004/006/007).
//! These storage helpers do not perform native teardown, callbacks, signal delivery or
//! resource cleanup; the existing attachment and interaction owners retain those operations.

use crate::core::{
    event::{InteractionDomainId, WindowId},
    signal_bus::SignalTarget,
};
use std::collections::HashMap;

/// Stored lifecycle state for a window or interaction-domain identity (HAL-162).
///
/// Transitions never move backward. The ordinary path is Created, Alive, Closing, Closed;
/// partial admission may also move Created directly to Closing before cleanup. Constructing
/// this enum does not transition a registry entry or release any resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleState {
    /// The identity is registered but is not yet eligible for signal delivery.
    Created,

    /// The stored state permits delivery to the explicitly addressed identity.
    Alive,

    /// Teardown was admitted; delivery is already forbidden while existing owners finish cleanup.
    Closing,

    /// Terminal invalid identity retained as a tombstone against registration reuse.
    Closed,
}

impl LifecycleState {
    /// Returns true only for the Alive value without consulting a registry or native window.
    #[inline]
    pub fn is_alive(self) -> bool {
        matches!(self, LifecycleState::Alive)
    }

    /// Returns true only for Closed; Closing remains nonterminal cleanup state.
    #[inline]
    pub fn is_terminal(self) -> bool {
        matches!(self, LifecycleState::Closed)
    }
}

/// Engine-owned storage of independent window and domain lifecycle states.
///
/// The default registry is empty. Duplicate registration, including a retained Closed
/// tombstone, is refused. These maps record eligibility; they allocate no IDs, infer no
/// window/domain association and perform no native destruction or owner cleanup.
#[derive(Debug, Default)]
pub struct LifecycleRegistry {
    /// Window lifecycle states. Tombstones are retained for closed windows.
    windows: HashMap<WindowId, LifecycleState>,
    /// Domain lifecycle states. Tombstones are retained for closed domains.
    domains: HashMap<InteractionDomainId, LifecycleState>,
}

impl LifecycleRegistry {
    /// Constructs an empty registry with the same state as Default.
    pub fn new() -> Self {
        Self::default()
    }

    // ========================================================================
    // Window Registration and Teardown
    // ========================================================================

    /// Records the supplied window ID in Created state without allocating or activating it.
    /// Returns false for any existing entry, including a Closed tombstone (INV-LIFE-001).
    pub fn register_window(&mut self, id: WindowId) -> bool {
        // INV-LIFE-001: Preserve existing registrations, including Closed tombstones.
        if self.windows.contains_key(&id) {
            return false;
        }

        self.windows.insert(id, LifecycleState::Created);

        true
    }

    /// Moves an existing Created window entry to Alive.
    /// Returns false for an unknown ID or any other state, including an already Alive entry.
    pub fn activate_window(&mut self, id: WindowId) -> bool {
        if let Some(state) = self.windows.get_mut(&id) {
            if *state == LifecycleState::Created {
                *state = LifecycleState::Alive;
                return true;
            }
        }

        false
    }

    /// Moves an existing Created or Alive window entry to Closing.
    ///
    /// The identity becomes ineligible for delivery immediately (INV-LIFE-005). Created permits
    /// cleanup of partially admitted resources. Returns false for missing, Closing or Closed
    /// entries; this helper records the transition without executing native or callback cleanup.
    pub fn begin_window_teardown(&mut self, id: WindowId) -> bool {
        if let Some(state) = self.windows.get_mut(&id) {
            if matches!(*state, LifecycleState::Created | LifecycleState::Alive) {
                *state = LifecycleState::Closing;
                return true;
            }
        }

        false
    }

    /// Moves an existing Closing window entry to Closed while retaining its tombstone.
    /// The caller completes the required owner/resource cleanup before finalization. Returns
    /// false for a missing ID or any state other than Closing; no resource is released here.
    pub fn finalize_window_teardown(&mut self, id: WindowId) -> bool {
        if let Some(state) = self.windows.get_mut(&id) {
            if *state == LifecycleState::Closing {
                *state = LifecycleState::Closed;
                return true;
            }
        }

        false
    }

    /// Returns true only when the supplied window ID is registered in Alive state.
    /// Missing, Created, Closing and Closed entries return false (INV-LIFE-002).
    #[inline]
    pub fn is_window_alive(&self, id: WindowId) -> bool {
        self.windows.get(&id).map_or(false, |s| s.is_alive())
    }

    /// Copies the stored window state, or returns `None` when the ID was never registered here.
    pub fn window_state(&self, id: WindowId) -> Option<LifecycleState> {
        self.windows.get(&id).copied()
    }

    // ========================================================================
    // Domain Registration and Teardown
    // ========================================================================

    /// Records the supplied interaction-domain ID in Created state without allocating or activating it.
    /// Returns false for any existing entry, including a Closed tombstone. Window state is unchanged.
    pub fn register_domain(&mut self, id: InteractionDomainId) -> bool {
        // INV-LIFE-001: Preserve existing registrations, including Closed tombstones.
        if self.domains.contains_key(&id) {
            return false;
        }

        self.domains.insert(id, LifecycleState::Created);

        true
    }

    /// Moves an existing Created domain entry to Alive.
    /// Returns false for a missing ID or any other state; no corresponding window is activated.
    pub fn activate_domain(&mut self, id: InteractionDomainId) -> bool {
        if let Some(state) = self.domains.get_mut(&id) {
            if *state == LifecycleState::Created {
                *state = LifecycleState::Alive;
                return true;
            }
        }

        false
    }

    /// Moves an existing Created or Alive domain entry to Closing, stopping its delivery eligibility.
    /// Returns false for missing, Closing or Closed entries. Window validity is independent;
    /// the caller retains the complete interaction and attachment cleanup protocol.
    pub fn begin_domain_teardown(&mut self, id: InteractionDomainId) -> bool {
        if let Some(state) = self.domains.get_mut(&id) {
            if matches!(*state, LifecycleState::Created | LifecycleState::Alive) {
                *state = LifecycleState::Closing;
                return true;
            }
        }

        false
    }

    /// Moves an existing Closing domain entry to Closed while retaining its tombstone.
    /// The caller finishes required owner cleanup first. Returns false for a missing ID or any
    /// other state; this operation neither finalizes a window nor destroys domain resources.
    pub fn finalize_domain_teardown(&mut self, id: InteractionDomainId) -> bool {
        if let Some(state) = self.domains.get_mut(&id) {
            if *state == LifecycleState::Closing {
                *state = LifecycleState::Closed;
                return true;
            }
        }

        false
    }

    /// Returns true only when the supplied domain ID is registered in Alive state.
    #[inline]
    pub fn is_domain_alive(&self, id: InteractionDomainId) -> bool {
        self.domains.get(&id).map_or(false, |s| s.is_alive())
    }

    /// Copies the stored domain state, or returns `None` when the ID was never registered here.
    pub fn domain_state(&self, id: InteractionDomainId) -> Option<LifecycleState> {
        self.domains.get(&id).copied()
    }

    // ========================================================================
    // Signal Target Validation (INV-LIFE-003)
    // ========================================================================

    /// Checks the current state for an explicitly addressed Window or Domain target.
    ///
    /// Both broadcast target variants return true as dispatch markers, including when there
    /// are no alive recipients. The delivery owner checks recipients separately; this helper
    /// does not enumerate, deliver, reroute or prove that a broadcast has a destination.
    /// The existing dispatcher calls it at delivery time (INV-LIFE-003).
    pub fn is_target_alive(&self, target: &SignalTarget) -> bool {
        match target {
            SignalTarget::Window(id) => self.is_window_alive(*id),
            SignalTarget::Domain(id) => self.is_domain_alive(*id),
            // Broadcasts are handled specially - each recipient checked individually
            SignalTarget::BroadcastWindows | SignalTarget::BroadcastDomains => true,
        }
    }

    /// Iterates the currently Alive window IDs while borrowing this registry.
    /// Closing and Closed entries are excluded. Hash-map iteration order is unspecified;
    /// this query performs no delivery or window/domain association.
    pub fn alive_windows(&self) -> impl Iterator<Item = WindowId> + '_ {
        self.windows.iter().filter(|(_, state)| state.is_alive()).map(|(id, _)| *id)
    }

    /// Iterates the currently Alive domain IDs while borrowing this registry.
    /// Closing and Closed entries are excluded. Hash-map iteration order is unspecified;
    /// this query performs no delivery.
    pub fn alive_domains(&self) -> impl Iterator<Item = InteractionDomainId> + '_ {
        self.domains.iter().filter(|(_, state)| state.is_alive()).map(|(id, _)| *id)
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    // ========================================================================
    // INV-LIFE-001: Identity Finality
    // ========================================================================

    #[test]
    fn inv_life_001_identity_finality_window() {
        let mut registry = LifecycleRegistry::new();
        let id = WindowId(42);

        // Register and activate
        assert!(registry.register_window(id));
        assert!(registry.activate_window(id));
        assert!(registry.is_window_alive(id));

        // Teardown
        assert!(registry.begin_window_teardown(id));
        assert!(!registry.is_window_alive(id)); // INV-LIFE-005

        assert!(registry.finalize_window_teardown(id));
        assert!(!registry.is_window_alive(id));

        // INV-LIFE-001: Cannot re-register closed window
        assert!(!registry.register_window(id));

        // State remains Closed (tombstone)
        assert_eq!(registry.window_state(id), Some(LifecycleState::Closed));
    }

    #[test]
    fn inv_life_001_identity_finality_domain() {
        let mut registry = LifecycleRegistry::new();
        let id = InteractionDomainId(99);

        assert!(registry.register_domain(id));
        assert!(registry.activate_domain(id));
        assert!(registry.begin_domain_teardown(id));
        assert!(registry.finalize_domain_teardown(id));

        // INV-LIFE-001: Cannot re-register closed domain
        assert!(!registry.register_domain(id));
        assert_eq!(registry.domain_state(id), Some(LifecycleState::Closed));
    }

    // ========================================================================
    // INV-LIFE-002: No Post-Mortem Delivery
    // ========================================================================

    #[test]
    fn inv_life_002_no_post_mortem_closing() {
        let mut registry = LifecycleRegistry::new();
        let id = WindowId(1);

        registry.register_window(id);
        registry.activate_window(id);
        registry.begin_window_teardown(id);

        // Closing state: not alive
        assert!(!registry.is_window_alive(id));
        assert!(!registry.is_target_alive(&SignalTarget::Window(id)));
    }

    #[test]
    fn inv_life_002_no_post_mortem_closed() {
        let mut registry = LifecycleRegistry::new();
        let id = WindowId(2);

        registry.register_window(id);
        registry.activate_window(id);
        registry.begin_window_teardown(id);
        registry.finalize_window_teardown(id);

        // Closed state: not alive
        assert!(!registry.is_window_alive(id));
        assert!(!registry.is_target_alive(&SignalTarget::Window(id)));
    }

    // ========================================================================
    // INV-LIFE-003: Delivery-Time Validation
    // ========================================================================

    #[test]
    fn inv_life_003_delivery_time_validation() {
        let mut registry = LifecycleRegistry::new();
        let id = WindowId(3);

        // Not registered: not alive
        assert!(!registry.is_target_alive(&SignalTarget::Window(id)));

        // Created: not alive
        registry.register_window(id);
        assert!(!registry.is_target_alive(&SignalTarget::Window(id)));

        // Alive: is alive
        registry.activate_window(id);
        assert!(registry.is_target_alive(&SignalTarget::Window(id)));

        // Closing: not alive
        registry.begin_window_teardown(id);
        assert!(!registry.is_target_alive(&SignalTarget::Window(id)));

        // Closed: not alive
        registry.finalize_window_teardown(id);
        assert!(!registry.is_target_alive(&SignalTarget::Window(id)));
    }

    // ========================================================================
    // INV-LIFE-005: Endpoint Invalidation
    // ========================================================================

    #[test]
    fn inv_life_005_endpoint_invalidation() {
        let mut registry = LifecycleRegistry::new();
        let id = WindowId(5);

        registry.register_window(id);
        registry.activate_window(id);

        // Before teardown: alive
        assert!(registry.is_window_alive(id));

        // Begin teardown: immediately not alive
        registry.begin_window_teardown(id);
        assert!(!registry.is_window_alive(id));
    }

    // ========================================================================
    // INV-LIFE-007: Deterministic Ordering
    // ========================================================================

    #[test]
    fn inv_life_007_deterministic_ordering() {
        // Run the same sequence twice and verify identical results
        for _ in 0..2 {
            let mut registry = LifecycleRegistry::new();

            let w1 = WindowId(10);
            let w2 = WindowId(20);
            let w3 = WindowId(30);

            // Register all
            assert!(registry.register_window(w1));
            assert!(registry.register_window(w2));
            assert!(registry.register_window(w3));

            // Activate all
            assert!(registry.activate_window(w1));
            assert!(registry.activate_window(w2));
            assert!(registry.activate_window(w3));

            // Same sequence of teardowns
            assert!(registry.begin_window_teardown(w2));
            assert!(registry.begin_window_teardown(w1));
            assert!(registry.finalize_window_teardown(w2));

            // Verify state is deterministic
            assert!(!registry.is_window_alive(w1)); // Closing
            assert!(!registry.is_window_alive(w2)); // Closed
            assert!(registry.is_window_alive(w3)); // Still Alive

            assert_eq!(registry.window_state(w1), Some(LifecycleState::Closing));
            assert_eq!(registry.window_state(w2), Some(LifecycleState::Closed));
            assert_eq!(registry.window_state(w3), Some(LifecycleState::Alive));
        }
    }

    // ========================================================================
    // State Machine One-Way Transitions
    // ========================================================================

    #[test]
    fn state_machine_no_backward_transitions() {
        let mut registry = LifecycleRegistry::new();
        let id = WindowId(100);

        registry.register_window(id);
        registry.activate_window(id);
        registry.begin_window_teardown(id);

        // Cannot go back to Alive from Closing
        assert!(!registry.activate_window(id));
        assert_eq!(registry.window_state(id), Some(LifecycleState::Closing));

        registry.finalize_window_teardown(id);

        // Cannot go back to Closing from Closed
        assert!(!registry.begin_window_teardown(id));
        assert_eq!(registry.window_state(id), Some(LifecycleState::Closed));
    }

    // ========================================================================
    // Broadcast Alive Iteration
    // ========================================================================

    #[test]
    fn broadcast_only_alive_windows() {
        let mut registry = LifecycleRegistry::new();

        let alive1 = WindowId(1);
        let alive2 = WindowId(2);
        let closing = WindowId(3);
        let closed = WindowId(4);

        for id in [alive1, alive2, closing, closed] {
            registry.register_window(id);
            registry.activate_window(id);
        }

        registry.begin_window_teardown(closing);
        registry.begin_window_teardown(closed);
        registry.finalize_window_teardown(closed);

        let alive: Vec<_> = registry.alive_windows().collect();
        assert_eq!(alive.len(), 2);
        assert!(alive.contains(&alive1));
        assert!(alive.contains(&alive2));
        assert!(!alive.contains(&closing));
        assert!(!alive.contains(&closed));
    }

    // ========================================================================
    // INV-LIFE-004: Silent Drop Policy
    // ========================================================================

    /// INV-LIFE-004: Dropped signals cause no side effects.
    ///
    /// This test verifies that when is_target_alive returns false,
    /// the caller can skip delivery without any compensation logic.
    #[test]
    fn inv_life_004_silent_drop() {
        let mut registry = LifecycleRegistry::new();
        let id = WindowId(4);

        registry.register_window(id);
        registry.activate_window(id);
        registry.begin_window_teardown(id);

        // Target is Closing, not alive
        assert!(!registry.is_target_alive(&SignalTarget::Window(id)));

        // INV-LIFE-004: The registry provides a simple boolean check.
        // No exceptions, no error states, no compensation callbacks.
        // The caller simply skips delivery — that's the "silent drop".
        // This test verifies the API is clean and side-effect-free.

        // Finalize to Closed
        registry.finalize_window_teardown(id);
        assert!(!registry.is_target_alive(&SignalTarget::Window(id)));

        // Still no side effects — just a boolean check
        assert_eq!(registry.window_state(id), Some(LifecycleState::Closed));
    }

    // ========================================================================
    // INV-LIFE-006: No Implicit Compensation
    // ========================================================================

    /// INV-LIFE-006: No rerouting or compensation for dropped signals.
    ///
    /// This test verifies that the registry provides no "fallback target"
    /// or "dead letter queue" mechanism. When a target is not alive,
    /// is_target_alive simply returns false. Period.
    #[test]
    fn inv_life_006_no_compensation() {
        let mut registry = LifecycleRegistry::new();

        let alive_window = WindowId(1);
        let dead_window = WindowId(2);

        // Setup: one alive, one dead
        registry.register_window(alive_window);
        registry.activate_window(alive_window);

        registry.register_window(dead_window);
        registry.activate_window(dead_window);
        registry.begin_window_teardown(dead_window);
        registry.finalize_window_teardown(dead_window);

        // Verify states
        assert!(registry.is_target_alive(&SignalTarget::Window(alive_window)));
        assert!(!registry.is_target_alive(&SignalTarget::Window(dead_window)));

        // INV-LIFE-006: There is NO API to:
        // - Get a "fallback" target for a dead window
        // - Reroute signals to another window
        // - Queue signals for later delivery
        // - Get notified of dropped signals
        //
        // The only API is is_target_alive() which returns bool.
        // This is by design: signals to dead targets are simply dropped.

        // Verify the registry has no rerouting mechanism
        // (This is implicit in the API design — there's simply no such method)
        assert_eq!(registry.window_state(dead_window), Some(LifecycleState::Closed));
        assert_eq!(registry.window_state(alive_window), Some(LifecycleState::Alive));
    }
}
