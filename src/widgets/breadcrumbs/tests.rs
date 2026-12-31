use super::*;
use crate::{
    core::{
        app::{RetainedSceneTestHarness, apply_deferred_focus_requests},
        event::{FusedInputEvent, InteractionDomains, Modifiers, PhysicalKeyCode, PointerButton, PointerDevice, PointerId, WindowId},
        event_router::EventRouter,
        icons::builtin_registry,
        layout::Alignment,
        scene::SceneNode,
        widget_tree::WidgetTree,
    },
    model::breadcrumbs::breadcrumbs_sink,
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::binding_registry::BindingRegistry,
    widgets::flex::Flex,
};
use unicode_segmentation::UnicodeSegmentation;

fn key(code: KeyCode, physical: PhysicalKeyCode, down: bool) -> FusedInputEvent {
    if down {
        FusedInputEvent::KeyDown {
            window_id:    WindowId::PRIMARY,
            time:         web_time::Instant::now(),
            key_code:     code,
            physical_key: physical,
            reservation:  None,
            modifiers:    Modifiers::default(),
            repeat:       false,
        }
    } else {
        FusedInputEvent::KeyUp {
            window_id:    WindowId::PRIMARY,
            time:         web_time::Instant::now(),
            key_code:     code,
            physical_key: physical,
            reservation:  None,
            modifiers:    Modifiers::default(),
        }
    }
}

#[test]
fn breadcrumbs_location_overflow_uses_real_menu_and_original_zero_identity() {
    for theme in [Theme::dark(), Theme::light()] {
        let sink = breadcrumbs_sink();
        let mut crumbs = Breadcrumbs::new(sink.clone());
        crumbs.set_crumbs(&[
            (CrumbId(0), "Plant", true),
            (CrumbId(1), "Area", true),
            (CrumbId(2), "Archived", false),
            (CrumbId(3), "Compressor", true),
        ]);
        crumbs.set_current_crumb(Some(CrumbId(3)));
        let (current_controller, current_sink) = dropdown_menu_handle();
        crumbs.enable_dropdown(
            current_controller.clone(),
            current_sink,
            vec![MenuItem::ActionRow {
                id:       1,
                label:    "Area".into(),
                icon:     None,
                shortcut: None,
                disabled: false,
                submenu:  None,
            }],
        );
        let overflow = crumbs.overflow_controller.clone();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
        let node = tree.add_child(root, Box::new(crumbs), None, 0);
        let handle = tree.widget_handle::<Breadcrumbs>(node).unwrap();
        let owner = tree.widget_id_for_node(node).unwrap();
        let mut harness = RetainedSceneTestHarness::new_at_scale(1.25);
        let mut text = FontManagerTextEngine::new();
        let icons = builtin_registry();
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let mut bindings = BindingRegistry::new();
        let frame = |tree: &mut WidgetTree, width, harness: &mut RetainedSceneTestHarness, text: &mut FontManagerTextEngine, domains: &InteractionDomains| {
            harness.frame_with_appearance(tree, root, Constraints::tight(Size::new(width, 260.0)), &theme, text, &icons, domains, WindowId::PRIMARY)
        };
        frame(&mut tree, 600.0, &mut harness, &mut text, &domains);
        tree.read_widget(&handle, |crumbs| {
            assert!(crumbs.hidden.is_empty());
            assert_eq!(crumbs.cells.len(), 4);
        })
        .unwrap();
        frame(&mut tree, 130.0, &mut harness, &mut text, &domains);
        tree.read_widget(&handle, |crumbs| {
            assert_eq!(crumbs.hidden, [0, 1, 2]);
            assert_eq!(crumbs.cells[0].target, CrumbTarget::Overflow);
            assert!(crumbs.cells.iter().all(|cell| cell.rect.x >= 0.0 && cell.rect.right() <= 130.0));
        })
        .unwrap();
        let allocation = tree.get_absolute_paint_rect(node).unwrap();
        let trigger = tree
            .read_widget(&handle, |crumbs| crumbs.cells[0].rect.translate(allocation.x, allocation.y).center())
            .unwrap();
        for event in [
            FusedInputEvent::PointerDown {
                window_id:   WindowId::PRIMARY,
                time:        web_time::Instant::now(),
                pos:         trigger,
                device:      PointerDevice::Mouse,
                button:      PointerButton::Primary,
                click_count: 1,
            },
            FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time:      web_time::Instant::now(),
                pos:       trigger,
                device:    PointerDevice::Mouse,
                button:    PointerButton::Primary,
            },
        ] {
            router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
        }
        assert_eq!(domains.primary_state().focus_manager.focused(), Some(owner));
        assert!(overflow.borrow().is_open());
        assert!(!current_controller.borrow().is_open());
        assert_eq!(sink.take(), None);
        let opened = frame(&mut tree, 130.0, &mut harness, &mut text, &domains);
        assert!(opened.scene_built);
        assert_eq!(overflow.borrow().items().len(), 3);
        for (code, physical) in [(KeyCode::Down, PhysicalKeyCode::ArrowDown), (KeyCode::Enter, PhysicalKeyCode::Enter)] {
            for event in [key(code, physical, true), key(code, physical, false)] {
                router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
            }
        }
        assert_eq!(sink.take(), Some(CrumbId(0)));
        assert_eq!(sink.take(), None);
        assert!(!overflow.borrow().is_open());

        // A new finite offer retires the exact open session before any late result.
        for event in [
            key(KeyCode::Enter, PhysicalKeyCode::Enter, true),
            key(KeyCode::Enter, PhysicalKeyCode::Enter, false),
        ] {
            router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
        }
        assert!(overflow.borrow().is_open());
        frame(&mut tree, 600.0, &mut harness, &mut text, &domains);
        apply_deferred_focus_requests(&mut tree, &mut router, domains.primary_state_mut(), &mut text);
        assert!(!overflow.borrow().is_open());
        assert_eq!(domains.primary_state().keyboard_mode, crate::core::event::KeyboardAuthorityMode::Navigation);
        assert_eq!(domains.primary_state().focus_manager.focused(), Some(owner));
        overflow.borrow_mut().select(0);
        assert_eq!(sink.take(), None);
        tree.read_widget(&handle, |crumbs| {
            assert!(crumbs.hidden.is_empty());
            assert_eq!(crumbs.cells.len(), 4);
        })
        .unwrap();
        let fragment = harness.local_fragment(owner).unwrap();
        fn gradient(nodes: &[SceneNode]) -> bool {
            nodes.iter().any(|node| match node {
                SceneNode::GradientRect(_) => true,
                SceneNode::Clip(clip) => gradient(&clip.children),
                _ => false,
            })
        }
        assert!(!gradient(&fragment), "stock current location stays flat");

        // A replacement controller starts its counters again. Its first open at
        // the same anchor must prepare its own rows, not the previous cache.
        for (code, physical) in [
            (KeyCode::Right, PhysicalKeyCode::ArrowRight),
            (KeyCode::Right, PhysicalKeyCode::ArrowRight),
            (KeyCode::Enter, PhysicalKeyCode::Enter),
        ] {
            for event in [key(code, physical, true), key(code, physical, false)] {
                router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
            }
        }
        frame(&mut tree, 600.0, &mut harness, &mut text, &domains);
        assert!(current_controller.borrow().is_open());
        let anchor = current_controller.borrow().anchor_rect().unwrap();
        let first_token = current_controller.borrow().surface().session();
        let first_height = tree.read_widget(&handle, |crumbs| crumbs.overlay.cached_popup_height()).unwrap();
        let pressed = tree.read_widget(&handle, |crumbs| crumbs.overlay.chain_bounds().center()).unwrap();
        router.route_input_event(
            &mut tree,
            FusedInputEvent::PointerDown {
                window_id:   WindowId::PRIMARY,
                time:        web_time::Instant::now(),
                pos:         pressed,
                device:      PointerDevice::Mouse,
                button:      PointerButton::Primary,
                click_count: 1,
            },
            Some(root),
            &mut text,
            None,
            domains.primary_state_mut(),
            &mut bindings,
        );
        assert_eq!(router.validate_capture_target(&tree, PointerId::MOUSE, domains.primary_state_mut()), Some(owner));
        let (replacement, replacement_sink) = dropdown_menu_handle();
        let replacement_items = ["Replacement first", "Replacement second", "Replacement third"]
            .into_iter()
            .enumerate()
            .map(|(index, label)| MenuItem::ActionRow {
                id:       41 + index as u32,
                label:    label.into(),
                icon:     None,
                shortcut: None,
                disabled: false,
                submenu:  None,
            })
            .collect::<Vec<_>>();
        tree.update_widget(&handle, |crumbs, effects| {
            crumbs.enable_dropdown(replacement.clone(), replacement_sink.clone(), replacement_items.clone());
            effects.invalidate_layout();
        })
        .unwrap();
        frame(&mut tree, 600.0, &mut harness, &mut text, &domains);
        apply_deferred_focus_requests(&mut tree, &mut router, domains.primary_state_mut(), &mut text);
        assert_eq!(domains.primary_state().keyboard_mode, crate::core::event::KeyboardAuthorityMode::Navigation);
        assert_eq!(domains.primary_state().focus_manager.focused(), Some(owner));
        assert_eq!(router.validate_capture_target(&tree, PointerId::MOUSE, domains.primary_state_mut()), None);
        for event in [
            key(KeyCode::Enter, PhysicalKeyCode::Enter, true),
            key(KeyCode::Enter, PhysicalKeyCode::Enter, false),
        ] {
            router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
        }
        let replacement_frame = frame(&mut tree, 600.0, &mut harness, &mut text, &domains);
        apply_deferred_focus_requests(&mut tree, &mut router, domains.primary_state_mut(), &mut text);
        assert_eq!(replacement.borrow().anchor_rect(), Some(anchor));
        assert_eq!(replacement.borrow().surface().session(), first_token);
        assert_eq!(domains.primary_state().keyboard_mode, crate::core::event::KeyboardAuthorityMode::Capture);
        router.route_input_event(
            &mut tree,
            FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time:      web_time::Instant::now(),
                pos:       pressed,
                device:    PointerDevice::Mouse,
                button:    PointerButton::Primary,
            },
            Some(root),
            &mut text,
            None,
            domains.primary_state_mut(),
            &mut bindings,
        );
        assert!(replacement.borrow().is_open());
        assert_eq!(sink.take(), None);
        let expected =
            MenuSurfaceOverlay::compute_popup_rect(&mut text, &theme, replacement.borrow().surface(), (anchor.x, anchor.bottom()), anchor.width.max(120.0));
        tree.read_widget(&handle, |crumbs| {
            assert_eq!(crumbs.overlay.cached_popup_height(), expected.height);
            assert!(crumbs.overlay.cached_popup_height() > first_height);
        })
        .unwrap();
        fn contains_text(nodes: &[SceneNode], wanted: &str) -> bool {
            nodes.iter().any(|node| match node {
                SceneNode::Text(text) => text.text == wanted,
                SceneNode::Clip(clip) => contains_text(&clip.children, wanted),
                SceneNode::RetainedFragment(fragment) => contains_text(&fragment.children, wanted),
                _ => false,
            })
        }
        for caption in ["Replacement first", "Replacement second", "Replacement third"] {
            assert!(contains_text(&replacement_frame.scene_root, caption));
        }
        for (code, physical) in [(KeyCode::Down, PhysicalKeyCode::ArrowDown), (KeyCode::Enter, PhysicalKeyCode::Enter)] {
            for event in [key(code, physical, true), key(code, physical, false)] {
                router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
            }
        }
        assert_eq!(sink.take(), Some(CrumbId(41)));
        assert_eq!(sink.take(), None);

        // A cloned public handle can replace the session while this owner still
        // remembers its old token. Neither that successor nor its result is ours.
        for publish in [false, true] {
            for event in [
                key(KeyCode::Enter, PhysicalKeyCode::Enter, true),
                key(KeyCode::Enter, PhysicalKeyCode::Enter, false),
            ] {
                router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
            }
            assert!(replacement.borrow().is_open());
            frame(&mut tree, 600.0, &mut harness, &mut text, &domains);
            let old_token = replacement.borrow().surface().session();
            let shared = replacement.clone();
            shared.borrow_mut().show(anchor, replacement_items.clone());
            assert_ne!(shared.borrow().surface().session(), old_token);
            if publish {
                shared.borrow_mut().select(43);
            }
            for event in [
                key(KeyCode::Down, PhysicalKeyCode::ArrowDown, true),
                key(KeyCode::Down, PhysicalKeyCode::ArrowDown, false),
            ] {
                router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
            }
            assert_eq!(sink.take(), None);
            assert_eq!(shared.borrow().is_open(), !publish);
            assert_eq!(replacement_sink.take(), publish.then_some(43));
            if !publish {
                assert_eq!(shared.borrow().items().len(), 3);
            }
        }

        let long_caption = "A\u{301}👨‍👩‍👧‍👦fiאב".repeat(32);
        let mut path = (0..128).map(|id| (CrumbId(id), format!("Level {id}"), true)).collect::<Vec<_>>();
        path.last_mut().unwrap().1 = long_caption.clone();
        for current in [None, Some(CrumbId(999))] {
            tree.update_widget(&handle, |crumbs, effects| {
                crumbs.set_crumbs(&path.iter().map(|(id, label, enabled)| (*id, label.as_str(), *enabled)).collect::<Vec<_>>());
                crumbs.set_current_crumb(current);
                effects.invalidate_layout();
            })
            .unwrap();
            for width in [20000.0, 130.0] {
                frame(&mut tree, width, &mut harness, &mut text, &domains);
                tree.read_widget(&handle, |crumbs| {
                    let mut offered = crumbs
                        .cells
                        .iter()
                        .filter_map(|cell| cell.source)
                        .chain(crumbs.hidden.iter().copied())
                        .collect::<Vec<_>>();
                    offered.sort_unstable();
                    assert_eq!(offered, (0..path.len()).collect::<Vec<_>>());
                    if width == 20000.0 {
                        assert!(crumbs.hidden.is_empty());
                    }
                    for cell in crumbs.cells.iter().filter(|cell| cell.source == Some(path.len() - 1) && cell.shortened) {
                        let prefix = cell.caption.strip_suffix('…').unwrap();
                        let end = prefix.len();
                        assert!(long_caption.grapheme_indices(true).any(|(index, _)| index == end));
                        let run = label_run(&theme, &mut text, &long_caption, false);
                        assert!(run.clusters.iter().all(|cluster| !(cluster.source.start < end && end < cluster.source.end)));
                    }
                })
                .unwrap();
            }
        }
        tree.update_widget(&handle, |crumbs, effects| {
            crumbs.set_crumbs(&[]);
            effects.invalidate_layout();
        })
        .unwrap();
        frame(&mut tree, 600.0, &mut harness, &mut text, &domains);
        // Stretch owns the cross-axis allocation; the empty control contributes
        // no row extent and reports a zero requirement of its own.
        assert_eq!(tree.get_rect(node).unwrap().height, 0.0);
        tree.read_widget(&handle, |crumbs| assert_eq!(crumbs.layout_size, Size::zero())).unwrap();
        tree.read_widget(&handle, |crumbs| assert!(!crumbs.focusable() && !crumbs.hit_testable() && crumbs.cells.is_empty()))
            .unwrap();

        let mut empty_tree = WidgetTree::new();
        let empty = empty_tree.create_root(Box::new(Breadcrumbs::new(breadcrumbs_sink())), None, 0);
        let mut empty_frame = RetainedSceneTestHarness::new_at_scale(1.25);
        empty_frame.frame(&mut empty_tree, empty, Constraints::tight(Size::new(600.0, 260.0)), &theme, &mut text, &icons);
        assert_eq!(empty_tree.get_rect(empty).unwrap().size(), Size::zero());
    }
}
