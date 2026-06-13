use crate::compositor::{Compositor, SceneKey, SurfaceId};
#[cfg(debug_assertions)]
use crate::core::math::Point;
use crate::core::math::RectF;
use crate::core::scene::{Color, SceneBuilder};
use crate::renderer::batcher::PipelineId;
use crate::renderer::custom_render_pass::{CustomRenderPass, PhysicalRect};
use crate::renderer::draw_plan::DrawPlan;
use crate::renderer::draw_plan_builder::DrawPlanBuilder;
use crate::renderer::mesh_cache::MeshCache;
use crate::renderer::wgpu_renderer::{GpuResources, WgpuRenderer};
use std::collections::HashMap;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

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

fn read_front_pixel(pass: &CustomRenderPass, gpu: &GpuResources) -> [u8; 4] {
    let (width, height) = pass.physical_size();
    let unpadded_bytes_per_row = width * 4;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(align) * align;
    let buffer_size = padded_bytes_per_row as u64 * height as u64;

    let output = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("custom render pass readback buffer"),
        size: buffer_size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("custom render pass readback encoder"),
        });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: pass
                .front_texture_for_test()
                .expect("front texture missing"),
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &output,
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
    gpu.queue.submit(std::iter::once(encoder.finish()));

    let done = Arc::new(AtomicBool::new(false));
    let succeeded = Arc::new(AtomicBool::new(false));
    let done_for_callback = done.clone();
    let succeeded_for_callback = succeeded.clone();
    let slice = output.slice(..);
    slice.map_async(wgpu::MapMode::Read, move |result| {
        succeeded_for_callback.store(result.is_ok(), Ordering::Release);
        done_for_callback.store(true, Ordering::Release);
    });
    while !done.load(Ordering::Acquire) {
        let _ = gpu.device.poll(wgpu::PollType::Wait);
    }
    assert!(succeeded.load(Ordering::Acquire));

    let data = slice.get_mapped_range();
    let pixel = [data[0], data[1], data[2], data[3]];
    drop(data);
    output.unmap();
    pixel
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
fn custom_render_pass_register_front_now_discards_pending_registration() {
    let Some(mut renderer) = setup_renderer() else {
        return;
    };

    let gpu = renderer.gpu_resources();
    let pass = CustomRenderPass::new(TEX_ID + 11, gpu.clone(), PhysicalRect::new(0, 0, 64, 48))
        .expect("custom render pass init failed");

    {
        let registrations = gpu
            .pending_registrations
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        assert_eq!(registrations.len(), 1);
        assert_eq!(registrations[0].texture_id, TEX_ID + 11);
    }

    pass.register_front_now(&mut renderer)
        .expect("register_front_now failed");

    {
        let registrations = gpu
            .pending_registrations
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        assert!(registrations.is_empty());
    }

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
    let pixel = read_front_pixel(&pass, &renderer.gpu_resources());
    match pass.texture_format() {
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
            assert!(pixel[1] > 200);
            assert!(pixel[0] < 20);
            assert!(pixel[2] < 20);
            assert!(pixel[3] > 200);
        }
        wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => {
            assert!(pixel[0] < 20);
            assert!(pixel[1] > 200);
            assert!(pixel[2] < 20);
            assert!(pixel[3] > 200);
        }
        _ => {
            assert!(pixel[3] > 200);
            assert!(pixel[0] > 200 || pixel[1] > 200 || pixel[2] > 200);
        }
    }

    renderer.drain_pending_image_registrations();
    let (_, draw_plan) = build_draw_plan(&mut renderer, build_image_scene(pass.texture_id()));
    let compiled = renderer
        .compile_multi(&draw_plan)
        .expect("compile_multi failed");
    assert!(compiled.is_some());

    pass.destroy(&mut renderer);
}

#[test]
fn custom_render_pass_accepts_custom_wgsl_pipeline() {
    let Some(mut renderer) = setup_renderer() else {
        return;
    };

    let gpu = renderer.gpu_resources();
    let mut pass = CustomRenderPass::new(TEX_ID + 6, gpu.clone(), PhysicalRect::new(0, 0, 32, 32))
        .expect("custom render pass init failed");
    renderer.drain_pending_image_registrations();

    let shader = gpu
        .device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("custom render pass wgsl test shader"),
            source: wgpu::ShaderSource::Wgsl(
                r#"
struct VsOut {
    @builtin(position) position: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    var out: VsOut;
    out.position = vec4<f32>(positions[index], 0.0, 1.0);
    return out;
}

@fragment
fn fs_main() -> @location(0) vec4<f32> {
    return vec4<f32>(1.0, 0.0, 0.0, 1.0);
}
"#
                .into(),
            ),
        });
    let pipeline_layout = gpu
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("custom render pass wgsl test pipeline layout"),
            bind_group_layouts: &[],
            push_constant_ranges: &[],
        });
    let pipeline = gpu
        .device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("custom render pass wgsl test pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: pass.texture_format(),
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

    let mut frame = pass
        .begin_frame(Some("custom render pass wgsl test encoder"))
        .expect("begin_frame failed");
    {
        let (encoder, view) = frame.encoder_and_view();
        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("custom render pass wgsl test pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            occlusion_query_set: None,
            timestamp_writes: None,
        });
        render_pass.set_pipeline(&pipeline);
        render_pass.draw(0..3, 0..1);
    }

    pass.submit_and_swap(frame).expect("submit_and_swap failed");
    assert_eq!(pass.swap_count(), 1);
    let pixel = read_front_pixel(&pass, &gpu);
    match pass.texture_format() {
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
            assert!(pixel[2] > 200);
            assert!(pixel[0] < 20);
            assert!(pixel[1] < 20);
            assert!(pixel[3] > 200);
        }
        wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => {
            assert!(pixel[0] > 200);
            assert!(pixel[1] < 20);
            assert!(pixel[2] < 20);
            assert!(pixel[3] > 200);
        }
        _ => {
            assert!(pixel[3] > 200);
            assert!(pixel[0] > 200 || pixel[1] > 200 || pixel[2] > 200);
        }
    }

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

#[test]
fn custom_render_pass_resize_registered_discards_pending_registration() {
    let Some(mut renderer) = setup_renderer() else {
        return;
    };

    let gpu = renderer.gpu_resources();
    let mut pass = CustomRenderPass::new(TEX_ID + 12, gpu.clone(), PhysicalRect::new(0, 0, 32, 32))
        .expect("custom render pass init failed");

    pass.resize_registered(&mut renderer, PhysicalRect::new(0, 0, 80, 40))
        .expect("resize_registered failed");

    {
        let registrations = gpu
            .pending_registrations
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        assert!(registrations.is_empty());
    }

    assert_eq!(pass.physical_size(), (80, 40));
    let (_, draw_plan) = build_draw_plan(&mut renderer, build_image_scene(pass.texture_id()));
    let compiled = renderer
        .compile_multi(&draw_plan)
        .expect("compile_multi failed");
    assert!(compiled.is_some());

    pass.destroy(&mut renderer);
}

#[test]
fn custom_render_pass_resize_retains_old_textures_until_unregister_drain() {
    let Some(mut renderer) = setup_renderer() else {
        return;
    };

    let gpu = renderer.gpu_resources();
    let mut pass = CustomRenderPass::new(TEX_ID + 7, gpu.clone(), PhysicalRect::new(0, 0, 32, 32))
        .expect("custom render pass init failed");
    renderer.drain_pending_image_registrations();

    pass.resize(PhysicalRect::new(0, 0, 48, 24))
        .expect("resize failed");
    assert_eq!(pass.physical_size(), (48, 24));

    {
        let removals = gpu
            .pending_unregistrations
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        assert_eq!(removals.len(), 1);
        assert_eq!(removals[0].texture_id, TEX_ID + 7);
        assert_eq!(removals[0].retained_textures.len(), 2);
    }

    renderer.drain_pending_image_registrations();
    pass.destroy(&mut renderer);
}

#[test]
fn custom_render_pass_repeated_resize_discards_stale_pending_registration() {
    let Some(mut renderer) = setup_renderer() else {
        return;
    };

    let gpu = renderer.gpu_resources();
    let mut pass = CustomRenderPass::new(TEX_ID + 9, gpu.clone(), PhysicalRect::new(0, 0, 32, 32))
        .expect("custom render pass init failed");
    renderer.drain_pending_image_registrations();

    pass.resize(PhysicalRect::new(0, 0, 48, 24))
        .expect("first resize failed");
    pass.resize(PhysicalRect::new(0, 0, 64, 32))
        .expect("second resize failed");

    {
        let registrations = gpu
            .pending_registrations
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        assert_eq!(registrations.len(), 1);
        assert_eq!(registrations[0].texture_id, TEX_ID + 9);
    }
    {
        let removals = gpu
            .pending_unregistrations
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        assert_eq!(removals.len(), 2);
        assert_eq!(
            removals
                .iter()
                .map(|removal| removal.retained_textures.len())
                .sum::<usize>(),
            4
        );
    }

    renderer.drain_pending_image_registrations();
    assert_eq!(pass.physical_size(), (64, 32));
    let (_, draw_plan) = build_draw_plan(&mut renderer, build_image_scene(pass.texture_id()));
    let compiled = renderer
        .compile_multi(&draw_plan)
        .expect("compile_multi failed");
    assert!(compiled.is_some());

    pass.destroy(&mut renderer);
}

#[test]
fn custom_render_pass_deferred_destroy_retains_textures_until_unregister_drain() {
    let Some(mut renderer) = setup_renderer() else {
        return;
    };

    let gpu = renderer.gpu_resources();
    let pass = CustomRenderPass::new(TEX_ID + 8, gpu.clone(), PhysicalRect::new(0, 0, 32, 32))
        .expect("custom render pass init failed");
    renderer.drain_pending_image_registrations();

    pass.destroy_deferred()
        .expect("deferred destroy queue failed");

    {
        let removals = gpu
            .pending_unregistrations
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        assert_eq!(removals.len(), 1);
        assert_eq!(removals[0].texture_id, TEX_ID + 8);
        assert_eq!(removals[0].retained_textures.len(), 2);
    }

    renderer.drain_pending_image_registrations();

    let removals = gpu
        .pending_unregistrations
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    assert!(removals.is_empty());
}

#[test]
fn custom_render_pass_deferred_destroy_discards_initial_pending_registration() {
    let Some(mut renderer) = setup_renderer() else {
        return;
    };

    let gpu = renderer.gpu_resources();
    let pass = CustomRenderPass::new(TEX_ID + 10, gpu.clone(), PhysicalRect::new(0, 0, 32, 32))
        .expect("custom render pass init failed");

    {
        let registrations = gpu
            .pending_registrations
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        assert_eq!(registrations.len(), 1);
        assert_eq!(registrations[0].texture_id, TEX_ID + 10);
    }

    pass.destroy_deferred()
        .expect("deferred destroy queue failed");

    {
        let registrations = gpu
            .pending_registrations
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        assert!(registrations.is_empty());
    }
    {
        let removals = gpu
            .pending_unregistrations
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        assert_eq!(removals.len(), 1);
        assert_eq!(removals[0].texture_id, TEX_ID + 10);
        assert_eq!(removals[0].retained_textures.len(), 2);
    }

    renderer.drain_pending_image_registrations();

    let registrations = gpu
        .pending_registrations
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    assert!(registrations.is_empty());
}

#[test]
fn custom_render_pass_destroy_discards_initial_pending_registration() {
    let Some(mut renderer) = setup_renderer() else {
        return;
    };

    let gpu = renderer.gpu_resources();
    let pass = CustomRenderPass::new(TEX_ID + 13, gpu.clone(), PhysicalRect::new(0, 0, 32, 32))
        .expect("custom render pass init failed");

    {
        let registrations = gpu
            .pending_registrations
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        assert_eq!(registrations.len(), 1);
        assert_eq!(registrations[0].texture_id, TEX_ID + 13);
    }

    pass.destroy(&mut renderer);

    {
        let registrations = gpu
            .pending_registrations
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        assert!(registrations.is_empty());
    }

    renderer.drain_pending_image_registrations();

    let registrations = gpu
        .pending_registrations
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    assert!(registrations.is_empty());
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

#[cfg(debug_assertions)]
#[test]
fn custom_render_pass_deferred_destroy_drains_before_compile() {
    let Some(mut renderer) = setup_renderer() else {
        return;
    };

    let pass = CustomRenderPass::new(
        TEX_ID + 4,
        renderer.gpu_resources(),
        PhysicalRect::new(0, 0, 32, 32),
    )
    .expect("custom render pass init failed");
    renderer.drain_pending_image_registrations();

    let (_, draw_plan) = build_draw_plan(&mut renderer, build_image_scene(pass.texture_id()));
    pass.destroy_deferred()
        .expect("deferred destroy queue failed");
    renderer.drain_pending_image_registrations();

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = renderer.compile_multi(&draw_plan);
    }));
    let panic_payload = result.expect_err("deferred unregistered texture must panic in debug");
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
        TEX_ID + 5,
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
    #[cfg(debug_assertions)]
    builder.push_text_probe(
        Point::new(8.0, 84.0),
        "axis".to_string(),
        12.0,
        Color::WHITE,
        8,
        None,
    );

    let (surface_id, draw_plan) = build_draw_plan(&mut renderer, builder.build());
    let surface = draw_plan
        .surface_scene(surface_id)
        .expect("surface scene missing");

    let image_batch = surface
        .batches
        .iter()
        .find(|batch| batch.key.pipeline == PipelineId::Image)
        .expect("image batch missing");
    let image_texture_id = image_batch.key.texture_id;
    let image_z_layer = image_batch.key.z_layer;
    let image_clip_rect = image_batch.clip_state.rect;
    let image_clip_hash = image_batch.clip_state.hash;
    let has_background_rect = surface
        .batches
        .iter()
        .any(|batch| batch.key.pipeline == PipelineId::Rect && batch.key.z_layer == 0);
    let has_foreground_rect = surface
        .batches
        .iter()
        .any(|batch| batch.key.pipeline == PipelineId::Rect && batch.key.z_layer == 10);

    let compiled = renderer
        .compile_multi(&draw_plan)
        .expect("compile_multi failed");
    let compiled_some = compiled.is_some();
    #[cfg(debug_assertions)]
    let has_text = compiled.as_ref().is_some_and(|plan| plan.has_text());

    pass.destroy(&mut renderer);

    assert_eq!(image_texture_id, Some(TEX_ID + 5));
    assert_eq!(image_z_layer, 5);
    assert_eq!(image_clip_rect, clip_rect);
    assert!(image_clip_hash != 0);
    assert!(has_background_rect);
    assert!(has_foreground_rect);
    assert!(compiled_some);
    #[cfg(debug_assertions)]
    assert!(has_text);
}
