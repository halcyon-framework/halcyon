// SPEC-HAL-246: SurfaceStack Navigation Projection Consumption
// Integration tests proving SurfaceStack is a pure consumer of projection data.
// No inference. No reordering. No recomputation.

use halcyon::compositor::Compositor;
use halcyon::core::math::RectF;
use halcyon::core::navigation_orchestrator::{
    IncrementalSceneKeyAllocator, NavigationSurfaceOrchestrator, OverlayKind,
};
use halcyon::model::navigation_host::{NavigationHost, NavigationIntent, NavigationNodeId};

fn nid(id: u32) -> NavigationNodeId {
    NavigationNodeId(id)
}

fn test_viewport() -> RectF {
    RectF::new(0.0, 0.0, 800.0, 600.0)
}

fn default_allocator() -> Box<IncrementalSceneKeyAllocator> {
    Box::new(IncrementalSceneKeyAllocator::new())
}

// 1. Different projections produce different views
#[test]
fn different_projections_produce_different_views() {
    let mut compositor = Compositor::new(test_viewport());
    let host = NavigationHost::new(nid(1));

    let mut orch = NavigationSurfaceOrchestrator::new(
        host,
        test_viewport(),
        &mut compositor,
        default_allocator(),
    );

    // Projection 1: single root
    let proj1 = orch.project();
    let view1 = compositor.apply_projection(
        &proj1.navigation_surfaces,
        proj1.active_surface,
        &proj1.overlay_surfaces,
        proj1.focused_surface,
    );

    // Navigate forward
    orch.dispatch(NavigationIntent::NavigateTo(nid(2).into()), &mut compositor);

    // Projection 2: root + child
    let proj2 = orch.project();
    let view2 = compositor.apply_projection(
        &proj2.navigation_surfaces,
        proj2.active_surface,
        &proj2.overlay_surfaces,
        proj2.focused_surface,
    );

    // Views must differ: different surface count, different active surface
    assert_ne!(
        view1.navigation_surfaces.len(),
        view2.navigation_surfaces.len()
    );
    assert_ne!(view1.active_surface, view2.active_surface);
}

// 2. Navigation surfaces are in exact projection order, not z-index order
#[test]
fn navigation_surfaces_preserve_projection_order() {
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

    let proj = orch.project();
    let view = compositor.apply_projection(
        &proj.navigation_surfaces,
        proj.active_surface,
        &proj.overlay_surfaces,
        proj.focused_surface,
    );

    // IDs in view match IDs in projection, in exact order
    let proj_ids: Vec<_> = proj.navigation_surfaces.iter().copied().collect();
    let view_ids: Vec<_> = view.navigation_surfaces.iter().map(|d| d.id).collect();
    assert_eq!(view_ids, proj_ids);
}

// 3. Active surface is passed through verbatim
#[test]
fn active_surface_verbatim() {
    let mut compositor = Compositor::new(test_viewport());
    let host = NavigationHost::new(nid(1));

    let mut orch = NavigationSurfaceOrchestrator::new(
        host,
        test_viewport(),
        &mut compositor,
        default_allocator(),
    );

    orch.dispatch(NavigationIntent::NavigateTo(nid(2).into()), &mut compositor);

    let proj = orch.project();
    let view = compositor.apply_projection(
        &proj.navigation_surfaces,
        proj.active_surface,
        &proj.overlay_surfaces,
        proj.focused_surface,
    );

    assert_eq!(view.active_surface, proj.active_surface);
}

// 4. Overlay surfaces are passed through verbatim
#[test]
fn overlay_surfaces_verbatim() {
    let mut compositor = Compositor::new(test_viewport());
    let host = NavigationHost::new(nid(1));

    let mut orch = NavigationSurfaceOrchestrator::new(
        host,
        test_viewport(),
        &mut compositor,
        default_allocator(),
    );

    orch.open_overlay(OverlayKind::Modal, &mut compositor);
    orch.open_overlay(OverlayKind::Popover, &mut compositor);

    let proj = orch.project();
    let view = compositor.apply_projection(
        &proj.navigation_surfaces,
        proj.active_surface,
        &proj.overlay_surfaces,
        proj.focused_surface,
    );

    assert_eq!(view.overlay_surfaces, proj.overlay_surfaces);
}

// 5. Focused surface is passed through verbatim
#[test]
fn focused_surface_verbatim() {
    let mut compositor = Compositor::new(test_viewport());
    let host = NavigationHost::new(nid(1));

    let mut orch = NavigationSurfaceOrchestrator::new(
        host,
        test_viewport(),
        &mut compositor,
        default_allocator(),
    );

    orch.open_overlay(OverlayKind::Modal, &mut compositor);

    let proj = orch.project();
    let view = compositor.apply_projection(
        &proj.navigation_surfaces,
        proj.active_surface,
        &proj.overlay_surfaces,
        proj.focused_surface,
    );

    // Focus is on overlay, not on active navigation surface
    assert_eq!(view.focused_surface, proj.focused_surface);
    assert_ne!(view.focused_surface, view.active_surface);
}

// 6. No field recomputed or reordered — full round-trip
#[test]
fn no_field_recomputed_or_reordered() {
    let mut compositor = Compositor::new(test_viewport());
    let host = NavigationHost::new(nid(1));

    let mut orch = NavigationSurfaceOrchestrator::new(
        host,
        test_viewport(),
        &mut compositor,
        default_allocator(),
    );

    orch.dispatch(NavigationIntent::NavigateTo(nid(2).into()), &mut compositor);
    orch.open_overlay(OverlayKind::Modal, &mut compositor);

    let proj = orch.project();
    let view = compositor.apply_projection(
        &proj.navigation_surfaces,
        proj.active_surface,
        &proj.overlay_surfaces,
        proj.focused_surface,
    );

    // Every field matches projection exactly
    let view_nav_ids: Vec<_> = view.navigation_surfaces.iter().map(|d| d.id).collect();
    assert_eq!(view_nav_ids, proj.navigation_surfaces);
    assert_eq!(view.active_surface, proj.active_surface);
    assert_eq!(view.overlay_surfaces, proj.overlay_surfaces);
    assert_eq!(view.focused_surface, proj.focused_surface);
}

// 7. Same projection applied twice produces identical output
#[test]
fn same_projection_produces_identical_output() {
    let mut compositor = Compositor::new(test_viewport());
    let host = NavigationHost::new(nid(1));

    let mut orch = NavigationSurfaceOrchestrator::new(
        host,
        test_viewport(),
        &mut compositor,
        default_allocator(),
    );

    orch.dispatch(NavigationIntent::NavigateTo(nid(2).into()), &mut compositor);
    orch.open_overlay(OverlayKind::Popover, &mut compositor);

    let proj = orch.project();

    let view_a = compositor.apply_projection(
        &proj.navigation_surfaces,
        proj.active_surface,
        &proj.overlay_surfaces,
        proj.focused_surface,
    );
    let view_b = compositor.apply_projection(
        &proj.navigation_surfaces,
        proj.active_surface,
        &proj.overlay_surfaces,
        proj.focused_surface,
    );

    // Identical navigation surface IDs
    let ids_a: Vec<_> = view_a.navigation_surfaces.iter().map(|d| d.id).collect();
    let ids_b: Vec<_> = view_b.navigation_surfaces.iter().map(|d| d.id).collect();
    assert_eq!(ids_a, ids_b);
    assert_eq!(view_a.active_surface, view_b.active_surface);
    assert_eq!(view_a.overlay_surfaces, view_b.overlay_surfaces);
    assert_eq!(view_a.focused_surface, view_b.focused_surface);
}

// 8. apply_projection does not mutate compositor state
#[test]
fn apply_projection_does_not_mutate_compositor() {
    let mut compositor = Compositor::new(test_viewport());
    let host = NavigationHost::new(nid(1));

    let mut orch = NavigationSurfaceOrchestrator::new(
        host,
        test_viewport(),
        &mut compositor,
        default_allocator(),
    );

    orch.dispatch(NavigationIntent::NavigateTo(nid(2).into()), &mut compositor);
    orch.open_overlay(OverlayKind::Modal, &mut compositor);

    let surface_count_before = compositor.surface_count();
    let proj = orch.project();

    // Call apply_projection multiple times
    let _ = compositor.apply_projection(
        &proj.navigation_surfaces,
        proj.active_surface,
        &proj.overlay_surfaces,
        proj.focused_surface,
    );
    let _ = compositor.apply_projection(
        &proj.navigation_surfaces,
        proj.active_surface,
        &proj.overlay_surfaces,
        proj.focused_surface,
    );
    let _ = compositor.apply_projection(
        &proj.navigation_surfaces,
        proj.active_surface,
        &proj.overlay_surfaces,
        proj.focused_surface,
    );

    assert_eq!(compositor.surface_count(), surface_count_before);
}
