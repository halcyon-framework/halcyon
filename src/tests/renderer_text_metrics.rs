#![cfg(target_os = "macos")]

use std::collections::HashMap;

use crate::compositor::{Compositor, MultiSurfaceContract, SceneKey, SurfaceId};
use crate::core::math::{Point, RectF};
use crate::core::paint::Color;
use crate::core::scene::{SceneBuilder, SceneGraph};
use crate::renderer::draw_plan::DrawPlan;
use crate::renderer::draw_plan_builder::DrawPlanBuilder;
use crate::renderer::mesh_cache::MeshCache;
use crate::renderer::wgpu_renderer::WgpuRenderer;

const WIDTH: u32 = 160;
const HEIGHT: u32 = 90;

#[test]
fn application_font_admission_is_transactional() {
    use crate::core::{paragraph::TextStyle, text_engine::{TextEngine, TextInputError}};
    use crate::platform::font_manager::FontAsset;
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("actual Metal renderer required for admission proof");
    assert_eq!(renderer.gpu_resources().adapter.get_info().backend, wgpu::Backend::Metal);
    let before = renderer.font_face_catalog();
    let installed = renderer.text_engine_mut().font_face_catalog().expect("installed default catalog");
    let default = renderer.text_engine_mut().shape("default binding", 14.0).binding.unwrap();
    let ids = |catalog: &crate::platform::font_manager::FontFaceCatalog| {
        let mut ids: Vec<_> = catalog.faces().map(|face| face.binding.font_id()).collect();
        ids.sort_unstable();
        ids
    };
    let mut candidate = super::retained_value_updates::ui_typography_font_assets().remove(0);
    candidate.family_name = "Application admission transaction witness".into();
    assert!(before.find(&candidate.family_name, candidate.weight, candidate.italic).is_none());
    let invalid = FontAsset { data: std::sync::Arc::new(Vec::new()), ..candidate.clone() };
    assert_eq!(renderer.admit_font_assets(&[candidate.clone(), invalid]), Err(TextInputError::FontUnavailable));
    let after = renderer.font_face_catalog();
    assert_eq!(ids(&after), ids(&before), "do not compare freshly rebuilt Arc identity");
    assert!(after.find(&candidate.family_name, candidate.weight, candidate.italic).is_none());
    assert!(installed.same_generation(&renderer.text_engine_mut().font_face_catalog().unwrap()));
    assert_eq!(renderer.text_engine_mut().shape("default binding", 14.0).binding.unwrap(), default);

    renderer.admit_font_assets(&[candidate.clone()]).unwrap();
    let face = renderer.font_face_catalog()
        .find(&candidate.family_name, candidate.weight, candidate.italic).expect("new alias admitted");
    assert!(!ids(&before).contains(&face.font_id));
    let style = TextStyle::default().with_family(candidate.family_name.clone()).with_weight(candidate.weight);
    let run = renderer.text_engine_mut().shape_styled("Application font", Some(&style), 14.0).unwrap();
    assert!(!run.glyphs.is_empty());
    assert!(run.width > 0.0);
    assert_eq!(run.binding.unwrap().face().font_id(), face.font_id);
    assert_eq!(renderer.text_engine_mut().shape("default binding", 14.0).binding.unwrap(), default);
}

#[test]
fn ui_typography_metrics_match_bound_shaping() {
    use crate::core::paragraph::TextStyle;
    use crate::core::text_engine::TextEngine;
    use crate::platform::font_manager::FontWeight;
    use crate::platform::font_manager_text_engine::FontManagerTextEngine;
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("headless adapter required for typography metrics");
    let assets = super::retained_value_updates::ui_typography_font_assets();
    renderer.admit_font_assets(&assets).unwrap();
    let catalog = renderer.font_face_catalog();
    let default_id = renderer
        .text_engine_mut()
        .shape("default", 16.0)
        .binding
        .unwrap()
        .face()
        .font_id();
    let mut ui = FontManagerTextEngine::with_face_catalog(catalog, default_id).unwrap();
    for scale in [1.0, 1.25, 2.0] {
        renderer.text_engine_mut().set_scale(scale);
        ui.set_scale(scale);
        for weight in [FontWeight::Regular, FontWeight::Bold] {
            let style = TextStyle::default()
                .with_family(assets[0].family_name.clone())
                .with_size(24.0)
                .with_weight(weight)
                .with_cluster_gap(2.25)
                .unwrap();
            for text in ["AV office", "Привет e\u{301}", "ffi  AV"] {
                let a = ui.shape_styled(text, Some(&style), 13.0).unwrap();
                let b = renderer
                    .text_engine_mut()
                    .shape_styled(text, Some(&style), 13.0)
                    .unwrap();
                assert_eq!(a.binding, b.binding);
                assert_eq!(a.clusters.len(), b.clusters.len());
                assert!((a.width - b.width).abs() < 0.002);
                for (a, b) in a.glyphs.iter().zip(&b.glyphs) {
                    assert_eq!(a.id, b.id);
                    assert!((a.x - b.x).abs() < 0.002);
                }
                let (compiled, keys) = renderer
                    .text_engine_mut()
                    .shape_bound_with_keys(text, b.font_size, b.binding.as_ref().unwrap())
                    .unwrap();
                assert_eq!(compiled.width, b.width);
                assert!(
                    keys.iter()
                        .all(|key| key.font_id == b.binding.as_ref().unwrap().face().font_id())
                );
                for key in keys {
                    assert!(
                        renderer
                            .text_engine_mut()
                            .rasterize_bound_glyph(&key, scale)
                            .is_some(),
                        "matching backend bytes must realize each supported glyph"
                    );
                }
            }
        }
    }
}

fn text_scene() -> SceneGraph {
    let mut builder = SceneBuilder::new();
    builder.push_rect(
        RectF::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32),
        Color::BLACK.into(),
        0,
        None,
    );
    builder.push_text_probe(
        Point::new(8.0, 20.0),
        "unchanged renderer text".to_string(),
        11.0,
        Color::WHITE.into(),
        1,
        None,
    );
    builder.build()
}

fn draw_plan(renderer: &mut WgpuRenderer) -> DrawPlan<MultiSurfaceContract> {
    let viewport = RectF::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32);
    let mut compositor = Compositor::new(viewport);
    let surface_id: SurfaceId = compositor.create_surface(0, viewport, SceneKey::BASE);
    renderer
        .register_headless_render_target(surface_id, (WIDTH, HEIGHT), 1.0)
        .expect("register headless text target");

    let mut scenes = HashMap::new();
    scenes.insert(surface_id, text_scene());
    DrawPlanBuilder::new()
        .build_multi(
            &scenes,
            compositor.snapshot_multi(),
            &mut MeshCache::new(),
            |_| 1.0,
            0,
        )
        .expect("scene must satisfy DrawPlan Build admission")
}

#[test]
fn repeated_renderer_compile_reuses_native_font_metrics_across_frames() {
    let Some(mut renderer) = pollster::block_on(WgpuRenderer::new_headless()) else {
        return;
    };
    let plan = draw_plan(&mut renderer);

    assert_eq!(
        renderer
            .text_engine_mut()
            .backend()
            .font_metrics_call_count_for_test(),
        0
    );
    assert!(
        renderer
            .compile_multi(&plan)
            .expect("first compile")
            .is_ready()
    );
    assert_eq!(
        renderer
            .text_engine_mut()
            .backend()
            .font_metrics_call_count_for_test(),
        1,
        "one exact metrics entry must serve shaping and renderer quad construction"
    );

    assert!(
        renderer
            .compile_multi(&plan)
            .expect("second compile")
            .is_ready()
    );
    assert_eq!(
        renderer
            .text_engine_mut()
            .backend()
            .font_metrics_call_count_for_test(),
        1,
        "an unchanged renderer frame must not reconstruct a native font"
    );
}

#[test]
fn native_text_baselines_preserve_offsets_and_warm_metal_coverage() {
    use crate::core::paint::PaintSink;
    use crate::core::text_engine::TextEngine;
    use super::renderer_z_order::{read_compiled_surface, setup_with_size_and_scale};

    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/evidence/text-baseline");
    std::fs::create_dir_all(&output).unwrap();
    let mut evidence = Vec::new();
    for scale in [1.0_f32, 1.25, 2.0] {
        let (mut renderer, compositor, surface) =
            setup_with_size_and_scale(480, 100, scale).expect("actual native Metal required");
        assert_eq!(renderer.gpu_resources().adapter.get_info().backend, wgpu::Backend::Metal);
        renderer.text_engine_mut().set_scale(scale);
        let source = "HHxxgypx\u{301}\u{323}";
        let mut builder = SceneBuilder::with_scale_factor(scale);
        builder.push_rect(RectF::new(0.0, 0.0, 480.0, 100.0), Color::WHITE.into(), 0, None);
        let mut expected = Vec::new();
        for (font_size, top) in [(13.0, 8.375), (14.0, 40.625)] {
            let run = renderer.text_engine_mut().shape(source, font_size);
            let metrics = renderer.text_engine_mut().font_metrics(font_size);
            let (_, keys) = renderer.text_engine_mut().shape_bound_with_keys(
                source, font_size, run.binding.as_ref().unwrap(),
            ).unwrap();
            for (glyph, key) in run.glyphs.iter().zip(keys) {
                let bitmap = renderer.text_engine_mut().rasterize_bound_glyph(&key, scale).unwrap();
                if bitmap.metrics.width == 0 || bitmap.metrics.height == 0 {
                    continue;
                }
                expected.push((glyph.clone(), bitmap.metrics.bearing_y, top, metrics.ascent));
            }
            PaintSink::push_text_with_backgrounds(
                &mut builder, &run, 12.0, top, Color::BLACK.into(), Vec::new(), 1, None,
            );
        }
        let scenes = HashMap::from([(surface, builder.build())]);
        let plan = DrawPlanBuilder::new().build_multi(
            &scenes, compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0,
        ).unwrap();
        let mut previous = None;
        for warm in [false, true] {
            let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("actual native text");
            assert!(compiled.text_realization(surface).unwrap().outcome().is_complete());
            let quads = &compiled.surface_compiled_data(surface).unwrap().text_quads;
            assert_eq!(quads.len(), expected.len());
            for (quad, (glyph, bearing_y, top, ascent)) in quads.iter().zip(&expected) {
                let baseline = ((top + ascent) * scale).round();
                let placed = quad.pos.y * scale + bearing_y / 2.0 - glyph.y * scale;
                assert!((placed - baseline).abs() < 0.0001, "{scale}x glyph {}: {placed} vs {baseline}", glyph.id);
            }
            let pixels = read_compiled_surface(&renderer, &compiled, surface).unwrap();
            assert!(pixels.chunks_exact(4).filter(|pixel| pixel[..3].iter().any(|v| *v < 220)).count() > 100);
            if let Some(previous) = &previous {
                assert_eq!(&pixels, previous, "warm atlas preserves exact native pixels");
            }
            std::fs::write(output.join(format!("native-{scale}-{warm}.rgba")), &pixels).unwrap();
            evidence.push(serde_json::json!({"source":source,"scale":scale,"warm":warm,"glyphs":quads.len(),
                "physical_width":(480.0*scale) as u32,"physical_height":(100.0*scale) as u32,
                "baselines":expected.iter().map(|(g,b,t,a)|serde_json::json!({"glyph":g.id,"shaped_y":g.y,
                    "bearing_y":b,"source_baseline":(t+a)*scale,"placed_baseline":((t+a)*scale).round()})).collect::<Vec<_>>()}));
            previous = Some(pixels);
        }
    }
    std::fs::write(output.join("native-baselines.json"), serde_json::to_vec_pretty(&evidence).unwrap()).unwrap();
}

#[test]
fn grayscale_text_coverage_preserves_neutral_source_over_gamma_and_intrinsic_backgrounds() {
    use super::renderer_z_order::{read_compiled_surface, setup_with_size_and_scale};
    use crate::core::paint::{PaintSink, TextBackgroundSpan};
    use crate::core::text_engine::TextEngine;

    fn decode(encoded: u8) -> f64 {
        let value = f64::from(encoded) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    }

    // Both independent GPU readbacks are quantized sRGB. Allow one encoded
    // step per read, then compare their intervals in linear light. The known
    // background is the actual already-quantized destination, not its input.
    fn quantized_interval(encoded: u8) -> (f64, f64) {
        (decode(encoded.saturating_sub(1)), decode(encoded.saturating_add(1)))
    }

    fn assert_source_over(actual: &[u8], reference: &[u8], background: &[u8], color: Color) {
        let coverage = quantized_interval(reference[1]);
        for (channel, foreground) in [color.r, color.g, color.b].into_iter().enumerate() {
            let destination = decode(background[channel]);
            let over = |c| destination + (f64::from(foreground) - destination) * f64::from(color.a) * c;
            let a = over(coverage.0);
            let b = over(coverage.1);
            let observed = quantized_interval(actual[channel]);
            assert!(observed.1 + 1e-6 >= a.min(b) && observed.0 - 1e-6 <= a.max(b),
                "premultiplied scalar source-over: channel {channel}, actual {actual:?}, reference {reference:?}, background {background:?}, expected linear interval {:?}, observed {:?}",
                (a.min(b), a.max(b)), observed);
        }
        assert_eq!(actual[3], 255, "opaque destination remains opaque");
    }

    let scale = 1.25_f32;
    let (mut renderer, compositor, surface) =
        setup_with_size_and_scale(360, 80, scale).expect("actual Metal adapter required for grayscale coverage");
    let adapter = renderer.gpu_resources().adapter.get_info();
    assert_eq!(adapter.backend, wgpu::Backend::Metal);
    assert_eq!(renderer.gpu_resources().format, wgpu::TextureFormat::Bgra8UnormSrgb);
    renderer.text_engine_mut().set_scale(scale);
    // Separated real glyphs avoid overlapping glyph coverage in the independent
    // partial-alpha source-over discriminator. All cases share this bound run.
    let source = "H n o x 2 3";
    let run = renderer.text_engine_mut().shape(source, 24.0);
    assert!(run.binding.is_some() && !run.glyphs.is_empty());
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/evidence/grayscale-text-coverage")
        .join(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos().to_string());
    std::fs::create_dir_all(&output).unwrap();
    let mut render = |renderer: &mut WgpuRenderer, name: &str, foreground: Color, background: Color,
                      spans: Vec<TextBackgroundSpan>| {
        let mut builder = SceneBuilder::with_scale_factor(scale);
        builder.push_rect(RectF::new(0.0, 0.0, 360.0, 80.0), background.into(), 0, None);
        PaintSink::push_text_with_backgrounds(
            &mut builder, &run, 12.25, 10.5, foreground, spans, 1, None,
        );
        let scenes = HashMap::from([(surface, builder.build())]);
        let plan = DrawPlanBuilder::new().build_multi(
            &scenes, compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0,
        ).unwrap();
        let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("complete grayscale text realization");
        assert!(compiled.text_realization(surface).unwrap().outcome().is_complete());
        assert!(!compiled.surface_compiled_data(surface).unwrap().text_quads.is_empty());
        let pixels = read_compiled_surface(renderer, &compiled, surface).expect("actual submitted Metal readback");
        assert_eq!(pixels.len(), 450 * 100 * 4);
        std::fs::write(output.join(format!("{name}.rgba")), &pixels).unwrap();
        pixels
    };
    let reference = render(&mut renderer, "white-on-black", Color::WHITE, Color::BLACK, Vec::new());
    let background = Color::from_linear(0.035, 0.035, 0.035, 1.0);
    let neutral = Color::from_linear(0.82, 0.82, 0.82, 1.0);
    let dark = render(&mut renderer, "neutral-on-dark", neutral, background, Vec::new());
    let fractional = reference.chunks_exact(4).filter(|pixel| pixel[1] > 8 && pixel[1] < 247).count();
    let maximum_channel_difference = dark.chunks_exact(4)
        .map(|pixel| pixel[..3].iter().max().unwrap() - pixel[..3].iter().min().unwrap())
        .max().unwrap();
    let metadata = serde_json::json!({"adapter":adapter.name,"backend":format!("{:?}",adapter.backend),
        "target_format":"Bgra8UnormSrgb","readback":"RGBA, still sRGB encoded","scale":scale,
        "physical_width":450,"physical_height":100,"source":source,"fractional_edge_pixels":fractional,
        "maximum_neutral_channel_difference":maximum_channel_difference,
        "neutral_tolerance_encoded_steps":1,"source_over_quantization":"one encoded step per independent read; compare decoded intervals; float allowance 1e-6"});
    std::fs::write(output.join("coverage.json"), serde_json::to_vec_pretty(&metadata).unwrap()).unwrap();
    assert!(fractional > 32, "real nonempty fractional glyph edges required: {fractional}");
    assert!(maximum_channel_difference <= 1,
        "grayscale coverage must remain neutral on dark: maximum encoded channel difference {maximum_channel_difference}; evidence {}", output.display());

    let zero = render(&mut renderer, "zero-alpha", Color::TRANSPARENT, background, Vec::new());
    let colored = Color::from_linear(0.15, 0.65, 0.90, 0.37);
    let translucent = render(&mut renderer, "colored-alpha", colored, background, Vec::new());
    for ((actual, reference), destination) in translucent.chunks_exact(4)
        .zip(reference.chunks_exact(4)).zip(zero.chunks_exact(4)) {
        assert_source_over(actual, reference, destination, colored);
    }
    let first_background = &zero[..4];
    assert!(zero.chunks_exact(4).all(|pixel| pixel == first_background),
        "zero-alpha glyphs must leave the entire destination unchanged");

    let selection = Color::from_linear(0.10, 0.35, 0.70, 0.45);
    let caret = Color::from_linear(0.82, 0.82, 0.82, 0.75);
    let spans = vec![
        TextBackgroundSpan { x_offset: 0.0, y_offset: 0.0, width: run.width, height: 32.0, color: selection },
        TextBackgroundSpan { x_offset: run.width, y_offset: 0.0, width: 1.0, height: 32.0, color: caret },
    ];
    let solids = render(&mut renderer, "selection-caret", Color::TRANSPARENT, background, spans.clone());
    for (offset, width, color) in [(0.0, run.width, selection), (run.width, 1.0, caret)] {
        let mut checked = 0;
        for y in 0..100 {
            for x in 0..450 {
                let lx = (x as f32 + 0.5) / scale - 12.25;
                let ly = (y as f32 + 0.5) / scale - 10.5;
                if lx > offset + 0.1 && lx < offset + width - 0.1 && ly > 1.0 && ly < 31.0 {
                    let index = (y * 450 + x) * 4;
                    assert_source_over(&solids[index..index + 4], &[255; 4], &zero[index..index + 4], color);
                    checked += 1;
                }
            }
        }
        assert!(checked > 10, "real intrinsic selection/caret coverage required");
    }

    renderer.set_text_gamma(1.0);
    let changed = render(&mut renderer, "gamma-1-neutral", neutral, background, Vec::new());
    let changed_edges = dark.chunks_exact(4).zip(changed.chunks_exact(4))
        .filter(|(before, after)| before[1].abs_diff(after[1]) > 1).count();
    assert!(changed_edges > 32, "valid gamma change must affect fractional coverage");
    assert!(changed.chunks_exact(4).all(|pixel| {
        pixel[..3].iter().max().unwrap() - pixel[..3].iter().min().unwrap() <= 1
    }), "gamma must not introduce channel tint");
    let solids_changed = render(&mut renderer, "gamma-1-selection-caret", Color::TRANSPARENT, background, spans);
    assert_eq!(solids, solids_changed, "negative-control solid backgrounds do not use glyph gamma");
    std::fs::write(output.join("passed.json"), serde_json::to_vec_pretty(&serde_json::json!({
        "passed":true,"fractional_edge_pixels":fractional,"gamma_changed_pixels":changed_edges,
        "neutral_maximum_encoded_difference":maximum_channel_difference,
        "colored_partial_alpha":true,"zero_alpha":true,"intrinsic_selection_caret":true,
        "physical_scanout":false})).unwrap()).unwrap();
}
