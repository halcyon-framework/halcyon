use super::*;
use halcyon::{
    core::{
        app::{EngineTicker, compute_absolute_paint_rects, compute_absolute_positions, layout_tree, paint_tree},
        event::{FusedInputEvent, InteractionDomains, KeyCode, Modifiers, PhysicalKeyCode, WindowId},
        event_router::EventRouter,
        icons::builtin_registry,
        layout::Constraints,
        math::{Point, RectF, Size},
        rect_authority::{LayoutAuthorityGuard, PaintAuthorityGuard},
        scene::SceneNode,
        theme::Theme,
    },
    model::navigation_host::{GuardDecision, NavigationGuard, NavigationState},
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::binding_registry::BindingRegistry,
};

#[test]
fn breadcrumbs_location_history_and_up_preserve_complete_entries_and_guards() {
    let example = BreadcrumbsExample::new();
    let root = example.locations.location(0).entry.clone();
    assert_eq!(example.host.control_projection().path, example.locations.path(&[0, 10]));
    let jump = example.locations.intent(&example.host, Command::Compressor).unwrap();
    assert!(matches!(example.host.execute(jump, None, None), Ok(NavigationOutcome::Committed { .. })));
    assert_eq!(example.host.control_projection().path, example.locations.path(&[0, 11, 12]));
    example.host.execute(NavigationIntent::HistoryBack, None, None).unwrap();
    assert_eq!(example.host.control_projection().path, example.locations.path(&[0, 10]));
    example.host.execute(NavigationIntent::HistoryForward, None, None).unwrap();
    example.host.execute(NavigationIntent::NavigateUp, None, None).unwrap();
    assert_eq!(example.host.control_projection().path, example.locations.path(&[0, 11]));
    example.host.execute(NavigationIntent::HistoryBack, None, None).unwrap();
    assert_eq!(example.host.control_projection().path, example.locations.path(&[0, 11, 12]));
    let prefix = example.locations.prefix(&example.host.control_projection(), CrumbId(0)).unwrap();
    assert_eq!(prefix, NavigationIntent::NavigatePath(vec![root.clone()]));
    assert_eq!(example.locations.prefix(&example.host.control_projection(), CrumbId(1)), None, "no guessed route for an absent crumb");
    let same = example.host.control_projection();
    assert_eq!(example.host.execute(NavigationIntent::NavigatePath(same.path.clone()), None, None).unwrap(), NavigationOutcome::NoOp);
    assert_eq!(example.host.control_projection(), same);
    let wrong = NavigationEntry::new(root.node_id());
    assert_eq!(example.host.execute(NavigationIntent::NavigatePath(vec![wrong]), None, None).unwrap(), NavigationOutcome::Unavailable);
    assert_eq!(example.host.control_projection(), same);

    struct Deny;
    impl NavigationGuard for Deny {
        fn evaluate(
            &self,
            _: &NavigationIntent,
            _: &NavigationIntent,
            _: &NavigationState,
            _: &NavigationState,
            _: Option<&dyn std::any::Any>,
        ) -> GuardDecision {
            GuardDecision::Deny
        }
    }
    let mut host = NavigationHost::new(root.clone());
    host.set_guard(Box::new(Deny));
    assert_eq!(
        host.execute(NavigationIntent::NavigatePath(example.locations.path(&[0, 11, 12])), None, None)
            .unwrap(),
        NavigationOutcome::Denied
    );
    assert_eq!(host.control_projection().path, [root]);
}

#[test]
fn breadcrumbs_location_native_projection_is_flat_responsive_and_keyboard_driven() {
    fn texts(nodes: &[SceneNode], captions: &mut Vec<(String, halcyon::core::scene::Color)>) {
        for node in nodes {
            match node {
                SceneNode::Text(text) => captions.push((text.text.clone(), text.color)),
                SceneNode::Clip(clip) => texts(&clip.children, captions),
                SceneNode::RetainedFragment(fragment) => texts(&fragment.children, captions),
                _ => {}
            }
        }
    }
    for theme in [Theme::dark(), Theme::light()] {
        let example = BreadcrumbsExample::new();
        example
            .host
            .execute(example.locations.intent(&example.host, Command::LongPath).unwrap(), None, None)
            .unwrap();
        let projection = example.host.control_projection();
        let mut crumbs = projected_crumbs(&example.locations, &projection, example.sink.clone());
        let (controller, sink) = dropdown_menu_handle();
        crumbs.enable_dropdown(controller, sink, vec![]);
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
        let node = tree.add_child(root, Box::new(crumbs), None, 0);
        let owner = tree.widget_id_for_node(node).unwrap();
        let mut text = FontManagerTextEngine::new();
        let mut ticker = EngineTicker::new(web_time::Instant::now());
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let mut bindings = BindingRegistry::new();
        let frame = |tree: &mut WidgetTree, width: f32, text: &mut FontManagerTextEngine, domains: &InteractionDomains| {
            {
                let _layout = LayoutAuthorityGuard::enter();
                layout_tree(tree, root, Constraints::tight(Size::new(width, 260.0)), &theme, text, None);
                compute_absolute_positions(tree, root, Point::zero());
                compute_absolute_paint_rects(tree, root, Point::zero());
                tree.compute_viewports(root);
            }
            tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, width, 260.0));
            let _paint = PaintAuthorityGuard::enter();
            paint_tree(
                tree,
                root,
                &theme,
                text,
                &builtin_registry(),
                0,
                &Default::default(),
                &Default::default(),
                1.0,
                None,
                &mut Vec::new(),
                None,
                domains.primary_state().focus_manager.focused(),
                domains.primary_state().keyboard_mode,
            )
            .0
        };
        for width in [1000.0, 130.0, 1000.0] {
            ticker.begin_frame();
            let scene = frame(&mut tree, width, &mut text, &domains);
            let mut captions = Vec::new();
            texts(&scene.root, &mut captions);
            assert!(!captions.is_empty());
            if width == 1000.0 {
                assert!(captions.contains(&("Plant".into(), theme.colors.typography.secondary.into())));
                assert!(captions.contains(&("Network settings".into(), theme.colors.typography.primary.into())));
                assert!(!captions.iter().any(|(caption, _)| caption == "…"));
            } else {
                assert!(captions.iter().any(|(caption, _)| caption == "…"), "offer={width}, allocation={:?}, captions={captions:?}", tree.get_rect(node));
                assert!(captions.len() < projection.path.len() * 2 - 1);
            }
            assert_eq!(example.sink.take(), None);
        }
        router.request_focus_for_widget(&mut tree, owner, domains.primary_state_mut());
        for event in [
            FusedInputEvent::KeyDown {
                window_id:    WindowId::PRIMARY,
                time:         web_time::Instant::now(),
                key_code:     KeyCode::Enter,
                physical_key: PhysicalKeyCode::Enter,
                reservation:  None,
                modifiers:    Modifiers::default(),
                repeat:       false,
            },
            FusedInputEvent::KeyUp {
                window_id:    WindowId::PRIMARY,
                time:         web_time::Instant::now(),
                key_code:     KeyCode::Enter,
                physical_key: PhysicalKeyCode::Enter,
                reservation:  None,
                modifiers:    Modifiers::default(),
            },
        ] {
            router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
        }
        assert_eq!(example.sink.take(), Some(CrumbId(0)));
        assert_eq!(example.sink.take(), None);
        assert_eq!(example.host.control_projection(), projection, "the widget publishes only an intent");
    }
}
