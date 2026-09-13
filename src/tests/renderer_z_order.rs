#![cfg(debug_assertions)]

use std::collections::HashMap;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use crate::compositor::{Compositor, SceneKey, SurfaceId};
use crate::core::math::{Point, RectF};
use crate::core::paint::LAYER_OVERLAY;
use crate::core::scene::{Color, SceneBuilder, SceneGraph};
use crate::renderer::DrawPlanBuilder;
use crate::renderer::mesh_cache::MeshCache;
use crate::renderer::path::Path;
use crate::renderer::wgpu_renderer::WgpuRenderer;

const WIDTH: u32 = 96;
const HEIGHT: u32 = 64;
const IMAGE_ID: u64 = 359_001;

fn setup() -> Option<(WgpuRenderer, Compositor, SurfaceId)> {
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())?;
    let viewport = RectF::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32);
    let mut compositor = Compositor::new(viewport);
    let surface_id = compositor.create_surface(0, viewport, SceneKey::BASE);
    renderer
        .register_headless_render_target(surface_id, (WIDTH, HEIGHT), 1.0)
        .expect("register SPEC-HAL-359 target");
    Some((renderer, compositor, surface_id))
}

fn base_scene() -> SceneBuilder {
    let mut builder = SceneBuilder::new();
    builder.push_rect(
        RectF::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32),
        Color::BLACK,
        0,
        None,
    );
    builder
}

fn render_scene(
    renderer: &mut WgpuRenderer,
    compositor: &Compositor,
    surface_id: SurfaceId,
    scene: SceneGraph,
) -> Vec<u8> {
    let mut scenes = HashMap::new();
    scenes.insert(surface_id, scene);
    let plan = DrawPlanBuilder::new().build_multi(
        &scenes,
        compositor.snapshot_multi(),
        &mut MeshCache::new(),
        |_| 1.0,
        0,
    );
    let compiled = renderer
        .compile_multi(&plan)
        .expect("compile SPEC-HAL-359 scene")
        .expect("compiled SPEC-HAL-359 target");
    let gpu = renderer.gpu_resources();
    let descriptor = compiled
        .get_target(surface_id)
        .expect("compiled target descriptor");
    let (width, height) = descriptor.physical_size;
    let output = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("SPEC-HAL-359 output"),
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
    let background = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("SPEC-HAL-359 text background"),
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
    let render = renderer
        .encode_compiled_target_for_test(
            &compiled,
            surface_id,
            &output.create_view(&wgpu::TextureViewDescriptor::default()),
            &background.create_view(&wgpu::TextureViewDescriptor::default()),
            (width, height),
        )
        .expect("encode SPEC-HAL-359 scene");

    let unpadded_bytes_per_row = width * 4;
    let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
        * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("SPEC-HAL-359 readback"),
        size: u64::from(padded_bytes_per_row * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut copy = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("SPEC-HAL-359 copy"),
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
        "SPEC-HAL-359 readback failed"
    );

    let mapped = slice.get_mapped_range();
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for row in 0..height as usize {
        let start = row * padded_bytes_per_row as usize;
        let end = start + unpadded_bytes_per_row as usize;
        for pixel in mapped[start..end].chunks_exact(4) {
            match gpu.format {
                wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
                    rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
                }
                wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => {
                    rgba.extend_from_slice(pixel);
                }
                format => panic!("unsupported SPEC-HAL-359 target format {format:?}"),
            }
        }
    }
    drop(mapped);
    readback.unmap();
    rgba
}

fn push_full_rect(builder: &mut SceneBuilder, color: Color, z_index: u32) {
    builder.push_rect(
        RectF::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32),
        color,
        z_index,
        None,
    );
}

fn push_probe_text(builder: &mut SceneBuilder, z_index: u32) {
    builder.push_text_probe(
        Point::new(12.0, 40.0),
        "HALCYON".to_string(),
        28.0,
        Color::WHITE,
        z_index,
        None,
    );
}

fn push_full_path(builder: &mut SceneBuilder, color: Color, z_index: u32) {
    let mut path = Path::new();
    path.move_to(0.0, 0.0);
    path.line_to(WIDTH as f32, 0.0);
    path.line_to(WIDTH as f32, HEIGHT as f32);
    path.line_to(0.0, HEIGHT as f32);
    path.close();
    builder.push_path(path, color, z_index, None);
}

#[test]
fn strict_z_orders_text_and_opaque_shapes_in_main_and_overlay_scopes() {
    let Some((mut renderer, compositor, surface_id)) = setup() else {
        return;
    };
    let red = Color::from_hex(0xD03030);

    let mut reference = base_scene();
    push_full_rect(&mut reference, red, 20);
    let red_reference = render_scene(&mut renderer, &compositor, surface_id, reference.build());

    let mut text_under = base_scene();
    push_probe_text(&mut text_under, 10);
    push_full_rect(&mut text_under, red, 20);
    assert_eq!(
        render_scene(&mut renderer, &compositor, surface_id, text_under.build()),
        red_reference,
        "higher-Z opaque shape must cover earlier text"
    );

    let mut text_over = base_scene();
    push_full_rect(&mut text_over, red, 10);
    push_probe_text(&mut text_over, 20);
    let text_over_pixels = render_scene(&mut renderer, &compositor, surface_id, text_over.build());
    assert!(
        text_over_pixels
            .chunks_exact(4)
            .zip(red_reference.chunks_exact(4))
            .filter(|(actual, expected)| actual != expected)
            .count()
            > 8,
        "higher-Z text must remain visibly above the opaque shape"
    );

    let mut overlay_reference = base_scene();
    push_full_rect(&mut overlay_reference, red, LAYER_OVERLAY + 20);
    let overlay_red = render_scene(
        &mut renderer,
        &compositor,
        surface_id,
        overlay_reference.build(),
    );

    let mut overlay_text_under = base_scene();
    push_probe_text(&mut overlay_text_under, LAYER_OVERLAY + 10);
    push_full_rect(&mut overlay_text_under, red, LAYER_OVERLAY + 20);
    assert_eq!(
        render_scene(
            &mut renderer,
            &compositor,
            surface_id,
            overlay_text_under.build()
        ),
        overlay_red,
        "overlay scope must not retain the old main-only text exception"
    );

    let mut overlay_text_over = base_scene();
    push_full_rect(&mut overlay_text_over, red, LAYER_OVERLAY + 10);
    push_probe_text(&mut overlay_text_over, LAYER_OVERLAY + 20);
    assert_ne!(
        render_scene(
            &mut renderer,
            &compositor,
            surface_id,
            overlay_text_over.build()
        ),
        overlay_red,
        "higher-Z overlay text must be visible"
    );
}

#[test]
fn strict_z_preserves_rect_and_image_ordering_controls() {
    let Some((mut renderer, compositor, surface_id)) = setup() else {
        return;
    };
    renderer.register_image_rgba8_srgb(IMAGE_ID, 1, 1, &[0, 255, 0, 255]);
    let red = Color::from_hex(0xD03030);
    let blue = Color::from_hex(0x2050D0);
    let full = RectF::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32);

    let mut red_scene = base_scene();
    push_full_rect(&mut red_scene, red, 20);
    let red_reference = render_scene(&mut renderer, &compositor, surface_id, red_scene.build());

    let mut blue_scene = base_scene();
    push_full_rect(&mut blue_scene, blue, 20);
    let blue_reference = render_scene(&mut renderer, &compositor, surface_id, blue_scene.build());

    let mut rects = base_scene();
    push_full_rect(&mut rects, blue, 10);
    push_full_rect(&mut rects, red, 20);
    assert_eq!(
        render_scene(&mut renderer, &compositor, surface_id, rects.build()),
        red_reference,
        "existing rect/rect strict-Z order must remain unchanged"
    );

    let mut reverse_rects = base_scene();
    push_full_rect(&mut reverse_rects, red, 10);
    push_full_rect(&mut reverse_rects, blue, 20);
    assert_eq!(
        render_scene(
            &mut renderer,
            &compositor,
            surface_id,
            reverse_rects.build()
        ),
        blue_reference,
        "rect/rect order must remain two-sided"
    );

    let mut image_scene = base_scene();
    image_scene.push_image(
        full,
        IMAGE_ID,
        RectF::new(0.0, 0.0, 1.0, 1.0),
        Color::WHITE,
        20,
        None,
    );
    let image_reference = render_scene(&mut renderer, &compositor, surface_id, image_scene.build());

    let mut image_under_rect = base_scene();
    image_under_rect.push_image(
        full,
        IMAGE_ID,
        RectF::new(0.0, 0.0, 1.0, 1.0),
        Color::WHITE,
        10,
        None,
    );
    push_full_rect(&mut image_under_rect, red, 20);
    assert_eq!(
        render_scene(
            &mut renderer,
            &compositor,
            surface_id,
            image_under_rect.build()
        ),
        red_reference,
        "higher-Z rect must cover an image"
    );

    let mut image_over_rect = base_scene();
    push_full_rect(&mut image_over_rect, red, 10);
    image_over_rect.push_image(
        full,
        IMAGE_ID,
        RectF::new(0.0, 0.0, 1.0, 1.0),
        Color::WHITE,
        20,
        None,
    );
    assert_eq!(
        render_scene(
            &mut renderer,
            &compositor,
            surface_id,
            image_over_rect.build()
        ),
        image_reference,
        "higher-Z image must cover a rect"
    );
}

#[test]
fn strict_z_orders_executable_paths_without_empty_path_index_drift() {
    let Some((mut renderer, compositor, surface_id)) = setup() else {
        return;
    };
    let red = Color::from_hex(0xD03030);
    let blue = Color::from_hex(0x2050D0);

    let mut red_reference = base_scene();
    push_full_rect(&mut red_reference, red, 20);
    let red_reference = render_scene(
        &mut renderer,
        &compositor,
        surface_id,
        red_reference.build(),
    );

    let mut path_reference = base_scene();
    path_reference.push_path(Path::new(), Color::WHITE, 5, None);
    push_full_path(&mut path_reference, blue, 20);
    let path_reference = render_scene(
        &mut renderer,
        &compositor,
        surface_id,
        path_reference.build(),
    );
    assert_ne!(
        path_reference, red_reference,
        "executable path reference must produce visible pixels"
    );

    let mut path_under_rect = base_scene();
    path_under_rect.push_path(Path::new(), Color::WHITE, 5, None);
    push_full_path(&mut path_under_rect, blue, 10);
    push_full_rect(&mut path_under_rect, red, 20);
    assert_eq!(
        render_scene(
            &mut renderer,
            &compositor,
            surface_id,
            path_under_rect.build()
        ),
        red_reference,
        "higher-Z rect must cover an executable path after an empty path"
    );

    let mut path_over_rect = base_scene();
    push_full_rect(&mut path_over_rect, red, 10);
    path_over_rect.push_path(Path::new(), Color::WHITE, 15, None);
    push_full_path(&mut path_over_rect, blue, 20);
    assert_eq!(
        render_scene(
            &mut renderer,
            &compositor,
            surface_id,
            path_over_rect.build()
        ),
        path_reference,
        "higher-Z executable path must cover a rect without empty-path index drift"
    );
}
