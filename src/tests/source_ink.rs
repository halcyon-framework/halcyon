use super::renderer_z_order::{read_compiled_surface, setup_with_size_and_scale};
use super::retained_value_updates::{ui_typography_font_assets, ui_typography_texts};
use crate::compositor::{Compositor, SurfaceId};
use crate::core::app::{RetainedSceneTestFrame, RetainedSceneTestHarness};
use crate::core::event::{
    Event, EventPhase, FusedInputEvent, InteractionDomains, PointerDevice, PointerEventKind,
    WindowId,
};
use crate::core::event_router::EventRouter;
use crate::core::icons::builtin_registry;
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{Point, RectF, Size};
use crate::core::paint::{Color, LAYER_CONTENT};
use crate::core::paragraph::TextStyle;
use crate::core::scene::{SceneBuilder, SceneGraph, SceneNode};
use crate::core::text_engine::{GlyphRun, SourceInkEffect, SourceInkError, TextEngine};
use crate::core::theme::Theme;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::{NodeId, WidgetTree};
use crate::renderer::mesh_cache::MeshCache;
use crate::renderer::wgpu_renderer::WgpuRenderer;
use crate::renderer::{DrawPlanBuilder, MultiTargetDrawPlan, TextRealizationOutcome};
use crate::runtime::binding_registry::BindingRegistry;
use crate::utils::id::WidgetInternalId;
use std::any::Any;
use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;
use std::time::Instant;

const SIZE: Size = Size::new(390.0, 80.0);
const TEXT: &str = "AV    NETTO    office";
const FONT_SIZE: f32 = 36.0;
const ORIGIN: Point = Point::new(12.0, 10.0);
const CLIP: RectF = RectF::new(18.0, 0.0, 350.0, 75.0);
const RED: Color = Color::from_linear(1.0, 0.0, 0.0, 1.0);
const GREEN: Color = Color::from_linear(0.0, 1.0, 0.0, 1.0);

fn range(text: &str, part: &str) -> Range<usize> {
    let start = text.find(part).unwrap();
    start..start + part.len()
}

struct InkTitle {
    id: WidgetInternalId,
    style: TextStyle,
    hovered: Option<f32>,
    layout_calls: Rc<Cell<usize>>,
}

impl WidgetDowncast for InkTitle {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl InkTitle {
    fn shape(&self, engine: &mut dyn TextEngine) -> GlyphRun {
        engine
            .shape_styled(TEXT, Some(&self.style), FONT_SIZE)
            .unwrap()
    }

    fn set_hover(&mut self, hovered: Option<f32>, cx: &mut EventContext) {
        if self.hovered != hovered {
            self.hovered = hovered;
            cx.invalidate_paint();
        }
    }
}

impl Widget for InkTitle {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn layout(
        &mut self,
        _: &mut LayoutContext,
        constraints: Constraints,
        _: &[NodeId],
    ) -> LayoutResult {
        self.layout_calls.set(self.layout_calls.get() + 1);
        LayoutResult::fit(constraints.constrain(SIZE))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        let run = self.shape(cx.text_engine);
        let origin = Point::new(rect.x + ORIGIN.x, rect.y + ORIGIN.y);
        cx.scene.begin_clip(CLIP, None);
        if let Some(scale) = self.hovered {
            let netto = cx
                .text_engine
                .source_ink_geometry(&run, range(TEXT, "NETTO"))
                .unwrap();
            let office = cx
                .text_engine
                .source_ink_geometry(&run, range(TEXT, "office"))
                .unwrap();
            cx.text_engine
                .draw_with_source_ink(
                    &run,
                    origin,
                    Color::WHITE,
                    LAYER_CONTENT,
                    &[
                        SourceInkEffect::try_new(&netto, RED, scale).unwrap(),
                        SourceInkEffect::try_new(&office, GREEN, 1.0).unwrap(),
                    ],
                    cx.scene,
                )
                .unwrap();
        } else {
            cx.text_engine
                .draw_with_source_ink(&run, origin, Color::WHITE, LAYER_CONTENT, &[], cx.scene)
                .unwrap();
        }
        cx.scene.end_clip();
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if let Event::Pointer(pointer) = event
            && pointer.kind == PointerEventKind::Move
            && phase == EventPhase::Target
        {
            let engine = cx.text_engine();
            let run = self.shape(engine);
            let geometry = engine
                .source_ink_geometry(&run, range(TEXT, "NETTO"))
                .unwrap();
            let hit = Point::new(
                pointer.local_pos.0 - ORIGIN.x,
                pointer.local_pos.1 - ORIGIN.y,
            );
            let sample = geometry
                .ink_boxes()
                .iter()
                .position(|rect| rect.contains(hit));
            self.set_hover(sample.map(|index| [1.0, 1.05, 1.08, 1.08, 1.08][index]), cx);
        }
        false
    }

    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        self.set_hover(None, cx);
    }
}

fn compile(
    renderer: &mut WgpuRenderer,
    compositor: &Compositor,
    surface: SurfaceId,
    scale: f32,
    scene: SceneGraph,
) -> MultiTargetDrawPlan {
    let plan = DrawPlanBuilder::new()
        .build_multi(
            &std::collections::HashMap::from([(surface, scene)]),
            compositor.snapshot_multi(),
            &mut MeshCache::new(),
            |_| scale,
            0,
        )
        .unwrap();
    renderer
        .compile_multi(&plan)
        .unwrap()
        .expect_ready("source ink target")
}

fn scene(frame: &RetainedSceneTestFrame) -> SceneGraph {
    let mut builder = SceneBuilder::new();
    builder.push_retained_fragment(frame.scene_root.clone().into());
    builder.build()
}

fn qualified_rtl_scene(engine: &mut dyn TextEngine, style: &TextStyle) -> SceneGraph {
    let mut shape = |text| engine.shape_styled(text, Some(style), FONT_SIZE).unwrap();
    let combining = shape("e\u{301}r");
    let rtl = shape("سلام AV");
    let emoji = shape("A👩\u{200d}🔧B");
    let kerned = shape("AV");
    let separate = shape("A").width + shape("V").width;
    assert!(
        kerned.width < separate,
        "chosen face must supply real pair kerning"
    );
    assert_eq!(
        engine.source_ink_geometry(&combining, 0..1).unwrap_err(),
        SourceInkError::SplitCluster
    );
    assert_eq!(
        engine.source_ink_geometry(&combining, 0..2).unwrap_err(),
        SourceInkError::InvalidRange
    );
    assert!(
        !engine
            .source_ink_geometry(&combining, 0..3)
            .unwrap()
            .ink_boxes()
            .is_empty()
    );
    let ligature = range(&rtl.text, "لا");
    assert!(
        rtl.clusters
            .iter()
            .any(|cluster| cluster.source == ligature)
    );
    assert_eq!(
        engine
            .source_ink_geometry(&rtl, ligature.start..ligature.start + "ل".len())
            .unwrap_err(),
        SourceInkError::SplitCluster,
    );
    let geometry = engine.source_ink_geometry(&rtl, ligature).unwrap();
    let later = engine
        .source_ink_geometry(&rtl, range(&rtl.text, "AV"))
        .unwrap();
    assert!(
        geometry.ink_boxes()[0].x > later.ink_boxes()[0].x,
        "RTL ink follows actual visual order"
    );
    let joined = range(&emoji.text, "👩\u{200d}🔧");
    assert_eq!(
        engine
            .source_ink_geometry(&emoji, joined.start..joined.start + "👩".len())
            .unwrap_err(),
        SourceInkError::MissingGlyph,
    );
    let mut builder = SceneBuilder::new();
    let effect = SourceInkEffect::try_new(&geometry, RED, 1.05).unwrap();
    let copy = rtl.clone();
    assert_eq!(
        engine.draw_with_source_ink(
            &copy,
            ORIGIN,
            Color::WHITE,
            LAYER_CONTENT,
            &[effect],
            &mut builder
        ),
        Err(SourceInkError::StaleGeometry),
    );
    assert_eq!(
        engine.draw_with_source_ink(
            &rtl,
            ORIGIN,
            Color::WHITE,
            LAYER_CONTENT,
            &[
                SourceInkEffect::try_new(&geometry, RED, 1.05).unwrap(),
                SourceInkEffect::try_new(&geometry, GREEN, 1.0).unwrap(),
            ],
            &mut builder,
        ),
        Err(SourceInkError::OverlappingRanges),
    );
    assert!(builder.build().root.is_empty(), "refusal is atomic");
    assert!(matches!(
        SourceInkEffect::try_new(&geometry, RED, f32::NAN),
        Err(SourceInkError::InvalidScale)
    ));
    assert!(matches!(
        SourceInkEffect::try_new(&geometry, RED.with_alpha(-0.25), 1.0),
        Err(SourceInkError::InvalidColor)
    ));
    let mut builder = SceneBuilder::new();
    engine
        .draw_with_source_ink(
            &rtl,
            ORIGIN,
            Color::WHITE,
            LAYER_CONTENT,
            &[
                SourceInkEffect::try_new(&geometry, RED, 1.05).unwrap(),
                SourceInkEffect::try_new(&later, GREEN, 1.0).unwrap(),
            ],
            &mut builder,
        )
        .unwrap();
    let scene = builder.build();
    assert_eq!(ui_typography_texts(&scene.root)[0].text, rtl.text);
    scene
}

fn ink_bounds(pixels: &[u8], stride: usize, channel: usize) -> (usize, usize, usize, usize, usize) {
    let (mut left, mut top, mut right, mut bottom, mut count) = (usize::MAX, usize::MAX, 0, 0, 0);
    for (index, p) in pixels.chunks_exact(4).enumerate() {
        if p[channel] > 120 && p[(channel + 1) % 3] < 10 && p[(channel + 2) % 3] < 10 {
            let (x, y) = (index % stride, index / stride);
            left = left.min(x);
            right = right.max(x);
            top = top.min(y);
            bottom = bottom.max(y);
            count += 1;
        }
    }
    (left, top, right, bottom, count)
}

#[test]
fn source_ink_gpu_qualifies_and_paints_a_single_run_at_1x_2x() {
    for scale in [1.0, 2.0] {
        let (mut renderer, compositor, surface) =
            setup_with_size_and_scale(SIZE.width as u32, SIZE.height as u32, scale)
                .expect("native readback is required");
        assert_eq!(
            renderer.gpu_resources().adapter.get_info().backend,
            wgpu::Backend::Metal
        );
        let assets = ui_typography_font_assets();
        renderer.admit_font_assets(&assets[..1]).unwrap();
        renderer.text_engine_mut().set_scale(scale);
        let style = TextStyle::default()
            .with_family(assets[0].family_name.clone())
            .with_size(FONT_SIZE);
        let rtl = qualified_rtl_scene(renderer.text_engine_mut(), &style);
        let compiled_rtl = compile(&mut renderer, &compositor, surface, scale, rtl);
        assert!(
            compiled_rtl
                .text_realization(surface)
                .unwrap()
                .outcome()
                .is_complete()
        );
        let rtl_pixels = read_compiled_surface(&renderer, &compiled_rtl, surface).unwrap();
        let stride = (SIZE.width * scale) as usize;
        let rtl_red = ink_bounds(&rtl_pixels, stride, 0);
        let rtl_green = ink_bounds(&rtl_pixels, stride, 1);
        assert!(rtl_red.4 > 40 && rtl_green.4 > 40 && rtl_red.0 > rtl_green.2);

        let layout_calls = Rc::new(Cell::new(0));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(InkTitle {
                id: WidgetInternalId::new(),
                style: style.clone(),
                hovered: None,
                layout_calls: Rc::clone(&layout_calls),
            }),
            None,
            0,
        );
        let theme = Theme::default();
        let icons = builtin_registry();
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let mut bindings = BindingRegistry::new();
        let mut harness = RetainedSceneTestHarness::new();
        let frame = |renderer: &mut WgpuRenderer,
                     tree: &mut WidgetTree,
                     harness: &mut RetainedSceneTestHarness| {
            harness.frame(
                tree,
                root,
                Constraints::tight(SIZE),
                &theme,
                renderer.text_engine_mut(),
                &icons,
            )
        };
        let initial = frame(&mut renderer, &mut tree, &mut harness);
        assert_eq!(layout_calls.get(), 1);
        let initial_rect = tree.get_rect(root).unwrap();
        let initial_text = ui_typography_texts(&initial.scene_root).pop().unwrap();
        assert_eq!(initial_text.text, TEXT);

        let draw = |renderer: &mut WgpuRenderer, frame: &RetainedSceneTestFrame| {
            let compiled = compile(renderer, &compositor, surface, scale, scene(frame));
            assert!(
                compiled
                    .text_realization(surface)
                    .unwrap()
                    .outcome()
                    .is_complete()
            );
            let quads = compiled.surface_data[&surface].text_quads.clone();
            let pixels = read_compiled_surface(renderer, &compiled, surface).unwrap();
            (quads, pixels)
        };
        let (plain_quads, plain) = draw(&mut renderer, &initial);
        let warm = renderer.text_rasterizations_for_test();
        assert_eq!(draw(&mut renderer, &initial).1, plain);
        // Existing ordinary spaces can be classified as no-ink each Compile.
        let ordinary_rasters = renderer.text_rasterizations_for_test() - warm;

        let engine = renderer.text_engine_mut();
        let run = engine.shape_styled(TEXT, Some(&style), FONT_SIZE).unwrap();
        let picked = engine
            .source_ink_geometry(&run, range(TEXT, "NETTO"))
            .unwrap();
        assert_eq!(picked.ink_boxes().len(), 5);
        let hit = |index: usize| {
            let b = picked.ink_boxes()[index];
            Point::new(
                ORIGIN.x + b.x + b.width / 2.0,
                ORIGIN.y + b.y + b.height / 2.0,
            )
        };

        let mut route = |renderer: &mut WgpuRenderer, tree: &mut WidgetTree, pos: Point| {
            router.route_input_event(
                tree,
                FusedInputEvent::PointerMove {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    pos,
                    device: PointerDevice::Mouse,
                    delta: (0.0, 0.0),
                    buttons: Default::default(),
                },
                Some(root),
                renderer.text_engine_mut(),
                None,
                domains.primary_state_mut(),
                &mut bindings,
            );
        };
        route(&mut renderer, &mut tree, hit(0));
        let tinted = frame(&mut renderer, &mut tree, &mut harness);
        let texts = ui_typography_texts(&tinted.scene_root);
        assert_eq!(texts.len(), 1);
        assert_eq!(texts[0].text, TEXT);
        assert_eq!(texts[0].font_size, initial_text.font_size);
        assert_eq!(texts[0].position, initial_text.position);
        assert!(texts[0].backgrounds.is_empty());
        let (tinted_quads, tinted_pixels) = draw(&mut renderer, &tinted);
        assert_eq!(plain_quads.len(), tinted_quads.len());
        for (normal, colored) in plain_quads.iter().zip(&tinted_quads) {
            assert_eq!(
                normal.pos, colored.pos,
                "scale 1 changes only the foreground"
            );
            assert_eq!(normal.uv, colored.uv);
            assert_eq!(normal.clip_rect, colored.clip_rect);
        }
        let red = ink_bounds(&tinted_pixels, (SIZE.width * scale) as usize, 0);
        let green = ink_bounds(&tinted_pixels, (SIZE.width * scale) as usize, 1);
        assert!(red.4 > 60 && green.4 > 60 && red.2 < green.0);

        route(&mut renderer, &mut tree, hit(1));
        let grown = frame(&mut renderer, &mut tree, &mut harness);
        let warm = renderer.text_rasterizations_for_test();
        let (grown_quads, grown_pixels) = draw(&mut renderer, &grown);
        assert_eq!(
            renderer.text_rasterizations_for_test() - warm,
            ordinary_rasters
        );
        assert_eq!(grown_quads.len(), tinted_quads.len());
        for (colored, enlarged) in tinted_quads.iter().zip(&grown_quads) {
            assert_eq!(colored.uv, enlarged.uv);
            assert_eq!(colored.clip_rect, enlarged.clip_rect);
            assert_eq!(colored.color, enlarged.color);
            if colored.color.r == 1.0 && colored.color.g == 0.0 {
                assert!((colored.pos.width * 1.05 - enlarged.pos.width).abs() < 0.0001);
                assert!((colored.pos.height * 1.05 - enlarged.pos.height).abs() < 0.0001);
            } else {
                assert_eq!(colored.pos, enlarged.pos);
            }
        }
        let larger_red = ink_bounds(&grown_pixels, stride, 0);
        assert!(larger_red.2 - larger_red.0 > red.2 - red.0 && larger_red.4 > red.4);
        for (index, (before, after)) in plain
            .chunks_exact(4)
            .zip(grown_pixels.chunks_exact(4))
            .enumerate()
        {
            let x = (index % stride) as f32 / scale;
            if x < ORIGIN.x + picked.ink_boxes()[0].x - 6.0 {
                assert_eq!(
                    before, after,
                    "the neighboring AV and its clipped edge remain exact"
                );
            }
            if x < CLIP.x || x >= CLIP.x + CLIP.width {
                assert_eq!(&after[..3], &[0, 0, 0]);
            }
        }

        route(&mut renderer, &mut tree, hit(2));
        let another_sample = frame(&mut renderer, &mut tree, &mut harness);
        let warm = renderer.text_rasterizations_for_test();
        let (_, another_pixels) = draw(&mut renderer, &another_sample);
        assert_ne!(another_pixels, grown_pixels);
        assert_eq!(
            renderer.text_rasterizations_for_test() - warm,
            ordinary_rasters
        );
        assert!(!frame(&mut renderer, &mut tree, &mut harness).scene_built);

        route(&mut renderer, &mut tree, Point::new(SIZE.width + 1.0, 20.0));
        let exited = frame(&mut renderer, &mut tree, &mut harness);
        assert_eq!(draw(&mut renderer, &exited).1, plain);
        assert_eq!(layout_calls.get(), 1);
        assert_eq!(tree.get_rect(root), Some(initial_rect));
        assert_eq!(domains.primary_state_mut().focus_manager.focused(), None);

        // Compile must independently reject the selected binding if the node's
        // text is replaced, even when the new text has valid byte boundaries.
        let mut tampered = SceneGraph::new();
        let mut foreign_text = texts[0].clone();
        foreign_text.text = TEXT.replace("NETTO", "OTHER");
        tampered.root.push(SceneNode::Text(foreign_text));
        let rejected = compile(&mut renderer, &compositor, surface, scale, tampered);
        assert!(matches!(
            rejected.text_realization(surface).unwrap().outcome(),
            TextRealizationOutcome::Unavailable(_)
        ));
        assert!(read_compiled_surface(&renderer, &rejected, surface).is_none());
        println!(
            "source ink Metal {scale}x: NETTO red {} -> {} pixels, office green {}, no extra rasterizations",
            red.4, larger_red.4, green.4
        );
    }
}
