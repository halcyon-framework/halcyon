use halcyon::core::math::{Point, RectF};
use halcyon::engines::route_geometry::{
    RouteDirection, RouteEndpoint, RouteParams, route_right_angle,
};
use halcyon::model::canvas::*;
use halcyon::model::node_graph::PortDirection;
use halcyon::model::spatial::*;
use halcyon::renderer::path::Path;

fn item(
    id: CanvasEntityId,
    bounds: WorldRect,
    z_order: i32,
    priority: HitPriority,
) -> ProjectedCanvasItem {
    ProjectedCanvasItem {
        id,
        bounds,
        z_order,
        hit_regions: vec![CanvasHitRegion::Rect {
            id,
            rect: bounds,
            priority,
        }],
        paint: CanvasPaintDescriptor::None,
    }
}

#[test]
fn spatial_transform_preserves_canvas_transform_formula() {
    let canvas = CanvasTransform {
        offset_x: 100.0,
        offset_y: -50.0,
        zoom: 2.5,
    };
    let spatial = SpatialTransform::from(canvas);
    let point = WorldPoint::new(140.0, -10.0);

    assert_eq!(
        spatial.world_to_screen(point),
        canvas.world_to_screen(point)
    );
    assert_eq!(
        spatial.screen_to_world(100.0, 100.0),
        canvas.screen_to_world(100.0, 100.0)
    );
}

#[test]
fn canvas_bridge_keeps_projection_revision_bounds_and_hit_parity() {
    let projection = CanvasProjection::new(
        ProjectionRevision(9),
        vec![
            item(
                CanvasEntityId::Node(1),
                WorldRect::new(0.0, 0.0, 100.0, 100.0),
                20,
                HitPriority::Node,
            ),
            item(
                CanvasEntityId::Port {
                    node_id: 1,
                    port_id: 2,
                    direction: PortDirection::Output,
                },
                WorldRect::new(10.0, 10.0, 12.0, 12.0),
                30,
                HitPriority::Port,
            ),
        ],
    );

    let bridge = CanvasSpatialBridge::from_canvas_projection(
        &projection,
        Some(CanvasViewportState::default()),
        SpatialVisualPolicy::default(),
    );
    let spatial = bridge.projection();

    assert_eq!(spatial.revision(), SpatialProjectionRevision(9));
    assert_eq!(
        spatial.coordinate_mode(),
        SpatialCoordinateMode::AffineSurface
    );
    assert_eq!(
        spatial.world_bounds(),
        Some(WorldRect::new(0.0, 0.0, 100.0, 100.0))
    );
    let canvas_hit = projection.hit_test(WorldPoint::new(11.0, 11.0)).unwrap();
    let spatial_hit = spatial.hit_test(WorldPoint::new(11.0, 11.0)).unwrap();
    assert_eq!(bridge.canvas_entity(spatial_hit.id), Some(canvas_hit.id));
    assert_eq!(spatial_hit.priority, SpatialHitPriority::Anchor);
}

#[test]
fn canvas_bridge_maps_canvas_roles_to_neutral_spatial_roles() {
    let mut path = Path::new();
    path.move_to(0.0, 0.0);
    path.line_to(100.0, 0.0);
    let projection = CanvasProjection::new(
        ProjectionRevision(1),
        vec![
            ProjectedCanvasItem {
                id: CanvasEntityId::Wire(7),
                bounds: WorldRect::new(0.0, -5.0, 100.0, 10.0),
                z_order: 10,
                hit_regions: vec![CanvasHitRegion::Path {
                    id: CanvasEntityId::Wire(7),
                    path,
                    tolerance: 5.0,
                    priority: HitPriority::Wire,
                }],
                paint: CanvasPaintDescriptor::Wire(7),
            },
            ProjectedCanvasItem {
                id: CanvasEntityId::Frame(3),
                bounds: WorldRect::new(-10.0, -10.0, 120.0, 80.0),
                z_order: 0,
                hit_regions: vec![CanvasHitRegion::Rect {
                    id: CanvasEntityId::Frame(3),
                    rect: WorldRect::new(-10.0, -10.0, 120.0, 80.0),
                    priority: HitPriority::Frame,
                }],
                paint: CanvasPaintDescriptor::Frame(3),
            },
        ],
    );

    let bridge = CanvasSpatialBridge::from_canvas_projection(
        &projection,
        None,
        SpatialVisualPolicy::default(),
    );
    let roles: Vec<SpatialItemRole> = bridge
        .projection()
        .in_draw_order()
        .into_iter()
        .map(|item| item.role)
        .collect();

    assert_eq!(
        roles,
        vec![SpatialItemRole::Container, SpatialItemRole::Route]
    );
    let hit = bridge
        .projection()
        .hit_test(WorldPoint::new(50.0, 4.9))
        .unwrap();
    assert_eq!(bridge.canvas_entity(hit.id), Some(CanvasEntityId::Wire(7)));
}

#[test]
fn spatial_route_plan_carries_route_geometry_without_recomputing_it() {
    let plan = route_right_angle(
        RouteEndpoint {
            point: Point::new(10.0, 20.0),
            dir: RouteDirection::Right,
        },
        RouteEndpoint {
            point: Point::new(100.0, 80.0),
            dir: RouteDirection::Left,
        },
        RouteParams {
            stub: 24.0,
            head_length: 8.0,
        },
    );
    let route = SpatialRoutePlan::RightAngle(plan);

    match route {
        SpatialRoutePlan::RightAngle(carried) => assert_eq!(carried, plan),
        SpatialRoutePlan::Polyline { .. } => panic!("expected right-angle plan"),
    }
}

#[test]
fn spatial_grid_realization_matches_affine_viewport() {
    let lines = realize_spatial_grid(
        RectF::new(10.0, 20.0, 128.0, 96.0),
        SpatialTransform::identity(),
        SpatialGridPolicy::default(),
    );
    let vertical: Vec<_> = lines
        .iter()
        .filter(|line| line.axis == SpatialGuideAxis::Vertical)
        .collect();
    let horizontal: Vec<_> = lines
        .iter()
        .filter(|line| line.axis == SpatialGuideAxis::Horizontal)
        .collect();

    assert_eq!(vertical.len(), 5);
    assert_eq!(horizontal.len(), 4);
    assert_eq!(vertical[0].rect, RectF::new(10.0, 20.0, 1.0, 96.0));
    assert_eq!(vertical[0].role, SpatialGridLineRole::Major);
    assert_eq!(vertical[4].rect, RectF::new(138.0, 20.0, 1.0, 96.0));
    assert_eq!(vertical[4].role, SpatialGridLineRole::Major);
}

#[test]
fn spatial_overlay_rect_is_viewport_anchored() {
    let rect = resolve_spatial_overlay_rect(
        RectF::new(10.0, 20.0, 200.0, 100.0),
        SpatialOverlayPlan {
            anchor: SpatialOverlayAnchor::BottomLeft,
            offset: Point::new(3.0, -2.0),
            size: RectF::new(0.0, 0.0, 50.0, 20.0),
            edge_padding: 12.0,
        },
    );

    assert_eq!(rect, RectF::new(25.0, 86.0, 50.0, 20.0));
}
