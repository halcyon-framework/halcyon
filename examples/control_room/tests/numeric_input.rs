use super::*;
use halcyon::{
    core::{
        app::{AppContext, AppRoot, EngineTicker, RetainedSceneTestHarness},
        event::{FusedInputEvent, InteractionDomains, KeyboardAuthorityMode, Modifiers, PointerButton, PointerDevice, WindowId},
        event_router::EventRouter,
        icons::builtin_registry,
        input_fusion::InputFusion,
        math::Point,
        theme::Theme,
        widget_tree::WidgetHandle,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    widgets::{screen_host::ScreenHost, text_field::TextField},
};

struct MountedRoom {
    app:     AppRoot,
    tree:    WidgetTree,
    root:    NodeId,
    text:    FontManagerTextEngine,
    frames:  RetainedSceneTestHarness,
    router:  EventRouter,
    domains: InteractionDomains,
    fusion:  InputFusion,
    ticker:  EngineTicker,
    model:   model::Shared,
}

impl MountedRoom {
    fn new(page: Page, theme: Theme) -> Self {
        let room = ControlRoom::new(page);
        let model = room.model.clone();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut app = AppRoot::new(AppContext::new(theme), root);
        app.push_screen(Box::new(room));

        let mut mounted = Self {
            app,
            tree,
            root,
            model,
            text: FontManagerTextEngine::new(),
            frames: RetainedSceneTestHarness::new(),
            router: EventRouter::new(),
            domains: InteractionDomains::new(),
            fusion: InputFusion::new(),
            ticker: EngineTicker::new(web_time::Instant::now()),
        };
        mounted.frame();

        mounted
    }

    fn frame(&mut self) {
        self.app.rebuild_active_view(&mut self.tree);
        self.app.flush_pending_actions_all(&mut self.tree);
        let settled = halcyon::core::app::settle_test_widget_availability(
            &mut self.tree,
            &mut self.router,
            &mut self.fusion,
            self.domains.primary_state_mut(),
            &mut self.app.context.registry.binding_registry,
            &mut self.text,
        );
        assert!(settled.rejected.is_empty());
        self.tree
            .process_composite_choice_work(&mut self.router, self.domains.primary_state_mut(), &mut self.text, 16);
        self.ticker.begin_frame();
        self.frames.frame(
            &mut self.tree,
            self.root,
            Constraints::tight(Size::new(1920.0, 1080.0)),
            &self.app.context.theme,
            &mut self.text,
            &builtin_registry(),
        );
        self.tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, 1920.0, 1080.0));
        halcyon::core::app::post_layout_populate_input_projections(&mut self.tree);
    }

    fn route(&mut self, event: FusedInputEvent) {
        self.router.route_input_event(
            &mut self.tree,
            event,
            Some(self.app.active_input_root_node()),
            &mut self.text,
            None,
            self.domains.primary_state_mut(),
            &mut self.app.context.registry.binding_registry,
        );
    }

    fn click(&mut self, pos: Point) {
        self.route(FusedInputEvent::PointerDown {
            window_id: WindowId::PRIMARY,
            time: web_time::Instant::now(),
            pos,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
            click_count: 1,
        });
        self.route(FusedInputEvent::PointerUp {
            window_id: WindowId::PRIMARY,
            time: web_time::Instant::now(),
            pos,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
        });
    }

    fn input(&mut self, text: &str, modifiers: Modifiers) {
        self.route(FusedInputEvent::TextInput {
            window_id: WindowId::PRIMARY,
            time: web_time::Instant::now(),
            text: text.into(),
            modifiers,
        });
    }

    fn state(&self, handle: &WidgetHandle<TextField>) -> (String, usize, usize, usize) {
        self.tree
            .read_widget(handle, |field| (field.text().into(), field.cursor_pos(), field.selection().anchor, field.selection().head))
            .unwrap()
    }
}

#[test]
fn control_room_numeric_input_real_form_inspector_and_resident_cells_keep_their_drafts() {
    for theme in [Theme::dark(), Theme::light()] {
        for page in [Page::Rows, Page::Console] {
            let mut f = MountedRoom::new(page, theme.clone());
            let initial = if page == Page::Rows {
                f.model.lock().unwrap().edit_text(model::FieldKey("validation.high"), "84.125".into()).unwrap();
                "84.125"
            } else {
                let mut state = f.model.lock().unwrap();
                state.select_point(Some(model::PointId(1))).unwrap();
                state
                    .input_numeric(
                        commands::NumericKey {
                            point:    model::PointId(1),
                            property: model::InspectorProperty::Point(model::PointField::Setpoint),
                        },
                        commands::NumericOrigin::Inspector,
                        "1.2345".into(),
                    )
                    .unwrap();
                "1.2345"
            };
            f.frame();
            f.frame();
            let mut fields: Vec<_> = f
                .tree
                .iter_nodes()
                .filter_map(|(id, node)| {
                    let field = node.widget().as_any().downcast_ref::<TextField>()?;
                    (field.text() == initial).then(|| (id, f.tree.widget_handle::<TextField>(id).unwrap()))
                })
                .collect();
            fields.sort_by(|(left, _), (right, _)| {
                f.tree
                    .get_absolute_paint_rect(*right)
                    .unwrap()
                    .x
                    .total_cmp(&f.tree.get_absolute_paint_rect(*left).unwrap().x)
            });
            assert!(!fields.is_empty(), "the actual numeric consumer is mounted");
            if page == Page::Console {
                assert!(fields.len() >= 2, "the inspector and same-point resident Setpoint share the raw draft");
            }

            for (node, handle) in fields {
                let identity = f.tree.widget_id_for_node(node);
                let rect = f.tree.get_absolute_paint_rect(node).unwrap();
                f.click(rect.center());
                assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
                f.input(
                    "a",
                    Modifiers {
                        ctrl: !cfg!(target_os = "macos"),
                        meta: cfg!(target_os = "macos"),
                        ..Default::default()
                    },
                );
                let before = f.state(&handle);
                let revision = f.model.lock().unwrap().revision;
                f.input("12word", Modifiers::default());
                assert_eq!(f.state(&handle), before, "a mixed user replacement leaves the real field and selection unchanged");
                f.frame();
                assert_eq!(f.model.lock().unwrap().revision, revision);

                f.input("-1.25e-", Modifiers::default());
                f.frame();
                assert_eq!(f.state(&handle).0, "-1.25e-");
                let retained = f.state(&handle);
                f.frame();
                assert_eq!(f.state(&handle), retained, "equal raw projection preserves cursor and selection");
                assert_eq!(f.tree.widget_id_for_node(node), identity);
                assert_eq!(f.model.lock().unwrap().page, page);
            }
        }
    }
}
