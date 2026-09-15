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
    let background = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("retained composition background"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: gpu.format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let background_view = background.create_view(&wgpu::TextureViewDescriptor::default());
    let render = renderer
        .encode_compiled_target_for_test(
            compiled,
            surface_id,
            &output_view,
            &background_view,
            (width, height),
        )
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
