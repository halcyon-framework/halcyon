use super::*;
use crate::{
    core::{
        app::RetainedSceneTestHarness,
        composition::{mount, widget},
        event::{FusedInputEvent, InteractionDomains, KeyCode, Modifiers, PhysicalKeyCode, PointerButton, PointerDevice, WindowId},
        event_router::EventRouter,
        layout::FlexParams,
        scene::SceneNode,
        text_engine::TextEngine,
        theme::Theme,
        widget_tree::WidgetTree,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::{actions::ActionRegistry, binding_registry::BindingRegistry},
    widgets::{
        button::Button,
        label::Label,
        readout::{Priority, PriorityBadge},
    },
};
use std::{cell::Cell, rc::Rc};

fn rects(nodes: &[SceneNode]) -> Vec<crate::core::scene::RectNode> {
    nodes
        .iter()
        .flat_map(|node| match node {
            SceneNode::Rect(rect) => vec![rect.clone()],
            SceneNode::Clip(node) => rects(&node.children),
            SceneNode::RetainedFragment(node) => rects(&node.children),
            _ => Vec::new(),
        })
        .collect()
}

fn badge_ink(nodes: &[SceneNode]) -> (crate::core::scene::PathNode, crate::core::scene::TextNode) {
    fn find(nodes: &[SceneNode], shapes: &mut Vec<crate::core::scene::PathNode>, figures: &mut Vec<crate::core::scene::TextNode>) {
        for node in nodes {
            match node {
                SceneNode::Path(path) => shapes.push(path.clone()),
                SceneNode::Text(run) => figures.push(run.clone()),
                SceneNode::Clip(node) => find(&node.children, shapes, figures),
                SceneNode::RetainedFragment(node) => find(&node.children, shapes, figures),
                _ => {}
            }
        }
    }
    let (mut shapes, mut figures) = (Vec::new(), Vec::new());
    find(nodes, &mut shapes, &mut figures);
    assert_eq!(shapes.len(), 1);
    assert_eq!(figures.len(), 1);
    (shapes.pop().unwrap(), figures.pop().unwrap())
}

#[test]
fn message_band_real_children_material_order_and_qualified_actions() {
    for theme in [Theme::dark(), Theme::light()] {
        for style in [
            MessageBandStyle::Notice,
            MessageBandStyle::Warning,
            MessageBandStyle::Critical,
            MessageBandStyle::SolidCritical,
        ] {
            let count = Rc::new(Cell::new(0));
            let send = count.clone();
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(Flex::row().with_message_band(style)), None, 0);
            let badge = mount(
                &mut tree,
                root,
                widget(PriorityBadge::new(Priority::Warning))
                    .with_flex(FlexParams::new(0.0, 0.0, 0.0))
                    .capture(),
            )
            .unwrap();
            let label = mount(
                &mut tree,
                root,
                widget(Label::new("Review the independent queue").with_feedback_ink(style.foreground()))
                    .with_flex(FlexParams::new(1.0, 1.0, 1.0))
                    .capture(),
            )
            .unwrap();
            let button = mount(
                &mut tree,
                root,
                widget(Button::with_text("Review").on_click(move || send.set(send.get() + 1)))
                    .with_flex(FlexParams::new(0.0, 0.0, 0.0))
                    .capture(),
            )
            .unwrap();
            let mut text = FontManagerTextEngine::new();
            let icons = crate::core::icons::builtin_registry();
            let mut harness = RetainedSceneTestHarness::new_at_scale(2.0);
            let mut measure = WidgetTree::new();
            let measured = measure.create_root(Box::new(Button::with_text("Review")), None, 0);
            RetainedSceneTestHarness::new_at_scale(2.0).frame(
                &mut measure,
                measured,
                Constraints::new(0.0, f32::INFINITY, 0.0, 26.0),
                &theme,
                &mut text,
                &icons,
            );
            let natural_button_width = measure.get_rect(measured).unwrap().width;
            let mut domains = InteractionDomains::new();
            let mut router = EventRouter::new();
            let mut registry = ActionRegistry::new();
            crate::runtime::builtins::register_builtin_actions(&mut registry);
            let mut bindings: BindingRegistry = registry.binding_registry;
            let mut first = None;
            for width in [340.0, 174.5] {
                harness.frame_with_appearance(
                    &mut tree,
                    root,
                    Constraints::tight(Size::new(width, 34.0)),
                    &theme,
                    &mut text,
                    &icons,
                    &domains,
                    WindowId::PRIMARY,
                );
                let button_node = tree.resolve_widget(&button).unwrap();
                let bounds = tree.get_absolute_paint_rect(button_node).unwrap();
                assert_eq!(bounds.height, 26.0);
                assert!((bounds.width - natural_button_width).abs() <= 0.001);
                assert!((bounds.right() - (width - 8.0)).abs() <= 0.001);
                assert!(bounds.right() <= width && bounds.y >= 3.0 && bounds.bottom() <= 31.0, "{style:?} width={width}, actual Button={bounds:?}");
                let badge_node = tree.resolve_widget(&badge).unwrap();
                assert_eq!(tree.get_rect(badge_node).unwrap().size(), Size::new(16.0, 16.0));
                let label_node = tree.resolve_widget(&label).unwrap();
                assert!(tree.get_absolute_paint_rect(label_node).unwrap().right() <= bounds.x - 8.0 + 0.001);
                let fragment = harness.local_fragment(tree.widget_id_for_node(root).unwrap()).unwrap();
                let faces = rects(&fragment);
                let (fill, edge) = theme.message_band_material(style);
                assert!(
                    faces
                        .iter()
                        .any(|face| face.rect == RectF::new(0.0, 0.0, width, 34.0) && face.color == fill.into() && face.z_index == 1)
                );
                let (shape, figure) = badge_ink(&harness.local_fragment(tree.widget_id_for_node(badge_node).unwrap()).unwrap());
                assert!(shape.path.bounds().width > 0.0 && shape.path.bounds().height > 0.0);
                assert_eq!(figure.text, "2");
                let numeral = text.shape_bound_text(&figure.text, figure.font_size, figure.binding.as_ref().unwrap()).unwrap();
                assert!(!numeral.glyphs.is_empty());
                assert_eq!(shape.z_index, crate::core::paint::LAYER_CONTENT);
                assert!(1 < shape.z_index && shape.z_index < figure.z_index);
                if let Some(edge) = edge {
                    assert!(
                        faces
                            .iter()
                            .any(|face| face.rect == RectF::new(0.0, 0.0, 3.0, 34.0) && face.color == edge.into() && face.z_index == 2)
                    );
                }
                let identity = tree.widget_id_for_node(button_node);
                if let Some(first) = first {
                    assert_eq!(identity, first);
                } else {
                    first = Some(identity);
                }
                tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, width, 34.0));
                let pos = bounds.center();
                assert_eq!(tree.hit_test(pos.x, pos.y).unwrap().widget_id, identity.unwrap());
                for down in [true, false] {
                    let event = if down {
                        FusedInputEvent::PointerDown {
                            window_id: WindowId::PRIMARY,
                            time: web_time::Instant::now(),
                            pos,
                            device: PointerDevice::Mouse,
                            button: PointerButton::Primary,
                            click_count: 1,
                        }
                    } else {
                        FusedInputEvent::PointerUp {
                            window_id: WindowId::PRIMARY,
                            time: web_time::Instant::now(),
                            pos,
                            device: PointerDevice::Mouse,
                            button: PointerButton::Primary,
                        }
                    };
                    router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
                }
            }
            assert_eq!(count.get(), 2, "one action per actual pointer gesture");
            router.request_focus_for_widget(&mut tree, first.unwrap().unwrap(), domains.primary_state_mut());
            for down in [true, false] {
                let event = if down {
                    FusedInputEvent::KeyDown {
                        window_id:    WindowId::PRIMARY,
                        time:         web_time::Instant::now(),
                        key_code:     KeyCode::Enter,
                        physical_key: PhysicalKeyCode::Unknown,
                        reservation:  None,
                        modifiers:    Modifiers::default(),
                        repeat:       false,
                    }
                } else {
                    FusedInputEvent::KeyUp {
                        window_id:    WindowId::PRIMARY,
                        time:         web_time::Instant::now(),
                        key_code:     KeyCode::Enter,
                        physical_key: PhysicalKeyCode::Unknown,
                        reservation:  None,
                        modifiers:    Modifiers::default(),
                    }
                };
                router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
            }
            assert_eq!(count.get(), 3, "ordinary keyboard activation stays with the real Button");
            assert!(!tree.node(root).unwrap().widget().focusable());
            assert!(!tree.node(root).unwrap().widget().hit_testable());
            assert_ne!(tree.hit_test(1.0, 17.0).map(|hit| hit.widget_id), tree.widget_id_for_node(root));
            assert!(!tree.node(root).unwrap().widget().needs_animation());
        }
    }
}

#[test]
fn message_band_equal_role_custom_material_and_default_geometry() {
    let mut plain = Flex::row();
    assert_eq!(plain.message_band(), None);
    assert!(plain.hit_testable(), "ordinary Flex keeps its existing participation");
    assert_eq!(plain.padding, EdgeInsets::zero());
    assert!(plain.set_message_band(MessageBandStyle::Warning));
    plain.band_layout_dirty = false;
    plain.band_paint_dirty = false;
    assert!(!plain.set_message_band(MessageBandStyle::Warning));
    assert!(!plain.band_layout_dirty && !plain.band_paint_dirty);
    let padding = plain.padding;
    assert!(plain.set_message_band(MessageBandStyle::Critical));
    assert_eq!(plain.padding, padding);
    assert!(!plain.band_layout_dirty && plain.band_paint_dirty);
    for mut theme in [Theme::dark(), Theme::light()] {
        theme.colors.semantic.warning = Color::from_hex(0x235677);
        assert_eq!(theme.feedback_ink(MessageBandStyle::Warning.foreground()), theme.colors.semantic.warning);
        let (fill, edge) = theme.message_band_material(MessageBandStyle::Warning);
        assert_eq!(fill, theme.colors.surfaces.level1.lerp(theme.colors.semantic.warning, 0.16));
        assert_eq!(edge, Some(theme.colors.semantic.warning));
        let literal = Color::from_hex(0x274938);
        let band = Flex::row().with_message_band(MessageBandStyle::Warning).with_background(literal);
        assert_eq!(band.background, Some(literal));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(band), None, 0);
        let mut text = FontManagerTextEngine::new();
        let icons = crate::core::icons::builtin_registry();
        let mut frames = RetainedSceneTestHarness::new();
        frames.frame(&mut tree, root, Constraints::tight(Size::new(240.5, 34.0)), &theme, &mut text, &icons);
        let emitted = rects(&frames.local_fragment(tree.widget_id_for_node(root).unwrap()).unwrap());
        assert!(
            emitted
                .iter()
                .any(|face| face.rect == RectF::new(0.0, 0.0, 240.5, 34.0) && face.color == literal.into() && face.z_index == 1)
        );
    }
}
