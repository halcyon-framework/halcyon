use super::*;
use halcyon::core::app::{AppContext, ModalStack, ScreenStack};

#[test]
fn mounted_consumer_drains_actual_text_field_and_displayed_view_before_pending_record_switch() {
    use halcyon::{
        core::{
            app::{AppRoot, EngineTicker, build_scene},
            event::{FusedInputEvent, InteractionDomainState, KeyboardAuthorityMode, PointerButton, PointerDevice, WindowId},
            event_router::EventRouter,
            layout::Constraints,
            layout_transition::ActiveLayoutTransitions,
            math::{Point, Size},
            transition::TransitionLayer,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        runtime::{actions::ActionId, binding_registry::BindingRegistry},
        widgets::screen_host::ScreenHost,
    };
    use std::{cell::RefCell, rc::Rc, time::Instant};
    struct Observed(Rc<RefCell<RecordsWorkspace>>);
    impl Screen for Observed {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            self.0.borrow_mut().mount(cx);
        }
        fn action_definitions(&self) -> &[ActionDefinition] {
            ACTIONS
        }
        fn evaluate_action(&self, request: &ActionRequest, subject: Option<&ActionSubject>) -> ActionClaim {
            self.0.borrow().evaluate_action(request, subject)
        }
        fn execute_action(&mut self, cx: &mut ScreenContext<'_>, request: &ActionRequest, subject: &ActionSubject) -> ActionOutcome {
            self.0.borrow_mut().execute_action(cx, request, subject)
        }
        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            self.0.borrow_mut().flush_pending_actions(cx);
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }
    let screen = Rc::new(RefCell::new(RecordsWorkspace::new()));
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
    let theme = Theme::light();
    let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
    app.push_screen(Box::new(Observed(screen.clone())));
    app.rebuild_active_view(&mut tree);
    app.flush_pending_actions_all(&mut tree);
    assert!(screen.borrow().startup_ready().unwrap());
    let mut text = FontManagerTextEngine::new();
    let mut ticker = EngineTicker::new(Instant::now());
    ticker.begin_frame();
    let mut layer = TransitionLayer::new();
    let mut transitions = ActiveLayoutTransitions::new();
    let mut tooltips = Vec::new();
    build_scene(
        &mut tree,
        root,
        Constraints::tight(Size::new(860.0, 560.0)),
        &theme,
        &mut text,
        &halcyon::core::icons::builtin_registry(),
        0,
        0.016,
        &mut layer,
        &mut transitions,
        None,
        1.0,
        None,
        None,
        false,
        &mut tooltips,
        None,
        None,
        KeyboardAuthorityMode::Navigation,
    );
    let field = {
        let screen = screen.borrow();
        let editor = tree.resolve_widget(&screen.mounted.as_ref().unwrap().editor).unwrap();
        tree.widget_handle::<TextField>(*tree.children(editor).last().unwrap()).unwrap()
    };
    let field_node = tree.resolve_widget(&field).unwrap();
    let owner = tree.widget_id_for_node(field_node).unwrap();
    let mut router = EventRouter::new();
    let mut domain = InteractionDomainState::new();
    router.request_focus_for_widget(&mut tree, owner, &mut domain);
    assert!(router.handle_engine_action(&mut tree, ActionId::ENTER_WIDGET, Some(root), &mut domain, &mut text, None));
    let mut bindings = BindingRegistry::new();
    router.route_input_event(
        &mut tree,
        FusedInputEvent::TextInput {
            window_id: WindowId::PRIMARY,
            time:      Instant::now(),
            text:      " retained λ".into(),
            modifiers: Default::default(),
        },
        Some(root),
        &mut text,
        None,
        &mut domain,
        &mut bindings,
    );
    let actual = tree.read_widget(&field, |field| field.text().to_owned()).unwrap();
    assert!(actual.contains("retained λ"));
    let (view_selector, document_selector, view_choice, document_choice) = {
        let screen = screen.borrow();
        let mounted = screen.mounted.as_ref().unwrap();
        let body = tree.resolve_widget(&mounted.body).unwrap();
        let view_selector = tree.children(tree.children(body)[0])[0];
        let view_rect = tree.get_absolute_paint_rect(view_selector).unwrap();
        let close1 = tree.resolve_widget(&mounted.documents.close_handle(TabId(1)).unwrap()).unwrap();
        let close2 = tree.resolve_widget(&mounted.documents.close_handle(TabId(2)).unwrap()).unwrap();
        let document_selector = tree.parent(close2).unwrap();
        let suffix1 = tree.get_absolute_paint_rect(close1).unwrap();
        let suffix2 = tree.get_absolute_paint_rect(close2).unwrap();
        (
            view_selector,
            document_selector,
            Point::new(view_rect.center().x, view_rect.y + theme.geometry.button.height * 1.5),
            Point::new(suffix1.right() + 2.0, suffix2.center().y),
        )
    };
    // Two actual ordinary tab choices share one owner settlement. Neither
    // pointer route may apply the displayed record's view to the new record.
    for (selector, position) in [(view_selector, view_choice), (document_selector, document_choice)] {
        assert_eq!(tree.hit_test(position.x, position.y).unwrap().widget_id, tree.widget_id_for_node(selector).unwrap());
        for down in [true, false] {
            let event = if down {
                FusedInputEvent::PointerDown {
                    window_id:   WindowId::PRIMARY,
                    time:        Instant::now(),
                    pos:         position,
                    button:      PointerButton::Primary,
                    device:      PointerDevice::Mouse,
                    click_count: 1,
                }
            } else {
                FusedInputEvent::PointerUp {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    pos:       position,
                    button:    PointerButton::Primary,
                    device:    PointerDevice::Mouse,
                }
            };
            router.route_input_event(&mut tree, event, Some(root), &mut text, None, &mut domain, &mut bindings);
        }
    }
    assert_eq!(screen.borrow().active, Some(RecordId(1)), "no intervening owner settlement");
    assert_eq!((screen.borrow().records[0].view, screen.borrow().records[1].view), (ViewId(0), ViewId(0)));
    app.flush_pending_actions_all(&mut tree);
    assert_eq!(screen.borrow().records[0].draft, actual, "actual TextField emission drains before record transition");
    assert_eq!(screen.borrow().active, Some(RecordId(2)));
    assert_eq!((screen.borrow().records[0].view, screen.borrow().records[1].view), (ViewId(1), ViewId(0)));
    assert_eq!(screen.borrow().records[0].committed, "Record 1 value");
    assert_eq!(screen.borrow().records[1].committed, "Record 2 value");
    assert_eq!(screen.borrow().records[1].draft, "Record 2 value", "pending text stays with the displayed record");
    assert_eq!(tree.resolve_widget(&field), Err(halcyon::core::widget_tree::WidgetAccessError::RetiredMount));
    screen.borrow().document_sink.set(Some(TabId(1)));
    app.flush_pending_actions_all(&mut tree);
    let screen = screen.borrow();
    let editor = tree.resolve_widget(&screen.mounted.as_ref().unwrap().editor).unwrap();
    let restored = tree.widget_handle::<TextField>(*tree.children(editor).last().unwrap()).unwrap();
    assert_eq!(tree.read_widget(&restored, |field| field.text().to_owned()).unwrap(), actual);
    assert_eq!(screen.records[0].committed, "Record 1 value");
}

#[test]
fn drafts_and_views_survive_real_form_drains_and_refused_close() {
    let mut screen = RecordsWorkspace::new();
    let mut app = AppContext::new(Theme::light());
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
    screen.values.draft.writer().set("Retained unsaved λ".into());
    screen.view_sink.set(Some(TabId(1)));
    screen.flush_pending_actions(&mut cx);
    let original = screen.records[0].clone();
    assert_eq!((&original.draft, original.view), (&"Retained unsaved λ".to_owned(), ViewId(1)));
    let description = screen.entries().entries()[0].description.clone();
    screen.document_sink.set(Some(TabId(2)));
    screen.flush_pending_actions(&mut cx);
    screen.view_sink.set(Some(TabId(3)));
    screen.values.draft.writer().set("Independent second draft".into());
    screen.flush_pending_actions(&mut cx);
    screen.document_sink.set(Some(TabId(1)));
    screen.flush_pending_actions(&mut cx);
    assert_eq!(screen.records[0], original);
    assert_eq!((&screen.records[1].draft, screen.records[1].view), (&"Independent second draft".to_owned(), ViewId(3)));
    let before = screen.records.clone();
    let active = screen.active;
    assert!(matches!(screen.execute_action(&mut cx, &CLOSE.request(()), &ActionSubject::new(RecordId(1))), ActionOutcome::Rejected(_)));
    assert_eq!(screen.records, before);
    assert_eq!(screen.active, active);
    assert_eq!(screen.entries().entries()[0].description, description);
}

#[test]
fn explicit_close_subject_never_selects_nonactive_and_active_fallback_is_app_owned() {
    let mut screen = RecordsWorkspace::new();
    let mut app = AppContext::new(Theme::light());
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
    assert_eq!(screen.execute_action(&mut cx, &CLOSE.request(()), &ActionSubject::new(RecordId(2))), ActionOutcome::Handled);
    assert_eq!(screen.active, Some(RecordId(1)));
    screen.values.command.writer().set(Command::Reopen);
    screen.flush_pending_actions(&mut cx);
    assert_eq!(screen.active, Some(RecordId(1)));
    assert_eq!(screen.records[1].id, RecordId(2));
    let original = screen.records[0].clone();
    let replacement = screen.records[1].clone();
    screen.view_sink.set(Some(TabId(1)));
    assert_eq!(screen.execute_action(&mut cx, &CLOSE.request(()), &ActionSubject::new(RecordId(1))), ActionOutcome::Handled);
    assert_eq!(screen.active, Some(RecordId(2)));
    let closed = screen.closed.last().unwrap();
    assert_eq!((closed.id, closed.view), (original.id, ViewId(1)), "pending view stays with the directly closed record");
    assert_eq!((&closed.draft, &closed.committed), (&original.draft, &original.committed));
    assert_eq!(screen.records[0], replacement);
    screen.flush_pending_actions(&mut cx);
    assert_eq!(screen.records[0], replacement, "later reducer cannot transfer a closed record's pending view");
    screen.values.command.writer().set(Command::Add);
    screen.flush_pending_actions(&mut cx);
    screen.select_record(RecordId(3));
    assert!(screen.close(RecordId(3)));
    assert_eq!(screen.active, Some(RecordId(2)));
    assert!(screen.close(RecordId(2)));
    assert_eq!(screen.active, None);
}

#[test]
fn pending_text_precedes_close_and_category_identities_are_independent() {
    let mut screen = RecordsWorkspace::new();
    let mut app = AppContext::new(Theme::light());
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
    screen.values.draft.writer().set("Pending at Close boundary".into());
    assert!(matches!(screen.execute_action(&mut cx, &CLOSE.request(()), &ActionSubject::new(RecordId(1))), ActionOutcome::Rejected(_)));
    let records = screen.records.clone();
    screen.values.commands.writer().set(CommandCategory(1));
    screen.flush_pending_actions(&mut cx);
    assert_eq!((screen.command_category, screen.palette_category, screen.tool_mode), (CommandCategory(1), PaletteCategory(0), ToolMode(0)));
    screen.values.palette.writer().set(PaletteCategory(1));
    screen.flush_pending_actions(&mut cx);
    assert_eq!((screen.command_category, screen.palette_category, screen.tool_mode), (CommandCategory(1), PaletteCategory(1), ToolMode(0)));
    screen.values.tool.writer().set(ToolMode(1));
    screen.flush_pending_actions(&mut cx);
    assert_eq!(screen.records, records);
    assert_eq!(screen.active, Some(RecordId(1)));
}
