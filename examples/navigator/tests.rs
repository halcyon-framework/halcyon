use super::*;

fn up_projection(app: &mut halcyon::core::app::AppRoot, tree: &mut WidgetTree) -> Vec<String> {
    app.rebuild_active_view(tree);
    app.flush_pending_actions_all(tree);

    tree.iter_nodes()
        .filter_map(|(_, node)| node.widget().as_any().downcast_ref::<Label>().map(|label| label.text.clone()))
        .collect()
}

#[test]
fn navigator_up_mounted_managed_action_and_local_commands_preserve_fixed_host() {
    use halcyon::{
        core::{
            app::{AppContext, AppRoot},
            event::{InteractionDomains, Modifiers, PhysicalKeyCode, WindowId},
            event_router::EventRouter,
            theme::Theme,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        runtime::actions::{ActionExposure, ActionTarget},
        widgets::screen_host::ScreenHost,
    };
    for theme in [Theme::dark(), Theme::light()] {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
        let screen = NavigatorScreen::new();
        let navigation = screen.navigation.clone();
        app.push_screen(Box::new(screen));
        let mut text = FontManagerTextEngine::new();

        assert!(up_projection(&mut app, &mut tree).iter().any(|text| text == "All cards · 1,000,000 items"));

        let request = UP.request(());
        assert_eq!(
            app.screens.current_mut().unwrap().evaluate_action(&request, None),
            ActionClaim::present(ActionSubject::new(UP.id()), ActionFacts::disabled(None))
        );
        assert_eq!(
            app.screens
                .current_mut()
                .unwrap()
                .evaluate_action(&request, Some(&ActionSubject::new(ActionId(99999)))),
            ActionClaim::Rejected(ActionRefusal::InvalidRequest)
        );
        assert_eq!(
            app.screens
                .current_mut()
                .unwrap()
                .evaluate_action(&ActionKey::unit(ActionId(99999)).request(()), None),
            ActionClaim::Absent
        );

        #[cfg(target_os = "macos")]
        {
            assert!(app.context.registry.binding_registry.preferred_binding(UP.id()).is_none());
            assert_ne!(
                app.context.registry.binding_registry.lookup_key(
                    KeyCode::Up,
                    PhysicalKeyCode::ArrowUp,
                    Modifiers {
                        meta: true,
                        ..Default::default()
                    }
                ),
                Some(UP.id())
            );
        }

        app.context.registry.binding_registry.remove_by_tag("navigator.sample");
        app.context.registry.binding_registry.add(up_binding());
        let binding = app.context.registry.binding_registry.preferred_binding(UP.id()).unwrap();
        assert_eq!((binding.pattern, binding.layer, binding.priority), (up_binding().pattern, BindingLayer::App, BindingPriority::Normal));
        assert_eq!(binding.shortcut().to_display_string(), "Alt+Up");

        let mut router = EventRouter::new();
        let mut domains = InteractionDomains::new();
        let open = |app: &mut AppRoot, tree: &mut WidgetTree| {
            navigation.borrow_mut().push_back(NavigationIntent::NavigateTo(location(2)));
            app.flush_pending_actions_all(tree);
        };

        open(&mut app, &mut tree);
        assert!(up_projection(&mut app, &mut tree).iter().any(|text| text == "Study collection · 128 items"));

        let event = FusedInputEvent::KeyDown {
            window_id:    WindowId::PRIMARY,
            time:         web_time::Instant::now(),
            key_code:     KeyCode::Up,
            physical_key: PhysicalKeyCode::ArrowUp,
            reservation:  None,
            modifiers:    Modifiers {
                alt: true,
                ..Default::default()
            },
            repeat:       false,
        };

        assert!(app.handle_fused_input_modal_first(&event, &mut tree));
        assert_eq!(
            app.screens.current_mut().unwrap().evaluate_action(&request, None),
            ActionClaim::present(ActionSubject::new(UP.id()), ActionFacts::enabled()),
            "the managed key queues before settlement"
        );

        app.flush_pending_actions_all(&mut tree);
        assert!(up_projection(&mut app, &mut tree).iter().any(|text| text == "All cards · 1,000,000 items"));

        assert_eq!(
            app.invoke_action(&mut tree, ActionExposure::new(request.clone(), ActionTarget::contextual())),
            ActionOutcome::Rejected(ActionRefusal::Disabled(None))
        );

        open(&mut app, &mut tree);
        assert!(up_projection(&mut app, &mut tree).iter().any(|text| text == "Study collection · 128 items"));

        assert_eq!(
            app.invoke_action_in_domain(&mut tree, &mut router, &mut domains, &mut text, ActionExposure::new(request.clone(), ActionTarget::contextual())),
            ActionOutcome::Handled
        );
        assert!(up_projection(&mut app, &mut tree).iter().any(|text| text == "All cards · 1,000,000 items"));

        app.flush_pending_actions_all(&mut tree);
        assert_eq!(
            app.screens.current_mut().unwrap().evaluate_action(&request, None),
            ActionClaim::present(ActionSubject::new(UP.id()), ActionFacts::disabled(None))
        );

        assert!(app.handle_fused_input_modal_first(&event, &mut tree));
        app.flush_pending_actions_all(&mut tree);
        assert_eq!(
            app.screens.current_mut().unwrap().evaluate_action(&request, None),
            ActionClaim::present(ActionSubject::new(UP.id()), ActionFacts::disabled(None))
        );
    }
}

fn source(start: u64, count: usize) -> MockGridSource {
    MockGridSource {
        start,
        count,
        name_col: ColumnId::new(),
        selection_order: OnceCell::new(),
    }
}

#[test]
fn navigator_normal_million_row_queries_leave_finite_oracle_empty() {
    let source = source(1, 1_000_000);
    let revision = source.order_revision();
    assert_eq!(source.order_access(), OrderAccess::Windowed);
    assert_eq!(source.extent(), Extent::Exact(1_000_000));
    assert_eq!(source.mode(), UniverseMode::Snapshot);
    assert!(source.selection_order.get().is_none());
    assert!(source.row_ids().is_empty());

    for start in [0, 500_000, 999_992] {
        let ValueState::Ready(window) = source.order_window(OrderWindowRequest { revision, start, length: 8 }) else {
            panic!("the fixed snapshot must offer its bounded window");
        };
        assert_eq!((window.revision, window.start, window.row_ids.len()), (revision, start, 8));
        for (offset, row) in window.row_ids.iter().copied().enumerate() {
            let ordinal = start + offset;
            assert_eq!(row.raw(), source.start + ordinal as u64);
            assert!(matches!(source.locate_row(revision, row), ValueState::Ready(Some(index)) if index == ordinal));
            assert!(matches!(source.read_cell(row, source.name_col), ValueState::Ready(CellValue::String(_))));
        }
        assert!(source.selection_order.get().is_none());
    }

    let stale = OrderRevision(revision.0 + 1);
    assert!(matches!(
        source.order_window(OrderWindowRequest {
            revision: stale,
            start:    0,
            length:   8,
        }),
        ValueState::Missing
    ));
    assert!(matches!(source.locate_row(stale, RowId::from_raw(1)), ValueState::Missing));
    assert!(source.selection_order.get().is_none());
}

#[test]
fn navigator_explicit_finite_oracles_are_ordered_reused_and_collection_local() {
    let root = source(1, 1_000_000);
    let collection = source(1_000_001, 128);
    assert!(root.selection_order.get().is_none());
    assert!(collection.selection_order.get().is_none());

    let all = root.selection_order().expect("the finite snapshot explicitly offers Select All");
    assert_eq!(all.len(), root.count);
    assert!(all.iter().enumerate().all(|(index, row)| row.raw() == root.start + index as u64));
    let root_pointer = all.as_ptr();
    assert_eq!(root.selection_order().unwrap().as_ptr(), root_pointer);
    assert!(std::ptr::eq(all, root.selection_order.get().unwrap().as_slice()));
    assert!(collection.selection_order.get().is_none());

    let study = collection.selection_order().expect("the separate finite collection offers its own order");
    assert_eq!(study.len(), collection.count);
    assert!(study.iter().enumerate().all(|(index, row)| row.raw() == collection.start + index as u64));
    assert_eq!(collection.selection_order().unwrap().as_ptr(), study.as_ptr());
    assert_ne!(root_pointer, study.as_ptr());
    assert_eq!(root.selection_order.get().unwrap().as_ptr(), root_pointer);
    assert!(matches!(root.locate_row(root.order_revision(), study[0]), ValueState::Ready(None)));
    assert!(matches!(collection.locate_row(collection.order_revision(), all[0]), ValueState::Ready(None)));
}
