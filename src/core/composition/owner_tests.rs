//! Registered under WidgetTree solely for its private lazy mount facts.
use super::*;
use crate::core::app::RetainedSceneTestHarness;
use crate::core::composition::{build, flex, mount, widget};
use crate::core::layout::{EdgeInsets, FlexParams};
use crate::core::scene::SceneNode;
use crate::core::theme::Theme;
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::widgets::{flex::Flex, label::Label};

#[test]
fn composition_only_requested_captures_initialize_lazy_mount_liveness() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let (container, ((), leaf, ())) = mount(
        &mut tree,
        root,
        flex(
            Flex::row(),
            (
                widget(Label::new("static")),
                widget(Label::new("captured")).capture(),
                flex(Flex::column(), ()),
            ),
        )
        .capture(),
    )
    .unwrap();
    let captured = [
        tree.resolve_widget(&container).unwrap(),
        tree.resolve_widget(&leaf).unwrap(),
    ];
    for (index, node) in tree
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(i, n)| n.as_ref().map(|n| (i, n)))
    {
        assert_eq!(
            node.concrete_mount.live.get().is_some(),
            captured.contains(&NodeId(index))
        );
    }
}

#[test]
fn composition_scoped_children_keep_static_mount_liveness_uninitialized() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let handle = mount(
        &mut tree,
        root,
        flex(
            Flex::column(),
            build(|scope| {
                for caption in ["one", "two"] {
                    scope.mount(widget(Label::new(caption)))?;
                }
                scope.mount(widget(Label::new("captured")).capture())
            }),
        ),
    )
    .unwrap();
    let captured = tree.resolve_widget(&handle).unwrap();
    for (index, node) in tree
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(i, n)| n.as_ref().map(|n| (i, n)))
    {
        assert_eq!(
            node.concrete_mount.live.get().is_some(),
            NodeId(index) == captured
        );
    }
}

fn captions(nodes: &[SceneNode], output: &mut Vec<(String, Point, f32)>) {
    for node in nodes {
        match node {
            SceneNode::Text(text) => {
                output.push((text.text.clone(), text.position, text.font_size))
            }
            SceneNode::RetainedFragment(fragment) => captions(&fragment.children, output),
            SceneNode::Clip(clip) => captions(&clip.children, output),
            SceneNode::Layer(layer) => captions(&layer.children, output),
            SceneNode::Scroll(scroll) => captions(&scroll.children, output),
            _ => {}
        }
    }
}

#[test]
fn composition_equivalent_ordinary_layout_and_retained_projection_settle_without_replacement() {
    fn build(recipe: bool) -> (WidgetTree, NodeId, WidgetHandle<Label>) {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let layout = || {
            Flex::column()
                .with_padding(EdgeInsets::all(20.0))
                .with_spacing(12.0)
        };
        let status = if recipe {
            let ((), status) = mount(
                &mut tree,
                root,
                flex(
                    layout(),
                    (
                        widget(Label::new("Hello")).with_flex(FlexParams::fixed(24.0)),
                        widget(Label::new("Clicks: 0"))
                            .with_flex(FlexParams::fixed(23.0))
                            .capture(),
                    ),
                ),
            )
            .unwrap();
            status
        } else {
            let column = tree.add_child(root, Box::new(layout()), None, 0);
            let hello = tree.add_child(column, Box::new(Label::new("Hello")), None, 0);
            tree.set_flex(hello, FlexParams::fixed(24.0));
            let status = tree.add_child(column, Box::new(Label::new("Clicks: 0")), None, 0);
            tree.set_flex(status, FlexParams::fixed(23.0));
            tree.widget_handle::<Label>(status).unwrap()
        };
        (tree, root, status)
    }
    let (mut recipe, root, status) = build(true);
    let (mut manual, manual_root, manual_status) = build(false);
    let mut actual = RetainedSceneTestHarness::new();
    let mut baseline = RetainedSceneTestHarness::new();
    let mut text = FontManagerTextEngine::new();
    let icons = crate::core::icons::builtin_registry();
    let theme = Theme::light();
    let constraints = Constraints::tight(Size::new(440.0, 260.0));
    let first = actual.frame(&mut recipe, root, constraints, &theme, &mut text, &icons);
    let prior = baseline.frame(
        &mut manual,
        manual_root,
        constraints,
        &theme,
        &mut text,
        &icons,
    );
    let mut actual_text = Vec::new();
    let mut prior_text = Vec::new();
    captions(&first.scene_root, &mut actual_text);
    captions(&prior.scene_root, &mut prior_text);
    assert_eq!(actual_text, prior_text);
    for (a, b) in recipe
        .nodes
        .iter()
        .flatten()
        .zip(manual.nodes.iter().flatten())
    {
        assert_eq!(a.absolute_paint_rect, b.absolute_paint_rect);
        assert_eq!(a.flex, b.flex);
    }
    assert_eq!(
        recipe.nodes.iter().flatten().count(),
        manual.nodes.iter().flatten().count()
    );
    let owner = recipe
        .widget_id_for_node(recipe.resolve_widget(&status).unwrap())
        .unwrap();
    let first = actual.local_fragment(owner).unwrap();
    for (tree, handle) in [(&mut recipe, &status), (&mut manual, &manual_status)] {
        tree.update_widget(handle, |label, effects| {
            label.set_text("Clicks: 3");
            effects.invalidate_layout();
        })
        .unwrap();
    }
    let updated = actual.frame(&mut recipe, root, constraints, &theme, &mut text, &icons);
    let expected = baseline.frame(
        &mut manual,
        manual_root,
        constraints,
        &theme,
        &mut text,
        &icons,
    );
    let mut actual_text = Vec::new();
    let mut prior_text = Vec::new();
    captions(&updated.scene_root, &mut actual_text);
    captions(&expected.scene_root, &mut prior_text);
    assert_eq!(actual_text, prior_text);
    assert!(actual_text.iter().any(|(text, _, _)| text == "Clicks: 3"));
    assert!(!Arc::ptr_eq(&first, &actual.local_fragment(owner).unwrap()));
    assert!(
        !actual
            .frame(&mut recipe, root, constraints, &theme, &mut text, &icons)
            .scene_built
    );
}
