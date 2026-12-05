use super::{read_compiled_surface, setup_with_size_and_scale};
use crate::{
    compositor::SceneKey,
    core::{
        math::RectF,
        paint::{Color, ColorStop, GradientDef, GradientKind, LAYER_OVERLAY, PaintSink, PathGradient, PathGradientError, SurfaceGradient},
        scene::{SceneBuilder, SceneGraph},
        scene_identity::SceneNodeKey,
    },
    renderer::{
        DrawPlanBuilder,
        mesh_cache::MeshCache,
        path::{Path, StrokeParams},
    },
};
use std::collections::HashMap;

const RED: Color = Color::from_linear(1.0, 0.0, 0.0, 1.0);
const BLUE: Color = Color::from_linear(0.0, 0.0, 1.0, 1.0);
const GREEN: Color = Color::from_linear(0.0, 1.0, 0.0, 1.0);
const BASE: Color = Color::from_linear(0.0, 0.25, 0.0, 1.0);
const TRANSLUCENT_BLUE: Color = Color::from_linear(0.0, 0.0, 1.0, 0.25);

fn linear(stops: &[(f32, Color)]) -> SurfaceGradient {
    SurfaceGradient::new(GradientDef {
        kind:  GradientKind::Linear,
        p0:    (0.0, 0.0),
        p1:    (1.0, 0.0),
        stops: stops.iter().map(|&(offset, color)| ColorStop { offset, color }).collect(),
    })
    .unwrap()
}

fn line(y: f32) -> Path {
    let mut path = Path::new();
    path.move_to(8.0, y);
    path.line_to(88.0, y);
    path
}

fn material(x: f32, stops: &[(f32, Color)]) -> PathGradient {
    PathGradient::new(RectF::new(x, 0.0, 48.0, 40.0), linear(stops)).unwrap()
}

fn scene(top: Option<PathGradient>, bottom: Option<PathGradient>) -> SceneGraph {
    let stroke = StrokeParams {
        width: 6.0,
        ..StrokeParams::default()
    };
    let mut scene = SceneBuilder::new();
    let mut content = SceneBuilder::new();
    content.begin_clip(RectF::new(5.0, 0.0, 71.0, 60.0), None);
    content.begin_scroll((8.0, 0.0));
    let sink: &mut dyn PaintSink = &mut content;
    let key = Some(SceneNodeKey::new(401));
    if let Some(gradient) = top {
        sink.push_gradient_stroked_path(line(15.0), stroke, gradient, 2, key).unwrap();
    } else {
        sink.push_stroked_path(line(15.0), stroke, TRANSLUCENT_BLUE, 2, key);
    }
    sink.push_stroked_path(line(30.0), stroke, RED, 2, None);
    if let Some(gradient) = bottom {
        sink.push_gradient_stroked_path(line(45.0), stroke, gradient, LAYER_OVERLAY, None).unwrap();
    } else {
        sink.push_stroked_path(line(45.0), stroke, BLUE, LAYER_OVERLAY, None);
    }
    sink.end_scroll();
    sink.end_clip();
    scene.push_retained_fragment(content.build().root.into());
    scene.push_rect(RectF::new(35.0, 12.0, 2.0, 6.0), GREEN.into(), 3, None);
    let mut result = scene.build();
    result.clear_color = BASE.into();
    result
}

fn sample(bytes: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
    bytes[(y * width + x) * 4..][..4].try_into().unwrap()
}

#[test]
fn r004_gradient_stroke_retained_material_and_gpu_pixels() {
    let (mut renderer, mut compositor, main) = setup_with_size_and_scale(96, 64, 1.0).expect("Metal");
    assert_eq!(renderer.gpu_resources().adapter.get_info().backend, wgpu::Backend::Metal);
    let other = compositor.create_surface(1, RectF::new(0.0, 0.0, 96.0, 64.0), SceneKey::BASE);
    renderer.register_headless_render_target(other, (192, 128), 2.0).unwrap();
    let constant = [(0.0, TRANSLUCENT_BLUE), (1.0, TRANSLUCENT_BLUE)];
    let colors = [(0.0, RED), (0.5, TRANSLUCENT_BLUE), (1.0, Color::WHITE)];
    let other_color = [(0.0, GREEN), (1.0, GREEN)];
    let build = |a, b| {
        DrawPlanBuilder::new()
            .build_multi(
                &HashMap::from([(main, a), (other, b)]),
                compositor.snapshot_multi(),
                &mut MeshCache::new(),
                |id| if id == main { 1.0 } else { 2.0 },
                0,
            )
            .unwrap()
    };
    let plain = renderer
        .compile_multi(&build(scene(None, None), scene(None, None)))
        .unwrap()
        .expect_ready("solid frame");
    let solid = read_compiled_surface(&renderer, &plain, main).unwrap();
    let prepared = renderer
        .compile_multi(&build(scene(Some(material(24.0, &constant)), None), scene(Some(material(24.0, &other_color)), Some(material(0.0, &other_color)))))
        .unwrap()
        .expect_ready("constant gradients");
    assert_eq!(solid, read_compiled_surface(&renderer, &prepared, main).unwrap(), "constant translucent linear gradient matches the solid path byte for byte");
    let second = read_compiled_surface(&renderer, &prepared, other).unwrap();
    assert_eq!(sample(&second, 192, 42, 30), [0, 255, 0, 255]);
    assert_eq!(sample(&second, 192, 42, 60), [255, 0, 0, 255]);
    assert_eq!(sample(&second, 192, 42, 90), [0, 255, 0, 255]);

    let mut prior_mesh = None;
    let mut captures = Vec::new();
    for x in [24.0, 40.0] {
        let current = renderer
            .compile_multi(&build(scene(Some(material(x, &colors)), Some(material(0.0, &other_color))), scene(None, None)))
            .unwrap()
            .expect_ready("current path materials");
        let draw = &current.surface_data[&main].frame_batches.paths[0];
        assert_eq!(draw.gradient.as_ref().unwrap().mapping_rect().x, x);
        assert_eq!(draw.transform[2], -8.0);
        if let Some((vertices, indices)) = &prior_mesh {
            assert_eq!(&draw.mesh.vertices, vertices);
            assert_eq!(&draw.mesh.indices, indices);
        } else {
            prior_mesh = Some((draw.mesh.vertices.clone(), draw.mesh.indices.clone()));
        }
        let pixels = read_compiled_surface(&renderer, &current, main).unwrap();
        assert_eq!(sample(&pixels, 96, 8, 15), [255, 0, 0, 255], "left endpoint");
        assert_eq!(sample(&pixels, 96, 35, 15), [0, 255, 0, 255], "later rect covers the path");
        assert_eq!(sample(&pixels, 96, 76, 15), sample(&pixels, 96, 90, 4), "rectangular clip");
        assert_eq!(sample(&pixels, 96, 4, 15), sample(&pixels, 96, 90, 4), "clip before first stop");
        assert_eq!(sample(&pixels, 96, 22, 25), sample(&pixels, 96, 90, 4), "no paint outside the stroke");
        let solid_again = read_compiled_surface(&renderer, &current, other).unwrap();
        assert_eq!(sample(&solid_again, 192, 42, 30), sample(&solid, 96, 21, 15), "solid selection on second target");
        captures.push(pixels);
    }
    assert_eq!(sample(&captures[0], 96, 73, 15), [255, 255, 255, 255], "right endpoint");
    let u = 2.0 * (27.5_f64 + 8.0 - 24.0) / 48.0;
    let base_green = super::frost_decode(f64::from(sample(&solid, 96, 90, 4)[1]) / 255.0);
    let expected = [1.0 - u, base_green * (0.75 * u), 0.25 * u].map(|channel| (255.0 * super::frost_encode(channel)).round() as u8);
    let mixed = sample(&captures[0], 96, 27, 15);
    assert!(
        mixed[..3].iter().zip(expected).all(|(&actual, expected)| actual.abs_diff(expected) <= 1),
        "linear premultiplied interpolation over the quantized known background: {mixed:?} vs {expected:?}"
    );
    assert_eq!(sample(&captures[1], 96, 27, 15), [255, 0, 0, 255], "only the moving material changed");
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/evidence/r004-gradient/{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    for (name, bytes) in [("solid", &solid), ("gradient", &captures[0]), ("moved", &captures[1]), ("second-dpr2", &second)] {
        std::fs::write(output.join(format!("{name}.rgba")), bytes).unwrap();
    }
    println!("R004 Metal RGBA {}, mixed pixel {mixed:?}, exact constant, two targets and moved mapping", output.display());
}

#[test]
fn r004_gradient_stroke_refuses_invalid_mapping_axis_and_mesh() {
    let valid = linear(&[(0.0, RED), (1.0, BLUE)]);
    let rect = RectF::new(0.0, 0.0, 10.0, 10.0);
    let mut modified = valid.definition().clone();
    modified.kind = GradientKind::Radial;
    assert_eq!(PathGradient::new(rect, SurfaceGradient::new(modified.clone()).unwrap()), Err(PathGradientError::UnsupportedGradient));
    modified.kind = GradientKind::Linear;
    modified.p1 = (0.005, 0.0);
    assert_eq!(PathGradient::new(rect, SurfaceGradient::new(modified).unwrap()), Err(PathGradientError::InvalidAxis));
    assert_eq!(PathGradient::new(RectF::new(f32::MAX, 0.0, f32::MAX, 1.0), valid.clone()), Err(PathGradientError::InvalidMappingRect));
    assert_eq!(PathGradient::new(RectF::new(1.0e25, 0.0, 1.0, 1.0), valid.clone()), Err(PathGradientError::InvalidMappingRect));
    let mut builder = SceneBuilder::new();
    assert_eq!(
        builder.push_gradient_stroked_path(Path::new(), StrokeParams::default(), PathGradient::new(rect, valid).unwrap(), 0, None),
        Err(PathGradientError::StrokeUnavailable)
    );
    assert!(builder.build().root.is_empty());
}
