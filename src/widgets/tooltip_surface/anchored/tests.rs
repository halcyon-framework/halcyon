use super::*;
use crate::{
    core::{
        app::RetainedSceneTestHarness,
        composition::{flex, mount, scroll_area, widget},
        event::{FusedInputEvent, InteractionDomains, PointerButton, PointerDevice, WindowId},
        event_router::EventRouter,
        hit_test::HIT_TEST_ACCEL_THRESHOLD,
        icons::builtin_registry,
        layout::{Alignment, Constraints, EdgeInsets, FlexParams},
        math::Size,
        scene::SceneNode,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::binding_registry::BindingRegistry,
    widgets::{button::Button, flex::Flex, retained_slot::RetainedSlot, scroll_area::ScrollArea},
};
use std::{cell::Cell, rc::Rc};

fn contains_text(nodes: &[SceneNode], text: &str) -> bool {
    nodes.iter().any(|node| match node {
        SceneNode::Text(run) => run.text == text,
        SceneNode::Clip(clip) => contains_text(&clip.children, text),
        SceneNode::RetainedFragment(fragment) => contains_text(&fragment.children, text),
        _ => false,
    })
}

#[test]
fn passive_hint_placement_qualifies_and_restores_real_targets() {
    for size in [Size::new(196.0, 24.0), Size::new(24.0, 196.0)] {
        let workspace = RectF::new(0.2, 0.2, 220.0, 220.0);
        let exact = passive_hint_rect(RectF::new(90.0, 80.0, 40.0, 26.0), size, workspace, &[]).unwrap();
        let safe = workspace.expand(-12.0);
        assert!(exact.x >= safe.x && exact.y >= safe.y && exact.right() <= safe.right() && exact.bottom() <= safe.bottom());
    }
    let below = passive_hint_rect(RectF::new(100.0, 100.0, 80.0, 26.0), Size::new(120.0, 24.0), RectF::new(20.0, 30.0, 400.0, 300.0), &[]).unwrap();
    assert_eq!(below.y, 134.0);
    assert!(passive_hint_rect(RectF::new(100.0, 100.0, 80.0, 26.0), Size::new(500.0, 24.0), RectF::new(20.0, 30.0, 400.0, 300.0), &[]).is_none());

    for theme in [Theme::dark(), Theme::light()] {
        let visible_slot = Rc::new(Cell::new(true));
        let visibility = visible_slot.clone();
        let clicks = Rc::new(Cell::new(0));
        let count = clicks.clone();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
        let workspace = tree.widget_handle::<Flex>(root).unwrap();
        let (body, (slot, other)) = mount(
            &mut tree,
            root,
            scroll_area(
                flex(
                    Flex::column()
                        .with_spacing(6.0)
                        .with_padding(EdgeInsets::all(12.0))
                        .with_align_items(Alignment::Start),
                    (widget(RetainedSlot::new().with_visibility(move || visibility.get())).capture(), widget(Button::with_text("Other action")).capture()),
                )
                .capture(),
            )
            .with_flex(FlexParams::new(1.0, 1.0, 1.0)),
        )
        .unwrap();
        let body_node = tree.resolve_widget(&body).unwrap();
        // A realized set of ordinary actions exercises the normal accelerated path.
        let selected = Rc::new(Cell::new(None));
        let mut actions = Vec::new();
        for index in 0..HIT_TEST_ACCEL_THRESHOLD {
            let selected = selected.clone();
            let node =
                tree.add_child(body_node, Box::new(Button::with_text(format!("Action {}", index + 1)).on_click(move || selected.set(Some(index)))), None, 0);
            actions.push(tree.widget_handle::<Button>(node).unwrap());
        }
        let scroll_node = tree.node(body_node).unwrap().parent.unwrap();
        let scroll = tree.widget_handle::<ScrollArea>(scroll_node).unwrap();
        let slot_node = tree.resolve_widget(&slot).unwrap();
        let target_node = tree.add_child(slot_node, Box::new(Button::with_text("Target counter").on_click(move || count.set(count.get() + 1))), None, 0);
        let target = tree.widget_handle::<Button>(target_node).unwrap();
        let surface = mount(&mut tree, root, widget(TooltipSurface::new()).capture().with_flex(FlexParams::fixed(0.0))).unwrap();
        let payload = TooltipPayload::Text("Explicit instruction".into());
        assert!(
            tree.place_passive_hint(&surface, &workspace, &target, payload.clone(), &[other.erase()])
                .unwrap()
        );
        let mut harness = RetainedSceneTestHarness::new_at_scale(1.25);
        let mut text = FontManagerTextEngine::new();
        let icons = builtin_registry();
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let mut bindings = BindingRegistry::new();
        let frame = |tree: &mut WidgetTree, width, harness: &mut RetainedSceneTestHarness, text: &mut FontManagerTextEngine, domains: &InteractionDomains| {
            harness.frame_with_appearance(tree, root, Constraints::tight(Size::new(width, 260.0)), &theme, text, &icons, domains, WindowId::PRIMARY)
        };
        let first = frame(&mut tree, 500.0, &mut harness, &mut text, &domains);
        assert!(contains_text(&first.scene_root, "Explicit instruction"));
        assert!(first.tooltip_triggers.is_empty());
        let (shown, anchor) = tree.read_widget(&surface, |hint| (hint.visible, hint.anchor)).unwrap();
        assert!(shown);
        tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, 500.0, 260.0));
        assert!(tree.has_current_hit_test_grid());
        tree.prepare_passive_hints(root, &theme, &mut text, 1.25, &Default::default());
        assert!(tree.has_current_hit_test_grid(), "equal preparation must not take mutable node access");
        tree.place_passive_hint(&surface, &workspace, &target, payload.clone(), &[other.erase()])
            .unwrap();
        assert!(tree.has_current_hit_test_grid(), "an equal offer leaves the hit grid intact");
        let hint_size = measure_text(&mut text, &theme, "Explicit instruction");
        let bounds = RectF::new(anchor.x, anchor.y, hint_size.width, hint_size.height);
        let other_rect = tree.get_absolute_paint_rect(tree.resolve_widget(&other).unwrap()).unwrap();
        assert!(bounds.intersection(&other_rect).is_none());
        assert!(bounds.x >= 12.0 && bounds.y >= 12.0 && bounds.right() <= 488.0 && bounds.bottom() <= 248.0);
        tree.read_widget(&surface, |hint| assert!(!hint.hit_testable() && !hint.focusable() && !hint.capture_eligible()))
            .unwrap();
        let point = tree.get_absolute_paint_rect(target_node).unwrap().center();
        for shown in [true, false] {
            if !shown {
                tree.clear_passive_hint(&surface).unwrap();
                frame(&mut tree, 500.0, &mut harness, &mut text, &domains);
            }
            for event in [
                FusedInputEvent::PointerDown {
                    window_id:   WindowId::PRIMARY,
                    time:        web_time::Instant::now(),
                    pos:         point,
                    device:      PointerDevice::Mouse,
                    button:      PointerButton::Primary,
                    click_count: 1,
                },
                FusedInputEvent::PointerUp {
                    window_id: WindowId::PRIMARY,
                    time:      web_time::Instant::now(),
                    pos:       point,
                    device:    PointerDevice::Mouse,
                    button:    PointerButton::Primary,
                },
            ] {
                router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
            }
        }
        assert_eq!(clicks.get(), 2);
        let action = tree.get_absolute_paint_rect(tree.resolve_widget(&actions[0]).unwrap()).unwrap().center();
        for event in [
            FusedInputEvent::PointerDown {
                window_id:   WindowId::PRIMARY,
                time:        web_time::Instant::now(),
                pos:         action,
                device:      PointerDevice::Mouse,
                button:      PointerButton::Primary,
                click_count: 1,
            },
            FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time:      web_time::Instant::now(),
                pos:       action,
                device:    PointerDevice::Mouse,
                button:    PointerButton::Primary,
            },
        ] {
            router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
        }
        assert_eq!(selected.get(), Some(0));
        tree.place_passive_hint(&surface, &workspace, &target, payload.clone(), &[other.erase()])
            .unwrap();
        frame(&mut tree, 500.0, &mut harness, &mut text, &domains);

        // A real scroll changes the next presented hint without pointer motion.
        tree.update_widget(&scroll, |scroll, effects| {
            scroll.scroll_to(0.0, 100.0);
            effects.invalidate_paint();
        })
        .unwrap();
        let clipped = frame(&mut tree, 500.0, &mut harness, &mut text, &domains);
        assert!(!contains_text(&clipped.scene_root, "Explicit instruction"));
        tree.read_widget(&surface, |hint| assert!(!hint.visible)).unwrap();
        tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, 500.0, 260.0));
        tree.prepare_passive_hints(root, &theme, &mut text, 1.25, &Default::default());
        assert!(tree.has_current_hit_test_grid(), "equal hidden preparation is inert");
        tree.update_widget(&scroll, |scroll, effects| {
            scroll.scroll_to(0.0, 0.0);
            effects.invalidate_paint();
        })
        .unwrap();
        frame(&mut tree, 500.0, &mut harness, &mut text, &domains);
        tree.read_widget(&surface, |hint| assert!(hint.visible)).unwrap();

        frame(&mut tree, 60.0, &mut harness, &mut text, &domains);
        tree.read_widget(&surface, |hint| assert!(!hint.visible)).unwrap();
        frame(&mut tree, 500.0, &mut harness, &mut text, &domains);
        tree.read_widget(&surface, |hint| assert!(hint.visible)).unwrap();
        visible_slot.set(false);
        tree.update_widget(&slot, |_, effects| effects.invalidate_layout()).unwrap();
        frame(&mut tree, 500.0, &mut harness, &mut text, &domains);
        tree.read_widget(&surface, |hint| assert!(!hint.visible)).unwrap();
        visible_slot.set(true);
        tree.update_widget(&slot, |_, effects| effects.invalidate_layout()).unwrap();
        frame(&mut tree, 500.0, &mut harness, &mut text, &domains);
        tree.read_widget(&surface, |hint| assert!(hint.visible)).unwrap();

        tree.remove_node(target_node);
        let successor = tree.add_child(slot_node, Box::new(Button::with_text("Successor")), None, 0);
        let successor = tree.widget_handle::<Button>(successor).unwrap();
        frame(&mut tree, 500.0, &mut harness, &mut text, &domains);
        tree.read_widget(&surface, |hint| assert!(!hint.visible)).unwrap();
        assert_eq!(tree.resolve_widget(&target), Err(WidgetAccessError::RetiredMount));
        assert!(
            tree.place_passive_hint(&surface, &workspace, &successor, payload.clone(), &[other.erase()])
                .unwrap()
        );
        frame(&mut tree, 500.0, &mut harness, &mut text, &domains);
        tree.read_widget(&surface, |hint| assert!(hint.visible)).unwrap();
        assert!(!tree.place_passive_hint(&surface, &body, &successor, payload.clone(), &[]).unwrap(), "surface is outside the declared narrower workspace");
        tree.read_widget(&surface, |hint| assert!(!hint.visible)).unwrap();
        tree.place_passive_hint(&surface, &workspace, &successor, payload.clone(), &[other.erase()])
            .unwrap();
        frame(&mut tree, 500.0, &mut harness, &mut text, &domains);
        tree.read_widget(&surface, |hint| assert!(hint.visible)).unwrap();
        tree.observe_host_allocation(slot_node, Constraints::tight(Size::new(120.0, 26.0)), 1.25);
        tree.prepare_passive_hints(root, &theme, &mut text, 1.25, &Default::default());
        tree.read_widget(&surface, |hint| assert!(!hint.visible)).unwrap();
        assert!(
            !tree.place_passive_hint(&surface, &workspace, &successor, payload, &[other.erase()]).unwrap(),
            "a subtree alone does not qualify a different allocated host"
        );
    }
}
