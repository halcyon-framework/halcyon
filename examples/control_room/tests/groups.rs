use super::*;
use halcyon::{
    core::{
        app::{EngineTicker, compute_absolute_paint_rects, compute_absolute_positions, layout_tree},
        event::{FusedInputEvent, InteractionDomains, KeyCode, Modifiers, PhysicalKeyCode, WindowId},
        event_router::EventRouter,
        math::Point,
        rect_authority::LayoutAuthorityGuard,
        theme::Theme,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::binding_registry::BindingRegistry,
    widgets::{radio_group_widget::RadioGroup, retained_slot::RetainedSlot, section_surfaces::DisclosureSectionHeader, tab_bar::TabBar, text_field::TextField},
};

#[test]
fn control_room_groups_mount_complete_memberships_and_stock_disclosures() {
    for (page, mut membership) in [
        (Page::Anatomy, vec![2]),
        (Page::Rows, vec![3]),
        (Page::Forms, vec![2, 3]),
        (Page::Console, vec![]),
    ] {
        let shared = Model::shared(page);
        let actions: Actions = Rc::new(|_| {});
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let mut ui = sheets::mount(&mut tree, root, &shared, &actions);
        let projection = shared.lock().unwrap().clone();
        ui.project(&mut tree, &projection);
        let mut actual: Vec<_> = tree
            .iter_nodes()
            .filter_map(|(_, node)| node.widget().as_any().downcast_ref::<RadioGroup>().map(|group| group.members().len()))
            .collect();
        actual.sort_unstable();
        membership.sort_unstable();
        assert_eq!(actual, membership, "one real group per choice on {page:?}");
        let headers = tree
            .iter_nodes()
            .filter(|(_, node)| node.widget().as_any().is::<DisclosureSectionHeader>())
            .count();
        assert_eq!(headers > 0, page != Page::Rows);
        assert!(tree.iter_nodes().any(|(_, node)| node.widget().as_any().is::<RetainedSlot>()));
        assert!(
            !tree
                .iter_nodes()
                .any(|(_, node)| node.widget().debug_type_name() == "ControlRoomRetainedSection")
        );
    }
}

#[test]
fn control_room_groups_first_tab_intents_settle_without_a_model_tick() {
    use std::{cell::RefCell, rc::Rc};

    for theme in [Theme::dark(), Theme::light()] {
        for (page, key, first) in [
            (Page::Anatomy, "anatomy.tabs", "Trends"),
            (Page::Anatomy, "workbench.tab", "Equipment"),
            (Page::Forms, "plan.tab", "Plan setup"),
            (Page::Console, "inspector.tab", "Properties"),
        ] {
            let shared = Model::shared(page);
            let requests = Rc::new(RefCell::new(Vec::new()));
            let output = requests.clone();
            let actions: Actions = Rc::new(move |command| output.borrow_mut().push(command));
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(Flex::column()), None, 0);
            let mut ui = sheets::mount(&mut tree, root, &shared, &actions);
            let snapshot = shared.lock().unwrap().clone();
            ui.project(&mut tree, &snapshot);
            let tab = tree
                .iter_nodes()
                .find_map(|(id, node)| {
                    node.widget()
                        .as_any()
                        .downcast_ref::<TabBar>()
                        .filter(|bar| bar.entries().first().is_some_and(|entry| entry.label == first))
                        .map(|_| id)
                })
                .expect("actual tab strip");
            let identity = tree.widget_id_for_node(tab).unwrap();
            let mut text = FontManagerTextEngine::new();
            let mut domains = InteractionDomains::new();
            let constraints = Constraints::tight(Size::new(1920.0, 1016.0));
            let mut ticker = EngineTicker::new(web_time::Instant::now());
            ticker.begin_frame();
            {
                let _layout = LayoutAuthorityGuard::enter();
                layout_tree(&mut tree, root, constraints, &theme, &mut text, None);
                compute_absolute_positions(&mut tree, root, Point::zero());
                compute_absolute_paint_rects(&mut tree, root, Point::zero());
                tree.compute_viewports(root);
                tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, 1920.0, 1016.0));
            }
            let mut router = EventRouter::new();
            router.request_focus_for_widget(&mut tree, identity, domains.primary_state_mut());
            let mut bindings = BindingRegistry::new();
            for key_code in [KeyCode::Right, KeyCode::Enter] {
                for down in [true, false] {
                    let event = if down {
                        FusedInputEvent::KeyDown {
                            window_id: WindowId::PRIMARY,
                            time: web_time::Instant::now(),
                            key_code,
                            physical_key: PhysicalKeyCode::Unknown,
                            reservation: None,
                            modifiers: Modifiers::default(),
                            repeat: false,
                        }
                    } else {
                        FusedInputEvent::KeyUp {
                            window_id: WindowId::PRIMARY,
                            time: web_time::Instant::now(),
                            key_code,
                            physical_key: PhysicalKeyCode::Unknown,
                            reservation: None,
                            modifiers: Modifiers::default(),
                        }
                    };
                    router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
                }
            }
            assert_eq!(shared.lock().unwrap().revision, snapshot.revision, "the intent does not need a revision or a tick");
            assert!(requests.borrow().is_empty(), "projection and the tab widget do not execute app commands");
            let commands = ui.take_tab_commands();
            assert_eq!(commands.len(), 1);
            let Command::Value(actual_key, model::Value::Choice(ordinal)) = commands[0] else {
                panic!("typed tab selection")
            };
            assert_eq!(actual_key, model::FieldKey(key));
            assert_eq!(ordinal, 1);
            shared.lock().unwrap().set_value(actual_key, model::Value::Choice(ordinal)).unwrap();
            let projection = shared.lock().unwrap().clone();
            ui.project(&mut tree, &projection);
            assert!(ui.take_tab_commands().is_empty());
            assert_eq!(tree.widget_id_for_node(tab), Some(identity));

            // External selection uses the same model and preserves the mounted
            // page fields, while the inactive slot removes their focus branch.
            if page == Page::Forms {
                let patient = tree
                    .iter_nodes()
                    .find_map(|(id, node)| {
                        node.widget()
                            .as_any()
                            .downcast_ref::<TextField>()
                            .filter(|field| field.text() == "RT-26-08814")
                            .map(|_| id)
                    })
                    .unwrap();
                let patient_id = tree.widget_id_for_node(patient).unwrap();
                domains.primary_state_mut().focus_manager.rebuild_focus_chain(&tree, root);
                assert!(!domains.primary_state().focus_manager.focus_chain().contains(&patient_id));
                shared.lock().unwrap().set_value(actual_key, model::Value::Choice(0)).unwrap();
                let projection = shared.lock().unwrap().clone();
                ui.project(&mut tree, &projection);
                domains.primary_state_mut().focus_manager.rebuild_focus_chain(&tree, root);
                assert!(domains.primary_state().focus_manager.focus_chain().contains(&patient_id));
            }
        }
    }
}
