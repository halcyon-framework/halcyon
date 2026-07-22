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
    DrawPlanBuilder::new().build_multi(
        &scenes,
        compositor.snapshot_multi(),
        &mut MeshCache::new(),
        |_| 1.0,
        0,
    )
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
            .is_some()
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
            .is_some()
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
