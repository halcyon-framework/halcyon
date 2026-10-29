use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use crate::compositor::{Compositor, MultiSurfaceContract, SceneKey, SurfaceId};
use crate::core::animation::{Animation, AnimationSample, Easing, Timeline};
use crate::core::app::RetainedSceneTestHarness;
use crate::core::icon::IconRegistry;
use crate::core::layout::Constraints;
use crate::core::math::{RectF, Size};
use crate::core::paint::LAYER_CONTENT;
use crate::core::scene::{ImageTextureSource, SceneBuilder, SceneGraph, SceneNode};
use crate::core::theme::Theme;
use crate::core::widget::Widget;
use crate::core::widget_tree::WidgetTree;
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::renderer::CustomRenderParticipant;
use crate::renderer::batcher::{PipelineId, PrimitiveData};
use crate::renderer::custom_render_pass::audit::{
    self as custom_render_audit, CustomRenderAuditEvent,
};
use crate::renderer::custom_render_prepare::{
    CustomRenderActivity, CustomRenderPresentationBindings, CustomRenderTargetMetrics,
    CustomRenderTargetSnapshot,
};
use crate::renderer::mesh_cache::MeshCache;
use crate::renderer::wgpu_renderer::{GpuDeviceFailureReason, WgpuRenderer};
use crate::renderer::{DrawPlan, DrawPlanBuilder, PhysicalExtent, PhysicalRect};
use crate::three_d::{
    AppearanceMode, AppearanceSourceDescriptor, Context3D, Context3DError, DrawPacketDescriptor,
    GeometryIndices, GeometrySemantics, GeometrySourceDescriptor, LocalPoint3, ModelPlacement3,
    ModelRevision, ModelState, ModelStateDescriptor, Orientation3, PerspectiveProjection,
    PolicyBudget3D, PolicyLimits3D, PositiveScale3, RasterMode, RenderSnapshot,
    RenderSnapshotDescriptor, RigidPose3, SampleCount3D, StructuralRevision, ViewDescriptor3,
    Viewport3D, Viewport3DError, Viewport3DLifecycleState, Viewport3DViewRevision, WorldPoint3,
    viewport_audit,
};
use crate::widgets::panel::Panel;

fn setup(policy: PolicyLimits3D) -> Option<(WgpuRenderer, Arc<Context3D>, ViewDescriptor3)> {
    let renderer = pollster::block_on(WgpuRenderer::new_headless())?;
    let context = Arc::new(Context3D::with_policy(renderer.gpu_resources(), policy).ok()?);
    Some((renderer, context, view_at(0.0)))
}

fn render_compiled_surface_center_pixel(
    renderer: &WgpuRenderer,
    compiled: &crate::renderer::compiled_draw_plan::MultiTargetDrawPlan,
    surface_id: SurfaceId,
) -> [u8; 4] {
    let gpu = renderer.gpu_resources();
    let descriptor = compiled
        .get_target(surface_id)
        .expect("compiled target must exist");
    let (width, height) = descriptor.physical_size;
    let output = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("retained composition output"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: gpu.format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let output_view = output.create_view(&wgpu::TextureViewDescriptor::default());
    let render = renderer
        .encode_compiled_target_for_test(compiled, surface_id, &output_view)
        .expect("compiled surface data must exist");

    let unpadded_bytes_per_row = width * 4;
    let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
        * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("retained composition readback"),
        size: u64::from(padded_bytes_per_row * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut copy = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("retained composition copy"),
        });
    copy.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &output,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_bytes_per_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit([render, copy.finish()]);

    let done = Arc::new(AtomicBool::new(false));
    let succeeded = Arc::new(AtomicBool::new(false));
    let done_for_callback = done.clone();
    let succeeded_for_callback = succeeded.clone();
    let slice = readback.slice(..);
    slice.map_async(wgpu::MapMode::Read, move |result| {
        succeeded_for_callback.store(result.is_ok(), Ordering::Release);
        done_for_callback.store(true, Ordering::Release);
    });
    while !done.load(Ordering::Acquire) {
        let _ = gpu.device.poll(wgpu::PollType::Wait);
    }
    assert!(
        succeeded.load(Ordering::Acquire),
        "retained composition readback failed"
    );
    let data = slice.get_mapped_range();
    let offset = ((height / 2) * padded_bytes_per_row + (width / 2) * 4) as usize;
    let stored = [
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ];
    drop(data);
    readback.unmap();

    match gpu.format {
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
            [stored[2], stored[1], stored[0], stored[3]]
        }
        wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => stored,
        format => panic!("unsupported retained composition target format {format:?}"),
    }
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
            StructuralRevision::new(revision),
            vec![DrawPacketDescriptor::new(
                geometry.handle().clone(),
                appearance.handle().clone(),
                raster_mode,
                0,
            )],
        ))
        .unwrap()
}

fn model(context: &Context3D, snapshot: &RenderSnapshot, revision: u64) -> ModelState {
    model_at(context, snapshot, revision, 0.0)
}

fn model_at(context: &Context3D, snapshot: &RenderSnapshot, revision: u64, x: f64) -> ModelState {
    context
        .admit_model_state(
            snapshot,
            ModelStateDescriptor::new(
                ModelRevision::new(revision),
                vec![
                    ModelPlacement3::try_new(
                        WorldPoint3::try_new(x, 0.0, -1.0).unwrap(),
                        Orientation3::identity(),
                        PositiveScale3::one(),
                    )
                    .unwrap(),
                ],
            ),
        )
        .unwrap()
}

fn make_viewport(
    context: Arc<Context3D>,
    view_revision: Viewport3DViewRevision,
    view: ViewDescriptor3,
    snapshot: RenderSnapshot,
    sample_count: SampleCount3D,
) -> Result<Viewport3D, Viewport3DError> {
    let model = model(&context, &snapshot, snapshot.structural_revision().value());
    Viewport3D::new(context, view_revision, view, snapshot, model, sample_count)
}

trait ViewportTestExt {
    fn set_scene_request(
        &mut self,
        view_revision: Viewport3DViewRevision,
        view: ViewDescriptor3,
        snapshot: RenderSnapshot,
        sample_count: SampleCount3D,
    ) -> Result<(), Viewport3DError>;
}

impl ViewportTestExt for Viewport3D {
    fn set_scene_request(
        &mut self,
        view_revision: Viewport3DViewRevision,
        view: ViewDescriptor3,
        snapshot: RenderSnapshot,
        sample_count: SampleCount3D,
    ) -> Result<(), Viewport3DError> {
        let model = if self.requested_model_for_test().matches_snapshot(&snapshot) {
            self.requested_model_for_test().clone()
        } else {
            model(
                self.context(),
                &snapshot,
                snapshot.structural_revision().value(),
            )
        };
        self.set_request(view_revision, view, snapshot, model, sample_count)
    }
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
        app_frame_attempt: None,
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
    let viewport_widget = make_viewport(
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
fn retained_viewport_inside_rounded_panel_composes_visible_pixels_at_sample_one_and_four() {
    const WIDTH: u32 = 64;
    const HEIGHT: u32 = 64;

    let Some((mut renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let viewport_rect = RectF::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32);
    let mut compositor = Compositor::new(viewport_rect);
    let surface_one = compositor.create_surface(0, viewport_rect, SceneKey::BASE);
    let surface_four = compositor.create_surface(1, viewport_rect, SceneKey::new(4));
    for surface_id in [surface_one, surface_four] {
        renderer
            .register_headless_render_target(surface_id, (WIDTH, HEIGHT), 1.0)
            .unwrap();
    }

    let mut surface_scenes = std::collections::HashMap::new();
    let mut bindings = CustomRenderPresentationBindings::default();
    let mut retained_viewports = Vec::new();
    for (surface_id, sample_count, revision) in [
        (surface_one, SampleCount3D::ONE, 1),
        (surface_four, SampleCount3D::FOUR, 2),
    ] {
        let viewport = make_viewport(
            context.clone(),
            Viewport3DViewRevision::new(1),
            view,
            snapshot(
                &context,
                revision,
                [1.0, 0.0, 0.0],
                RasterMode::SingleSided,
                true,
            ),
            sample_count,
        )
        .unwrap();
        let mut tree = WidgetTree::new();
        let panel = tree.create_root(
            Box::new(Panel::new(crate::core::widget_tree::NodeId(0))),
            None,
            0,
        );
        let viewport_id = tree.add_child(panel, Box::new(viewport), None, 0);
        tree.replace_widget_only(
            panel,
            Box::new(
                Panel::new(viewport_id)
                    .with_padding(0.0)
                    .with_background(crate::core::paint::Color::from_hex(0x244D63))
                    .with_radius(5.0),
            ),
        );

        let mut harness = RetainedSceneTestHarness::new();
        let theme = Theme::default();
        let mut text = FontManagerTextEngine::new();
        let icons = IconRegistry::new(&[]);
        let frame = harness.frame_with_custom_render_target(
            &mut tree,
            panel,
            Constraints::tight(Size::new(WIDTH as f32, HEIGHT as f32)),
            &theme,
            &mut text,
            &icons,
            CustomRenderTargetSnapshot::new(surface_id, PhysicalExtent::new(WIDTH, HEIGHT), 1.0)
                .unwrap(),
        );
        let image = image_node(&frame.scene_root).expect("Viewport3D image must be retained");
        assert_eq!(image.z_index, LAYER_CONTENT);

        let viewport = tree_viewport(&tree, viewport_id);
        let admission = viewport.custom_render_admission().unwrap();
        let texture_id = viewport
            .target_texture_id_for_test(surface_id)
            .expect("Viewport3D front must be published");
        bindings
            .publish_for_target(
                surface_id,
                admission.presentation_id(),
                admission.presentation_binding(texture_id),
            )
            .unwrap();

        let mut scene = SceneGraph::new();
        scene.root = frame.scene_root;
        surface_scenes.insert(surface_id, scene);
        retained_viewports.push((tree, harness));
    }

    let mut builder = DrawPlanBuilder::new();
    let plan = builder.build_multi_with_presentation_bindings(
        &surface_scenes,
        compositor.snapshot_multi(),
        &mut MeshCache::new(),
        &bindings,
        |_| 1.0,
        0,
    );
    for surface_id in [surface_one, surface_four] {
        let surface = plan.surface_scene(surface_id).unwrap();
        assert!(
            surface.batches.iter().any(|batch| {
                batch.key.pipeline == PipelineId::SdfRect && batch.key.z_layer == 0
            })
        );
        assert!(surface.batches.iter().any(|batch| {
            batch.key.pipeline == PipelineId::Image && batch.key.z_layer == LAYER_CONTENT
        }));
    }

    renderer.drain_pending_image_registrations();
    let compiled = renderer.compile_multi(&plan).unwrap().unwrap();
    for surface_id in [surface_one, surface_four] {
        let pixel = render_compiled_surface_center_pixel(&renderer, &compiled, surface_id);
        assert!(
            pixel[0] > 240 && pixel[1] < 16 && pixel[2] < 16 && pixel[3] > 240,
            "Viewport3D surface {surface_id:?} was covered by its Panel background: {pixel:?}"
        );
    }
    drop(retained_viewports);
}

#[test]
fn surface_dpr_resize_and_inactive_lifecycles_are_exact_and_isolated() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [0.0, 1.0, 0.0], RasterMode::SingleSided, false);
    let mut viewport = make_viewport(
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
fn terminal_device_failure_withdraws_every_front_and_preserves_target_truth() {
    let Some((renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(
        &context,
        1,
        [0.25, 0.75, 1.0],
        RasterMode::SingleSided,
        false,
    );
    let mut viewport = make_viewport(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot,
        SampleCount3D::ONE,
    )
    .unwrap();
    let metrics_a = active_metrics(71, 96, 64, 1.0);
    let metrics_b = active_metrics(72, 144, 96, 1.5);

    assert!(
        viewport
            .prepare_custom_render(&metrics_a)
            .front_publication_changed
    );
    assert!(
        viewport
            .prepare_custom_render(&metrics_b)
            .front_publication_changed
    );
    let surface_a = metrics_a.surface_id;
    let surface_b = metrics_b.surface_id;
    let requested_a = viewport
        .status_for(surface_a)
        .unwrap()
        .requested()
        .unwrap()
        .clone();
    let committed_a = viewport
        .status_for(surface_a)
        .unwrap()
        .committed()
        .unwrap()
        .clone();
    assert_eq!(viewport.target_statuses().len(), 2);
    let current = viewport.current_prepared_target().unwrap();
    assert_eq!(current.surface_id(), surface_b);
    assert_eq!(current.metrics(), Some(metrics_b));

    let gpu = renderer.gpu_resources();
    gpu.device.destroy();
    let _ = gpu.device.poll(wgpu::PollType::Wait);
    let context_failure = context
        .device_failure()
        .expect("destroying the captured device must publish terminal status");
    assert_eq!(context_failure.reason(), GpuDeviceFailureReason::Destroyed);

    let terminal_a = viewport.prepare_custom_render(&metrics_a);
    assert!(terminal_a.front_publication_changed);
    assert!(terminal_a.presentation_binding().is_none());
    let status_a = viewport.status_for(surface_a).unwrap();
    assert_eq!(
        status_a.state(),
        Viewport3DLifecycleState::TerminalDeviceFailure
    );
    assert_eq!(
        status_a.requested().unwrap().request_serial(),
        requested_a.request_serial()
    );
    assert_eq!(
        status_a.committed().unwrap().request_serial(),
        committed_a.request_serial()
    );
    assert_eq!(
        status_a.device_failure().unwrap().reason(),
        GpuDeviceFailureReason::Destroyed
    );
    assert!(viewport.target_texture_id_for_test(surface_a).is_none());

    let terminal_b = viewport.prepare_custom_render(&metrics_b);
    assert!(terminal_b.front_publication_changed);
    assert!(terminal_b.presentation_binding().is_none());
    assert!(
        !viewport
            .prepare_custom_render(&metrics_b)
            .front_publication_changed
    );
    assert!(viewport.target_statuses().all(|target| {
        target.status().state() == Viewport3DLifecycleState::TerminalDeviceFailure
            && target.status().device_failure().is_some()
    }));
    let current = viewport.current_prepared_target().unwrap();
    assert_eq!(current.surface_id(), surface_b);
    assert_eq!(current.metrics(), Some(metrics_b));
}

#[test]
fn three_d_wheel_anchor_committed_target_ray_requires_active_committed_target() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(
        &context,
        1,
        [0.25, 0.75, 1.0],
        RasterMode::SingleSided,
        false,
    );
    let mut viewport = make_viewport(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot.clone(),
        SampleCount3D::ONE,
    )
    .unwrap();
    assert!(viewport.current_prepared_target().is_none());

    let metrics = active_metrics(91, 96, 64, 1.0);
    assert!(
        viewport
            .prepare_custom_render(&metrics)
            .front_publication_changed
    );
    let current = viewport.current_prepared_target().unwrap();
    let ray = current.committed_ray(0.5, 0.5).unwrap().unwrap();
    assert_eq!(ray.origin(), view.pose().translation());

    let requested_view = view_at(0.1);
    let invalid_model = model_at(&context, &snapshot, 2, 1.0e300);
    viewport
        .set_request(
            Viewport3DViewRevision::new(2),
            requested_view,
            snapshot,
            invalid_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    assert!(
        !viewport
            .prepare_custom_render(&metrics)
            .front_publication_changed
    );
    {
        let failed = viewport.current_prepared_target().unwrap();
        assert_eq!(
            failed.status().state(),
            Viewport3DLifecycleState::FailedWithLastGood
        );
        assert_eq!(
            failed.status().requested().unwrap().view_revision(),
            Viewport3DViewRevision::new(2)
        );
        assert_eq!(failed.status().requested().unwrap().view(), requested_view);
        assert_eq!(
            failed.status().committed().unwrap().view_revision(),
            Viewport3DViewRevision::new(1)
        );
        assert_eq!(failed.status().committed().unwrap().view(), view);
        let last_good_ray = failed.committed_ray(0.5, 0.5).unwrap().unwrap();
        assert_eq!(last_good_ray.origin(), view.pose().translation());
        assert_ne!(last_good_ray.origin(), requested_view.pose().translation());
    }

    let inactive = inactive_metrics(91, 96, 64);
    let _ = viewport.prepare_custom_render(&inactive);
    assert_eq!(
        viewport
            .current_prepared_target()
            .unwrap()
            .committed_ray(0.5, 0.5)
            .unwrap(),
        None
    );
}

#[test]
fn renderer_and_gpu_resources_stay_observer_free_until_shared_context_admission() {
    let before = custom_render_audit::snapshot();
    let Some(renderer) = pollster::block_on(WgpuRenderer::new_headless()) else {
        return;
    };
    let after_renderer = custom_render_audit::snapshot();
    assert_eq!(
        after_renderer.device_lifetime_observations,
        before.device_lifetime_observations
    );
    assert_eq!(
        after_renderer.device_lost_callbacks,
        before.device_lost_callbacks
    );

    let gpu = renderer.gpu_resources();
    let sibling_gpu = renderer.gpu_resources();
    let after_gpu_resources = custom_render_audit::snapshot();
    assert_eq!(after_gpu_resources, after_renderer);

    let mut invalid_policy = PolicyLimits3D::conservative();
    invalid_policy.max_live_views = 0;
    assert!(Context3D::with_policy(gpu.clone(), invalid_policy).is_err());
    assert_eq!(custom_render_audit::snapshot(), after_gpu_resources);

    let first = Context3D::new(gpu.clone()).expect("first context admission failed");
    let after_first = custom_render_audit::snapshot();
    assert_eq!(
        after_first.device_lifetime_observations,
        before.device_lifetime_observations + 1
    );
    assert_eq!(
        after_first.device_lost_callbacks,
        before.device_lost_callbacks + 1
    );

    let second = Context3D::new(sibling_gpu).expect("second context admission failed");
    assert_eq!(custom_render_audit::snapshot(), after_first);

    gpu.device.destroy();
    let _ = gpu.device.poll(wgpu::PollType::Wait);
    let first_failure = first
        .device_failure()
        .expect("first context must observe the shared terminal event");
    let second_failure = second
        .device_failure()
        .expect("second context must observe the shared terminal event");
    assert_eq!(first_failure.reason(), GpuDeviceFailureReason::Destroyed);
    assert_eq!(second_failure, first_failure);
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
    let mut viewport = make_viewport(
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
        .set_scene_request(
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
    let mut viewport = make_viewport(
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
        .set_scene_request(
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
fn pending_request_and_publication_exhaustion_preserve_last_good_and_retry_after_release() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_pending_requests = 1;
    policy.max_pending_publications = 1;
    let Some((_renderer, context, view)) = setup(policy) else {
        return;
    };
    let first_snapshot = snapshot(&context, 1, [1.0, 0.0, 0.0], RasterMode::SingleSided, false);
    let mut viewport = make_viewport(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        first_snapshot,
        SampleCount3D::ONE,
    )
    .unwrap();
    let metrics = active_metrics(1, 96, 64, 1.0);
    viewport.prepare_custom_render(&metrics);

    let second_snapshot = snapshot(&context, 2, [0.0, 1.0, 0.0], RasterMode::SingleSided, false);
    viewport
        .set_scene_request(
            Viewport3DViewRevision::new(1),
            view,
            second_snapshot,
            SampleCount3D::ONE,
        )
        .unwrap();
    let occupied_request = context.reserve_pending_request().unwrap();
    let request_failure = viewport.prepare_custom_render(&metrics);
    assert!(!request_failure.front_publication_changed);
    let status = viewport.status_for(SurfaceId::test_id(1)).unwrap();
    assert_eq!(status.state(), Viewport3DLifecycleState::FailedWithLastGood);
    assert_eq!(status.committed().unwrap().model_revision().value(), 1);
    assert_eq!(status.requested().unwrap().model_revision().value(), 2);
    assert_eq!(
        status.failure().unwrap().error(),
        &Viewport3DError::Context(Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::PendingRequests,
            requested: 2,
            maximum: 1,
        })
    );
    drop(occupied_request);
    assert!(
        viewport
            .prepare_custom_render(&metrics)
            .front_publication_changed
    );
    assert_eq!(
        viewport
            .status_for(SurfaceId::test_id(1))
            .unwrap()
            .committed()
            .unwrap()
            .model_revision()
            .value(),
        2
    );

    let third_snapshot = snapshot(&context, 3, [0.0, 0.0, 1.0], RasterMode::SingleSided, false);
    viewport
        .set_scene_request(
            Viewport3DViewRevision::new(1),
            view,
            third_snapshot,
            SampleCount3D::ONE,
        )
        .unwrap();
    let occupied_publication = context.reserve_pending_publication().unwrap();
    let before_publication_failure = viewport_audit::snapshot();
    let publication_failure = viewport.prepare_custom_render(&metrics);
    assert!(!publication_failure.front_publication_changed);
    let status = viewport.status_for(SurfaceId::test_id(1)).unwrap();
    assert_eq!(status.state(), Viewport3DLifecycleState::FailedWithLastGood);
    assert_eq!(status.committed().unwrap().model_revision().value(), 2);
    assert_eq!(status.requested().unwrap().model_revision().value(), 3);
    assert_eq!(
        status.failure().unwrap().error(),
        &Viewport3DError::Context(Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::PendingPublications,
            requested: 2,
            maximum: 1,
        })
    );
    let after_publication_failure = viewport_audit::snapshot();
    assert_eq!(
        after_publication_failure.structural_preparations,
        before_publication_failure.structural_preparations
    );
    assert_eq!(
        after_publication_failure.dynamic_writes,
        before_publication_failure.dynamic_writes
    );
    assert_eq!(
        after_publication_failure.gpu_buffers,
        before_publication_failure.gpu_buffers
    );
    assert_eq!(
        after_publication_failure.encodes,
        before_publication_failure.encodes
    );
    drop(occupied_publication);
    assert!(
        viewport
            .prepare_custom_render(&metrics)
            .front_publication_changed
    );
    let status = viewport.status_for(SurfaceId::test_id(1)).unwrap();
    assert_eq!(status.state(), Viewport3DLifecycleState::Committed);
    assert_eq!(status.committed().unwrap().model_revision().value(), 3);
    let usage = context.resource_usage().unwrap();
    assert_eq!(usage.pending_requests, 0);
    assert_eq!(usage.pending_publications, 0);
}

#[test]
fn semantic_revision_identity_is_enforced_and_target_changes_get_new_serials() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let first_snapshot = snapshot(&context, 1, [1.0, 0.0, 0.0], RasterMode::SingleSided, false);
    let mut viewport = make_viewport(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        first_snapshot.clone(),
        SampleCount3D::ONE,
    )
    .unwrap();
    assert!(matches!(
        viewport.set_scene_request(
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
        viewport.set_scene_request(
            Viewport3DViewRevision::new(1),
            view,
            same_revision_new_identity,
            SampleCount3D::ONE,
        ),
        Err(Viewport3DError::Snapshot(
            crate::three_d::RenderSnapshot3DError::ReusedStructuralRevision { .. }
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
        .set_scene_request(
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
    let mut first = make_viewport(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot.clone(),
        SampleCount3D::ONE,
    )
    .unwrap();
    let mut second = make_viewport(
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
    let mut sample_one = make_viewport(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        opaque,
        SampleCount3D::ONE,
    )
    .unwrap();
    sample_one.prepare_custom_render(&active_metrics(1, 64, 64, 1.0));

    let partial = snapshot(&context, 2, [1.0, 0.0, 0.0], RasterMode::SingleSided, false);
    let mut sample_four = make_viewport(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        partial.clone(),
        SampleCount3D::FOUR,
    )
    .unwrap();
    sample_four.prepare_custom_render(&active_metrics(2, 64, 64, 1.0));

    let gpu = renderer.gpu_resources();
    let partial_model = model(&context, &partial, partial.structural_revision().value());
    let direct_sample_four = context
        .render_headless_snapshot_for_test(
            &partial,
            &partial_model,
            view,
            view.pose().translation(),
            [64, 64],
            4,
        )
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
    let viewport = make_viewport(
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
        make_viewport(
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
    let _viewport = make_viewport(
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
    let mut after_context = before;
    after_context.contexts += 1;
    assert_eq!(viewport_audit::snapshot(), after_context);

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
    assert_eq!(viewport_audit::snapshot(), after_context);
}

#[test]
fn viewport_dynamic_model_updates_reuse_warm_structural_resources_for_60_and_120_frames() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [0.2, 0.8, 1.0], RasterMode::SingleSided, false);
    let initial_model = model_at(&context, &snapshot, 1, 0.0);
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot.clone(),
        initial_model,
        SampleCount3D::ONE,
    )
    .unwrap();
    let surface = SurfaceId::test_id(1);
    let metrics = active_metrics(1, 96, 72, 1.0);
    viewport.prepare_custom_render(&metrics);

    let warm = viewport_audit::snapshot();
    #[cfg(feature = "render-audit")]
    let cadence_warm = crate::three_d::viewport_cadence_snapshot();
    let texture = viewport.target_texture_id_for_test(surface).unwrap();
    let dynamic_bytes = viewport
        .target_dynamic_storage_bytes_for_test(surface)
        .unwrap();
    assert!(dynamic_bytes <= context.limits().policy.max_dynamic_storage_bytes_per_target);

    let mut after_sixty = None;
    for revision in 2..=121 {
        let next_model = model_at(
            &context,
            &snapshot,
            revision,
            f64::from(revision as u32) * 0.0005,
        );
        viewport
            .set_request(
                Viewport3DViewRevision::new(1),
                view,
                snapshot.clone(),
                next_model,
                SampleCount3D::ONE,
            )
            .unwrap();
        viewport.prepare_custom_render(&metrics);
        if revision == 61 {
            after_sixty = Some(viewport_audit::snapshot());
        }
    }

    let after_sixty = after_sixty.unwrap();
    let after_one_twenty = viewport_audit::snapshot();
    for observed in [after_sixty, after_one_twenty] {
        assert_eq!(observed.resource_generations, warm.resource_generations);
        assert_eq!(observed.gpu_buffers, warm.gpu_buffers);
        assert_eq!(observed.gpu_textures, warm.gpu_textures);
        assert_eq!(observed.gpu_samplers, warm.gpu_samplers);
        assert_eq!(observed.raster_states, warm.raster_states);
        assert_eq!(observed.shader_modules, warm.shader_modules);
        assert_eq!(observed.pipelines, warm.pipelines);
        assert_eq!(
            observed.structural_preparations,
            warm.structural_preparations
        );
        assert_eq!(observed.dynamic_buffers, warm.dynamic_buffers);
        assert_eq!(observed.dynamic_bind_groups, warm.dynamic_bind_groups);
    }
    assert_eq!(after_sixty.dynamic_writes - warm.dynamic_writes, 60);
    assert_eq!(after_one_twenty.dynamic_writes - warm.dynamic_writes, 120);
    assert_eq!(
        after_one_twenty.dynamic_bytes_written - warm.dynamic_bytes_written,
        context.abi_layout().object_block_size() * 120
    );
    #[cfg(feature = "render-audit")]
    {
        let cadence = crate::three_d::viewport_cadence_snapshot();
        assert_eq!(
            cadence.custom_preparations - cadence_warm.custom_preparations,
            120
        );
        assert_eq!(cadence.encodes - cadence_warm.encodes, 120);
        assert_eq!(cadence.submissions - cadence_warm.submissions, 120);
        assert_eq!(cadence.swaps - cadence_warm.swaps, 120);
        assert_eq!(cadence.publications - cadence_warm.publications, 120);
        assert_eq!(
            cadence.unchanged_preparations,
            cadence_warm.unchanged_preparations
        );
        assert_eq!(
            cadence.failed_preparations,
            cadence_warm.failed_preparations
        );
    }
    assert_eq!(viewport.target_texture_id_for_test(surface), Some(texture));
    assert_eq!(
        viewport.target_dynamic_storage_bytes_for_test(surface),
        Some(dynamic_bytes)
    );
    let committed = viewport.status_for(surface).unwrap().committed().unwrap();
    assert_eq!(committed.structural_revision(), StructuralRevision::new(1));
    assert_eq!(committed.model_revision(), ModelRevision::new(121));
}

#[test]
fn viewport_dynamic_updates_write_only_changed_uniform_blocks() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [0.2, 0.8, 1.0], RasterMode::SingleSided, false);
    let initial_model = model_at(&context, &snapshot, 1, 0.0);
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot.clone(),
        initial_model.clone(),
        SampleCount3D::ONE,
    )
    .unwrap();
    let surface = SurfaceId::test_id(1);
    let metrics = active_metrics(1, 96, 72, 1.0);
    viewport.prepare_custom_render(&metrics);
    let warm = viewport_audit::snapshot();

    let moved_view = view_at(0.1);
    viewport
        .set_request(
            Viewport3DViewRevision::new(2),
            moved_view,
            snapshot.clone(),
            initial_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    viewport.prepare_custom_render(&metrics);
    let after_view = viewport_audit::snapshot();
    assert_eq!(after_view.dynamic_writes - warm.dynamic_writes, 1);
    assert_eq!(
        after_view.dynamic_bytes_written - warm.dynamic_bytes_written,
        context.abi_layout().view_block_size()
    );

    let moved_model = model_at(&context, &snapshot, 2, 0.1);
    viewport
        .set_request(
            Viewport3DViewRevision::new(2),
            moved_view,
            snapshot.clone(),
            moved_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    viewport.prepare_custom_render(&metrics);
    let after_model = viewport_audit::snapshot();
    assert_eq!(after_model.dynamic_writes - after_view.dynamic_writes, 1);
    assert_eq!(
        after_model.dynamic_bytes_written - after_view.dynamic_bytes_written,
        context.abi_layout().object_block_size()
    );

    let equal_model = model_at(&context, &snapshot, 3, 0.1);
    viewport
        .set_request(
            Viewport3DViewRevision::new(2),
            moved_view,
            snapshot,
            equal_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    viewport.prepare_custom_render(&metrics);
    let after_equal_model = viewport_audit::snapshot();
    assert_eq!(after_equal_model.dynamic_writes, after_model.dynamic_writes);
    assert_eq!(
        after_equal_model.dynamic_bytes_written,
        after_model.dynamic_bytes_written
    );
    assert_eq!(after_equal_model.encodes - after_model.encodes, 1);
    assert_eq!(after_equal_model.publications - after_model.publications, 1);
    assert_eq!(
        viewport
            .status_for(surface)
            .unwrap()
            .committed()
            .unwrap()
            .model_revision(),
        ModelRevision::new(3)
    );
}

#[test]
fn viewport_dynamic_failure_preserves_last_good_then_commits_camera_and_model_atomically() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [1.0, 0.3, 0.1], RasterMode::SingleSided, false);
    let initial_model = model_at(&context, &snapshot, 1, 0.0);
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot.clone(),
        initial_model,
        SampleCount3D::ONE,
    )
    .unwrap();
    let surface = SurfaceId::test_id(1);
    let metrics = active_metrics(1, 96, 72, 1.0);
    viewport.prepare_custom_render(&metrics);
    let texture = viewport.target_texture_id_for_test(surface).unwrap();
    let warm = viewport_audit::snapshot();
    #[cfg(feature = "render-audit")]
    let cadence_warm = crate::three_d::viewport_cadence_snapshot();

    let invalid_model = model_at(&context, &snapshot, 2, 1.0e300);
    viewport
        .set_request(
            Viewport3DViewRevision::new(1),
            view,
            snapshot.clone(),
            invalid_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    viewport.prepare_custom_render(&metrics);
    let failed = viewport.status_for(surface).unwrap();
    assert_eq!(failed.state(), Viewport3DLifecycleState::FailedWithLastGood);
    assert_eq!(
        failed.requested().unwrap().model_revision(),
        ModelRevision::new(2)
    );
    assert_eq!(
        failed.committed().unwrap().model_revision(),
        ModelRevision::new(1)
    );
    assert_eq!(viewport.target_texture_id_for_test(surface), Some(texture));
    let after_failure = viewport_audit::snapshot();
    assert_eq!(after_failure.dynamic_writes, warm.dynamic_writes);
    assert_eq!(after_failure.encodes, warm.encodes);
    assert_eq!(
        after_failure.structural_preparations,
        warm.structural_preparations
    );
    assert_eq!(after_failure.gpu_buffers, warm.gpu_buffers);
    #[cfg(feature = "render-audit")]
    {
        let cadence = crate::three_d::viewport_cadence_snapshot();
        assert_eq!(
            cadence.custom_preparations - cadence_warm.custom_preparations,
            1
        );
        assert_eq!(
            cadence.failed_preparations - cadence_warm.failed_preparations,
            1
        );
        assert_eq!(cadence.encodes, cadence_warm.encodes);
        assert_eq!(cadence.publications, cadence_warm.publications);
    }

    let next_view = view_at(0.1);
    let valid_model = model_at(&context, &snapshot, 3, 0.05);
    viewport
        .set_request(
            Viewport3DViewRevision::new(2),
            next_view,
            snapshot,
            valid_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    viewport.prepare_custom_render(&metrics);
    let committed = viewport.status_for(surface).unwrap().committed().unwrap();
    assert_eq!(committed.view_revision(), Viewport3DViewRevision::new(2));
    assert_eq!(committed.view(), next_view);
    assert_eq!(committed.model_revision(), ModelRevision::new(3));
    let recovered = viewport_audit::snapshot();
    assert_eq!(recovered.dynamic_writes - warm.dynamic_writes, 1);
    assert_eq!(
        recovered.structural_preparations,
        warm.structural_preparations
    );
    assert_eq!(recovered.gpu_buffers, warm.gpu_buffers);
}

#[test]
fn viewport_dynamic_semantic_failure_preserves_committed_packed_bytes_atomically() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let geometry = context.register_geometry(geometry(false)).unwrap();
    let appearance = context
        .register_appearance(
            AppearanceSourceDescriptor::try_new_with_mode(
                constant_source([0.2, 0.7, 1.0]),
                GeometrySemantics::NONE,
                AppearanceMode::Opaque,
            )
            .unwrap(),
        )
        .unwrap();
    let packets = (0..2)
        .map(|ordinal| {
            DrawPacketDescriptor::new(
                geometry.handle().clone(),
                appearance.handle().clone(),
                RasterMode::SingleSided,
                ordinal,
            )
        })
        .collect();
    let snapshot = context
        .admit_render_snapshot(RenderSnapshotDescriptor::new(
            StructuralRevision::new(1),
            packets,
        ))
        .unwrap();
    let placement = |x| {
        ModelPlacement3::try_new(
            WorldPoint3::try_new(x, 0.0, -1.0).unwrap(),
            Orientation3::identity(),
            PositiveScale3::one(),
        )
        .unwrap()
    };
    let initial_model = context
        .admit_model_state(
            &snapshot,
            ModelStateDescriptor::new(
                ModelRevision::new(1),
                vec![placement(-0.25), placement(0.25)],
            ),
        )
        .unwrap();
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot.clone(),
        initial_model,
        SampleCount3D::ONE,
    )
    .unwrap();
    let surface = SurfaceId::test_id(1);
    let metrics = active_metrics(1, 96, 72, 1.0);
    viewport.prepare_custom_render(&metrics);
    let committed_bytes = viewport.target_dynamic_bytes_for_test(surface).unwrap();
    let warm = viewport_audit::snapshot();

    let invalid_model = context
        .admit_model_state(
            &snapshot,
            ModelStateDescriptor::new(
                ModelRevision::new(2),
                vec![placement(0.4), placement(1.0e300)],
            ),
        )
        .unwrap();
    viewport
        .set_request(
            Viewport3DViewRevision::new(2),
            view_at(0.2),
            snapshot,
            invalid_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    viewport.prepare_custom_render(&metrics);

    assert_eq!(
        viewport.target_dynamic_bytes_for_test(surface),
        Some(committed_bytes)
    );
    let after = viewport_audit::snapshot();
    assert_eq!(after.dynamic_writes, warm.dynamic_writes);
    assert_eq!(after.encodes, warm.encodes);
    assert_eq!(after.publications, warm.publications);
    let status = viewport.status_for(surface).unwrap();
    assert_eq!(status.state(), Viewport3DLifecycleState::FailedWithLastGood);
    assert_eq!(
        status.committed().unwrap().model_revision(),
        ModelRevision::new(1)
    );
}

#[test]
fn viewport_dynamic_updates_are_target_isolated_and_unchanged_targets_do_zero_work() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [0.8, 0.8, 0.2], RasterMode::SingleSided, false);
    let initial_model = model_at(&context, &snapshot, 1, 0.0);
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot.clone(),
        initial_model,
        SampleCount3D::ONE,
    )
    .unwrap();
    let first_surface = SurfaceId::test_id(1);
    let second_surface = SurfaceId::test_id(2);
    let first_metrics = active_metrics(1, 96, 72, 1.0);
    let second_metrics = active_metrics(2, 96, 72, 1.0);
    viewport.prepare_custom_render(&first_metrics);
    viewport.prepare_custom_render(&second_metrics);
    let first_texture = viewport.target_texture_id_for_test(first_surface).unwrap();
    let second_texture = viewport.target_texture_id_for_test(second_surface).unwrap();
    let warm = viewport_audit::snapshot();
    #[cfg(feature = "render-audit")]
    let cadence_warm = crate::three_d::viewport_cadence_snapshot();

    viewport.prepare_custom_render(&first_metrics);
    assert_eq!(viewport_audit::snapshot(), warm);
    #[cfg(feature = "render-audit")]
    {
        let cadence = crate::three_d::viewport_cadence_snapshot();
        assert_eq!(
            cadence.custom_preparations - cadence_warm.custom_preparations,
            1
        );
        assert_eq!(
            cadence.unchanged_preparations - cadence_warm.unchanged_preparations,
            1
        );
        assert_eq!(cadence.encodes, cadence_warm.encodes);
        assert_eq!(cadence.submissions, cadence_warm.submissions);
        assert_eq!(cadence.swaps, cadence_warm.swaps);
        assert_eq!(cadence.publications, cadence_warm.publications);
        assert_eq!(
            cadence.failed_preparations,
            cadence_warm.failed_preparations
        );
    }

    let next_model = model_at(&context, &snapshot, 2, 0.05);
    viewport
        .set_request(
            Viewport3DViewRevision::new(1),
            view,
            snapshot,
            next_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    viewport.prepare_custom_render(&first_metrics);
    assert_eq!(
        viewport
            .status_for(first_surface)
            .unwrap()
            .committed()
            .unwrap()
            .model_revision(),
        ModelRevision::new(2)
    );
    assert_eq!(
        viewport
            .status_for(second_surface)
            .unwrap()
            .committed()
            .unwrap()
            .model_revision(),
        ModelRevision::new(1)
    );
    viewport.prepare_custom_render(&second_metrics);

    let updated = viewport_audit::snapshot();
    assert_eq!(updated.dynamic_writes - warm.dynamic_writes, 2);
    assert_eq!(
        updated.structural_preparations,
        warm.structural_preparations
    );
    assert_eq!(updated.gpu_buffers, warm.gpu_buffers);
    assert_eq!(updated.dynamic_buffers, warm.dynamic_buffers);
    assert_eq!(updated.dynamic_bind_groups, warm.dynamic_bind_groups);
    assert_eq!(
        viewport.target_texture_id_for_test(first_surface),
        Some(first_texture)
    );
    assert_eq!(
        viewport.target_texture_id_for_test(second_surface),
        Some(second_texture)
    );
}

#[test]
fn viewport_dynamic_timeline_sample_commits_model_state_in_the_same_frame() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [0.3, 0.7, 1.0], RasterMode::SingleSided, false);
    let initial_model = model_at(&context, &snapshot, 1, 0.0);
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot.clone(),
        initial_model,
        SampleCount3D::ONE,
    )
    .unwrap();
    let surface = SurfaceId::test_id(1);
    let metrics = active_metrics(1, 96, 72, 1.0);
    viewport.prepare_custom_render(&metrics);
    let warm = viewport_audit::snapshot();

    let mut timeline = Timeline::new();
    timeline.update(0.0).unwrap();
    let handle = timeline
        .start(Animation::new(0.0_f32, 1.0, 1.0, Easing::Linear))
        .unwrap();
    timeline.update(1.0 / 120.0).unwrap();
    let AnimationSample::Active(sample) = timeline.sample::<f32>(handle) else {
        panic!("the admitted frame must expose an active Timeline sample");
    };
    assert!(sample > 0.0);

    let same_frame_model = model_at(&context, &snapshot, 2, f64::from(sample));
    viewport
        .set_request(
            Viewport3DViewRevision::new(1),
            view,
            snapshot,
            same_frame_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    viewport.prepare_custom_render(&metrics);

    let committed = viewport.status_for(surface).unwrap().committed().unwrap();
    assert_eq!(committed.model_revision(), ModelRevision::new(2));
    assert_eq!(
        committed.model().placements()[0].translation().x(),
        f64::from(sample)
    );
    let after = viewport_audit::snapshot();
    assert_eq!(after.dynamic_writes - warm.dynamic_writes, 1);
    assert_eq!(after.structural_preparations, warm.structural_preparations);
    assert_eq!(after.dynamic_buffers, warm.dynamic_buffers);
    assert_eq!(after.dynamic_bind_groups, warm.dynamic_bind_groups);
}

#[test]
fn viewport_dynamic_storage_budget_fails_before_dynamic_resource_creation() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_dynamic_storage_bytes_per_target = 1;
    let Some((_renderer, context, view)) = setup(policy) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [1.0, 0.2, 0.2], RasterMode::SingleSided, false);
    let expected_dynamic_bytes = context
        .abi_layout()
        .view_dynamic_stride()
        .checked_add(context.abi_layout().object_dynamic_stride())
        .unwrap();
    let initial_model = model_at(&context, &snapshot, 1, 0.0);
    let mut viewport = Viewport3D::new(
        context,
        Viewport3DViewRevision::new(1),
        view,
        snapshot,
        initial_model,
        SampleCount3D::ONE,
    )
    .unwrap();
    let surface = SurfaceId::test_id(1);
    let before = viewport_audit::snapshot();

    let outcome = viewport.prepare_custom_render(&active_metrics(1, 96, 72, 1.0));

    assert!(!outcome.front_publication_changed);
    let status = viewport.status_for(surface).unwrap();
    assert_eq!(status.state(), Viewport3DLifecycleState::ReadyWithoutCommit);
    assert_eq!(
        status.failure().unwrap().error(),
        &Viewport3DError::Context(Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::DynamicStorageBytesPerTarget,
            requested: expected_dynamic_bytes,
            maximum: 1,
        })
    );
    assert!(status.committed().is_none());
    assert!(viewport.target_texture_id_for_test(surface).is_none());
    let after = viewport_audit::snapshot();
    assert_eq!(
        after.structural_preparations,
        before.structural_preparations
    );
    assert_eq!(after.dynamic_buffers, before.dynamic_buffers);
    assert_eq!(after.dynamic_bind_groups, before.dynamic_bind_groups);
    assert_eq!(after.dynamic_writes, before.dynamic_writes);
}

#[test]
fn viewport_structural_replacement_tracks_dynamic_high_water_and_releases_every_lease() {
    let Some((renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let first_snapshot = snapshot(&context, 1, [1.0, 0.2, 0.2], RasterMode::SingleSided, false);
    let first_model = model_at(&context, &first_snapshot, 1, 0.0);
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        first_snapshot,
        first_model,
        SampleCount3D::ONE,
    )
    .unwrap();
    let surface = SurfaceId::test_id(1);
    assert!(
        viewport
            .prepare_custom_render(&active_metrics(1, 96, 72, 1.0))
            .front_publication_changed
    );

    let warm = context.dynamic_state_accounting_for_test().unwrap();
    assert!(warm.dynamic_storage_bytes > 0);
    assert_eq!(warm.dynamic_object_capacity, 1);
    assert_eq!(warm.dynamic_storage_slots, 1);
    assert!(warm.retained_cpu_bytes > 0);
    assert_eq!(warm.retained_model_states, 1);

    let next_snapshot = snapshot(&context, 2, [0.2, 1.0, 0.2], RasterMode::SingleSided, false);
    let next_model = model_at(&context, &next_snapshot, 2, 0.25);
    viewport
        .set_request(
            Viewport3DViewRevision::new(2),
            view,
            next_snapshot,
            next_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    assert!(
        viewport
            .prepare_custom_render(&active_metrics(1, 96, 72, 1.0))
            .front_publication_changed
    );

    let in_flight = context.dynamic_state_accounting_for_test().unwrap();
    assert_eq!(
        in_flight.dynamic_storage_bytes,
        warm.dynamic_storage_bytes.checked_mul(2).unwrap()
    );
    assert_eq!(in_flight.dynamic_object_capacity, 2);
    assert_eq!(in_flight.dynamic_storage_slots, 2);
    assert_eq!(
        in_flight.retained_cpu_bytes,
        warm.retained_cpu_bytes.checked_mul(2).unwrap()
    );
    assert_eq!(in_flight.retained_model_states, 1);
    let _ = renderer.gpu_resources().device.poll(wgpu::PollType::Wait);

    let replaced = context.dynamic_state_accounting_for_test().unwrap();
    assert_eq!(replaced.dynamic_storage_bytes, warm.dynamic_storage_bytes);
    assert_eq!(
        replaced.dynamic_storage_bytes_high_water,
        warm.dynamic_storage_bytes.checked_mul(2).unwrap()
    );
    assert_eq!(replaced.dynamic_object_capacity, 1);
    assert_eq!(replaced.dynamic_object_capacity_high_water, 2);
    assert_eq!(replaced.dynamic_storage_slots, 1);
    assert_eq!(replaced.dynamic_storage_slots_high_water, 2);
    assert_eq!(replaced.retained_cpu_bytes, warm.retained_cpu_bytes);
    assert_eq!(
        replaced.retained_cpu_bytes_high_water,
        warm.retained_cpu_bytes.checked_mul(2).unwrap()
    );
    assert_eq!(replaced.retained_model_states, 1);
    assert_eq!(replaced.retained_model_states_high_water, 2);

    drop(viewport);
    let _ = renderer.gpu_resources().device.poll(wgpu::PollType::Wait);
    let released = context.dynamic_state_accounting_for_test().unwrap();
    assert_eq!(released.dynamic_storage_bytes, 0);
    assert_eq!(released.dynamic_object_capacity, 0);
    assert_eq!(released.dynamic_storage_slots, 0);
    assert_eq!(released.retained_cpu_bytes, 0);
    assert_eq!(released.retained_model_states, 0);
    assert_eq!(
        released.dynamic_storage_bytes_high_water,
        replaced.dynamic_storage_bytes_high_water
    );
    assert_eq!(
        released.dynamic_object_capacity_high_water,
        replaced.dynamic_object_capacity_high_water
    );
    assert_eq!(
        released.dynamic_storage_slots_high_water,
        replaced.dynamic_storage_slots_high_water
    );
    assert_eq!(
        released.retained_cpu_bytes_high_water,
        replaced.retained_cpu_bytes_high_water
    );
    assert_eq!(
        released.retained_model_states_high_water,
        replaced.retained_model_states_high_water
    );
}

#[test]
fn viewport_aggregate_object_capacity_failure_preserves_the_prior_surface_and_accounting() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_total_dynamic_object_capacity = 1;
    let Some((renderer, context, view)) = setup(policy) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [1.0, 0.2, 0.2], RasterMode::SingleSided, false);
    let initial_model = model_at(&context, &snapshot, 1, 0.0);
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot,
        initial_model,
        SampleCount3D::ONE,
    )
    .unwrap();
    let first_surface = SurfaceId::test_id(1);
    let second_surface = SurfaceId::test_id(2);
    viewport.prepare_custom_render(&active_metrics(1, 96, 72, 1.0));
    let first_texture = viewport
        .target_texture_id_for_test(first_surface)
        .expect("the first surface must retain its published front");
    let accounting_before = context.dynamic_state_accounting_for_test().unwrap();
    let audit_before = viewport_audit::snapshot();

    let outcome = viewport.prepare_custom_render(&active_metrics(2, 96, 72, 1.0));

    assert!(!outcome.front_publication_changed);
    assert_eq!(
        viewport.target_texture_id_for_test(first_surface),
        Some(first_texture)
    );
    assert!(
        viewport
            .target_texture_id_for_test(second_surface)
            .is_none()
    );
    let second_status = viewport.status_for(second_surface).unwrap();
    assert!(second_status.committed().is_none());
    assert_eq!(
        second_status.failure().unwrap().error(),
        &Viewport3DError::Context(Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::TotalDynamicObjectCapacity,
            requested: 2,
            maximum: 1,
        })
    );
    assert_eq!(
        context.dynamic_state_accounting_for_test().unwrap(),
        accounting_before
    );
    let audit_after = viewport_audit::snapshot();
    assert_eq!(
        audit_after.structural_preparations,
        audit_before.structural_preparations
    );
    assert_eq!(audit_after.dynamic_buffers, audit_before.dynamic_buffers);
    assert_eq!(
        audit_after.dynamic_bind_groups,
        audit_before.dynamic_bind_groups
    );
    assert_eq!(audit_after.dynamic_writes, audit_before.dynamic_writes);

    assert!(
        viewport
            .prepare_custom_render(&inactive_metrics(1, 96, 72))
            .front_publication_changed
    );
    let _ = renderer.gpu_resources().device.poll(wgpu::PollType::Wait);
    assert!(
        viewport
            .prepare_custom_render(&active_metrics(2, 96, 72, 1.0))
            .front_publication_changed
    );
    assert!(viewport.target_texture_id_for_test(first_surface).is_none());
    assert!(
        viewport
            .target_texture_id_for_test(second_surface)
            .is_some()
    );
    let recovered = viewport.status_for(second_surface).unwrap();
    assert_eq!(recovered.state(), Viewport3DLifecycleState::Committed);
    assert!(recovered.failure().is_none());
}

#[test]
fn viewport_slot_budget_failure_preserves_compatible_last_good_state() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_dynamic_storage_slots = 1;
    let Some((_renderer, context, view)) = setup(policy) else {
        return;
    };
    let first_snapshot = snapshot(&context, 1, [1.0, 0.2, 0.2], RasterMode::SingleSided, false);
    let first_model = model_at(&context, &first_snapshot, 1, 0.0);
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        first_snapshot,
        first_model,
        SampleCount3D::ONE,
    )
    .unwrap();
    let surface = SurfaceId::test_id(1);
    viewport.prepare_custom_render(&active_metrics(1, 96, 72, 1.0));
    let first_texture = viewport
        .target_texture_id_for_test(surface)
        .expect("the first structural state must publish a front");

    let next_snapshot = snapshot(&context, 2, [0.2, 1.0, 0.2], RasterMode::SingleSided, false);
    let next_model = model_at(&context, &next_snapshot, 2, 0.25);
    viewport
        .set_request(
            Viewport3DViewRevision::new(2),
            view,
            next_snapshot,
            next_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    let accounting_before = context.dynamic_state_accounting_for_test().unwrap();
    assert_eq!(accounting_before.dynamic_storage_slots, 1);
    assert_eq!(accounting_before.retained_model_states, 2);
    let audit_before = viewport_audit::snapshot();

    let outcome = viewport.prepare_custom_render(&active_metrics(1, 96, 72, 1.0));

    assert!(!outcome.front_publication_changed);
    assert_eq!(
        viewport.target_texture_id_for_test(surface),
        Some(first_texture)
    );
    let status = viewport.status_for(surface).unwrap();
    assert_eq!(
        status.committed().unwrap().model_revision(),
        ModelRevision::new(1)
    );
    assert_eq!(
        status.requested().unwrap().model_revision(),
        ModelRevision::new(2)
    );
    assert_eq!(
        status.failure().unwrap().error(),
        &Viewport3DError::Context(Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::DynamicStorageSlots,
            requested: 2,
            maximum: 1,
        })
    );
    assert_eq!(
        context.dynamic_state_accounting_for_test().unwrap(),
        accounting_before
    );
    let audit_after = viewport_audit::snapshot();
    assert_eq!(
        audit_after.structural_preparations,
        audit_before.structural_preparations
    );
    assert_eq!(audit_after.dynamic_buffers, audit_before.dynamic_buffers);
    assert_eq!(
        audit_after.dynamic_bind_groups,
        audit_before.dynamic_bind_groups
    );
    assert_eq!(audit_after.dynamic_writes, audit_before.dynamic_writes);
}

fn assert_initial_dynamic_accounting_budget_failure(
    policy: PolicyLimits3D,
    expected_budget: PolicyBudget3D,
) {
    let Some((_renderer, context, view)) = setup(policy) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [1.0, 0.2, 0.2], RasterMode::SingleSided, false);
    let initial_model = model_at(&context, &snapshot, 1, 0.0);
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot,
        initial_model,
        SampleCount3D::ONE,
    )
    .unwrap();
    let surface = SurfaceId::test_id(1);
    let audit_before = viewport_audit::snapshot();

    let outcome = viewport.prepare_custom_render(&active_metrics(1, 96, 72, 1.0));

    assert!(!outcome.front_publication_changed);
    let status = viewport.status_for(surface).unwrap();
    let Viewport3DError::Context(Context3DError::PolicyBudgetExceeded {
        budget,
        requested,
        maximum,
    }) = status.failure().unwrap().error()
    else {
        panic!("expected a typed dynamic-state policy failure");
    };
    assert_eq!(*budget, expected_budget);
    assert!(*requested > *maximum);
    assert_eq!(*maximum, 1);
    assert!(status.committed().is_none());
    assert!(viewport.target_texture_id_for_test(surface).is_none());
    let accounting = context.dynamic_state_accounting_for_test().unwrap();
    assert_eq!(accounting.dynamic_storage_bytes, 0);
    assert_eq!(accounting.dynamic_object_capacity, 0);
    assert_eq!(accounting.dynamic_storage_slots, 0);
    assert_eq!(accounting.retained_cpu_bytes, 0);
    let audit_after = viewport_audit::snapshot();
    assert_eq!(
        audit_after.structural_preparations,
        audit_before.structural_preparations
    );
    assert_eq!(audit_after.dynamic_buffers, audit_before.dynamic_buffers);
    assert_eq!(
        audit_after.dynamic_bind_groups,
        audit_before.dynamic_bind_groups
    );
    assert_eq!(audit_after.dynamic_writes, audit_before.dynamic_writes);
}

#[test]
fn viewport_aggregate_dynamic_bytes_fail_before_gpu_dynamic_resources() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_total_dynamic_storage_bytes = 1;
    assert_initial_dynamic_accounting_budget_failure(
        policy,
        PolicyBudget3D::TotalDynamicStorageBytes,
    );
}

#[test]
fn viewport_retained_cpu_staging_fails_before_gpu_dynamic_resources() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_retained_dynamic_cpu_bytes = 1;
    assert_initial_dynamic_accounting_budget_failure(
        policy,
        PolicyBudget3D::RetainedDynamicCpuBytes,
    );
}

mod flat_viewport3d_transfer_tests {
    use super::*;
    use std::num::NonZeroUsize;
    use std::sync::Mutex;

    use crate::core::app::{AppContext, AppRoot, Screen, ScreenContext, ScreenFrameContext};
    use crate::core::frame_realization::{AppFrameAttemptId, AppFrameAttempts};
    use crate::core::layout::LayoutResult;
    use crate::core::rect_authority::UpdateAuthorityGuard;
    use crate::core::widget::{LayoutContext, PaintContext, UpdateContext, WidgetDowncast};
    use crate::core::widget_tree::{NodeId, WidgetMountToken};
    use crate::three_d::transfer::FlatViewport3DTransfers;
    use crate::three_d::{
        FlatViewport3DLinkId, FlatViewport3DLinkResult, FlatViewport3DPublicationStatus,
        FlatViewport3DRetirementReason, FlatViewport3DStaleReason, FlatViewport3DTransferError,
        FlatViewport3DTransferOutcome, FlatViewport3DTransferStage, Viewport3DStatus,
    };
    use crate::utils::id::WidgetInternalId;
    use crate::widgets::{label::Label, screen_host::ScreenHost};

    #[derive(Clone)]
    struct Candidate {
        correlation: u64,
        revision: Viewport3DViewRevision,
        view: ViewDescriptor3,
        snapshot: RenderSnapshot,
        model: ModelState,
        derive_view_from_dt: bool,
        duplicate: bool,
    }

    struct Producer {
        id: WidgetInternalId,
        link: Option<FlatViewport3DLinkId>,
        candidate: Option<Candidate>,
        dt: Option<f32>,
        published_view: Option<ViewDescriptor3>,
        admission: Option<Result<FlatViewport3DPublicationStatus, FlatViewport3DTransferError>>,
        duplicate_admission:
            Option<Result<FlatViewport3DPublicationStatus, FlatViewport3DTransferError>>,
    }

    impl Producer {
        fn new() -> Self {
            Self {
                id: WidgetInternalId::new(),
                link: None,
                candidate: None,
                dt: None,
                published_view: None,
                admission: None,
                duplicate_admission: None,
            }
        }
    }

    impl WidgetDowncast for Producer {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    impl Widget for Producer {
        fn id(&self) -> WidgetInternalId {
            self.id
        }
        fn layout(
            &mut self,
            _cx: &mut LayoutContext,
            constraints: Constraints,
            _children: &[NodeId],
        ) -> LayoutResult {
            LayoutResult::fit(Size::new(constraints.max_width, constraints.max_height))
        }
        fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}
        fn hit_testable(&self) -> bool {
            false
        }
        fn needs_update(&self) -> bool {
            self.candidate.is_some()
        }
        fn update(&mut self, dt: f32, cx: &mut UpdateContext<'_>) {
            let Some(mut candidate) = self.candidate.take() else {
                return;
            };
            self.dt = Some(dt);
            if candidate.derive_view_from_dt {
                candidate.view = view_at(f64::from(dt));
            }
            self.published_view = Some(candidate.view);
            let link = self
                .link
                .as_ref()
                .expect("application supplies only this source's link");
            self.admission = Some(cx.publish_flat_viewport3d_request(
                link,
                candidate.correlation,
                candidate.revision,
                candidate.view,
                candidate.snapshot.clone(),
                candidate.model.clone(),
                SampleCount3D::ONE,
            ));
            if candidate.duplicate {
                self.duplicate_admission = Some(cx.publish_flat_viewport3d_request(
                    link,
                    candidate.correlation + 1,
                    candidate.revision,
                    candidate.view,
                    candidate.snapshot,
                    candidate.model,
                    SampleCount3D::ONE,
                ));
            }
        }
    }

    struct Fixture {
        renderer: WgpuRenderer,
        context: Arc<Context3D>,
        snapshot: RenderSnapshot,
        model: ModelState,
        tree: WidgetTree,
        root: NodeId,
        source: NodeId,
        target: NodeId,
        app: AppContext,
        link: FlatViewport3DLinkId,
        harness: RetainedSceneTestHarness,
        theme: Theme,
        icons: IconRegistry,
        attempts: AppFrameAttempts,
    }

    impl Fixture {
        fn new(capacity: usize) -> Self {
            let (renderer, context, _) = setup(PolicyLimits3D::conservative())
                .expect("G1 owner proof requires an actual headless GPU adapter and 3D context");
            let snapshot = snapshot(&context, 1, [0.3, 0.7, 1.0], RasterMode::SingleSided, false);
            let model = model_at(&context, &snapshot, 1, 0.0);
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
            let source = tree.add_child(root, Box::new(Producer::new()), None, 0);
            let target = tree.add_child(
                root,
                Box::new(
                    Viewport3D::new(
                        context.clone(),
                        Viewport3DViewRevision::new(1),
                        view_at(0.0),
                        snapshot.clone(),
                        model.clone(),
                        SampleCount3D::ONE,
                    )
                    .unwrap(),
                ),
                None,
                0,
            );
            let theme = Theme::default();
            let mut app = AppContext::new_with_flat_viewport3d_transfer_capacity(
                theme.clone(),
                NonZeroUsize::new(capacity).unwrap(),
            )
            .unwrap();
            let source_id = tree.node(source).unwrap().id();
            let target_id = tree.node(target).unwrap().id();
            let link = app
                .admit_flat_viewport3d_link(&mut tree, source_id, target_id)
                .unwrap();
            tree.node_mut(source)
                .unwrap()
                .widget_mut()
                .as_any_mut()
                .downcast_mut::<Producer>()
                .unwrap()
                .link = Some(link.clone());
            Self {
                renderer,
                context,
                snapshot,
                model,
                tree,
                root,
                source,
                target,
                app,
                link,
                harness: RetainedSceneTestHarness::new(),
                theme,
                icons: IconRegistry::new(&[]),
                attempts: AppFrameAttempts::new(),
            }
        }

        fn candidate(&self, correlation: u64, revision: u64, x: f64) -> Candidate {
            Candidate {
                correlation,
                revision: Viewport3DViewRevision::new(revision),
                view: view_at(x),
                snapshot: self.snapshot.clone(),
                model: self.model.clone(),
                derive_view_from_dt: false,
                duplicate: false,
            }
        }

        fn producer(&self) -> &Producer {
            self.tree
                .node(self.source)
                .unwrap()
                .widget()
                .as_any()
                .downcast_ref::<Producer>()
                .unwrap()
        }

        fn plan(&mut self, candidate: Candidate) {
            let producer = self
                .tree
                .node_mut(self.source)
                .unwrap()
                .widget_mut()
                .as_any_mut()
                .downcast_mut::<Producer>()
                .unwrap();
            producer.candidate = Some(candidate);
            producer.admission = None;
            producer.duplicate_admission = None;
        }

        fn frame(&mut self, dt: f32, size: Size) -> AppFrameAttemptId {
            let attempt = self.attempts.next();
            let target = CustomRenderTargetSnapshot::new(
                SurfaceId::test_id(1),
                PhysicalExtent::new(96, 72),
                1.0,
            )
            .unwrap()
            .with_app_frame_attempt(attempt);
            self.harness.frame_with_flat_viewport3d_transfers(
                &mut self.tree,
                &mut self.app,
                self.root,
                Constraints::tight(size),
                &self.theme,
                &mut self.renderer,
                &self.icons,
                dt,
                Some(target),
                Some(attempt),
            );
            attempt
        }

        fn active_frame(&mut self, dt: f32) -> AppFrameAttemptId {
            self.frame(dt, Size::new(96.0, 72.0))
        }

        fn receipt(&mut self) -> FlatViewport3DLinkResult {
            self.app
                .flat_viewport3d_link_result(&self.link)
                .unwrap()
                .expect("publication must remain observable under its exact link")
        }

        fn take(&mut self) -> FlatViewport3DLinkResult {
            self.app
                .take_flat_viewport3d_link_result(&self.link)
                .unwrap()
                .expect("terminal receipt must be explicitly consumed")
        }

        fn status(&self) -> Viewport3DStatus {
            tree_viewport(&self.tree, self.target)
                .status_for(SurfaceId::test_id(1))
                .expect("actual frame preparation establishes this target")
                .clone()
        }

        // Supplementary mechanical lifetime tests enter the owning registry directly;
        // the canonical timed/preparation tests above and below use AppContext.
        fn mechanical_owner(&mut self) -> (FlatViewport3DTransfers, FlatViewport3DLinkId) {
            self.app.retire_flat_viewport3d_link(&self.link).unwrap();
            let mut owner = FlatViewport3DTransfers::new(NonZeroUsize::new(1).unwrap()).unwrap();
            let source = self.tree.node(self.source).unwrap().id();
            let target = self.tree.node(self.target).unwrap().id();
            let link = owner.admit(&mut self.tree, source, target).unwrap();
            (owner, link)
        }

        fn publish_mechanical(
            &self,
            owner: &mut FlatViewport3DTransfers,
            link: &FlatViewport3DLinkId,
            correlation: u64,
        ) -> WidgetMountToken {
            let source = self.tree.concrete_mount(link.source()).unwrap();
            let _update = UpdateAuthorityGuard::enter();
            assert_eq!(
                owner.publish(
                    link.source(),
                    Some(&source),
                    link,
                    correlation,
                    Viewport3DViewRevision::new(2),
                    view_at(0.25),
                    self.snapshot.clone(),
                    self.model.clone(),
                    SampleCount3D::ONE,
                ),
                Ok(FlatViewport3DPublicationStatus::AcceptedForCutoff)
            );
            source
        }
    }

    fn assert_terminal(result: &FlatViewport3DLinkResult, outcome: FlatViewport3DTransferOutcome) {
        assert_eq!(result.stage, FlatViewport3DTransferStage::Settled(outcome));
    }

    #[test]
    fn flat_viewport3d_transfer_timed_owned_publication_reaches_same_frame_preparation() {
        let mut f = Fixture::new(1);
        f.active_frame(0.01);
        let before = viewport_audit::snapshot();
        let mut candidate = f.candidate(201, 2, 0.0);
        candidate.derive_view_from_dt = true;
        f.plan(candidate);
        let dt = 1.0 / 60.0;
        let attempt = f.active_frame(dt);
        assert_eq!(f.producer().dt, Some(dt));
        assert_eq!(
            f.producer().admission,
            Some(Ok(FlatViewport3DPublicationStatus::AcceptedForCutoff))
        );
        let receipt = f.receipt();
        assert_terminal(&receipt, FlatViewport3DTransferOutcome::Transferred);
        assert_eq!(receipt.link, f.link);
        assert_eq!(
            (receipt.source, receipt.target),
            (f.link.source(), f.link.target())
        );
        assert_eq!(receipt.correlation, 201);
        assert_eq!(receipt.cutoff_frame, Some(attempt));
        let prepared = tree_viewport(&f.tree, f.target)
            .current_prepared_target()
            .unwrap();
        assert_eq!(prepared.surface_id(), SurfaceId::test_id(1));
        assert_eq!(prepared.metrics().unwrap().app_frame_attempt, Some(attempt));
        let status = prepared.status().clone();
        assert_eq!(status.state(), Viewport3DLifecycleState::Committed);
        let requested = status.requested().unwrap();
        let committed = status.committed().unwrap();
        assert_eq!(committed.view_revision(), Viewport3DViewRevision::new(2));
        assert_eq!(committed.view(), f.producer().published_view.unwrap());
        assert_eq!(committed.view(), view_at(f64::from(dt)));
        assert_eq!(committed.request_serial(), requested.request_serial());
        assert!(committed.snapshot().same_identity(&f.snapshot));
        assert!(committed.model().same_identity(&f.model));
        let after = viewport_audit::snapshot();
        assert_eq!(after.encodes, before.encodes + 1);
        assert_eq!(after.publications, before.publications + 1);
        assert_eq!(after.dynamic_writes, before.dynamic_writes + 1);
        assert_eq!(
            after.structural_preparations,
            before.structural_preparations
        );
        assert_eq!(after.gpu_buffers, before.gpu_buffers);
        assert_eq!(after.pipelines, before.pipelines);

        // A direct equal request is still a second writer, not an allowed no-op.
        let target = f
            .tree
            .node_mut(f.target)
            .unwrap()
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<Viewport3D>()
            .unwrap();
        assert_eq!(
            target.set_request(
                committed.view_revision(),
                committed.view(),
                committed.snapshot().clone(),
                committed.model().clone(),
                committed.sample_count(),
            ),
            Err(Viewport3DError::LinkedWriterExclusive)
        );
        assert_eq!(viewport_audit::snapshot(), after);
        assert_eq!(f.receipt(), receipt);
    }

    #[test]
    fn flat_viewport3d_transfer_unchanged_is_consumable_without_gpu_work() {
        let mut f = Fixture::new(1);
        f.active_frame(0.01);
        let serial = f.status().committed().unwrap().request_serial();
        let before = viewport_audit::snapshot();
        f.plan(f.candidate(301, 1, 0.0));
        let attempt = f.active_frame(0.02);
        let receipt = f.receipt();
        assert_terminal(&receipt, FlatViewport3DTransferOutcome::Unchanged);
        assert_eq!(receipt.cutoff_frame, Some(attempt));
        assert_eq!(f.status().committed().unwrap().request_serial(), serial);
        assert_eq!(viewport_audit::snapshot(), before);
        assert_eq!(f.take(), receipt);
        assert!(
            f.app
                .flat_viewport3d_link_result(&f.link)
                .unwrap()
                .is_none()
        );
        f.plan(f.candidate(302, 2, 0.2));
        f.active_frame(0.02);
        assert_terminal(&f.take(), FlatViewport3DTransferOutcome::Transferred);
    }

    #[test]
    fn flat_viewport3d_transfer_duplicate_and_unconsumed_candidate_do_not_overwrite_receipt() {
        let mut f = Fixture::new(1);
        f.active_frame(0.01);
        let mut candidate = f.candidate(401, 2, 0.2);
        candidate.duplicate = true;
        f.plan(candidate);
        f.active_frame(0.02);
        assert_eq!(
            f.producer().duplicate_admission,
            Some(Err(FlatViewport3DTransferError::CandidatePending))
        );
        let first = f.receipt();
        let before = viewport_audit::snapshot();
        f.plan(f.candidate(403, 3, 0.3));
        f.active_frame(0.03);
        assert_eq!(
            f.producer().admission,
            Some(Err(FlatViewport3DTransferError::ResultUnconsumed))
        );
        assert_eq!(f.receipt(), first);
        assert_eq!(viewport_audit::snapshot(), before);
        assert_eq!(
            f.status().committed().unwrap().view_revision(),
            Viewport3DViewRevision::new(2)
        );
    }

    #[test]
    fn flat_viewport3d_transfer_wrong_updating_mount_and_outside_update_are_refused() {
        let mut f = Fixture::new(1);
        let mut foreign = Producer::new();
        foreign.link = Some(f.link.clone());
        foreign.candidate = Some(f.candidate(501, 2, 0.2));
        let foreign_node = f.tree.add_child(f.root, Box::new(foreign), None, 0);
        f.active_frame(0.02);
        let foreign = f
            .tree
            .node(foreign_node)
            .unwrap()
            .widget()
            .as_any()
            .downcast_ref::<Producer>()
            .unwrap();
        assert_eq!(
            foreign.admission,
            Some(Err(FlatViewport3DTransferError::WrongSource))
        );
        assert!(
            f.app
                .flat_viewport3d_link_result(&f.link)
                .unwrap()
                .is_none()
        );
        let mut outside = UpdateContext::new(None);
        assert_eq!(
            outside.publish_flat_viewport3d_request(
                &f.link,
                502,
                Viewport3DViewRevision::new(2),
                view_at(0.2),
                f.snapshot.clone(),
                f.model.clone(),
                SampleCount3D::ONE,
            ),
            Err(FlatViewport3DTransferError::NotEngineUpdate)
        );
    }

    #[test]
    fn flat_viewport3d_transfer_admission_is_exclusive_bounded_and_explicitly_reusable() {
        let mut f = Fixture::new(1);
        let other_source = f.tree.add_child(f.root, Box::new(Producer::new()), None, 0);
        let source = f.tree.node(other_source).unwrap().id();
        assert_eq!(
            f.app
                .admit_flat_viewport3d_link(&mut f.tree, source, f.link.target()),
            Err(FlatViewport3DTransferError::WriterConflict)
        );
        let other_target = f.tree.add_child(
            f.root,
            Box::new(
                Viewport3D::new(
                    f.context.clone(),
                    Viewport3DViewRevision::new(1),
                    view_at(0.0),
                    f.snapshot.clone(),
                    f.model.clone(),
                    SampleCount3D::ONE,
                )
                .unwrap(),
            ),
            None,
            0,
        );
        let target = f.tree.node(other_target).unwrap().id();
        assert_eq!(
            f.app
                .admit_flat_viewport3d_link(&mut f.tree, source, target),
            Err(FlatViewport3DTransferError::CapacityExhausted)
        );
        let mut foreign_app = AppContext::new_with_flat_viewport3d_transfer_capacity(
            f.theme.clone(),
            NonZeroUsize::new(1).unwrap(),
        )
        .unwrap();
        assert_eq!(
            foreign_app.flat_viewport3d_link_result(&f.link),
            Err(FlatViewport3DTransferError::ForeignApplication)
        );
        f.app.retire_flat_viewport3d_link(&f.link).unwrap();
        let wrong_target = f.tree.node(f.root).unwrap().id();
        assert_eq!(
            f.app
                .admit_flat_viewport3d_link(&mut f.tree, source, wrong_target),
            Err(FlatViewport3DTransferError::WrongTarget)
        );
        let new_link = f
            .app
            .admit_flat_viewport3d_link(&mut f.tree, source, target)
            .unwrap();
        assert_ne!(new_link, f.link);
        assert_eq!(
            f.app.flat_viewport3d_link_result(&f.link),
            Err(FlatViewport3DTransferError::Retired)
        );
        let old_target = f
            .tree
            .node_mut(f.target)
            .unwrap()
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<Viewport3D>()
            .unwrap();
        assert!(
            old_target
                .set_request(
                    Viewport3DViewRevision::new(2),
                    view_at(0.2),
                    f.snapshot.clone(),
                    f.model.clone(),
                    SampleCount3D::ONE,
                )
                .is_ok()
        );
    }

    fn replacement_settles_original(source_replaced: bool) {
        let mut f = Fixture::new(1);
        let (mut owner, link) = f.mechanical_owner();
        let original_source_mount = f.publish_mechanical(&mut owner, &link, 601);
        let node = if source_replaced { f.source } else { f.target };
        let old_id = f.tree.node(node).unwrap().id();
        let old_mount = f.tree.concrete_mount(old_id).unwrap();
        let replacement: Box<dyn Widget> = if source_replaced {
            Box::new(Producer::new())
        } else {
            Box::new(
                Viewport3D::new(
                    f.context.clone(),
                    Viewport3DViewRevision::new(1),
                    view_at(0.0),
                    f.snapshot.clone(),
                    f.model.clone(),
                    SampleCount3D::ONE,
                )
                .unwrap(),
            )
        };
        f.tree.replace_widget_only(node, replacement);
        assert_eq!(f.tree.node(node).unwrap().id(), old_id);
        assert_ne!(f.tree.concrete_mount(old_id).unwrap(), old_mount);
        assert!(!old_mount.is_live());
        if source_replaced {
            assert!(!original_source_mount.is_live());
        }
        let result = owner.result(&link).unwrap().unwrap();
        assert_eq!(result.correlation, 601);
        assert_eq!(result.link, link);
        assert_terminal(
            &result,
            FlatViewport3DTransferOutcome::Stale(if source_replaced {
                FlatViewport3DStaleReason::SourceMountEnded
            } else {
                FlatViewport3DStaleReason::TargetMountEnded
            }),
        );
        let _update = UpdateAuthorityGuard::enter();
        owner.cutoff(&mut f.tree, None);
        drop(_update);
        assert_eq!(owner.result(&link).unwrap(), Some(result.clone()));
        let successor_id = f.tree.node(node).unwrap().id();
        let (source, target) = if source_replaced {
            (successor_id, link.target())
        } else {
            (link.source(), successor_id)
        };
        assert_eq!(
            owner.admit(&mut f.tree, source, target),
            Err(FlatViewport3DTransferError::CapacityExhausted)
        );
        assert_eq!(owner.take_result(&link).unwrap(), Some(result));
        let successor = owner.admit(&mut f.tree, source, target).unwrap();
        assert_ne!(successor, link);
    }

    #[test]
    fn flat_viewport3d_transfer_source_same_tree_id_replacement_retires_concrete_lineage() {
        replacement_settles_original(true);
    }

    #[test]
    fn flat_viewport3d_transfer_target_same_type_tree_id_replacement_retires_concrete_lineage() {
        replacement_settles_original(false);
    }

    #[test]
    fn flat_viewport3d_transfer_recycled_node_and_tree_teardown_never_retarget_old_receipt() {
        let mut f = Fixture::new(1);
        let (mut owner, link) = f.mechanical_owner();
        f.publish_mechanical(&mut owner, &link, 701);
        f.tree.remove_node(f.target);
        let successor = f.tree.add_child(
            f.root,
            Box::new(
                Viewport3D::new(
                    f.context.clone(),
                    Viewport3DViewRevision::new(1),
                    view_at(0.0),
                    f.snapshot.clone(),
                    f.model.clone(),
                    SampleCount3D::ONE,
                )
                .unwrap(),
            ),
            None,
            0,
        );
        assert_eq!(
            successor, f.target,
            "this proves actual recycled arena-slot reuse"
        );
        let successor_id = f.tree.node(successor).unwrap().id();
        assert_ne!(successor_id, link.target());
        let result = owner.result(&link).unwrap().unwrap();
        assert_terminal(
            &result,
            FlatViewport3DTransferOutcome::Stale(FlatViewport3DStaleReason::TargetMountEnded),
        );
        assert_eq!(result.target, link.target());
        assert_eq!(
            owner.admit(&mut f.tree, link.source(), successor_id),
            Err(FlatViewport3DTransferError::CapacityExhausted)
        );
        f.tree.remove_node(f.root);
        assert!(f.tree.find_by_id(link.source()).is_none());
        assert!(f.tree.find_by_id(link.target()).is_none());
        drop(f.tree);
        assert_eq!(owner.result(&link).unwrap(), Some(result.clone()));
        assert_eq!(owner.take_result(&link).unwrap(), Some(result));
        assert!(!owner.has_active());
    }

    #[test]
    fn flat_viewport3d_transfer_pending_result_is_not_consumed_and_explicit_retirement_is_bounded()
    {
        let mut f = Fixture::new(1);
        let (mut owner, link) = f.mechanical_owner();
        f.publish_mechanical(&mut owner, &link, 801);
        let pending = owner.result(&link).unwrap().unwrap();
        assert_eq!(
            pending.stage,
            FlatViewport3DTransferStage::AcceptedForCutoff
        );
        assert_eq!(pending.cutoff_frame, None);
        assert_eq!(owner.take_result(&link).unwrap(), None);
        owner.retire(&link).unwrap();
        let terminal = owner.result(&link).unwrap().unwrap();
        assert_terminal(
            &terminal,
            FlatViewport3DTransferOutcome::Retired(FlatViewport3DRetirementReason::Explicit),
        );
        assert_eq!(terminal.correlation, pending.correlation);
        assert_eq!(
            owner.admit(&mut f.tree, link.source(), link.target()),
            Err(FlatViewport3DTransferError::CapacityExhausted)
        );
        assert_eq!(owner.take_result(&link).unwrap(), Some(terminal));
        let successor = owner
            .admit(&mut f.tree, link.source(), link.target())
            .unwrap();
        assert_ne!(successor, link);
    }

    #[test]
    fn flat_viewport3d_transfer_shutdown_settles_pending_and_preserves_existing_terminal() {
        let mut f = Fixture::new(1);
        let (mut owner, link) = f.mechanical_owner();
        f.publish_mechanical(&mut owner, &link, 901);
        owner.shutdown();
        let terminal = owner.result(&link).unwrap().unwrap();
        assert_terminal(
            &terminal,
            FlatViewport3DTransferOutcome::Retired(
                FlatViewport3DRetirementReason::ApplicationShutdown,
            ),
        );
        assert_eq!(terminal.correlation, 901);
        owner.shutdown();
        assert_eq!(owner.result(&link).unwrap(), Some(terminal.clone()));
        assert_eq!(
            owner.admit(&mut f.tree, link.source(), link.target()),
            Err(FlatViewport3DTransferError::ApplicationShutdown)
        );
        let mount = f.tree.concrete_mount(link.source()).unwrap();
        assert_eq!(
            owner.publish(
                link.source(),
                Some(&mount),
                &link,
                902,
                Viewport3DViewRevision::new(3),
                view_at(0.3),
                f.snapshot.clone(),
                f.model.clone(),
                SampleCount3D::ONE,
            ),
            Err(FlatViewport3DTransferError::ApplicationShutdown)
        );
        assert_eq!(owner.take_result(&link).unwrap(), Some(terminal));

        let mut g = Fixture::new(1);
        let (mut other, other_link) = g.mechanical_owner();
        g.publish_mechanical(&mut other, &other_link, 903);
        let _update = UpdateAuthorityGuard::enter();
        other.cutoff(&mut g.tree, None);
        drop(_update);
        let transferred = other.result(&other_link).unwrap().unwrap();
        assert_terminal(&transferred, FlatViewport3DTransferOutcome::Transferred);
        other.shutdown();
        assert_eq!(other.result(&other_link).unwrap(), Some(transferred));
    }

    #[test]
    fn flat_viewport3d_transfer_known_setter_error_is_rejected_without_false_commit() {
        let mut f = Fixture::new(1);
        f.active_frame(0.01);
        let old = f.status().committed().unwrap().clone();
        let before = viewport_audit::snapshot();
        f.plan(f.candidate(1001, 1, 0.5));
        f.active_frame(0.02);
        assert_eq!(
            f.producer().admission,
            Some(Ok(FlatViewport3DPublicationStatus::AcceptedForCutoff))
        );
        assert_terminal(
            &f.receipt(),
            FlatViewport3DTransferOutcome::Rejected(Viewport3DError::ReusedViewRevision {
                revision: Viewport3DViewRevision::new(1),
            }),
        );
        let status = f.status();
        assert_eq!(
            status.committed().unwrap().request_serial(),
            old.request_serial()
        );
        assert_eq!(status.committed().unwrap().view(), old.view());
        assert_eq!(viewport_audit::snapshot(), before);
    }

    #[test]
    fn flat_viewport3d_transfer_inactive_target_and_last_good_are_distinct_from_transfer() {
        let mut f = Fixture::new(1);
        let before = viewport_audit::snapshot();
        f.plan(f.candidate(1101, 2, 0.2));
        f.frame(0.02, Size::new(0.0, 0.0));
        assert_terminal(&f.receipt(), FlatViewport3DTransferOutcome::Transferred);
        let status = f.status();
        assert_eq!(status.state(), Viewport3DLifecycleState::Inactive);
        assert!(status.committed().is_none());
        assert_eq!(viewport_audit::snapshot().encodes, before.encodes);
        assert_eq!(viewport_audit::snapshot().publications, before.publications);

        let mut g = Fixture::new(1);
        g.active_frame(0.01);
        let original = g.status().committed().unwrap().clone();
        let texture = tree_viewport(&g.tree, g.target)
            .target_texture_id_for_test(SurfaceId::test_id(1))
            .unwrap();
        let mut candidate = g.candidate(1102, 2, 0.2);
        candidate.model = model_at(&g.context, &g.snapshot, 2, 1.0e300);
        let before = viewport_audit::snapshot();
        g.plan(candidate);
        g.active_frame(0.02);
        assert_terminal(&g.receipt(), FlatViewport3DTransferOutcome::Transferred);
        let status = g.status();
        assert_eq!(status.state(), Viewport3DLifecycleState::FailedWithLastGood);
        assert_eq!(
            status.requested().unwrap().view_revision(),
            Viewport3DViewRevision::new(2)
        );
        let old = status.committed().unwrap();
        assert_eq!(old.request_serial(), original.request_serial());
        assert_eq!(old.view_revision(), original.view_revision());
        assert!(old.model().same_identity(original.model()));
        assert!(status.failure().is_some());
        assert_eq!(
            tree_viewport(&g.tree, g.target).target_texture_id_for_test(SurfaceId::test_id(1)),
            Some(texture)
        );
        let after = viewport_audit::snapshot();
        assert_eq!(after.encodes, before.encodes);
        assert_eq!(after.publications, before.publications);
        assert_eq!(after.dynamic_writes, before.dynamic_writes);
    }

    struct MountedScreen {
        stub: ScreenHost,
        context: Arc<Context3D>,
        snapshot: RenderSnapshot,
        model: ModelState,
        binding: Arc<Mutex<Option<(NodeId, NodeId, FlatViewport3DLinkId)>>>,
        dropped: Arc<AtomicBool>,
    }

    impl Drop for MountedScreen {
        fn drop(&mut self) {
            self.dropped.store(true, Ordering::SeqCst);
        }
    }

    impl Screen for MountedScreen {
        fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            let root = cx.mount_child(Box::new(ScreenHost::new()));
            let mut producer = Producer::new();
            producer.candidate = Some(Candidate {
                correlation: 1201,
                revision: Viewport3DViewRevision::new(2),
                view: view_at(0.25),
                snapshot: self.snapshot.clone(),
                model: self.model.clone(),
                derive_view_from_dt: false,
                duplicate: false,
            });
            let source = cx.tree.add_child(root, Box::new(producer), None, 0);
            let target = cx.tree.add_child(
                root,
                Box::new(
                    Viewport3D::new(
                        self.context.clone(),
                        Viewport3DViewRevision::new(1),
                        view_at(0.0),
                        self.snapshot.clone(),
                        self.model.clone(),
                        SampleCount3D::ONE,
                    )
                    .unwrap(),
                ),
                None,
                0,
            );
            let source_id = cx.tree.node(source).unwrap().id();
            let target_id = cx.tree.node(target).unwrap().id();
            let link = cx
                .app
                .admit_flat_viewport3d_link(cx.tree, source_id, target_id)
                .unwrap();
            cx.tree
                .node_mut(source)
                .unwrap()
                .widget_mut()
                .as_any_mut()
                .downcast_mut::<Producer>()
                .unwrap()
                .link = Some(link.clone());
            *self.binding.lock().unwrap() = Some((source, target, link));
            &mut self.stub
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }

    struct SuccessorScreen {
        stub: ScreenHost,
        link: FlatViewport3DLinkId,
        observed: Arc<Mutex<Option<FlatViewport3DLinkResult>>>,
    }

    impl Screen for SuccessorScreen {
        fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            cx.mount_child(Box::new(ScreenHost::new()));
            &mut self.stub
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            *self.observed.lock().unwrap() =
                cx.app.flat_viewport3d_link_result(&self.link).unwrap();
        }
    }

    #[test]
    fn flat_viewport3d_transfer_app_receipt_survives_origin_screen_and_both_mounts() {
        let (mut renderer, context, _) = setup(PolicyLimits3D::conservative())
            .expect("G1 Screen lifetime proof requires an actual GPU adapter");
        let snapshot = snapshot(&context, 1, [0.4, 0.6, 0.8], RasterMode::SingleSided, false);
        let model = model_at(&context, &snapshot, 1, 0.0);
        let theme = Theme::default();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let app = AppContext::new_with_flat_viewport3d_transfer_capacity(
            theme.clone(),
            NonZeroUsize::new(1).unwrap(),
        )
        .unwrap();
        let mut app_root = AppRoot::new(app, root);
        let binding = Arc::new(Mutex::new(None));
        let dropped = Arc::new(AtomicBool::new(false));
        app_root.push_screen(Box::new(MountedScreen {
            stub: ScreenHost::new(),
            context,
            snapshot,
            model,
            binding: binding.clone(),
            dropped: dropped.clone(),
        }));
        app_root.rebuild_active_view(&mut tree);
        let (_, _, link) = binding.lock().unwrap().clone().unwrap();
        let mut harness = RetainedSceneTestHarness::new();
        let icons = IconRegistry::new(&[]);
        let mut attempts = AppFrameAttempts::new();
        let attempt = attempts.next();
        let target = CustomRenderTargetSnapshot::new(
            SurfaceId::test_id(1),
            PhysicalExtent::new(96, 72),
            1.0,
        )
        .unwrap()
        .with_app_frame_attempt(attempt);
        harness.frame_with_flat_viewport3d_transfers(
            &mut tree,
            &mut app_root.context,
            root,
            Constraints::tight(Size::new(96.0, 72.0)),
            &theme,
            &mut renderer,
            &icons,
            0.02,
            Some(target),
            Some(attempt),
        );
        let receipt = app_root
            .context
            .flat_viewport3d_link_result(&link)
            .unwrap()
            .unwrap();
        assert_terminal(&receipt, FlatViewport3DTransferOutcome::Transferred);
        let observed = Arc::new(Mutex::new(None));
        drop(app_root.replace_screen(Box::new(SuccessorScreen {
            stub: ScreenHost::new(),
            link: link.clone(),
            observed: observed.clone(),
        })));
        assert!(dropped.load(Ordering::SeqCst));
        app_root.rebuild_active_view(&mut tree);
        assert!(tree.find_by_id(link.source()).is_none());
        assert!(tree.find_by_id(link.target()).is_none());
        app_root.flush_pending_actions_all(&mut tree);
        assert_eq!(*observed.lock().unwrap(), Some(receipt.clone()));
        assert_eq!(
            app_root
                .context
                .take_flat_viewport3d_link_result(&link)
                .unwrap(),
            Some(receipt)
        );
    }

    #[test]
    fn flat_viewport3d_transfer_disabled_and_zero_link_two_d_frames_have_no_three_d_work() {
        let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
            .expect("zero-link canonical-frame proof requires a headless adapter");
        let theme = Theme::default();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let panel = tree.add_child(root, Box::new(Panel::new(root)), None, 0);
        let label = tree.add_child(panel, Box::new(Label::new("ordinary 2D")), None, 0);
        tree.node_mut(panel)
            .unwrap()
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<Panel>()
            .unwrap()
            .child = label;
        let source = tree.node(label).unwrap().id();
        let target = tree.node(panel).unwrap().id();
        let mut disabled = AppContext::new(theme.clone());
        assert_eq!(
            disabled.admit_flat_viewport3d_link(&mut tree, source, target),
            Err(FlatViewport3DTransferError::Disabled)
        );
        let mut enabled = AppContext::new_with_flat_viewport3d_transfer_capacity(
            theme.clone(),
            NonZeroUsize::new(1).unwrap(),
        )
        .unwrap();
        let before = viewport_audit::snapshot();
        let custom_before = custom_render_audit::snapshot();
        let icons = IconRegistry::new(&[]);
        let mut harness = RetainedSceneTestHarness::new();
        let mut attempts = AppFrameAttempts::new();
        for app in [&mut disabled, &mut enabled] {
            let attempt = attempts.next();
            harness.frame_with_flat_viewport3d_transfers(
                &mut tree,
                app,
                root,
                Constraints::tight(Size::new(96.0, 72.0)),
                &theme,
                &mut renderer,
                &icons,
                0.02,
                None,
                Some(attempt),
            );
            assert_eq!(
                viewport_audit::snapshot(),
                before,
                "disabled and configured-but-unlinked 2D work must allocate no Context3D/resources"
            );
            assert_eq!(custom_render_audit::snapshot(), custom_before);
        }
        assert_eq!(tree.custom_render_participant_count_for_test(), 0);
    }
}
