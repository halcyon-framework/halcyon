use super::*;
use crate::{
    core::{
        animation::Timeline,
        event::KeyboardAuthorityMode,
        icons::builtin_registry,
        scene::{SceneBuilder, SceneNode},
        theme::Theme,
        widget_tree::WidgetTree,
    },
    engines::cell_source::Severity,
    platform::font_manager_text_engine::FontManagerTextEngine,
    widgets::readout::Priority,
};

fn draw(presentation: &CellCaptionPresentation, theme: &Theme, rect: RectF, selected: bool) -> Vec<SceneNode> {
    draw_with_padding(presentation, theme, rect, selected, 6.0)
}

fn draw_with_padding(presentation: &CellCaptionPresentation, theme: &Theme, rect: RectF, selected: bool, padding: f32) -> Vec<SceneNode> {
    let tree = WidgetTree::new();
    let mut scene = SceneBuilder::new();
    let mut text = FontManagerTextEngine::new();
    let icons = builtin_registry();
    let timeline = Timeline::default();
    let values = Default::default();
    let mut overlays = Vec::new();
    let mut tooltips = Vec::new();
    let mut cx = PaintContext::new(
        &tree,
        &mut scene,
        theme,
        &mut text,
        &icons,
        0,
        &timeline,
        &values,
        &mut overlays,
        &mut tooltips,
        2.0,
        None,
        KeyboardAuthorityMode::Navigation,
    );
    presentation.paint(&mut cx, rect, selected, 13.0, padding);
    scene.build().root
}

#[test]
fn cell_caption_pending_respects_small_padding_and_empty_allocations() {
    fn marks(nodes: &[SceneNode]) -> Vec<RectF> {
        nodes
            .iter()
            .flat_map(|node| match node {
                SceneNode::Rect(node) => vec![node.rect],
                SceneNode::Clip(node) => marks(&node.children),
                _ => Vec::new(),
            })
            .collect()
    }

    for theme in [Theme::dark(), Theme::light()] {
        let caption = CellCaptionPresentation::new("Queued reading");
        let pending = caption.clone().with_leading(CellCaptionMark::Pending);
        let rect = RectF::new(31.5, 47.25, 170.0, 24.0);
        for padding in [0.0, 2.0, 6.0] {
            let plain = texts(&draw_with_padding(&caption, &theme, rect, false, padding));
            assert_eq!(plain[0].position.x, rect.x + padding);
            let output = draw_with_padding(&pending, &theme, rect, false, padding);
            let marks = marks(&output);
            assert_eq!(marks.len(), 1);
            let text = texts(&output);
            assert!(text[0].position.x >= marks[0].right() + 1.0);
            assert_eq!(text[0].position.x, rect.x + padding.max(5.0));
        }
        for (width, height) in [(0.5, 24.0), (1.0, 24.0), (2.5, 3.0)] {
            let output = draw_with_padding(&pending, &theme, RectF::new(rect.x, rect.y, width, height), false, 0.0);
            assert!(marks(&output).iter().all(|mark| mark.width > 0.0 && mark.height > 0.0));
        }
    }
}

fn texts(nodes: &[SceneNode]) -> Vec<crate::core::scene::TextNode> {
    nodes
        .iter()
        .flat_map(|node| match node {
            SceneNode::Text(node) => vec![node.clone()],
            SceneNode::Clip(node) => texts(&node.children),
            _ => Vec::new(),
        })
        .collect()
}

#[test]
fn cell_caption_shared_marks_literal_ink_and_constrained_geometry() {
    for theme in [Theme::dark(), Theme::light()] {
        let rect = RectF::new(31.5, 47.25, 170.0, 24.0);
        let caption = CellCaptionPresentation::new("Review station").with_ink(CellCaptionInk::Secondary);
        let plain = texts(&draw(&caption, &theme, rect, false));
        assert_eq!(plain.len(), 1);
        assert_eq!(plain[0].text, "Review station");
        assert_eq!(plain[0].position.x, rect.x + 6.0);
        assert_eq!(plain[0].color, theme.colors.typography.secondary.into());
        let selected = texts(&draw(&caption, &theme, rect, true));
        assert_eq!(selected[0].color, theme.colors.list.text_selected.into());
        for mark in [
            CellCaptionMark::Status(StatusMarkerPresentation::new(Severity::Warning)),
            CellCaptionMark::Priority(PriorityPresentation::new(Priority::Critical)),
            CellCaptionMark::Priority(PriorityPresentation::new(Priority::Warning)),
            CellCaptionMark::Priority(PriorityPresentation::new(Priority::Advisory)),
            CellCaptionMark::Pending,
        ] {
            let marked = caption.clone().with_leading(mark);
            let output = draw(&marked, &theme, rect, false);
            let captions = texts(&output);
            let text = captions.iter().find(|text| text.text == "Review station").unwrap();
            assert!(text.position.x >= plain[0].position.x);
            if let CellCaptionMark::Priority(priority) = mark {
                let expected = match priority {
                    _ if mark == CellCaptionMark::Priority(PriorityPresentation::new(Priority::Critical)) => "1",
                    _ if mark == CellCaptionMark::Priority(PriorityPresentation::new(Priority::Warning)) => "2",
                    _ => "3",
                };
                assert!(captions.iter().any(|text| text.text == expected));
            }
            for width in [0.0, 2.5, 17.25] {
                let tiny = draw(&marked, &theme, RectF::new(rect.x, rect.y, width, rect.height), false);
                assert!(texts(&tiny).iter().all(|text| text.position.x.is_finite() && text.position.y.is_finite()));
            }
        }
    }
}
