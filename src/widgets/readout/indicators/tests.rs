use super::*;
mod row_tests;
use crate::{
    core::{
        app::RetainedSceneTestHarness,
        paint::{PaintSink, TextBackgroundSpan, ZIndex},
        scene::{SceneBuilder, SceneNode, TextNode},
        text_engine::{TextBinding, TextEngine, TextInputError},
        widget_tree::WidgetTree,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
};

fn text_nodes(nodes: &[SceneNode]) -> Vec<TextNode> {
    nodes
        .iter()
        .flat_map(|node| match node {
            SceneNode::Text(text) => vec![text.clone()],
            SceneNode::Clip(node) => text_nodes(&node.children),
            SceneNode::Scroll(node) => text_nodes(&node.children),
            SceneNode::Layer(node) => text_nodes(&node.children),
            SceneNode::RetainedFragment(node) => text_nodes(&node.children),
            _ => Vec::new(),
        })
        .collect()
}

fn paint_at(widget: &dyn Widget, theme: &Theme, text: &mut dyn TextEngine, rect: RectF, background: Option<Color>) -> Vec<SceneNode> {
    let tree = WidgetTree::new();
    let mut scene = SceneBuilder::new();
    let icons = crate::core::icons::builtin_registry();
    let timeline = Default::default();
    let interpolated = Default::default();
    let mut overlays = Vec::new();
    let mut tooltips = Vec::new();
    let mut cx = PaintContext::new(
        &tree,
        &mut scene,
        theme,
        text,
        &icons,
        0,
        &timeline,
        &interpolated,
        &mut overlays,
        &mut tooltips,
        2.0,
        None,
        crate::core::event::KeyboardAuthorityMode::Navigation,
    );
    if let Some(background) = background {
        cx.scene.push_rect(rect, background, 0, None);
    }
    widget.paint(&mut cx, rect, &[]);

    scene.build().root
}

// Force the same whole-run fallback used when the preferred face cannot cover
// a caption. Both the preferred metrics and actual fallback face remain real.
struct FallbackTextEngine(FontManagerTextEngine);

impl TextEngine for FallbackTextEngine {
    fn font_face_catalog(&self) -> Option<crate::platform::font_manager::FontFaceCatalog> {
        self.0.font_face_catalog()
    }

    fn shape_bound_text(&mut self, _: &str, _: f32, _: &TextBinding) -> Result<GlyphRun, TextInputError> {
        Err(TextInputError::UnsupportedTypography)
    }

    fn metrics_bound_text(&mut self, size: f32, binding: &TextBinding) -> Result<TextMetrics, TextInputError> {
        self.0.metrics_bound_text(size, binding)
    }

    fn measure(&mut self, text: &str, size: f32) -> (f32, f32) {
        self.0.measure(text, size)
    }

    fn metrics(&mut self, text: &str, size: f32) -> TextMetrics {
        self.0.metrics(text, size)
    }

    fn shape(&mut self, text: &str, size: f32) -> GlyphRun {
        self.0.shape(text, size)
    }

    fn draw(&mut self, run: &GlyphRun, x: f32, y: f32, color: Color, layer: ZIndex, sink: &mut dyn PaintSink) {
        self.0.draw(run, x, y, color, layer, sink);
    }

    fn draw_with_backgrounds(
        &mut self,
        run: &GlyphRun,
        x: f32,
        y: f32,
        color: Color,
        backgrounds: Vec<TextBackgroundSpan>,
        layer: ZIndex,
        sink: &mut dyn PaintSink,
    ) {
        self.0.draw_with_backgrounds(run, x, y, color, backgrounds, layer, sink);
    }
}

#[test]
fn value_readout_common_baseline_content_validation_and_passive_fit() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut reading = ValueReadout::new("128.6", "kPa").unwrap().with_size(ValueReadoutSize::Large);
        assert!(!reading.hit_testable() && !reading.focusable() && !reading.needs_animation());
        assert_eq!(reading.set_content("invalid\ntext", "kPa"), Err(ReadoutContentError::Text));
        for separator in ['\u{2028}', '\u{2029}'] {
            assert!(matches!(ValueReadout::new(format!("12{separator}8"), "kPa"), Err(ReadoutContentError::Text)));
            assert_eq!(reading.set_content("changed", format!("k{separator}Pa")), Err(ReadoutContentError::Text));
            assert_eq!(reading.value(), "128.6", "a refused unit cannot partially replace the value");
            assert_eq!(reading.unit(), "kPa");
        }
        assert_eq!(reading.value(), "128.6");
        assert!(!reading.set_content("128.6", "kPa").unwrap());
        assert!(reading.set_emphasis(ValueEmphasis::Warning));
        assert!(!reading.set_emphasis(ValueEmphasis::Warning));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(reading), None, 0);
        let mut text = FontManagerTextEngine::new();
        let icons = crate::core::icons::builtin_registry();
        let mut harness = RetainedSceneTestHarness::new_at_scale(2.0);
        for size in [Size::new(260.0, 44.0), Size::new(28.0, 12.0), Size::new(0.0, 0.0)] {
            harness.frame(&mut tree, root, Constraints::tight(size), &theme, &mut text, &icons);
            let fragment = harness.local_fragment(tree.widget_id_for_node(root).unwrap()).unwrap();
            let nodes = text_nodes(&fragment);
            if size.width > 100.0 {
                assert_eq!(nodes.len(), 2);
                let value = nodes.iter().find(|node| node.text == "128.6").unwrap();
                let unit = nodes.iter().find(|node| node.text == "kPa").unwrap();
                let vr = text.shape_bound_text(&value.text, value.font_size, value.binding.as_ref().unwrap()).unwrap();
                let ur = text.shape_bound_text(&unit.text, unit.font_size, unit.binding.as_ref().unwrap()).unwrap();
                assert!(((value.position.y + vr.ascent) - (unit.position.y + ur.ascent)).abs() < 0.01);
                assert!((unit.position.x - (value.position.x + vr.width) - 6.0).abs() < 0.01);
                assert_eq!(unit.color, theme.colors.typography.secondary.into());
                let surface = fragment
                    .iter()
                    .find_map(|node| match node {
                        SceneNode::Clip(clip) if clip.rect == RectF::new(0.0, 0.0, size.width, size.height) => Some(clip),
                        _ => None,
                    })
                    .expect("one ordinary component clip owns value fill and text");
                let fill = surface
                    .children
                    .iter()
                    .find_map(|node| match node {
                        SceneNode::Rect(rect) if rect.color == theme.colors.semantic.warning.into() => Some(rect),
                        _ => None,
                    })
                    .expect("the emphasis fill is inside the same component surface as its text");
                assert!((fill.rect.width - vr.width).abs() < 0.01);
                assert_eq!(fill.rect.height, size.height);
                assert!(fill.z_index > 0, "emphasis is content above the neutral ancestor background plane");
                assert!(fill.z_index < value.z_index, "the real value remains above its emphasis face");
            }
        }
        let field = tree.node(root).unwrap().widget().as_any().downcast_ref::<ValueReadout>().unwrap();
        assert_eq!(field.value(), "128.6");
        assert_eq!(field.unit(), "kPa");
    }
    let empty = ValueReadout::new("7.0", "").unwrap();
    assert_eq!(empty.unit(), "");
}

#[test]
fn value_readout_fallback_run_metrics_absent_regions_and_clips_agree() {
    for mut theme in [Theme::dark(), Theme::light()] {
        theme.typography.baseline_offset += 0.75;
        let mut engine = FallbackTextEngine(FontManagerTextEngine::new());
        for (value, unit) in [("128.6", "kPa"), ("128.6", ""), ("", "kPa"), ("", "")] {
            let mut widget = ValueReadout::new(value, unit).unwrap().with_size(ValueReadoutSize::Large);
            let (vf, uf) = widget.fonts(&theme);
            let vr = (!value.is_empty()).then(|| engine.0.shape(value, vf.size));
            let ur = (!unit.is_empty()).then(|| engine.0.shape(unit, uf.size));
            let runs: Vec<_> = vr.iter().chain(ur.iter()).collect();
            let ascent = runs.iter().map(|run| run.ascent).fold(0.0_f32, f32::max);
            let descent = runs.iter().map(|run| run.descent).fold(0.0_f32, f32::max);
            let gap = if vr.is_some() && ur.is_some() { 6.0 } else { 0.0 };
            let expected_width = runs.iter().map(|run| run.width).sum::<f32>() + gap;
            let expected_height = if runs.is_empty() { 0.0 } else { ascent + descent + 2.0 * theme.typography.baseline_offset.abs() };
            if let Some(run) = &vr {
                let preferred = vf.binding(&engine.font_face_catalog().unwrap()).unwrap();
                let preferred_metrics = engine.metrics_bound_text(vf.size, &preferred).unwrap();
                assert_ne!(run.binding.as_ref().unwrap(), &preferred);
                assert!((preferred_metrics.ascent - run.ascent).abs() > 0.01, "the fixture distinguishes the actual fallback metrics");
            }

            let mut tree = WidgetTree::new();
            let natural = widget
                .layout(&mut LayoutContext::new(&mut tree, &mut engine, &theme), Constraints::loose(Size::new(500.0, 100.0)), &[])
                .size;
            assert!((natural.width - expected_width).abs() < 0.01);
            assert!((natural.height - expected_height).abs() < 0.01, "only present, actual bindings contribute metrics");

            for rect in [RectF::new(17.25, 29.5, 260.0, 44.0), RectF::new(17.25, 29.5, 1.0, 8.0)] {
                let scene = paint_at(&widget, &theme, &mut engine, rect, None);
                let texts = text_nodes(&scene);
                assert_eq!(texts.len(), runs.len());
                let baseline = rect.y + compute_control_text_baseline_y(rect.height, ascent, descent, theme.typography.baseline_offset);
                for node in &texts {
                    let run = runs.iter().find(|run| run.text == node.text).unwrap();
                    assert_eq!(node.binding, run.binding);
                    assert!((node.position.y + run.ascent - baseline).abs() < 0.01);
                }
                let SceneNode::Clip(surface) = &scene[0] else {
                    panic!("the component owns its clip")
                };
                assert_eq!(surface.rect, rect);
                for node in &surface.children {
                    if let SceneNode::Clip(clip) = node {
                        assert!(clip.rect.x >= rect.x && clip.rect.y >= rect.y);
                        assert!(clip.rect.right() <= rect.right() && clip.rect.bottom() <= rect.bottom());
                        assert!(clip.rect.width >= 0.0 && clip.rect.height >= 0.0);
                    }
                }
            }
        }
    }
}

#[test]
fn status_marker_shared_series_ink_and_priority_badge_shapes_are_stock_and_passive() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut marker = StatusMarker::new(Severity::Success);
        let mut update = UpdateContext::new(None);
        assert!(!marker.set_severity(Severity::Success));
        marker.update(0.0, &mut update);
        assert_eq!(update.take_widget_invalidations(), (false, false, false));
        assert!(marker.set_severity(Severity::Warning));
        marker.update(0.0, &mut update);
        assert_eq!(update.take_widget_invalidations(), (true, false, false));
        let ink = SeriesInk::Palette {
            dark:  Color::from_hex(0x9ca8d1),
            light: Color::from_hex(0x414f81),
        };
        let presentation = StatusMarkerPresentation::for_series(ink).unwrap();
        assert!(marker.set_presentation(presentation));
        marker.update(0.0, &mut update);
        assert_eq!(update.take_widget_invalidations(), (true, false, true));
        assert!(!marker.set_presentation(presentation));
        marker.update(0.0, &mut update);
        assert_eq!(update.take_widget_invalidations(), (false, false, false));
        assert!(marker.set_presentation(presentation.with_outline(true)));
        marker.update(0.0, &mut update);
        assert_eq!(update.take_widget_invalidations(), (true, false, false));
        assert!(marker.set_severity(Severity::Info));
        marker.update(0.0, &mut update);
        assert_eq!(update.take_widget_invalidations(), (true, false, true), "set_severity also retires a six-pixel series extent");
        let icons = crate::core::icons::builtin_registry();
        for (priority, figure, id) in [
            (Priority::Critical, "1", crate::core::icon::IconId::PRIORITY_CRITICAL),
            (Priority::Warning, "2", crate::core::icon::IconId::PRIORITY_WARNING),
            (Priority::Advisory, "3", crate::core::icon::IconId::PRIORITY_ADVISORY),
        ] {
            crate::core::icon::validate_icon(icons.get(id).unwrap()).unwrap();
            for solid in [false, true] {
                let mut widget = PriorityBadge::new(priority);
                if solid {
                    widget = widget.on_solid();
                }
                assert!(!widget.hit_testable() && !widget.focusable());
                let mut tree = WidgetTree::new();
                let root = tree.create_root(Box::new(widget), None, 0);
                let mut harness = RetainedSceneTestHarness::new();
                harness.frame(&mut tree, root, Constraints::tight(Size::new(20.0, 20.0)), &theme, &mut FontManagerTextEngine::new(), &icons);
                let texts = text_nodes(&harness.local_fragment(tree.widget_id_for_node(root).unwrap()).unwrap());
                assert_eq!(texts.len(), 1);
                assert_eq!(texts[0].text, figure);
                assert!(texts[0].position.x >= 0.0 && texts[0].position.y >= 0.0);
                if solid {
                    let material = match priority {
                        Priority::Critical => theme.colors.semantic.error,
                        Priority::Warning => theme.colors.semantic.warning,
                        Priority::Advisory => theme.colors.semantic.info,
                    };
                    let widget = tree.node(root).unwrap().widget();
                    let scene = paint_at(widget, &theme, &mut FontManagerTextEngine::new(), RectF::new(7.0, 11.0, 20.0, 20.0), Some(material));
                    let SceneNode::Rect(background) = &scene[0] else {
                        panic!("actual solid severity material")
                    };
                    assert_eq!(background.color, material.into());
                    let SceneNode::Clip(surface) = &scene[1] else { panic!("badge clip") };
                    let shape = surface
                        .children
                        .iter()
                        .find_map(|node| match node {
                            SceneNode::Path(path) => Some(path),
                            _ => None,
                        })
                        .unwrap();
                    let shape_ink = Color::from_linear(shape.color.r, shape.color.g, shape.color.b, shape.color.a);
                    assert!(
                        crate::core::appearance::contrast_ratio(shape_ink, material) >= 4.5,
                        "all three silhouettes contrast with their actual solid material"
                    );
                    let numeral = text_nodes(&scene).pop().unwrap();
                    let numeral_ink = Color::from_linear(numeral.color.r, numeral.color.g, numeral.color.b, numeral.color.a);
                    let numeral_background = if priority == Priority::Advisory { material } else { shape_ink };
                    assert!(
                        crate::core::appearance::contrast_ratio(numeral_ink, numeral_background) >= 4.5,
                        "the open ring's center is the enclosing material, not its outline"
                    );
                }
            }
        }
    }
}
