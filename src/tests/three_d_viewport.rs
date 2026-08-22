use std::sync::Arc;

use crate::compositor::{Compositor, MultiSurfaceContract, SceneKey, SurfaceId};
use crate::core::app::RetainedSceneTestHarness;
use crate::core::icon::IconRegistry;
use crate::core::layout::Constraints;
use crate::core::math::{RectF, Size};
use crate::core::scene::{ImageTextureSource, SceneBuilder, SceneGraph, SceneNode};
use crate::core::theme::Theme;
use crate::core::widget::Widget;
use crate::core::widget_tree::WidgetTree;
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::renderer::CustomRenderParticipant;
use crate::renderer::batcher::PrimitiveData;
use crate::renderer::custom_render_pass::audit::{
    self as custom_render_audit, CustomRenderAuditEvent,
};
use crate::renderer::custom_render_prepare::{
    CustomRenderActivity, CustomRenderPresentationBindings, CustomRenderTargetMetrics,
    CustomRenderTargetSnapshot,
};
use crate::renderer::mesh_cache::MeshCache;
use crate::renderer::wgpu_renderer::WgpuRenderer;
use crate::renderer::{DrawPlan, DrawPlanBuilder, PhysicalExtent, PhysicalRect};
use crate::three_d::{
    AppearanceMode, AppearanceSourceDescriptor, Context3D, DrawPacketDescriptor, GeometryIndices,
    GeometrySemantics, GeometrySourceDescriptor, LocalPoint3, ModelPlacement3, ModelRevision,
    Orientation3, PerspectiveProjection, PolicyLimits3D, PositiveScale3, RasterMode,
    RenderSnapshot, RenderSnapshotDescriptor, RigidPose3, SampleCount3D, ViewDescriptor3,
    Viewport3D, Viewport3DError, Viewport3DLifecycleState, Viewport3DViewRevision, WorldPoint3,
    viewport_audit,
};

fn setup(policy: PolicyLimits3D) -> Option<(WgpuRenderer, Arc<Context3D>, ViewDescriptor3)> {
    let renderer = pollster::block_on(WgpuRenderer::new_headless())?;
    let context = Arc::new(Context3D::with_policy(renderer.gpu_resources(), policy).ok()?);
    Some((renderer, context, view_at(0.0)))
}

fn point(x: f32, y: f32, z: f32) -> LocalPoint3 {
    LocalPoint3::try_new(x, y, z).unwrap()
}

fn view_at(x: f64) -> ViewDescriptor3 {
    ViewDescriptor3::new(
        RigidPose3::new(
            WorldPoint3::try_new(x, 0.0, 0.0).unwrap(),
            Orientation3::identity(),
        ),
        PerspectiveProjection::try_finite(std::f32::consts::FRAC_PI_2, 0.1, 10.0)
            .unwrap()
            .into(),
    )
}

fn geometry(full: bool) -> GeometrySourceDescriptor {
    let positions = if full {
        vec![
            point(-1.2, -1.2, 0.0),
            point(1.2, -1.2, 0.0),
            point(1.2, 1.2, 0.0),
            point(-1.2, -1.2, 0.0),
            point(1.2, 1.2, 0.0),
            point(-1.2, 1.2, 0.0),
        ]
    } else {
        vec![
            point(-0.78, -0.74, 0.0),
            point(0.82, -0.66, 0.0),
            point(-0.07, 0.79, 0.0),
        ]
    };
    GeometrySourceDescriptor::try_new(positions, None, None, None, GeometryIndices::Unindexed)
        .unwrap()
}

fn constant_source(color: [f32; 3]) -> String {
    format!(
        r#"
fn halcyon_appearance(
    position_render_relative: vec3<f32>,
    normal_world_interpolated: vec3<f32>,
    view_direction_world: vec3<f32>,
    uv: vec2<f32>,
    vertex_color_linear: vec4<f32>,
    front_facing: bool,
    color_factor_linear: vec4<f32>,
    appearance_texture: texture_2d<f32>,
    appearance_sampler: sampler,
) -> vec3<f32> {{
    return vec3<f32>({:.8}, {:.8}, {:.8});
}}
"#,
        color[0], color[1], color[2]
    )
}

fn snapshot(
    context: &Context3D,
    revision: u64,
    color: [f32; 3],
    raster_mode: RasterMode,
    full: bool,
) -> RenderSnapshot {
    let geometry = context.register_geometry(geometry(full)).unwrap();
    let appearance = context
        .register_appearance(
            AppearanceSourceDescriptor::try_new_with_mode(
                constant_source(color),
                GeometrySemantics::NONE,
                AppearanceMode::Opaque,
            )
            .unwrap(),
        )
        .unwrap();
    context
        .admit_render_snapshot(RenderSnapshotDescriptor::new(
            ModelRevision::new(revision),
            vec![DrawPacketDescriptor::new(
                geometry.handle().clone(),
                appearance.handle().clone(),
                ModelPlacement3::try_new(
                    WorldPoint3::try_new(0.0, 0.0, -1.0).unwrap(),
                    Orientation3::identity(),
                    PositiveScale3::one(),
                )
                .unwrap(),
                raster_mode,
                0,
            )],
        ))
        .unwrap()
}

fn active_metrics(
    surface: u64,
    width: u32,
    height: u32,
    scale_factor: f32,
) -> CustomRenderTargetMetrics {
    active_metrics_for_surface(SurfaceId::test_id(surface), width, height, scale_factor)
}

fn active_metrics_for_surface(
    surface_id: SurfaceId,
    width: u32,
    height: u32,
    scale_factor: f32,
) -> CustomRenderTargetMetrics {
    let logical_width = width as f32 / scale_factor;
    let logical_height = height as f32 / scale_factor;
    let logical = RectF::new(0.0, 0.0, logical_width, logical_height);
    CustomRenderTargetMetrics {
        surface_id,
        final_logical_rect: logical,
        final_logical_viewport: logical,
        target_logical_extent: logical.size(),
        scale_factor,
        target_physical_extent: PhysicalExtent::new(width, height),
        activity: CustomRenderActivity::Active {
            physical_render_extent: PhysicalExtent::new(width, height),
            physical_composition_coverage: PhysicalRect::new(0, 0, width, height),
        },
    }
}

fn inactive_metrics(surface: u64, width: u32, height: u32) -> CustomRenderTargetMetrics {
    let mut metrics = active_metrics(surface, width, height, 1.0);
    metrics.activity = CustomRenderActivity::Inactive;
    metrics
}

fn tree_viewport<'a>(
    tree: &'a WidgetTree,
    root: crate::core::widget_tree::NodeId,
) -> &'a Viewport3D {
    tree.node(root)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<Viewport3D>()
        .unwrap()
}

fn image_node(nodes: &[SceneNode]) -> Option<&crate::core::scene::ImageNode> {
    for node in nodes {
        match node {
            SceneNode::Image(image) => return Some(image),
            SceneNode::RetainedFragment(fragment) => {
                if let Some(image) = image_node(&fragment.children) {
                    return Some(image);
                }
            }
            SceneNode::Clip(clip) => {
                if let Some(image) = image_node(&clip.children) {
                    return Some(image);
                }
            }
            SceneNode::Layer(layer) => {
                if let Some(image) = image_node(&layer.children) {
                    return Some(image);
                }
            }
            SceneNode::Scroll(scroll) => {
                if let Some(image) = image_node(&scroll.children) {
                    return Some(image);
                }
            }
            _ => {}
        }
    }
    None
}

fn target_bound_scene(presentation_id: crate::renderer::CustomRenderPresentationId) -> SceneGraph {
    let mut scene = SceneBuilder::new();
    scene.push_target_bound_image(
        RectF::new(0.0, 0.0, 96.0, 64.0),
        presentation_id,
        RectF::new(0.0, 0.0, 1.0, 1.0),
        crate::core::scene::Color::WHITE,
        0,
        None,
    );
    scene.build()
}

fn draw_plan_image_texture(
    plan: &DrawPlan<MultiSurfaceContract>,
    surface_id: SurfaceId,
) -> Option<u64> {
    plan.surface_scene(surface_id)?
        .primitives
        .iter()
        .find_map(|primitive| match &primitive.data {
            PrimitiveData::Image { texture_id, .. } => Some(*texture_id),
            _ => None,
        })
}

#[test]
fn retained_viewport_prepares_after_layout_paints_one_image_and_reuses_stable_front() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [1.0, 0.0, 0.0], RasterMode::SingleSided, false);
    let viewport_widget = Viewport3D::new(
        context,
        Viewport3DViewRevision::new(1),
        view,
        snapshot,
        SampleCount3D::ONE,
    )
    .unwrap();
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(viewport_widget), None, 0);
    assert_eq!(tree.custom_render_participant_count_for_test(), 1);

    let mut harness = RetainedSceneTestHarness::new();
    let theme = Theme::default();
    let mut text = FontManagerTextEngine::new();
    let icons = IconRegistry::new(&[]);
    let target =
        CustomRenderTargetSnapshot::new(SurfaceId::test_id(1), PhysicalExtent::new(96, 64), 1.0)
            .unwrap();
    let events_before = custom_render_audit::events().len();
    let first = harness.frame_with_custom_render_target(
        &mut tree,
        root,
        Constraints::tight(Size::new(96.0, 64.0)),
        &theme,
        &mut text,
        &icons,
        target,
    );
    assert!(first.scene_built);
    assert!(first.visual_changed);
    let image = image_node(&first.scene_root).unwrap();
    assert_eq!(image.uv_rect, RectF::new(0.0, 0.0, 1.0, 1.0));
    assert!(matches!(
        image.texture_source,
        ImageTextureSource::TargetBound(_)
    ));
    assert_eq!(
        image.tint,
        crate::core::scene::Color::from(crate::core::paint::Color::WHITE)
    );
    let status = tree_viewport(&tree, root)
        .status_for(SurfaceId::test_id(1))
        .unwrap();
    assert_eq!(status.state(), Viewport3DLifecycleState::Committed);
    assert_eq!(
        status.requested().unwrap().request_serial(),
        status.committed().unwrap().request_serial()
    );
    assert_eq!(
        &custom_render_audit::events()[events_before..],
        &[
            CustomRenderAuditEvent::Submission,
            CustomRenderAuditEvent::Registration,
        ]
    );

    let audit_before = viewport_audit::snapshot();
    let retained = harness.frame_with_custom_render_target(
        &mut tree,
        root,
        Constraints::tight(Size::new(96.0, 64.0)),
        &theme,
        &mut text,
        &icons,
        target,
    );
    assert!(!retained.scene_built);
    assert!(!retained.visual_changed);
    assert_eq!(viewport_audit::snapshot(), audit_before);
}

#[test]
fn surface_dpr_resize_and_inactive_lifecycles_are_exact_and_isolated() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [0.0, 1.0, 0.0], RasterMode::SingleSided, false);
    let mut viewport = Viewport3D::new(
        context,
        Viewport3DViewRevision::new(1),
        view,
        snapshot,
        SampleCount3D::ONE,
    )
    .unwrap();

    let first_inactive = inactive_metrics(99, 100, 50);
    let first_inactive_surface = first_inactive.surface_id;
    let audit_before_first_inactive = viewport_audit::snapshot();
    assert!(
        !viewport
            .prepare_custom_render(&first_inactive)
            .front_publication_changed
    );
    assert_eq!(viewport_audit::snapshot(), audit_before_first_inactive);
    assert_eq!(
        viewport.status_for(first_inactive_surface).unwrap().state(),
        Viewport3DLifecycleState::Inactive
    );
    assert_eq!(
        viewport.target_metrics_for_test(first_inactive_surface),
        Some(first_inactive)
    );
    assert_eq!(
        viewport.composition_coverage_for_test(first_inactive_surface),
        None
    );
    assert!(
        viewport
            .target_texture_id_for_test(first_inactive_surface)
            .is_none()
    );

    let first = active_metrics(1, 100, 50, 1.0);
    assert!(
        viewport
            .prepare_custom_render(&first)
            .front_publication_changed
    );
    let surface_one = SurfaceId::test_id(1);
    let first_serial = viewport
        .status_for(surface_one)
        .unwrap()
        .committed()
        .unwrap()
        .request_serial();
    let first_texture = viewport.target_texture_id_for_test(surface_one).unwrap();

    let resized = active_metrics(1, 150, 75, 1.5);
    assert!(
        viewport
            .prepare_custom_render(&resized)
            .front_publication_changed
    );
    let resized_status = viewport.status_for(surface_one).unwrap();
    let resized_tuple = resized_status.committed().unwrap();
    assert!(resized_tuple.request_serial() > first_serial);
    assert_eq!(
        resized_tuple.target_key().physical_render_extent(),
        PhysicalExtent::new(150, 75)
    );
    assert_ne!(
        viewport.target_texture_id_for_test(surface_one).unwrap(),
        first_texture
    );
    assert_eq!(viewport.target_metrics_for_test(surface_one), Some(resized));
    assert_eq!(
        viewport.composition_coverage_for_test(surface_one),
        Some(PhysicalRect::new(0, 0, 150, 75))
    );

    let surface_two = SurfaceId::test_id(2);
    let second_surface = active_metrics(2, 200, 100, 2.0);
    viewport.prepare_custom_render(&second_surface);
    assert_ne!(
        viewport.target_texture_id_for_test(surface_one),
        viewport.target_texture_id_for_test(surface_two)
    );
    assert_eq!(
        viewport
            .status_for(surface_one)
            .unwrap()
            .committed()
            .unwrap()
            .target_key()
            .physical_render_extent(),
        PhysicalExtent::new(150, 75)
    );
    assert_eq!(
        viewport
            .status_for(surface_two)
            .unwrap()
            .committed()
            .unwrap()
            .target_key()
            .physical_render_extent(),
        PhysicalExtent::new(200, 100)
    );

    let audit_before = viewport_audit::snapshot();
    assert!(
        viewport
            .prepare_custom_render(&inactive_metrics(2, 200, 100))
            .front_publication_changed
    );
    let audit_after = viewport_audit::snapshot();
    assert_eq!(audit_after.targets, audit_before.targets);
    assert_eq!(audit_after.encodes, audit_before.encodes);
    assert_eq!(
        viewport.status_for(surface_two).unwrap().state(),
        Viewport3DLifecycleState::Inactive
    );
    assert!(viewport.target_texture_id_for_test(surface_two).is_none());
    assert!(viewport.target_texture_id_for_test(surface_one).is_some());
}

#[test]
fn viewport_target_bindings_resolve_per_surface_and_serials_order_actual_attempts() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let first_snapshot = snapshot(
        &context,
        1,
        [1.0, 0.25, 0.0],
        RasterMode::SingleSided,
        false,
    );
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        first_snapshot,
        SampleCount3D::ONE,
    )
    .unwrap();
    let presentation_id = viewport
        .custom_render_admission()
        .unwrap()
        .presentation_id();
    let mut compositor = Compositor::new(RectF::new(0.0, 0.0, 240.0, 160.0));
    let surface_a = compositor.create_surface(0, RectF::new(0.0, 0.0, 96.0, 64.0), SceneKey::BASE);
    let surface_b =
        compositor.create_surface(1, RectF::new(0.0, 0.0, 144.0, 96.0), SceneKey::new(42));
    let metrics_a = active_metrics_for_surface(surface_a, 96, 64, 1.0);
    let metrics_b = active_metrics_for_surface(surface_b, 144, 96, 1.5);
    let mut surface_scenes = std::collections::HashMap::new();
    surface_scenes.insert(surface_a, target_bound_scene(presentation_id));
    surface_scenes.insert(surface_b, target_bound_scene(presentation_id));
    let mut bindings = CustomRenderPresentationBindings::default();
    let mut builder = DrawPlanBuilder::new();

    let outcome_a = viewport.prepare_custom_render(&metrics_a);
    bindings
        .publish_for_target(
            surface_a,
            presentation_id,
            outcome_a.presentation_binding().unwrap(),
        )
        .unwrap();
    let outcome_b = viewport.prepare_custom_render(&metrics_b);
    bindings
        .publish_for_target(
            surface_b,
            presentation_id,
            outcome_b.presentation_binding().unwrap(),
        )
        .unwrap();
    let first_a_serial = viewport
        .status_for(surface_a)
        .unwrap()
        .committed()
        .unwrap()
        .request_serial();
    let first_b_serial = viewport
        .status_for(surface_b)
        .unwrap()
        .committed()
        .unwrap()
        .request_serial();
    assert!(first_a_serial < first_b_serial);
    let plan = builder.build_multi_with_presentation_bindings(
        &surface_scenes,
        compositor.snapshot_multi(),
        &mut MeshCache::new(),
        &bindings,
        |_| 1.0,
        0,
    );
    assert_eq!(
        draw_plan_image_texture(&plan, surface_a),
        viewport.target_texture_id_for_test(surface_a)
    );
    assert_eq!(
        draw_plan_image_texture(&plan, surface_b),
        viewport.target_texture_id_for_test(surface_b)
    );

    let second_snapshot = snapshot(
        &context,
        2,
        [0.0, 0.25, 1.0],
        RasterMode::SingleSided,
        false,
    );
    viewport
        .set_request(
            Viewport3DViewRevision::new(2),
            view,
            second_snapshot,
            SampleCount3D::ONE,
        )
        .unwrap();
    bindings.begin_frame();
    let outcome_b = viewport.prepare_custom_render(&metrics_b);
    bindings
        .publish_for_target(
            surface_b,
            presentation_id,
            outcome_b.presentation_binding().unwrap(),
        )
        .unwrap();
    let outcome_a = viewport.prepare_custom_render(&metrics_a);
    bindings
        .publish_for_target(
            surface_a,
            presentation_id,
            outcome_a.presentation_binding().unwrap(),
        )
        .unwrap();
    let second_b_serial = viewport
        .status_for(surface_b)
        .unwrap()
        .committed()
        .unwrap()
        .request_serial();
    let second_a_serial = viewport
        .status_for(surface_a)
        .unwrap()
        .committed()
        .unwrap()
        .request_serial();
    assert!(first_b_serial < second_b_serial);
    assert!(second_b_serial < second_a_serial);
    let plan = builder.build_multi_with_presentation_bindings(
        &surface_scenes,
        compositor.snapshot_multi(),
        &mut MeshCache::new(),
        &bindings,
        |_| 1.0,
        1,
    );
    assert_eq!(
        draw_plan_image_texture(&plan, surface_a),
        viewport.target_texture_id_for_test(surface_a)
    );
    assert_eq!(
        draw_plan_image_texture(&plan, surface_b),
        viewport.target_texture_id_for_test(surface_b)
    );

    bindings.begin_frame();
    let mut inactive_metrics_b = metrics_b;
    inactive_metrics_b.activity = CustomRenderActivity::Inactive;
    let inactive_b = viewport.prepare_custom_render(&inactive_metrics_b);
    assert!(inactive_b.presentation_binding().is_none());
    let inactive_b_serial = viewport
        .status_for(surface_b)
        .unwrap()
        .requested()
        .unwrap()
        .request_serial();
    assert!(second_a_serial < inactive_b_serial);
    let stable_a = viewport.prepare_custom_render(&metrics_a);
    bindings
        .publish_for_target(
            surface_a,
            presentation_id,
            stable_a.presentation_binding().unwrap(),
        )
        .unwrap();
    let plan = builder.build_multi_with_presentation_bindings(
        &surface_scenes,
        compositor.snapshot_multi(),
        &mut MeshCache::new(),
        &bindings,
        |_| 1.0,
        2,
    );
    assert_eq!(
        draw_plan_image_texture(&plan, surface_a),
        viewport.target_texture_id_for_test(surface_a)
    );
    assert_eq!(draw_plan_image_texture(&plan, surface_b), None);
}

#[test]
fn failed_newer_request_keeps_compatible_last_good_but_resize_withdraws_it() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_pipeline_variants = 1;
    let Some((_renderer, context, view)) = setup(policy) else {
        return;
    };
    let first_snapshot = snapshot(&context, 1, [1.0, 0.0, 0.0], RasterMode::SingleSided, false);
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        first_snapshot,
        SampleCount3D::ONE,
    )
    .unwrap();
    let metrics = active_metrics(1, 96, 64, 1.0);
    viewport.prepare_custom_render(&metrics);
    let committed_texture = viewport
        .target_texture_id_for_test(SurfaceId::test_id(1))
        .unwrap();

    let failed_snapshot = snapshot(&context, 2, [0.0, 0.0, 1.0], RasterMode::DoubleSided, false);
    viewport
        .set_request(
            Viewport3DViewRevision::new(1),
            view,
            failed_snapshot,
            SampleCount3D::ONE,
        )
        .unwrap();
    let outcome = viewport.prepare_custom_render(&metrics);
    assert!(!outcome.front_publication_changed);
    let status = viewport.status_for(SurfaceId::test_id(1)).unwrap();
    assert_eq!(status.state(), Viewport3DLifecycleState::FailedWithLastGood);
    assert_eq!(status.requested().unwrap().model_revision().value(), 2);
    assert_eq!(status.committed().unwrap().model_revision().value(), 1);
    assert_eq!(
        status.failure().unwrap().request_serial(),
        status.requested().unwrap().request_serial()
    );
    assert_eq!(
        viewport.target_texture_id_for_test(SurfaceId::test_id(1)),
        Some(committed_texture)
    );

    assert!(
        viewport
            .prepare_custom_render(&active_metrics(1, 120, 80, 1.0))
            .front_publication_changed
    );
    let resized_status = viewport.status_for(SurfaceId::test_id(1)).unwrap();
    assert_eq!(
        resized_status.state(),
        Viewport3DLifecycleState::ReadyWithoutCommit
    );
    assert!(resized_status.committed().is_none());
    assert!(
        viewport
            .target_texture_id_for_test(SurfaceId::test_id(1))
            .is_none()
    );
}

#[test]
fn semantic_revision_identity_is_enforced_and_target_changes_get_new_serials() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let first_snapshot = snapshot(&context, 1, [1.0, 0.0, 0.0], RasterMode::SingleSided, false);
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        first_snapshot.clone(),
        SampleCount3D::ONE,
    )
    .unwrap();
    assert!(matches!(
        viewport.set_request(
            Viewport3DViewRevision::new(1),
            view_at(0.25),
            first_snapshot.clone(),
            SampleCount3D::ONE,
        ),
        Err(Viewport3DError::ReusedViewRevision { .. })
    ));
    let same_revision_new_identity =
        snapshot(&context, 1, [0.0, 1.0, 0.0], RasterMode::SingleSided, false);
    assert!(matches!(
        viewport.set_request(
            Viewport3DViewRevision::new(1),
            view,
            same_revision_new_identity,
            SampleCount3D::ONE,
        ),
        Err(Viewport3DError::Snapshot(
            crate::three_d::RenderSnapshot3DError::ReusedModelRevision { .. }
        ))
    ));

    viewport.prepare_custom_render(&active_metrics(1, 80, 60, 1.0));
    let surface = SurfaceId::test_id(1);
    let first_serial = viewport
        .status_for(surface)
        .unwrap()
        .committed()
        .unwrap()
        .request_serial();
    viewport.prepare_custom_render(&active_metrics(1, 100, 75, 1.0));
    assert!(
        viewport
            .status_for(surface)
            .unwrap()
            .committed()
            .unwrap()
            .request_serial()
            > first_serial
    );

    viewport
        .set_request(
            Viewport3DViewRevision::new(1),
            view,
            first_snapshot,
            SampleCount3D::FOUR,
        )
        .unwrap();
    viewport.prepare_custom_render(&active_metrics(1, 100, 75, 1.0));
    assert_eq!(
        viewport
            .status_for(surface)
            .unwrap()
            .committed()
            .unwrap()
            .sample_count(),
        SampleCount3D::FOUR
    );
    assert!(
        viewport
            .status_for(surface)
            .unwrap()
            .committed()
            .unwrap()
            .request_serial()
            > first_serial
    );
}

#[test]
fn two_viewports_share_context_pipeline_cache_but_not_target_publication_identity() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [1.0, 0.5, 0.0], RasterMode::SingleSided, false);
    let mut first = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot.clone(),
        SampleCount3D::ONE,
    )
    .unwrap();
    let mut second = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot,
        SampleCount3D::ONE,
    )
    .unwrap();
    let metrics = active_metrics(1, 64, 64, 1.0);
    first.prepare_custom_render(&metrics);
    second.prepare_custom_render(&metrics);

    assert_ne!(
        first.target_texture_id_for_test(SurfaceId::test_id(1)),
        second.target_texture_id_for_test(SurfaceId::test_id(1))
    );
    assert_ne!(
        first
            .status_for(SurfaceId::test_id(1))
            .unwrap()
            .committed()
            .unwrap()
            .target_key(),
        second
            .status_for(SurfaceId::test_id(1))
            .unwrap()
            .committed()
            .unwrap()
            .target_key()
    );
    assert_eq!(context.resident_pipeline_count_for_test().unwrap(), 1);
}

#[test]
fn viewport_fronts_compose_through_production_image_alpha_at_sample_one_and_four() {
    let Some((mut renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let opaque = snapshot(&context, 1, [1.0, 0.0, 0.0], RasterMode::SingleSided, true);
    let mut sample_one = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        opaque,
        SampleCount3D::ONE,
    )
    .unwrap();
    sample_one.prepare_custom_render(&active_metrics(1, 64, 64, 1.0));

    let partial = snapshot(&context, 2, [1.0, 0.0, 0.0], RasterMode::SingleSided, false);
    let mut sample_four = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        partial.clone(),
        SampleCount3D::FOUR,
    )
    .unwrap();
    sample_four.prepare_custom_render(&active_metrics(2, 64, 64, 1.0));

    let gpu = renderer.gpu_resources();
    let direct_sample_four = context
        .render_headless_snapshot_for_test(&partial, view, view.pose().translation(), [64, 64], 4)
        .unwrap();
    let direct_pixels = direct_sample_four.readback_rgba8(&gpu).unwrap();
    let (partial_index, partial_pixel) = direct_pixels
        .iter()
        .enumerate()
        .find(|(_, pixel)| pixel[3] > 0 && pixel[3] < 255)
        .unwrap();
    let partial_uv = [
        (partial_index % 64) as f32 / 64.0 + 0.5 / 64.0,
        (partial_index / 64) as f32 / 64.0 + 0.5 / 64.0,
    ];
    renderer.drain_pending_image_registrations();

    let opaque_id = sample_one
        .target_texture_id_for_test(SurfaceId::test_id(1))
        .unwrap();
    let sample_four_id = sample_four
        .target_texture_id_for_test(SurfaceId::test_id(2))
        .unwrap();
    let blue = wgpu::Color {
        r: 0.0,
        g: 0.0,
        b: 1.0,
        a: 1.0,
    };
    assert_eq!(
        renderer.render_registered_image_pixel_for_test(opaque_id, [0.5, 0.5], [1.0; 4], blue,),
        [255, 0, 0, 255]
    );
    assert_eq!(
        renderer.render_registered_image_pixel_for_test(
            sample_four_id,
            [0.5 / 64.0, 0.5 / 64.0],
            [1.0; 4],
            blue,
        ),
        [0, 0, 255, 255]
    );
    assert_eq!(
        renderer
            .render_registered_image_pixel_for_test(sample_four_id, [0.5, 0.5], [1.0; 4], blue,),
        [255, 0, 0, 255]
    );

    let composed_partial =
        renderer.render_registered_image_pixel_for_test(sample_four_id, partial_uv, [1.0; 4], blue);
    let alpha = f32::from(partial_pixel[3]) / 255.0;
    assert!(composed_partial[0] > 0 && composed_partial[0] < 255);
    assert_eq!(composed_partial[1], 0);
    assert!(composed_partial[2] > 0 && composed_partial[2] < 255);
    assert!((srgb_u8_to_linear(composed_partial[0]) - alpha).abs() < 0.08);
    assert!((srgb_u8_to_linear(composed_partial[2]) - (1.0 - alpha)).abs() < 0.08);
}

fn srgb_u8_to_linear(value: u8) -> f32 {
    let encoded = f32::from(value) / 255.0;
    if encoded <= 0.04045 {
        encoded / 12.92
    } else {
        ((encoded + 0.055) / 1.055).powf(2.4)
    }
}

#[test]
fn removal_queues_unregistration_retains_front_back_and_releases_live_view_budget() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_live_views = 1;
    let Some((mut renderer, context, view)) = setup(policy) else {
        return;
    };
    let first_snapshot = snapshot(&context, 1, [1.0, 0.0, 0.0], RasterMode::SingleSided, false);
    let viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        first_snapshot,
        SampleCount3D::ONE,
    )
    .unwrap();
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(viewport), None, 0);
    let mut harness = RetainedSceneTestHarness::new();
    let theme = Theme::default();
    let mut text = FontManagerTextEngine::new();
    let icons = IconRegistry::new(&[]);
    harness.frame_with_custom_render_target(
        &mut tree,
        root,
        Constraints::tight(Size::new(64.0, 64.0)),
        &theme,
        &mut text,
        &icons,
        CustomRenderTargetSnapshot::new(SurfaceId::test_id(1), PhysicalExtent::new(64, 64), 1.0)
            .unwrap(),
    );
    renderer.drain_pending_image_registrations();
    tree.remove_node(root);
    assert_eq!(tree.custom_render_participant_count_for_test(), 0);
    let gpu = renderer.gpu_resources();
    let pending = gpu
        .pending_unregistrations
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].retained_textures.len(), 2);
    drop(pending);

    let replacement_snapshot =
        snapshot(&context, 2, [0.0, 1.0, 0.0], RasterMode::SingleSided, false);
    assert!(
        Viewport3D::new(
            context,
            Viewport3DViewRevision::new(2),
            view,
            replacement_snapshot,
            SampleCount3D::ONE,
        )
        .is_ok()
    );
}

#[test]
fn viewport_construction_admits_identity_without_instantiating_target_raster_resources() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [1.0, 0.0, 0.0], RasterMode::SingleSided, false);
    let viewport_before = viewport_audit::snapshot();
    let custom_before = custom_render_audit::snapshot();
    let _viewport = Viewport3D::new(
        context,
        Viewport3DViewRevision::new(1),
        view,
        snapshot,
        SampleCount3D::FOUR,
    )
    .unwrap();
    let viewport_after = viewport_audit::snapshot();
    let custom_after = custom_render_audit::snapshot();

    assert_eq!(viewport_after.viewports, viewport_before.viewports + 1);
    assert_eq!(viewport_after.targets, viewport_before.targets);
    assert_eq!(viewport_after.depth_targets, viewport_before.depth_targets);
    assert_eq!(
        viewport_after.multisample_targets,
        viewport_before.multisample_targets
    );
    assert_eq!(viewport_after.encodes, viewport_before.encodes);
    assert_eq!(viewport_after.publications, viewport_before.publications);
    assert_eq!(
        custom_after.custom_render_passes,
        custom_before.custom_render_passes
    );
    assert_eq!(custom_after.custom_textures, custom_before.custom_textures);
    assert_eq!(
        custom_after.custom_command_encoders,
        custom_before.custom_command_encoders
    );
    assert_eq!(
        custom_after.custom_submissions,
        custom_before.custom_submissions
    );
}

#[test]
fn ordinary_two_d_work_and_context_construction_do_not_enter_viewport_machinery() {
    let before = viewport_audit::snapshot();
    assert_eq!(before, Default::default());
    let Some((_renderer, _context, _view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    assert_eq!(viewport_audit::snapshot(), before);

    let mut tree = WidgetTree::new();
    let root = tree.create_root(
        Box::new(crate::widgets::divider::Divider::horizontal()),
        None,
        0,
    );
    let mut harness = RetainedSceneTestHarness::new();
    let theme = Theme::default();
    let mut text = FontManagerTextEngine::new();
    let icons = IconRegistry::new(&[]);
    harness.frame(
        &mut tree,
        root,
        Constraints::tight(Size::new(100.0, 1.0)),
        &theme,
        &mut text,
        &icons,
    );
    assert_eq!(viewport_audit::snapshot(), before);
}
