// SPEC-HAL-234: Surface Lifecycle and Termination Authority
// Integration tests proving all navigation-driven surface destruction is
// centralized, reasoned, and test-covered.

use halcyon::compositor::Compositor;
use halcyon::core::math::RectF;
use halcyon::core::navigation_orchestrator::{
    IncrementalSceneKeyAllocator, NavigationSurfaceOrchestrator, SurfaceTerminationReason,
};
use halcyon::model::navigation_host::{
    GuardDecision, NavigationDecision, NavigationGuard, NavigationHost, NavigationIntent,
    NavigationNodeId, NavigationState,
};
use std::any::Any;

fn nid(id: u32) -> NavigationNodeId {
    NavigationNodeId(id)
}

fn test_viewport() -> RectF {
    RectF::new(0.0, 0.0, 800.0, 600.0)
}

fn default_allocator() -> Box<IncrementalSceneKeyAllocator> {
    Box::new(IncrementalSceneKeyAllocator::new())
}

struct DenyAllGuard;

impl NavigationGuard for DenyAllGuard {
    fn evaluate(
        &self,
        _requested_intent: &NavigationIntent,
        _intent: &NavigationIntent,
        _from: &NavigationState,
        _to: &NavigationState,
        _context: Option<&dyn Any>,
    ) -> GuardDecision {
        GuardDecision::Deny
    }
}

// 1. Retreat terminates exactly one surface with reason StepRetreat
#[test]
fn retreat_terminates_one_surface_with_step_retreat() {
    let mut compositor = Compositor::new(test_viewport());
    let host = NavigationHost::new(nid(1));

    let mut orch = NavigationSurfaceOrchestrator::new(
        host,
        test_viewport(),
        &mut compositor,
        default_allocator(),
    );

    orch.dispatch(NavigationIntent::NavigateTo(nid(2).into()), &mut compositor);
    assert_eq!(compositor.surface_count(), 2);

    let surface_2 = orch.surface_for_node(nid(2)).unwrap();

    let result = orch.dispatch(NavigationIntent::NavigateUp, &mut compositor);

    assert_eq!(result.decision, NavigationDecision::Allow);
    assert_eq!(result.terminated_surfaces.len(), 1);
    assert_eq!(result.terminated_surfaces[0].0, surface_2);
    assert_eq!(
        result.terminated_surfaces[0].1,
        SurfaceTerminationReason::StepRetreat
    );
    assert!(!compositor.has_surface(surface_2));
    assert_eq!(compositor.surface_count(), 1);
}

// 2. Replace terminates N surfaces with reason StepReplace
// Path [1, 2, 3, 4] → NavigateTo(2) → [1, 2]: removed=2, added=0, new_path_len=2
#[test]
fn replace_terminates_n_surfaces_with_step_replace() {
    let mut compositor = Compositor::new(test_viewport());
    let host = NavigationHost::new(nid(1));

    let mut orch = NavigationSurfaceOrchestrator::new(
        host,
        test_viewport(),
        &mut compositor,
        default_allocator(),
    );

    orch.dispatch(NavigationIntent::NavigateTo(nid(2).into()), &mut compositor);
    orch.dispatch(NavigationIntent::NavigateTo(nid(3).into()), &mut compositor);
    orch.dispatch(NavigationIntent::NavigateTo(nid(4).into()), &mut compositor);
    assert_eq!(compositor.surface_count(), 4);

    let surface_3 = orch.surface_for_node(nid(3)).unwrap();
    let surface_4 = orch.surface_for_node(nid(4)).unwrap();

    // Jump to ancestor node 2: destroys surfaces for nodes 3 and 4
    let result = orch.dispatch(NavigationIntent::NavigateTo(nid(2).into()), &mut compositor);

    assert_eq!(result.decision, NavigationDecision::Allow);
    assert_eq!(result.terminated_surfaces.len(), 2);

    // All terminated surfaces must have reason StepReplace
    for &(_, reason) in &result.terminated_surfaces {
        assert_eq!(reason, SurfaceTerminationReason::StepReplace);
    }

    // Verify the specific surfaces were terminated
    let terminated_ids: Vec<_> = result
        .terminated_surfaces
        .iter()
        .map(|&(id, _)| id)
        .collect();
    assert!(terminated_ids.contains(&surface_3));
    assert!(terminated_ids.contains(&surface_4));

    assert!(!compositor.has_surface(surface_3));
    assert!(!compositor.has_surface(surface_4));
    assert_eq!(compositor.surface_count(), 2);
}

// 3. NoOp causes zero termination
#[test]
fn noop_causes_zero_termination() {
    let mut compositor = Compositor::new(test_viewport());
    let host = NavigationHost::new(nid(1));

    let mut orch = NavigationSurfaceOrchestrator::new(
        host,
        test_viewport(),
        &mut compositor,
        default_allocator(),
    );

    orch.dispatch(NavigationIntent::NavigateTo(nid(2).into()), &mut compositor);
    assert_eq!(compositor.surface_count(), 2);

    // NavigateTo(current) resolves to same path — no-op
    let result = orch.dispatch(NavigationIntent::NavigateTo(nid(2).into()), &mut compositor);

    assert_eq!(result.decision, NavigationDecision::Allow);
    assert!(result.terminated_surfaces.is_empty());
    assert_eq!(compositor.surface_count(), 2);
}

// 4. Deny causes zero termination
#[test]
fn deny_causes_zero_termination() {
    let mut compositor = Compositor::new(test_viewport());
    let mut host = NavigationHost::new(nid(1));
    host.set_guard(Box::new(DenyAllGuard));

    let mut orch = NavigationSurfaceOrchestrator::new(
        host,
        test_viewport(),
        &mut compositor,
        default_allocator(),
    );
    let count_before = compositor.surface_count();

    let result = orch.dispatch(NavigationIntent::NavigateTo(nid(2).into()), &mut compositor);

    assert_eq!(result.decision, NavigationDecision::Deny);
    assert!(result.terminated_surfaces.is_empty());
    assert_eq!(compositor.surface_count(), count_before);
}

// 5. Root reset leaves exactly one surface alive, all terminated with RootReset
// Path [1, 2, 3] → NavigateTo(1) → [1]: removed=2, added=0, new_path_len=1
#[test]
fn root_reset_leaves_one_surface_alive() {
    let mut compositor = Compositor::new(test_viewport());
    let host = NavigationHost::new(nid(1));

    let mut orch = NavigationSurfaceOrchestrator::new(
        host,
        test_viewport(),
        &mut compositor,
        default_allocator(),
    );

    orch.dispatch(NavigationIntent::NavigateTo(nid(2).into()), &mut compositor);
    orch.dispatch(NavigationIntent::NavigateTo(nid(3).into()), &mut compositor);
    assert_eq!(compositor.surface_count(), 3);

    let surface_1 = orch.surface_for_node(nid(1)).unwrap();
    let surface_2 = orch.surface_for_node(nid(2)).unwrap();
    let surface_3 = orch.surface_for_node(nid(3)).unwrap();

    // Jump to root: destroys all non-root surfaces
    let result = orch.dispatch(NavigationIntent::NavigateTo(nid(1).into()), &mut compositor);

    assert_eq!(result.decision, NavigationDecision::Allow);
    assert_eq!(result.terminated_surfaces.len(), 2);

    // All terminated surfaces must have reason RootReset
    for &(_, reason) in &result.terminated_surfaces {
        assert_eq!(reason, SurfaceTerminationReason::RootReset);
    }

    // Root surface survives, others destroyed
    assert!(compositor.has_surface(surface_1));
    assert!(!compositor.has_surface(surface_2));
    assert!(!compositor.has_surface(surface_3));
    assert_eq!(compositor.surface_count(), 1);
}
