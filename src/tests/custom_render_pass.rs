use crate::compositor::{Compositor, SceneKey, SurfaceId};
use crate::core::math::RectF;
use crate::core::scene::{Color, SceneBuilder};
use crate::renderer::batcher::PipelineId;
use crate::renderer::custom_render_pass::{CustomRenderPass, PhysicalRect};
use crate::renderer::draw_plan::DrawPlan;
use crate::renderer::draw_plan_builder::DrawPlanBuilder;
use crate::renderer::mesh_cache::MeshCache;
use crate::renderer::wgpu_renderer::WgpuRenderer;
use std::collections::HashMap;

const W: u32 = 128;
const H: u32 = 96;
const TEX_ID: u64 = 295_001;

fn setup_renderer() -> Option<WgpuRenderer> {
    pollster::block_on(WgpuRenderer::new_headless())
}

fn build_image_scene(texture_id: u64) -> crate::core::scene::SceneGraph {
    let mut builder = SceneBuilder::new();
    builder.push_image(
        RectF::new(16.0, 12.0, 64.0, 48.0),
        texture_id,
        RectF::new(0.0, 0.0, 1.0, 1.0),
        Color::WHITE,
        4,
        None,
    );
    builder.build()
}

fn build_draw_plan(
    renderer: &mut WgpuRenderer,
    scene: crate::core::scene::SceneGraph,
) -> (SurfaceId, DrawPlan<crate::compositor::MultiSurfaceContract>) {
    let viewport = RectF::new(0.0, 0.0, W as f32, H as f32);
    let mut compositor = Compositor::new(viewport);
    let surface_id = compositor.create_surface(0, viewport, SceneKey::BASE);
    renderer
        .register_headless_render_target(surface_id, (W, H), 1.0)
        .expect("register_headless_render_target failed");

    let mut surface_scenes = HashMap::new();
    surface_scenes.insert(surface_id, scene);

    let mut draw_plan_builder = DrawPlanBuilder::new();
    let draw_plan = draw_plan_builder.build_multi(
        &surface_scenes,
        compositor.snapshot_multi(),
        &mut MeshCache::new(),
        |_| 1.0,
        0,
    );

    (surface_id, draw_plan)
}

#[test]
fn custom_render_pass_registers_front_view_for_compile() {
    let Some(mut renderer) = setup_renderer() else {
        return;
    };

    let pass = CustomRenderPass::new(
        TEX_ID,
        renderer.gpu_resources(),
        PhysicalRect::new(0, 0, 64, 48),
    )
    .expect("custom render pass init failed");

    renderer.drain_pending_image_registrations();
    let (_, draw_plan) = build_draw_plan(&mut renderer, build_image_scene(pass.texture_id()));
    let compiled = renderer
        .compile_multi(&draw_plan)
        .expect("compile_multi failed");
    assert!(compiled.is_some());

    pass.destroy(&mut renderer);
}

#[test]
fn custom_render_pass_renders_to_back_then_swaps_front() {
    let Some(mut renderer) = setup_renderer() else {
        return;
    };

    let mut pass = CustomRenderPass::new(
        TEX_ID + 1,
        renderer.gpu_resources(),
        PhysicalRect::new(0, 0, 32, 32),
    )
    .expect("custom render pass init failed");
    renderer.drain_pending_image_registrations();

    let mut frame = pass
        .begin_frame(Some("custom render pass test encoder"))
        .expect("begin_frame failed");
    {
        let (encoder, view) = frame.encoder_and_view();
        let _render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("custom render pass test clear"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.0,
                        g: 1.0,
                        b: 0.0,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            occlusion_query_set: None,
            timestamp_writes: None,
        });
    }

    pass.submit_and_swap(frame).expect("submit_and_swap failed");
    assert_eq!(pass.swap_count(), 1);

    renderer.drain_pending_image_registrations();
    let (_, draw_plan) = build_draw_plan(&mut renderer, build_image_scene(pass.texture_id()));
    let compiled = renderer
        .compile_multi(&draw_plan)
        .expect("compile_multi failed");
    assert!(compiled.is_some());

    pass.destroy(&mut renderer);
}

#[test]
fn custom_render_pass_resize_recreates_front_registration() {
    let Some(mut renderer) = setup_renderer() else {
        return;
    };

    let mut pass = CustomRenderPass::new(
        TEX_ID + 2,
        renderer.gpu_resources(),
        PhysicalRect::new(0, 0, 32, 32),
    )
    .expect("custom render pass init failed");
    renderer.drain_pending_image_registrations();

    pass.resize_registered(&mut renderer, PhysicalRect::new(0, 0, 80, 40))
        .expect("resize_registered failed");
    assert_eq!(pass.physical_size(), (80, 40));
    assert_eq!(pass.swap_count(), 0);

    let (_, draw_plan) = build_draw_plan(&mut renderer, build_image_scene(pass.texture_id()));
    let compiled = renderer
        .compile_multi(&draw_plan)
        .expect("compile_multi failed");
    assert!(compiled.is_some());

    pass.destroy(&mut renderer);
}

#[cfg(debug_assertions)]
#[test]
fn custom_render_pass_destroy_unregisters_before_drop() {
    let Some(mut renderer) = setup_renderer() else {
        return;
    };

    let pass = CustomRenderPass::new(
        TEX_ID + 3,
        renderer.gpu_resources(),
        PhysicalRect::new(0, 0, 32, 32),
    )
    .expect("custom render pass init failed");
    renderer.drain_pending_image_registrations();

    let (_, draw_plan) = build_draw_plan(&mut renderer, build_image_scene(pass.texture_id()));
    pass.destroy(&mut renderer);

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = renderer.compile_multi(&draw_plan);
    }));
    let panic_payload = result.expect_err("unregistered custom texture must panic in debug");
    let panic_msg = panic_payload
        .downcast_ref::<String>()
        .map(|s| s.as_str())
        .or_else(|| panic_payload.downcast_ref::<&str>().copied())
        .unwrap_or("");
    assert!(panic_msg.contains("INV-IMG-005"));
}

#[test]
fn custom_render_pass_image_batches_with_clip_z_order_and_surrounding_primitives() {
    let Some(mut renderer) = setup_renderer() else {
        return;
    };

    let pass = CustomRenderPass::new(
        TEX_ID + 4,
        renderer.gpu_resources(),
        PhysicalRect::new(0, 0, 64, 48),
    )
    .expect("custom render pass init failed");
    renderer.drain_pending_image_registrations();

    let image_rect = RectF::new(16.0, 12.0, 64.0, 48.0);
    let clip_rect = RectF::new(20.0, 16.0, 40.0, 24.0);

    let mut builder = SceneBuilder::new();
    builder.push_rect(
        RectF::new(0.0, 0.0, W as f32, H as f32),
        Color::BLACK,
        0,
        None,
    );
    builder.with_clip(clip_rect, None, |scene| {
        scene.push_image(
            image_rect,
            pass.texture_id(),
            RectF::new(0.0, 0.0, 1.0, 1.0),
            Color::WHITE,
            5,
            None,
        );
    });
    builder.push_rect(RectF::new(4.0, 4.0, 20.0, 10.0), Color::WHITE, 10, None);

    let (surface_id, draw_plan) = build_draw_plan(&mut renderer, builder.build());
    let surface = draw_plan
        .surface_scene(surface_id)
        .expect("surface scene missing");

    let image_batch = surface
        .batches
        .iter()
        .find(|batch| batch.key.pipeline == PipelineId::Image)
        .expect("image batch missing");
    assert_eq!(image_batch.key.texture_id, Some(pass.texture_id()));
    assert_eq!(image_batch.key.z_layer, 5);
    assert_eq!(image_batch.clip_state.rect, clip_rect);
    assert!(image_batch.clip_state.hash != 0);
    assert!(
        surface
            .batches
            .iter()
            .any(|batch| batch.key.pipeline == PipelineId::Rect && batch.key.z_layer == 0)
    );
    assert!(
        surface
            .batches
            .iter()
            .any(|batch| batch.key.pipeline == PipelineId::Rect && batch.key.z_layer == 10)
    );

    let compiled = renderer
        .compile_multi(&draw_plan)
        .expect("compile_multi failed");
    assert!(compiled.is_some());

    pass.destroy(&mut renderer);
}
