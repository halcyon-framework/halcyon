use halcyon::model::navigation_host::{
    GuardDecision, NavigationDecision, NavigationGuard, NavigationHost, NavigationIntent,
    NavigationNodeId, NavigationState,
};
use std::any::Any;

fn nid(id: u32) -> NavigationNodeId {
    NavigationNodeId(id)
}

// --- Guard implementations for tests ---

/// Denies NavigateBack, allows everything else.
struct DenyBackGuard;

impl NavigationGuard for DenyBackGuard {
    fn evaluate(
        &self,
        intent: &NavigationIntent,
        _from: &NavigationState,
        _to: &NavigationState,
        _context: Option<&dyn Any>,
    ) -> GuardDecision {
        match intent {
            NavigationIntent::NavigateBack => GuardDecision::Deny,
            _ => GuardDecision::Allow,
        }
    }
}

/// Redirects NavigateTo(source) to NavigateTo(target), allows everything else.
struct RedirectGuard {
    source: NavigationNodeId,
    target: NavigationNodeId,
}

impl NavigationGuard for RedirectGuard {
    fn evaluate(
        &self,
        intent: &NavigationIntent,
        _from: &NavigationState,
        _to: &NavigationState,
        _context: Option<&dyn Any>,
    ) -> GuardDecision {
        match intent {
            NavigationIntent::NavigateTo(id) if *id == self.source => {
                GuardDecision::ReplaceWith(NavigationIntent::NavigateTo(self.target))
            }
            _ => GuardDecision::Allow,
        }
    }
}

/// Always returns ReplaceWith the same intent (infinite loop trigger).
struct InfiniteReplaceGuard;

impl NavigationGuard for InfiniteReplaceGuard {
    fn evaluate(
        &self,
        _intent: &NavigationIntent,
        _from: &NavigationState,
        _to: &NavigationState,
        _context: Option<&dyn Any>,
    ) -> GuardDecision {
        GuardDecision::ReplaceWith(NavigationIntent::NavigateTo(nid(99)))
    }
}

// --- Tests ---

// 1. Deny blocks Back without state change (INV-NG-231-04)
#[test]
fn deny_blocks_back_without_state_change() {
    let mut host = NavigationHost::new(nid(1));
    host.apply(NavigationIntent::NavigateTo(nid(2)));
    host.apply(NavigationIntent::NavigateTo(nid(3)));

    // Snapshot state before denied Back
    let path_before = host.path().to_vec();
    let current_before = host.current();

    host.set_guard(Box::new(DenyBackGuard));
    host.apply(NavigationIntent::NavigateBack);

    // State unchanged (INV-NG-231-04)
    assert_eq!(host.current(), current_before);
    assert_eq!(host.path(), path_before.as_slice());
}

// 2. ReplaceWith redirects; original intent never executed (INV-NG-231-06)
#[test]
fn replacewith_redirects_and_original_not_executed() {
    let mut host = NavigationHost::new(nid(1));

    // Guard: NavigateTo(5) → NavigateTo(10)
    host.set_guard(Box::new(RedirectGuard {
        source: nid(5),
        target: nid(10),
    }));

    host.apply(NavigationIntent::NavigateTo(nid(5)));

    // Final state is the replacement target, not the original
    assert_eq!(host.current(), nid(10));
    assert!(host.path().contains(&nid(10)));
    // Original target was never executed (no nid(5) in path)
    assert!(!host.path().contains(&nid(5)));
}

// 3. No guard installed: behavior unchanged (INV-NG-231-08)
#[test]
fn no_guard_installed_behavior_unchanged() {
    let mut host = NavigationHost::new(nid(1));
    host.apply(NavigationIntent::NavigateTo(nid(2)));
    host.apply(NavigationIntent::NavigateTo(nid(3)));

    assert_eq!(host.current(), nid(3));
    assert_eq!(host.path(), &[nid(1), nid(2), nid(3)]);

    // Back works normally
    host.apply(NavigationIntent::NavigateBack);
    assert_eq!(host.current(), nid(2));
    assert_eq!(host.path(), &[nid(1), nid(2)]);

    // NavigateTo works normally
    host.apply(NavigationIntent::NavigateTo(nid(4)));
    assert_eq!(host.current(), nid(4));
    assert_eq!(host.path(), &[nid(1), nid(2), nid(4)]);
}

// 4. ReplaceWith loop hits safety cap and fails safe (deny-equivalent)
#[test]
fn replacewith_loop_cap_fails_safe() {
    let mut host = NavigationHost::new(nid(1));
    host.apply(NavigationIntent::NavigateTo(nid(2)));

    let path_before = host.path().to_vec();
    let current_before = host.current();

    // Guard always returns ReplaceWith — triggers safety cap
    host.set_guard(Box::new(InfiniteReplaceGuard));
    host.apply(NavigationIntent::NavigateTo(nid(3)));

    // State unchanged — safety cap denied
    assert_eq!(host.current(), current_before);
    assert_eq!(host.path(), path_before.as_slice());
}

// --- Authority bridge guards ---

/// Denies all navigation.
struct DenyAllGuard;

impl NavigationGuard for DenyAllGuard {
    fn evaluate(
        &self,
        _intent: &NavigationIntent,
        _from: &NavigationState,
        _to: &NavigationState,
        _context: Option<&dyn Any>,
    ) -> GuardDecision {
        GuardDecision::Deny
    }
}

// 5. Surface creation requires NavigationHost approval — bypass impossible (INV-BRIDGE-01)
#[test]
fn surface_creation_requires_navigation_host_approval() {
    let mut host = NavigationHost::new(nid(1));

    // Root surface exists
    assert_eq!(host.surfaces().len(), 1);

    // Install deny-all guard: no surface can be created
    host.set_guard(Box::new(DenyAllGuard));
    let decision = host.request(NavigationIntent::NavigateTo(nid(2)));
    assert!(matches!(decision, NavigationDecision::Deny));

    // No surface created, no state change (INV-BRIDGE-03)
    assert_eq!(host.surfaces().len(), 1);
    assert_eq!(host.current(), nid(1));

    // Clear guard: request succeeds, surface created
    host.clear_guard();
    let decision = host.request(NavigationIntent::NavigateTo(nid(2)));
    match decision {
        NavigationDecision::Allow(handle) => {
            assert_eq!(handle.node, nid(2));
        }
        _ => panic!("Expected NavigationDecision::Allow"),
    }

    // Surface created (INV-BRIDGE-02)
    assert_eq!(host.surfaces().len(), 2);
    assert_eq!(host.current(), nid(2));

    // Back via request: surface popped
    let decision = host.request(NavigationIntent::NavigateBack);
    match decision {
        NavigationDecision::Allow(handle) => {
            assert_eq!(handle.node, nid(1));
        }
        _ => panic!("Expected NavigationDecision::Allow"),
    }
    assert_eq!(host.surfaces().len(), 1);
    assert_eq!(host.current(), nid(1));
}
