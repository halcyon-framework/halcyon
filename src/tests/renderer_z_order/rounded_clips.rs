use super::{read_compiled_surface, setup_with_size_and_scale};
use crate::compositor::SceneKey;
use crate::core::math::RectF;
use crate::core::paint::Color;
use crate::core::scene::{RoundedCorners, SceneBuilder, SceneGraph};
use crate::renderer::DrawPlanBuilder;
use crate::renderer::mesh_cache::MeshCache;
use std::collections::{HashMap, HashSet};

const IMAGE: u64 = 20_001;
const WIDTH: u32 = 96;
const HEIGHT: u32 = 100;

fn clip_grid() -> SceneGraph {
    let mut scene = SceneBuilder::new();
    scene.push_rect(RectF::new(0.0, 0.0, 4.0, 4.0), Color::WHITE.into(), 0, None);
    for row in 0..9 {
        for column in 0..8 {
            let rect = RectF::new((2 + column * 10) as f32, (8 + row * 10) as f32, 8.0, 8.0);
            scene.begin_clip(rect, Some(RoundedCorners::uniform(4.0)));
            if column % 2 == 0 {
                scene.push_rect(rect, Color::from_hex(0xFF0000).into(), 0, None);
            } else {
                scene.push_image(rect, IMAGE, RectF::new(0.0, 0.0, 1.0, 1.0), Color::WHITE.into(), 1, None);
            }
            scene.end_clip();
        }
    }
    let mut scene = scene.build();
    scene.clear_color = Color::BLACK.into();
    scene
}

#[test]
fn complete_rounded_clip_bindings_past_initial_capacity_on_two_metal_targets() {
    let (mut renderer, mut compositor, first) = setup_with_size_and_scale(WIDTH, HEIGHT, 1.0).unwrap();
    assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
    let second = compositor.create_surface(1, RectF::new(0.0, 0.0, 112.0, 104.0), SceneKey::BASE);
    renderer.register_headless_render_target(second, (224, 208), 2.0).unwrap();
    renderer.register_image_rgba8_srgb(IMAGE, 1, 1, &[0, 255, 0, 255]);
    let scenes = HashMap::from([(first, clip_grid()), (second, clip_grid())]);
    let plan = DrawPlanBuilder::new().build_multi(
        &scenes, compositor.snapshot_multi(), &mut MeshCache::new(),
        |id| if id == second { 2.0 } else { 1.0 }, 0,
    ).unwrap();
    let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("full clip slab");
    let first_offsets = &compiled.surface_compiled_data(first).unwrap().rounded_clip_offsets;
    let second_offsets = &compiled.surface_compiled_data(second).unwrap().rounded_clip_offsets;
    assert_eq!(first_offsets.len(), 73);
    assert_eq!(second_offsets.len(), 73);
    assert_eq!(first_offsets.keys().collect::<HashSet<_>>(), second_offsets.keys().collect());
    let offsets: HashSet<_> = first_offsets.values().chain(second_offsets.values()).collect();
    assert_eq!(offsets.len(), 146);
    let align = renderer.gpu_resources().device.limits().min_uniform_buffer_offset_alignment;
    assert!(offsets.iter().all(|&&offset| offset % align == 0));

    for (surface, width, scale) in [(first, WIDTH, 1), (second, 224, 2)] {
        let rgba = read_compiled_surface(&renderer, &compiled, surface).unwrap();
        let pixel = |x, y| {
            let start = ((width * y * scale + x * scale) * 4) as usize;
            &rgba[start..start + 4]
        };
        assert_eq!(pixel(1, 1), [255, 255, 255, 255]);
        assert_eq!(pixel(66, 92), [255, 0, 0, 255]);
        assert_eq!(pixel(76, 92), [0, 255, 0, 255]);
        assert_eq!(pixel(62, 88), [0, 0, 0, 255]);
        assert_eq!(pixel(72, 88), [0, 0, 0, 255]);
    }
    println!("Rounded clip slab resolved 146 aligned offsets and drew late Rect/Image clips on both Metal targets");
}
