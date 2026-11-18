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
    let run = engine
        .shape_laid_out_paragraph_run(&paragraph, original)
        .unwrap();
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
        engine.shape_laid_out_paragraph_run(&paragraph, &moved),
        Err(TextInputError::UnsupportedTypography),
    ));
}
