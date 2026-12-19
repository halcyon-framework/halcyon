use super::{read_compiled_surface, setup_with_size_and_scale};
use crate::{
    compositor::SceneKey,
    core::{
        math::RectF,
        paint::Color,
        scene::{RoundedCorners, SceneBuilder, SceneGraph},
    },
    renderer::{DrawPlanBuilder, mesh_cache::MeshCache},
};
use std::collections::{HashMap, HashSet};

#[test]
fn per_corner_ordinary_fill_outline_scissor_scroll_and_scalar_pixels_on_metal() {
    use crate::{
        core::paint::{PaintSink, RoundedCorners as PaintCorners},
        renderer::batcher::{PipelineId, PrimitiveData},
    };
    const W: u32 = 352;
    const H: u32 = 224;
    let tuples = [
        PaintCorners::new(12.0, 0.0, 12.0, 0.0),
        PaintCorners::new(0.0, 12.0, 0.0, 12.0),
        PaintCorners::new(0.0, 6.0, 16.0, 12.0),
        PaintCorners::uniform(0.0),
    ];
    for scale in [1.0, 2.0] {
        let (mut renderer, compositor, surface) = setup_with_size_and_scale(W, H, scale).expect("ordinary per-corner proof requires actual Metal");
        assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
        let mut scene = SceneBuilder::new();
        // Two different materials must remain visible through each tested
        // outline interior; a black eraser cannot satisfy these observations.
        for (x, y) in [(136.25, 64.25), (136.25, 176.25), (200.25, 176.25)] {
            scene.push_rect(RectF::new(x + 12.0, y + 12.0, 12.0, 12.0), Color::from_hex(0xFF0000).into(), 0, None);
            scene.push_rect(RectF::new(x + 24.0, y + 12.0, 12.0, 12.0), Color::from_hex(0x0000FF).into(), 0, None);
        }
        // Final shape origin is fractional (8.25, 8.25); scroll applies once.
        scene.begin_scroll((1.25, 1.5));
        for (column, corners) in tuples.into_iter().enumerate() {
            let x = 9.5 + column as f32 * 64.0;
            PaintSink::push_rounded_rect(&mut scene, RectF::new(x, 9.75, 48.0, 40.0), Color::WHITE, corners, 1, None);
            PaintSink::push_border_rounded_rect(&mut scene, RectF::new(x, 65.75, 48.0, 40.0), Color::WHITE, 2.0, corners, 2, None);
        }
        scene.end_scroll();
        scene.push_rounded_rect(RectF::new(8.25, 120.25, 48.0, 32.0), Color::WHITE.into(), 8.0, 3, None);
        PaintSink::push_rounded_rect(&mut scene, RectF::new(72.25, 120.25, 48.0, 32.0), Color::WHITE, PaintCorners::uniform(8.0), 3, None);
        for (x, color) in [(288.25, Color::from_hex(0x00FF00)), (308.25, Color::from_hex(0xFF0000))] {
            scene.begin_clip(RectF::new(x, 8.25, 18.0, 40.0), None);
            PaintSink::push_rounded_rect(&mut scene, RectF::new(x - 8.0, 4.25, 40.0, 50.0), color, PaintCorners::new(6.0, 0.0, 8.0, 0.0), 4, None);
            scene.end_clip();
        }
        PaintSink::push_rounded_rect(&mut scene, RectF::new(8.25, 176.25, 48.0, 32.0), Color::WHITE, PaintCorners::uniform(0.0), 5, None);
        PaintSink::push_rounded_rect(&mut scene, RectF::new(72.25, 176.25, 48.0, 32.0), Color::WHITE, tuples[0], 5, None);
        PaintSink::push_border_rounded_rect(&mut scene, RectF::new(136.25, 176.25, 48.0, 32.0), Color::WHITE, 2.0, PaintCorners::uniform(0.0), 6, None);
        PaintSink::push_border_rounded_rect(&mut scene, RectF::new(200.25, 176.25, 48.0, 32.0), Color::WHITE, 2.0, tuples[0], 6, None);
        let mut scene = scene.build();
        let mut zero_representations = 0;
        for node in &mut scene.root {
            match node {
                crate::core::scene::SceneNode::RoundedRectCorners(n) if n.rect.y == 176.25 => {
                    n.corners = PaintCorners::uniform(0.0);
                    zero_representations += 1;
                }
                crate::core::scene::SceneNode::BorderRectCorners(n) if n.rect.y == 176.25 => {
                    n.corners = PaintCorners::uniform(0.0);
                    zero_representations += 1;
                }
                _ => {}
            }
        }
        assert_eq!(zero_representations, 2, "direct valid new-node zero representations");
        scene.clear_color = Color::BLACK.into();
        let scenes = HashMap::from([(surface, scene)]);
        let plan = DrawPlanBuilder::new()
            .build_multi(&scenes, compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0)
            .unwrap();
        let source = &plan.surface_data[&surface];
        let sdf = source
            .primitives
            .iter()
            .filter(|primitive| matches!(primitive.data, PrimitiveData::SdfRect { .. }))
            .collect::<Vec<_>>();
        assert_eq!(sdf.len(), 10);
        assert!(sdf.iter().all(|primitive| primitive.key.pipeline == PipelineId::SdfRect));
        for (column, corners) in tuples.iter().enumerate().take(3) {
            for (z, y, width) in [(1, 8.25, 0.0), (2, 64.25, 2.0)] {
                let center = (8.25 + column as f32 * 64.0 + 24.0, y + 20.0);
                let occurrences = sdf
                    .iter()
                    .filter(|primitive| {
                        primitive.key.z_layer == z
                            && matches!(primitive.data,
                    PrimitiveData::SdfRect { rect_center, rect_half_size, border_width, .. }
                        if rect_center == center && rect_half_size == (24.0, 20.0) && border_width == width)
                    })
                    .collect::<Vec<_>>();
                assert_eq!(occurrences.len(), 1, "one concrete family/geometry/Z/width occurrence");
                let PrimitiveData::SdfRect {
                    radii,
                    fill_color,
                    border_color,
                    ..
                } = occurrences[0].data
                else {
                    panic!()
                };
                assert_eq!(radii, corners.to_array(), "column {column}, Z {z}, border width {width}");
                assert_eq!((fill_color.a, border_color.a), if z == 1 { (1.0, 0.0) } else { (0.0, 1.0) });
            }
        }
        for x in [8.25, 72.25] {
            let occurrences = sdf
                .iter()
                .filter(|primitive| {
                    primitive.key.z_layer == 3
                        && matches!(primitive.data,
                PrimitiveData::SdfRect { rect_center, rect_half_size, border_width, .. }
                    if rect_center == (x + 24.0, 136.25) && rect_half_size == (24.0, 16.0) && border_width == 0.0)
                })
                .collect::<Vec<_>>();
            assert_eq!(occurrences.len(), 1);
            assert!(matches!(occurrences[0].data, PrimitiveData::SdfRect { radii, .. } if radii == [8.0; 4]));
        }
        let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("ordinary four-corner fill/outline");
        let rgba = read_compiled_surface(&renderer, &compiled, surface).expect("ordinary Encode/Execute and mapped readback");
        let physical_width = (W as f32 * scale) as usize;
        let pixel = |x: f32, y: f32| -> [u8; 4] {
            let offset = (((y * scale).floor() as usize * physical_width) + (x * scale).floor() as usize) * 4;
            rgba[offset..offset + 4].try_into().unwrap()
        };
        let white = |x, y| assert_eq!(pixel(x, y), [255, 255, 255, 255], "DPR {scale}, white at {x},{y}");
        let black = |x, y| assert_eq!(pixel(x, y), [0, 0, 0, 255], "DPR {scale}, exterior/interior at {x},{y}");
        for y in [8.25, 64.25] {
            black(9.0, y + 0.75); // left exterior is rounded
            white(55.0, y + 0.75); // left segment's right join is square
            white(73.0, y + 0.75); // right segment's left join is square
            black(119.0, y + 0.75); // right exterior is rounded
            white(201.0, y + 0.75); // zero-corner scalar fast path
        }
        for x in [8.25, 72.25, 136.25, 200.25] {
            white(x + 24.0, 9.0);
            if x != 136.25 {
                black(x + 24.0, 84.25);
            }
            white(x + 0.75, 84.25);
            white(x + 24.0, 65.0);
        }
        // Four independent corner profiles, not total ink. Larger radii remove
        // strictly more of these observed exterior-corner pixels.
        let mut outside = [0; 4];
        for iy in 0..10 {
            for ix in 0..10 {
                let d = 0.25 + ix as f32 / scale;
                let e = 0.25 + iy as f32 / scale;
                for (corner, (x, y)) in [(136.25 + d, 8.25 + e), (184.25 - d, 8.25 + e), (184.25 - d, 48.25 - e), (136.25 + d, 48.25 - e)]
                    .into_iter()
                    .enumerate()
                {
                    outside[corner] += usize::from(pixel(x, y)[0] < 128);
                }
            }
        }
        assert_eq!(outside[0], 0, "top-left square payload slot");
        assert!(
            outside[0] < outside[1] && outside[1] < outside[2] && outside[2] < outside[3],
            "DPR {scale}: four-distinct [tl,tr,br,bl] exterior profiles {outside:?}"
        );
        white(137.0, 9.0);
        black(183.0, 47.0);
        black(137.0, 47.0);
        // Independent four-distinct OUTLINE observations. In particular the
        // bottom-right radius12 and bottom-left radius16 have opposite results
        // at these two exterior/inside-ring pairs, even if fills stay correct.
        white(137.0, 65.0);
        black(183.0, 65.0);
        white(182.0, 67.0);
        white(179.5, 100.0);
        black(178.5, 98.5);
        black(140.0, 100.0);
        white(141.5, 98.5);
        assert_eq!(pixel(152.25, 84.25), [255, 0, 0, 255]);
        assert_eq!(pixel(168.25, 84.25), [0, 0, 255, 255]);
        black(9.0, 121.0);
        white(32.0, 121.0);
        for y in 0..32 * scale as u32 {
            for x in 0..48 * scale as u32 {
                let logical_x = 8.25 + x as f32 / scale;
                let logical_y = 120.25 + y as f32 / scale;
                assert_eq!(pixel(logical_x, logical_y), pixel(logical_x + 64.0, logical_y), "uniform scalar/paint compatibility");
            }
        }
        assert_eq!(pixel(296.0, 25.0), [0, 255, 0, 255]);
        assert_eq!(pixel(316.0, 25.0), [255, 0, 0, 255]);
        for x in [286.0, 307.0, 330.0] {
            black(x, 25.0);
        }
        let dpr = scale as i32;
        for y in -2 * dpr..34 * dpr {
            for x in -2 * dpr..50 * dpr {
                let dy = 176.25 + y as f32 / scale;
                let dx = x as f32 / scale;
                assert_eq!(pixel(8.25 + dx, dy), pixel(72.25 + dx, dy), "DPR {scale}: fractional zero fill cross-representation pixels");
                assert_eq!(pixel(136.25 + dx, dy), pixel(200.25 + dx, dy), "DPR {scale}: fractional zero outline cross-representation pixels");
            }
        }
        white(96.25, 192.25);
        for x in [136.25, 200.25] {
            assert_eq!(pixel(x + 16.0, 192.25), [255, 0, 0, 255]);
            assert_eq!(pixel(x + 32.0, 192.25), [0, 0, 255, 255]);
        }
        white(201.25, 192.25);
        println!(
            "Metal DPR {scale}: per-corner square joins/exteriors, four slots {outside:?}, transparent outline, fractional scroll, isolated neighbors and uniform pixels observed"
        );
    }
}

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
    let plan = DrawPlanBuilder::new()
        .build_multi(&scenes, compositor.snapshot_multi(), &mut MeshCache::new(), |id| if id == second { 2.0 } else { 1.0 }, 0)
        .unwrap();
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
