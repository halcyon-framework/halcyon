//! Registered under WidgetTree solely for its private lazy mount facts.
use super::*;
use crate::{
    core::{
        app::RetainedSceneTestHarness,
        composition::{build, flex, mount, widget},
        layout::{EdgeInsets, FlexParams},
        scene::SceneNode,
        theme::Theme,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    widgets::{flex::Flex, label::Label},
};

#[test]
fn composition_list_view_capture_adds_only_requested_host_and_body_liveness() {
    use crate::{
        core::{composition::list_view, scroll_container::HorizontalScrollLink},
        widgets::{
            list_view::ListView,
            tabular_view::{
                column::ColumnId,
                data_adapter::{CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, UniverseMode, ValueState},
                row::RowId,
            },
        },
    };
    use std::{cell::Cell, rc::Rc};
    struct Source;
    impl DataSource for Source {
        fn extent(&self) -> Extent {
            Extent::Exact(0)
        }
        fn mode(&self) -> UniverseMode {
            UniverseMode::Snapshot
        }
        fn read_cell(&self, _: RowId, _: ColumnId) -> ValueState<CellValue> {
            ValueState::Missing
        }
        fn capabilities(&self, _: RowId, _: ColumnId) -> CellCapabilities {
            CellCapabilities::default()
        }
        fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
            Vec::new()
        }
    }
    let mut facts = Vec::new();
    for mode in 0..3 {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let mut list = ListView::new(Source);
        list.add_column("Value", 180.0);
        let captured = match mode {
            0 => {
                let link = HorizontalScrollLink::new();
                let freeze = Rc::new(Cell::new(false));
                list.set_horizontal_scroll_link(link.clone(), freeze.clone());
                let scroll = list.take_body_scroll_area().with_horizontal_scroll_link(link).with_horizontal_freeze(freeze);
                let body = list.create_body_widget();
                let footer = list.create_footer_widget();
                let host = tree.add_child(root, Box::new(list), None, 0);
                let scroll = tree.add_child(host, Box::new(scroll), None, 0);
                let body = tree.add_child(scroll, Box::new(body), None, 0);
                tree.add_child(host, Box::new(footer), None, 0);
                tree.node_mut(scroll)
                    .unwrap()
                    .widget_mut()
                    .as_any_mut()
                    .downcast_mut::<crate::widgets::scroll_area::ScrollArea>()
                    .unwrap()
                    .wire_content(body);
                Vec::new()
            }
            1 => {
                mount(&mut tree, root, list_view(list)).unwrap();
                Vec::new()
            }
            _ => {
                let result = mount(&mut tree, root, list_view(list).capture()).unwrap();
                vec![tree.resolve_widget(result.handle()).unwrap(), result.body_node(&tree).unwrap()]
            }
        };
        facts.push(
            tree.nodes
                .iter()
                .enumerate()
                .filter_map(|(i, n)| {
                    n.as_ref()
                        .map(|n| (NodeId(i), n.concrete_mount.live.get().is_some(), captured.contains(&NodeId(i))))
                })
                .collect::<Vec<_>>(),
        );
    }
    assert_eq!(facts[0], facts[1], "uncaptured adapter adds no identity records over ordinary assembly");
    assert_eq!(facts[0].len(), 5);
    for (baseline, captured) in facts[0].iter().zip(&facts[2]) {
        assert_eq!(baseline.0, captured.0);
        assert_eq!(captured.1, baseline.1 || captured.2);
    }
}

#[test]
fn composition_only_requested_captures_initialize_lazy_mount_liveness() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let (container, ((), leaf, ())) =
        mount(&mut tree, root, flex(Flex::row(), (widget(Label::new("static")), widget(Label::new("captured")).capture(), flex(Flex::column(), ()))).capture())
            .unwrap();
    let captured = [tree.resolve_widget(&container).unwrap(), tree.resolve_widget(&leaf).unwrap()];
    for (index, node) in tree.nodes.iter().enumerate().filter_map(|(i, n)| n.as_ref().map(|n| (i, n))) {
        assert_eq!(node.concrete_mount.live.get().is_some(), captured.contains(&NodeId(index)));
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
    for (index, node) in tree.nodes.iter().enumerate().filter_map(|(i, n)| n.as_ref().map(|n| (i, n))) {
        assert_eq!(node.concrete_mount.live.get().is_some(), NodeId(index) == captured);
    }
}

fn captions(nodes: &[SceneNode], output: &mut Vec<(String, Point, f32)>) {
    for node in nodes {
        match node {
            SceneNode::Text(text) => output.push((text.text.clone(), text.position, text.font_size)),
            SceneNode::RetainedFragment(fragment) => captions(&fragment.children, output),
            SceneNode::Clip(clip) => captions(&clip.children, output),
            SceneNode::Layer(layer) => captions(&layer.children, output),
            SceneNode::Scroll(scroll) => captions(&scroll.children, output),
            _ => {}
        }
    }
}

#[test]
fn composition_modal_frame_installs_complete_order_without_private_host_capture() {
    use crate::core::composition::modal_frame;
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let body = mount(&mut tree, root, modal_frame("Form", widget(Label::new("Body")).capture())).unwrap();
    let body_node = tree.resolve_widget(&body).unwrap();
    let host = tree.parent(body_node).unwrap();

    let order = &tree.control_subtree_orders[&host];
    assert_eq!(order.members, [(body_node, tree.widget_id_for_node(body_node).unwrap())]);
    assert_eq!(order.placement, ControlSubtreePlacement::Main { z_index: 16 });
    for (index, node) in tree.nodes.iter().enumerate().filter_map(|(i, n)| n.as_ref().map(|n| (i, n))) {
        assert_eq!(node.concrete_mount.live.get().is_some(), NodeId(index) == body_node);
    }
}

#[test]
fn composition_equivalent_ordinary_layout_and_retained_projection_settle_without_replacement() {
    fn build(recipe: bool) -> (WidgetTree, NodeId, WidgetHandle<Label>) {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let layout = || Flex::column().with_padding(EdgeInsets::all(20.0)).with_spacing(12.0);
        let status = if recipe {
            let ((), status) = mount(
                &mut tree,
                root,
                flex(
                    layout(),
                    (
                        widget(Label::new("Hello")).with_flex(FlexParams::fixed(24.0)),
                        widget(Label::new("Clicks: 0")).with_flex(FlexParams::fixed(23.0)).capture(),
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
    let prior = baseline.frame(&mut manual, manual_root, constraints, &theme, &mut text, &icons);
    let mut actual_text = Vec::new();
    let mut prior_text = Vec::new();
    captions(&first.scene_root, &mut actual_text);
    captions(&prior.scene_root, &mut prior_text);
    assert_eq!(actual_text, prior_text);
    for (a, b) in recipe.nodes.iter().flatten().zip(manual.nodes.iter().flatten()) {
        assert_eq!(a.absolute_paint_rect, b.absolute_paint_rect);
        assert_eq!(a.flex, b.flex);
    }
    assert_eq!(recipe.nodes.iter().flatten().count(), manual.nodes.iter().flatten().count());
    let owner = recipe.widget_id_for_node(recipe.resolve_widget(&status).unwrap()).unwrap();
    let first = actual.local_fragment(owner).unwrap();
    for (tree, handle) in [(&mut recipe, &status), (&mut manual, &manual_status)] {
        tree.update_widget(handle, |label, effects| {
            label.set_text("Clicks: 3");
            effects.invalidate_layout();
        })
        .unwrap();
    }
    let updated = actual.frame(&mut recipe, root, constraints, &theme, &mut text, &icons);
    let expected = baseline.frame(&mut manual, manual_root, constraints, &theme, &mut text, &icons);
    let mut actual_text = Vec::new();
    let mut prior_text = Vec::new();
    captions(&updated.scene_root, &mut actual_text);
    captions(&expected.scene_root, &mut prior_text);
    assert_eq!(actual_text, prior_text);
    assert!(actual_text.iter().any(|(text, _, _)| text == "Clicks: 3"));
    assert!(!Arc::ptr_eq(&first, &actual.local_fragment(owner).unwrap()));
    assert!(!actual.frame(&mut recipe, root, constraints, &theme, &mut text, &icons).scene_built);
}
