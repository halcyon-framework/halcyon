use super::*;
use crate::{
    core::{app::RetainedSceneTestHarness, scene::SceneNode, theme::FeedbackTextRole, widget_tree::WidgetTree},
    platform::font_manager_text_engine::FontManagerTextEngine,
};

fn ink(nodes: &[SceneNode]) -> Option<crate::core::scene::TextNode> {
    nodes.iter().find_map(|node| match node {
        SceneNode::Text(run) => Some(run.clone()),
        SceneNode::Clip(node) => ink(&node.children),
        SceneNode::RetainedFragment(node) => ink(&node.children),
        _ => None,
    })
}

#[test]
fn feedback_ink_live_palette_customization_literal_precedence_and_equal_echo() {
    let mut text = FontManagerTextEngine::new();
    let icons = crate::core::icons::builtin_registry();
    for role in [
        FeedbackTextRole::Error,
        FeedbackTextRole::Warning,
        FeedbackTextRole::Success,
        FeedbackTextRole::Pending,
        FeedbackTextRole::Secondary,
        FeedbackTextRole::OnCritical,
    ] {
        let label = Label::new("Review station B").with_feedback_ink(role);
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(label), None, 0);
        let handle = tree.widget_handle::<Label>(root).unwrap();
        let identity = tree.widget_id_for_node(root).unwrap();
        let mut harness = RetainedSceneTestHarness::new();
        for mut theme in [Theme::dark(), Theme::light(), Theme::dark()] {
            theme.colors.semantic.error = Color::from_hex(0x9a3565);
            theme.colors.semantic.warning = Color::from_hex(0x996c24);
            harness.frame(&mut tree, root, Constraints::tight(Size::new(280.0, 26.0)), &theme, &mut text, &icons);
            let run = ink(&harness.local_fragment(identity).unwrap()).unwrap();
            assert_eq!(run.color, theme.feedback_ink(role).into());
            if role == FeedbackTextRole::Success {
                let expected = Color::from_hex(if theme.is_dark() { 0x7cc48f } else { 0x28733d });
                assert_eq!(theme.feedback_ink(role), expected);
                assert_eq!(run.color, expected.into(), "the independently specified healthy ink reaches the actual Label");
                let authored = Color::from_hex(0x356a71);
                theme.colors.semantic.success = authored;
                assert_eq!(theme.feedback_ink(role), authored);
                // This local retained fixture supplies the ordinary theme paint
                // invalidation that the application theme owner publishes.
                tree.mark_paint_dirty(root);
                harness.frame(&mut tree, root, Constraints::tight(Size::new(280.0, 26.0)), &theme, &mut text, &icons);
                assert_eq!(ink(&harness.local_fragment(identity).unwrap()).unwrap().color, authored.into());
            }
            assert_eq!(run.text, "Review station B");
            tree.update_widget(&handle, |label, _| assert!(!label.set_feedback_ink(Some(role)))).unwrap();
            let literal = Color::from_hex(0x446688);
            tree.update_widget(&handle, |label, effects| {
                label.color = Some(literal);
                effects.invalidate_paint();
            })
            .unwrap();
            harness.frame(&mut tree, root, Constraints::tight(Size::new(280.0, 26.0)), &theme, &mut text, &icons);
            assert_eq!(ink(&harness.local_fragment(identity).unwrap()).unwrap().color, literal.into());
            tree.update_widget(&handle, |label, effects| {
                label.color = None;
                effects.invalidate_paint();
            })
            .unwrap();
        }
        assert_eq!(tree.widget_id_for_node(root), Some(identity));
    }
}
