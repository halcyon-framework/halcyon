use super::*;
use crate::{
    core::event::{KeyState, KeyboardAuthorityMode, PhysicalKeyCode},
    model::{
        node_editor::{NodeEditorIntent, NodeEditorSession, NodeFlowInputs, SessionIntent},
        node_graph::{NodeGraphDocument, NodeTypeCatalog, PortTypeRegistry},
    },
    runtime::actions::{ActionId, Shortcut},
    widgets::{ActionPalette, NodeFlowSurface, NodeFlowSurfaceBinding},
};

struct RoutedNodeFlowScreen {
    host:              ScreenHost,
    binding:           NodeFlowSurfaceBinding,
    document:          NodeGraphDocument,
    session:           NodeEditorSession,
    catalog:           NodeTypeCatalog,
    port_registry:     PortTypeRegistry,
    node:              Rc<Cell<Option<NodeId>>>,
    applied:           Rc<Cell<(usize, f64)>>,
    retire_after_zoom: bool,
}

impl RoutedNodeFlowScreen {
    fn new(binding: NodeFlowSurfaceBinding, node: Rc<Cell<Option<NodeId>>>, applied: Rc<Cell<(usize, f64)>>) -> Self {
        let mut screen = Self {
            host: ScreenHost::new(),
            binding,
            document: NodeGraphDocument::new(1, "graph"),
            session: NodeEditorSession::new(),
            catalog: NodeTypeCatalog::new(),
            port_registry: PortTypeRegistry::new(),
            node,
            applied,
            retire_after_zoom: false,
        };
        screen.session.viewport.transform.zoom = 2.0;
        screen.publish();
        screen
    }

    fn publish(&self) {
        self.binding
            .publish(NodeFlowInputs {
                document:          &self.document,
                session:           &self.session,
                catalog:           &self.catalog,
                port_registry:     &self.port_registry,
                execution_overlay: None,
            })
            .unwrap();
    }
}

impl Screen for RoutedNodeFlowScreen {
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }

    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let surface = NodeFlowSurface::new(self.binding.clone());
        self.node.set(Some(cx.mount_child(Box::new(surface))));
        &mut self.host
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        for intent in self.binding.take_intents() {
            let NodeEditorIntent::Session(SessionIntent::SetViewport(viewport)) = intent else {
                panic!("unexpected viewport command intent: {intent:?}");
            };
            self.session.viewport = viewport;
            let (count, _) = self.applied.get();
            self.applied.set((count + 1, viewport.transform.zoom));
            if self.retire_after_zoom && count == 0 {
                self.document = NodeGraphDocument::new(1, "replacement");
            }
            self.publish();
            if let (Some(tree), Some(node)) = (cx.tree.as_deref_mut(), self.node.get()) {
                tree.invalidate_action_provider(node);
            }
        }
    }
}

#[test]
fn node_flow_queued_actions_settle_the_real_reducer_before_the_next_request() {
    fn run(batched: bool, retire: bool) -> (usize, f64) {
        use crate::runtime::actions::{ActionClaim, ActionKey};
        let mounted = Rc::new(Cell::new(None));
        let applied = Rc::new(Cell::new((0, 2.0)));
        let mut screen = RoutedNodeFlowScreen::new(NodeFlowSurfaceBinding::default(), mounted.clone(), applied.clone());
        screen.retire_after_zoom = retire;
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut app = AppRoot::new(AppContext::new(Theme::dark()), root);
        app.push_screen(Box::new(screen));
        app.rebuild_active_view(&mut tree);
        let node = mounted.get().unwrap();
        let owner = tree.widget_id_for_node(node).unwrap();
        let request = ActionKey::unit(ActionId::NODE_FLOW_ZOOM_IN).request(());
        let ActionClaim::Present { subject, .. } = tree.node(node).unwrap().widget.evaluate_action(&request, None) else {
            panic!("real graph command must be exposed")
        };
        let mut router = EventRouter::new();
        let mut domain = InteractionDomainState::new();
        let mut text = FontManagerTextEngine::new_with_system_ui();
        for _ in 0..2 {
            assert!(tree.queue_component_action(owner, request.clone(), subject.clone()));
            if !batched {
                app.flush_pending_actions_with_composite_editors(&mut tree, &mut router, &mut domain, &mut text);
            }
        }
        app.flush_pending_actions_with_composite_editors(&mut tree, &mut router, &mut domain, &mut text);
        let result = applied.get();
        app.flush_pending_actions_with_composite_editors(&mut tree, &mut router, &mut domain, &mut text);
        assert_eq!(applied.get(), result, "settled requests cannot replay");
        result
    }
    let separate = run(false, false);
    assert_eq!(separate.0, 2);
    assert!(separate.1 > 2.0);
    assert_eq!(run(true, false), separate, "both commands use successively settled viewport state");
    let retired = run(true, true);
    assert_eq!(retired.0, 1, "the first reducer retires the captured document of the second request");
    assert!(retired.1 < separate.1);
}

#[test]
fn node_flow_action_routed_capture_key_reaches_owner_once() {
    let node = Rc::new(Cell::new(None));
    let applied = Rc::new(Cell::new((0, 2.0)));
    let screen = RoutedNodeFlowScreen::new(NodeFlowSurfaceBinding::default(), node.clone(), applied.clone());
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
    let mut app = AppRoot::new(AppContext::new(Theme::dark()), root);
    app.push_screen(Box::new(screen));
    app.rebuild_active_view(&mut tree);
    let owner = tree.widget_id_for_node(node.get().unwrap()).unwrap();

    let mut router = EventRouter::new();
    let mut domain = InteractionDomainState::new();
    let mut fusion = InputFusion::new();
    let mut text = FontManagerTextEngine::new_with_system_ui();
    router.request_focus_for_widget(&mut tree, owner, &mut domain);
    let mut route_home =
        |app: &mut AppRoot, tree: &mut WidgetTree, router: &mut EventRouter, domain: &mut InteractionDomainState, text: &mut FontManagerTextEngine| {
            dispatch_physical_raw(
                app,
                tree,
                router,
                domain,
                &mut fusion,
                text,
                physical_raw_key(KeyCode::Home, PhysicalKeyCode::Home, Modifiers::default(), false, None),
            );
            app.flush_pending_actions_with_composite_editors(tree, router, domain, text);
            dispatch_physical_raw(
                app,
                tree,
                router,
                domain,
                &mut fusion,
                text,
                RawInputEvent::Key {
                    window_id:    WindowId::PRIMARY,
                    time:         Instant::now(),
                    key_code:     KeyCode::Home,
                    physical_key: PhysicalKeyCode::Home,
                    reservation:  None,
                    state:        KeyState::Up,
                    modifiers:    Modifiers::default(),
                    repeat:       false,
                },
            );
        };
    route_home(&mut app, &mut tree, &mut router, &mut domain, &mut text);
    assert_eq!(applied.get(), (0, 2.0), "Navigation cannot trigger a local editor command");

    let input_root = app.active_input_root_node();
    assert!(router.handle_engine_action(&mut tree, ActionId::ENTER_WIDGET, Some(input_root), &mut domain, &mut text, None,));
    assert_eq!(domain.keyboard_mode, KeyboardAuthorityMode::Capture);
    route_home(&mut app, &mut tree, &mut router, &mut domain, &mut text);
    assert_eq!(applied.get(), (1, 1.0));
    app.flush_pending_actions_with_composite_editors(&mut tree, &mut router, &mut domain, &mut text);
    assert_eq!(applied.get(), (1, 1.0), "a repeated flush cannot replay the retired invocation");
}

#[test]
fn node_flow_action_open_palette_retires_replaced_provider() {
    for positive in [false, true] {
        let node = Rc::new(Cell::new(None));
        let applied = Rc::new(Cell::new((0, 2.0)));
        let binding = NodeFlowSurfaceBinding::default();
        let screen = RoutedNodeFlowScreen::new(binding.clone(), node.clone(), applied.clone());
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut context = AppContext::new(Theme::dark());
        crate::runtime::builtins::register_builtin_actions(&mut context.registry);
        let mut app = AppRoot::new(context, root);
        app.push_screen(Box::new(screen));
        app.rebuild_active_view(&mut tree);
        let node = node.get().unwrap();
        let original = tree.action_provider(node).unwrap();
        let owner = tree.widget_id_for_node(node).unwrap();
        let mut router = EventRouter::new();
        let mut domain = InteractionDomainState::new();
        let mut fusion = InputFusion::new();
        let mut text = FontManagerTextEngine::new_with_system_ui();
        router.request_focus_for_widget(&mut tree, owner, &mut domain);

        app.flush_pending_actions_with_composite_editors(&mut tree, &mut router, &mut domain, &mut text);
        let shortcut = Shortcut::platform_command(KeyCode::Character('p'), true);
        let mut route = |app: &mut AppRoot,
                         tree: &mut WidgetTree,
                         router: &mut EventRouter,
                         domain: &mut InteractionDomainState,
                         text: &mut FontManagerTextEngine,
                         input| {
            dispatch_physical_raw(app, tree, router, domain, &mut fusion, text, input);
            app.flush_pending_actions_with_composite_editors(tree, router, domain, text);
            app.process_nav_queue_with_actions(tree, router, domain, text);
        };
        route(
            &mut app,
            &mut tree,
            &mut router,
            &mut domain,
            &mut text,
            physical_raw_key(
                KeyCode::Character('p'),
                PhysicalKeyCode::KeyP,
                Modifiers {
                    ctrl:  shortcut.ctrl,
                    alt:   shortcut.alt,
                    shift: shortcut.shift,
                    meta:  shortcut.meta,
                },
                false,
                None,
            ),
        );
        app.rebuild_active_view(&mut tree);
        let chooser = app.active_modal_input_root_node().expect("shortcut opened the real palette");
        let palette = tree.children(chooser)[0];

        router.clear_focus(&mut tree, &mut domain);
        route(
            &mut app,
            &mut tree,
            &mut router,
            &mut domain,
            &mut text,
            RawInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time:      Instant::now(),
                text:      "Reset graph view".into(),
                modifiers: Modifiers::default(),
            },
        );
        let palette_widget = |tree: &WidgetTree| {
            let palette = tree.node(palette).unwrap().widget.as_any().downcast_ref::<ActionPalette>().unwrap();
            (palette.selected_action_id(), palette.selected_row())
        };
        let (selected, row) = palette_widget(&tree);
        assert_eq!(selected, Some(ActionId::NODE_FLOW_RESET_VIEW));
        assert!(row.is_some_and(|(_, _, enabled)| enabled), "the chooser pins the origin after focus leaves");

        if positive {
            use crate::runtime::actions::{ActionClaim, ActionKey};
            route(
                &mut app,
                &mut tree,
                &mut router,
                &mut domain,
                &mut text,
                physical_raw_key(KeyCode::Enter, PhysicalKeyCode::Enter, Modifiers::default(), false, None),
            );
            assert!(app.active_modal_input_root_node().is_none(), "selection completes the actual chooser dismissal");
            assert_eq!(applied.get(), (1, 1.0), "the graph reducer settles exactly once before navigation returns");
            app.process_nav_queue_with_actions(&mut tree, &mut router, &mut domain, &mut text);
            assert_eq!(applied.get(), (1, 1.0), "a second cutoff cannot replay the selection");
            let zoom = ActionKey::unit(ActionId::NODE_FLOW_ZOOM_IN).request(());
            let ActionClaim::Present { subject, .. } = tree.node(node).unwrap().widget.evaluate_action(&zoom, None) else {
                panic!("the settled graph must admit its next viewport command")
            };
            assert!(tree.queue_component_action(owner, zoom, subject));
            app.flush_pending_actions_with_composite_editors(&mut tree, &mut router, &mut domain, &mut text);
            assert_eq!(applied.get(), (2, 1.2), "the dependent zoom observes the reset session immediately");
            continue;
        }

        tree.replace_widget_only(node, Box::new(NodeFlowSurface::new(binding)));
        assert_ne!(tree.action_provider(node), Some(original));
        app.flush_pending_actions_with_composite_editors(&mut tree, &mut router, &mut domain, &mut text);
        route(
            &mut app,
            &mut tree,
            &mut router,
            &mut domain,
            &mut text,
            physical_raw_key(KeyCode::Enter, PhysicalKeyCode::Enter, Modifiers::default(), false, None),
        );
        assert!(palette_widget(&tree).1.is_none());
        assert_eq!(app.active_modal_input_root_node(), Some(chooser));
        assert_eq!(applied.get(), (0, 2.0), "Enter cannot execute or retarget the retired row");
    }
}
