use halcyon::core::math::Point;
use halcyon::core::paint::{Color, LAYER_CONTENT};
use halcyon::core::paragraph::{LayoutParams, Paragraph, ParagraphLayoutEngine, TextStyle};
use halcyon::core::scene::{SceneBuilder, SceneNode};
use halcyon::core::text_engine::{
    QualifiedTextClusterRange, TextEngine, TextInputError, TextRangeEffectError,
    TextSourceRangeEffect,
};
use halcyon::platform::font_manager_text_engine::FontManagerTextEngine;

#[test]
fn text_source_range_public_complete_run() -> Result<(), TextRangeEffectError> {
    let mut backing = FontManagerTextEngine::new();
    let engine: &mut dyn TextEngine = &mut backing;
    let run = engine.shape("Price NETTO", 28.0);
    let origin = Point::new(6.0, 12.0);
    let geometry: QualifiedTextClusterRange = engine.qualify_source_range(&run, 6..11)?;
    assert_eq!(geometry.source(), 6..11);
    assert_eq!(geometry.clusters().len(), 5);
    for (cluster, range) in geometry.clusters().iter().zip((6..11).map(|i| i..i + 1)) {
        assert_eq!(cluster.source(), range);
        assert!(cluster.ink_bounds().is_some());
    }
    let pivot = geometry.pivot().unwrap();
    assert!(geometry.ink_bounds().unwrap().contains(pivot));
    let effect = TextSourceRangeEffect {
        source: geometry.source(),
        foreground: Color::from_hex(0xd5ac7a),
        scale: 1.10,
    };

    let mut scene = SceneBuilder::new();
    engine.draw_with_source_range_effects(
        &run,
        origin,
        Color::WHITE,
        LAYER_CONTENT,
        &[effect],
        &mut scene,
    )?;
    let graph = scene.build();
    let [SceneNode::Text(text)] = graph.root.as_slice() else {
        panic!("the public effect must preserve one complete logical TextNode");
    };
    assert_eq!(text.text, run.text);
    assert_eq!(text.font_size, run.font_size);
    assert_eq!(text.position, origin);
    assert_eq!(text.z_index, LAYER_CONTENT);
    assert_eq!(
        text.binding.as_ref().unwrap().face(),
        run.binding.as_ref().unwrap().face()
    );

    let mut ordinary = SceneBuilder::new();
    engine.draw(
        &run,
        origin.x,
        origin.y,
        Color::WHITE,
        LAYER_CONTENT,
        &mut ordinary,
    );
    let ordinary = ordinary.build();
    let mut empty = SceneBuilder::new();
    engine.draw_with_source_range_effects(
        &run,
        origin,
        Color::WHITE,
        LAYER_CONTENT,
        &[],
        &mut empty,
    )?;
    let empty = empty.build();
    let ([SceneNode::Text(ordinary)], [SceneNode::Text(empty)]) =
        (ordinary.root.as_slice(), empty.root.as_slice())
    else {
        panic!("ordinary node")
    };
    assert_eq!(empty.text, ordinary.text);
    assert_eq!(empty.binding, ordinary.binding);
    assert_eq!(empty.position, ordinary.position);
    assert_eq!(empty.font_size, ordinary.font_size);
    assert_eq!(empty.z_index, ordinary.z_index);
    assert_eq!(empty.color, ordinary.color);
    assert!(empty.backgrounds.is_empty() && ordinary.backgrounds.is_empty());
    Ok(())
}

#[test]
fn text_source_range_public_wrapped_paragraph_run() {
    let mut backing = FontManagerTextEngine::new();
    let engine: &mut dyn TextEngine = &mut backing;
    let style = TextStyle::default().with_size(24.0);
    let face = engine
        .resolve_text_style(&style)
        .unwrap()
        .binding
        .face()
        .font_id();
    let text = "First row. NETTO без налога";
    let paragraph = Paragraph::new(text, style.clone());
    let max_width = 120.0;
    let params = LayoutParams {
        max_width,
        scale: 1.0,
        canonical_metrics: engine.metrics_styled(Some(&style), 24.0).unwrap(),
    };
    let lines = ParagraphLayoutEngine::try_layout_with_catalog(
        &paragraph,
        &engine.font_face_catalog().unwrap(),
        face,
        &params,
    )
    .unwrap();
    assert!(lines.len() > 1);
    let start = text.find("NETTO").unwrap();
    let range = start..start + "NETTO".len();
    let (index, line, original) = lines
        .iter()
        .enumerate()
        .find_map(|(index, line)| {
            line.runs
                .iter()
                .find(|run| run.range.start <= range.start && range.end <= run.range.end)
                .map(|run| (index, line, run))
        })
        .unwrap();
    assert!(index > 0, "the annotated term must be in a wrapped line");
    let run = ParagraphLayoutEngine::shape_laid_out_run(&paragraph, original, engine).unwrap();
    assert_eq!(run.text, &text[original.range.clone()]);
    assert_eq!(run.width, original.width);
    assert_eq!(
        run.binding.as_ref().unwrap().face().font_id(),
        original.font_id
    );
    let local = (range.start - original.range.start)..(range.end - original.range.start);
    let geometry = engine.qualify_source_range(&run, local.clone()).unwrap();
    assert_eq!(geometry.source(), local);
    assert_eq!(geometry.clusters().len(), 5);
    let origin = Point::new(2.0, line.baseline - run.ascent);
    let mut scene = SceneBuilder::new();
    engine
        .draw_with_source_range_effects(
            &run,
            origin,
            Color::WHITE,
            LAYER_CONTENT,
            &[TextSourceRangeEffect {
                source: local,
                foreground: Color::from_hex(0xc89e67),
                scale: 1.05,
            }],
            &mut scene,
        )
        .unwrap();
    assert!(matches!(&scene.build().root[..], [SceneNode::Text(node)] if node.text == run.text));
    let mut moved = original.clone();
    moved.glyphs[0].x_offset += 1.0;
    assert!(matches!(
        ParagraphLayoutEngine::shape_laid_out_run(&paragraph, &moved, engine),
        Err(TextInputError::UnsupportedTypography),
    ));
    let mut wrong_metrics = original.clone();
    wrong_metrics.metrics.line_height += 1.0;
    assert!(matches!(
        ParagraphLayoutEngine::shape_laid_out_run(&paragraph, &wrong_metrics, engine),
        Err(TextInputError::UnsupportedTypography),
    ));
}

#[cfg(target_os = "macos")]
#[test]
fn text_source_range_public_wrapped_fallback_runs() {
    use halcyon::core::paragraph::Span;
    use halcyon::core::text_shaper::TextDirection;
    use halcyon::platform::font_manager::{FontAsset, FontManager};
    use halcyon::platform::font_manager_text_engine::FontIdentity;
    use std::sync::Arc;

    let asset = |name| {
        let data = Arc::new(
            std::fs::read(format!("/System/Library/Fonts/Supplemental/{name}.ttf")).unwrap(),
        );
        let identity = FontIdentity::from_font_data(&data, name);
        FontAsset {
            data,
            family_name: identity.family_name,
            weight: identity.weight,
            italic: identity.italic,
        }
    };
    let mut primary_only = FontManager::new();
    let primary_asset = asset("Apple Chancery");
    let primary_style = TextStyle::default()
        .with_family(primary_asset.family_name.clone())
        .with_weight(primary_asset.weight)
        .with_italic(primary_asset.italic)
        .with_size(36.0);
    let primary = primary_only.register_font_asset(primary_asset).unwrap();
    let mut fonts = primary_only.clone();
    let fallback_asset = asset("Arial");
    let rtl_style = TextStyle::default()
        .with_family(fallback_asset.family_name.clone())
        .with_weight(fallback_asset.weight)
        .with_italic(fallback_asset.italic)
        .with_size(24.0);
    let fallback = fonts.register_font_asset(fallback_asset).unwrap();
    let catalog = fonts.face_catalog();
    let mut engine = FontManagerTextEngine::with_face_catalog(catalog.clone(), primary).unwrap();
    let mut without_fallback =
        FontManagerTextEngine::with_face_catalog(primary_only.face_catalog(), primary).unwrap();
    for scale in [1.0, 2.0] {
        engine.set_scale(scale);
        without_fallback.set_scale(scale);
        let lead = "NNNNNNNNNN ";
        let paragraph = Paragraph::new(format!("{lead}AV ЖЖ NETTO"), primary_style.clone());
        let width = engine
            .shape_styled(lead, Some(&primary_style), 36.0)
            .unwrap()
            .width
            + 0.05;
        let params = LayoutParams {
            max_width: width,
            scale,
            canonical_metrics: engine.metrics_styled(Some(&primary_style), 36.0).unwrap(),
        };
        let lines =
            ParagraphLayoutEngine::try_layout_with_catalog(&paragraph, &catalog, primary, &params)
                .unwrap();
        assert_eq!(lines.len(), 2);
        let start = paragraph.text.find("V ЖЖ").unwrap();
        let annotation = start..start + "V ЖЖ".len();
        let line_top = lines[0].height;
        let mut pen_x = 0.0;
        let mut prepared = Vec::new();
        for record in &lines[1].runs {
            // Keep the complete run's native ascent and the original line's baseline.
            let run =
                ParagraphLayoutEngine::shape_laid_out_run(&paragraph, record, &mut engine).unwrap();
            assert_eq!(run.text, &paragraph.text[record.range.clone()]);
            assert_eq!(
                run.binding.as_ref().unwrap().face().font_id(),
                record.font_id
            );
            let origin = Point::new(pen_x, line_top + lines[1].baseline - run.ascent);
            pen_x += record.width;
            let start = annotation.start.max(record.range.start);
            let end = annotation.end.min(record.range.end);
            let effect = if start < end {
                let local = (start - record.range.start)..(end - record.range.start);
                let geometry = engine.qualify_source_range(&run, local.clone()).unwrap();
                assert_eq!(geometry.source(), local);
                assert!(geometry.pivot().is_some());
                if record.font_id == fallback {
                    assert_eq!(
                        engine.qualify_source_range(&run, 0..1).unwrap_err(),
                        TextRangeEffectError::InvalidRange,
                    );
                    assert!(matches!(
                        ParagraphLayoutEngine::shape_laid_out_run(
                            &paragraph,
                            record,
                            &mut without_fallback
                        ),
                        Err(TextInputError::FontUnavailable),
                    ));
                }
                Some(TextSourceRangeEffect {
                    source: local,
                    foreground: Color::from_hex(0xc89e67),
                    scale: 1.05,
                })
            } else {
                None
            };
            prepared.push((run, origin, effect));
        }
        assert_eq!(
            prepared
                .iter()
                .filter(|(_, _, effect)| effect.is_some())
                .count(),
            2
        );
        let mut scene = SceneBuilder::new();
        for (run, origin, effect) in prepared {
            engine
                .draw_with_source_range_effects(
                    &run,
                    origin,
                    Color::WHITE,
                    LAYER_CONTENT,
                    effect.as_slice(),
                    &mut scene,
                )
                .unwrap();
        }
        assert_eq!(scene.build().root.len(), lines[1].runs.len());

        // The final Latin run belongs to an RTL span in an LTR paragraph.
        let rtl = "שלום AV";
        let text = format!("Start {rtl}");
        let other_style = rtl_style.clone().with_color(Color::from_hex(0xaabbcc));
        let paragraph = Paragraph::with_spans(
            text.clone(),
            vec![
                Span::new(0..6, other_style),
                Span::new(6..text.len(), rtl_style.clone()),
            ],
        );
        let label_width = engine
            .shape_styled("Start ", Some(&rtl_style), 24.0)
            .unwrap()
            .width;
        let rtl_width = engine
            .shape_styled("שלום ", Some(&rtl_style), 24.0)
            .unwrap()
            .width;
        let params = LayoutParams {
            max_width: label_width.max(rtl_width) + 0.05,
            ..params
        };
        let lines =
            ParagraphLayoutEngine::try_layout_with_catalog(&paragraph, &catalog, fallback, &params)
                .unwrap();
        let record = lines
            .iter()
            .flat_map(|line| &line.runs)
            .find(|run| &text[run.range.clone()] == "AV")
            .unwrap();
        let run =
            ParagraphLayoutEngine::shape_laid_out_run(&paragraph, record, &mut engine).unwrap();
        assert_eq!(run.clusters[0].source, 1..2);
        assert!(
            run.clusters
                .iter()
                .all(|cluster| cluster.direction == TextDirection::RightToLeft)
        );
    }
}
