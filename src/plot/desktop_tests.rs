use super::*;
use crate::{
    core::{
        animation::Timeline,
        event::KeyboardAuthorityMode,
        icons::builtin_registry,
        rect_authority::PaintAuthorityGuard,
        scene::{SceneBuilder, SceneNode},
        text_engine::TextEngine,
        theme::Theme,
        widget_tree::WidgetTree,
    },
    platform::{font_manager::DesktopFont, font_manager_text_engine::FontManagerTextEngine},
};

#[test]
fn plot_theme_registered_captions_keep_explicit_size_and_ink() {
    for theme in [Theme::dark(), Theme::light()] {
        for size in [12.0, 17.0] {
            let ink = crate::core::paint::Color::from_hex(0x875323);
            let mut plot = Plot::new().with_title("Signal").with_label_config(Some(LabelConfig {
                font_size: size,
                color: ink,
                ..Default::default()
            }));
            plot.update(0.0, &mut UpdateContext::with_theme(None, &theme));
            let tree = WidgetTree::new();
            let icons = builtin_registry();
            let mut text = FontManagerTextEngine::new_with_system_ui();
            let mut scene = SceneBuilder::new();
            let timeline = Timeline::new();
            let rects = Default::default();
            let mut overlays = Vec::new();
            let mut tooltips = Vec::new();
            {
                let _paint = PaintAuthorityGuard::enter();
                let mut cx = PaintContext::new(
                    &tree,
                    &mut scene,
                    &theme,
                    &mut text,
                    &icons,
                    0,
                    &timeline,
                    &rects,
                    &mut overlays,
                    &mut tooltips,
                    2.0,
                    None,
                    KeyboardAuthorityMode::Navigation,
                );
                plot.paint_axis_labels(&mut cx, RectF::new(0.0, 0.0, 400.0, 240.0));
                plot.paint_chart_info(&mut cx, RectF::new(0.0, 0.0, 400.0, 240.0));
            }
            let graph = scene.build();
            let catalog = text.font_face_catalog().unwrap();
            let mut axes = 0;
            let mut titles = 0;
            for node in &graph.root {
                if let SceneNode::Text(caption) = node {
                    if caption.text == "Signal" {
                        assert_eq!(caption.binding, theme.ui_text(11.0, DesktopFont::SemiBold).binding(&catalog));
                        assert_eq!(caption.font_size, 11.0);
                        titles += 1;
                    } else {
                        assert_eq!(caption.binding, theme.ui_body(size).binding(&catalog));
                        assert_eq!(caption.font_size, size);
                        assert_eq!(caption.color, ink.into());
                        axes += 1;
                    }
                    assert!(caption.position.x.is_finite() && caption.position.y.is_finite());
                }
            }
            assert!(axes > 2);
            assert_eq!(titles, 1);
        }
    }
}
