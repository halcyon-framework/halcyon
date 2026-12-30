use super::*;
use crate::{
    core::{app::RetainedSceneTestHarness, icons::builtin_registry, scene::SceneNode, theme::Theme, widget_tree::WidgetTree},
    platform::font_manager_text_engine::FontManagerTextEngine,
    widgets::flex::Flex,
};

fn rects(nodes: &[SceneNode], output: &mut Vec<(RectF, crate::core::scene::Color)>) {
    for node in nodes {
        match node {
            SceneNode::Rect(node) => output.push((node.rect, node.color)),
            SceneNode::Clip(node) => rects(&node.children, output),
            SceneNode::RetainedFragment(node) => rects(&node.children, output),
            _ => {}
        }
    }
}

#[test]
fn text_field_feedback_is_changed_only_paint_and_preserves_the_document_and_geometry() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let node = tree.add_child(root, Box::new(TextField::new().with_text("4e")), None, 0);
        let handle = tree.widget_handle::<TextField>(node).unwrap();
        let mut harness = RetainedSceneTestHarness::new();
        let mut text = FontManagerTextEngine::new();
        let mut frame = |tree: &mut WidgetTree| harness.frame(tree, root, Constraints::tight(Size::new(180.0, 40.0)), &theme, &mut text, &builtin_registry());
        frame(&mut tree);
        tree.update_widget(&handle, |field, _| field.select_all()).unwrap();
        let before = tree
            .read_widget(&handle, |field| (field.id(), field.state.document.version(), field.state.selection.clone(), field.state.scroll_x))
            .unwrap();
        let geometry = tree.get_rect(node);

        tree.update_widget(&handle, |field, effects| {
            assert!(field.set_feedback(ControlValidationState::Error, true));
            effects.invalidate_paint();
        })
        .unwrap();
        assert!(!tree.node(node).unwrap().dirty_layout);
        let painted = frame(&mut tree);
        let mut shapes = Vec::new();
        rects(&painted.scene_root, &mut shapes);
        assert!(
            shapes
                .iter()
                .any(|(rect, color)| (rect.width - 3.0).abs() < 0.001 && *color == theme.colors.borders.focus.into())
        );
        assert_eq!(tree.get_rect(node), geometry);
        assert_eq!(
            tree.read_widget(&handle, |field| (field.id(), field.state.document.version(), field.state.selection.clone(), field.state.scroll_x))
                .unwrap(),
            before
        );

        tree.update_widget(&handle, |field, _| assert!(!field.set_feedback(ControlValidationState::Error, true)))
            .unwrap();
        assert!(!tree.node(node).unwrap().dirty_layout && !tree.node(node).unwrap().dirty_paint);
        assert_eq!(tree.read_widget(&handle, |field| field.text().to_owned()).unwrap(), "4e");
    }
}
