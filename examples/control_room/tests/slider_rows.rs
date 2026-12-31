use super::*;
use halcyon::{
    core::{
        app::{EngineTicker, compute_absolute_paint_rects, compute_absolute_positions, layout_tree},
        event::{
            FusedInputEvent, InteractionDomains, KeyCode, KeyboardAuthorityMode, Modifiers, PhysicalKeyCode, PointerButton, PointerButtonsState, PointerDevice,
            WindowId,
        },
        event_router::EventRouter,
        math::Point,
        rect_authority::LayoutAuthorityGuard,
        theme::Theme,
        widget_tree::NodeId,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::{actions::ActionId, binding_registry::BindingRegistry},
    widgets::{segmented_control::SegmentedControl, slider::Slider, text_field::TextField},
};
use std::cell::RefCell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pair {
    row:    NodeId,
    slider: NodeId,
    input:  NodeId,
}

struct Fixture {
    tree:     WidgetTree,
    root:     NodeId,
    shared:   Shared,
    ui:       ui::Ui,
    text:     FontManagerTextEngine,
    ticker:   EngineTicker,
    router:   EventRouter,
    domains:  InteractionDomains,
    bindings: BindingRegistry,
    requests: Rc<RefCell<Vec<Command>>>,
}

impl Fixture {
    fn new(page: Page) -> Self {
        let shared = Model::shared(page);
        let requests = Rc::new(RefCell::new(Vec::new()));
        let sink = requests.clone();
        let actions: Actions = Rc::new(move |command| sink.borrow_mut().push(command));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(heading::workspace_column()), None, 0);
        compose::column(&mut tree, root, halcyon::core::layout::FlexParams::fixed(40.0), 0.0);
        let board = mount(
            &mut tree,
            root,
            scroll_area(
                halcyon::core::composition::viewport_content(
                    Size::new(1200.0, 768.0),
                    widget(Flex::row().with_align_items(halcyon::core::layout::Alignment::Stretch)).capture(),
                )
                .unwrap(),
            )
            .with_horizontal_scrollbar(true)
            .with_flex(halcyon::core::layout::FlexParams::new(1.0, 1.0, 0.0)),
        )
        .unwrap();
        let ui = sheets::mount_board(&mut tree, board, &shared, &actions);
        compose::column(&mut tree, root, halcyon::core::layout::FlexParams::fixed(24.0), 0.0);
        let mut registry = halcyon::runtime::actions::ActionRegistry::new();
        halcyon::runtime::builtins::register_builtin_actions(&mut registry);
        Self {
            tree,
            root,
            shared,
            ui,
            text: FontManagerTextEngine::new(),
            ticker: EngineTicker::new(web_time::Instant::now()),
            router: EventRouter::new(),
            domains: InteractionDomains::new(),
            bindings: registry.binding_registry,
            requests,
        }
    }

    fn frame(&mut self, theme: &Theme, size: Size) {
        // The real projections and sources may lock the model independently.
        let snapshot = self.shared.lock().unwrap().clone();
        self.ui.project(&mut self.tree, &snapshot);
        self.ui.project_theme(&mut self.tree, theme, &snapshot);
        self.ui.observe_presentations(&mut self.tree);
        self.ticker.begin_frame();
        self.tree.mark_subtree_dirty(self.root);
        let _layout = LayoutAuthorityGuard::enter();
        layout_tree(&mut self.tree, self.root, Constraints::tight(size), theme, &mut self.text, None);
        compute_absolute_positions(&mut self.tree, self.root, Point::zero());
        compute_absolute_paint_rects(&mut self.tree, self.root, Point::zero());
        self.tree.compute_viewports(self.root);
        self.tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, size.width, size.height));
    }

    fn pairs(&self) -> Vec<Pair> {
        self.tree
            .iter_nodes()
            .filter_map(|(row, node)| {
                if !node.widget().as_any().is::<Flex>() {
                    return None;
                }
                let children = self.tree.children(row);
                if children.len() != 2 {
                    return None;
                }
                let slider = children[0];
                let input = children[1];
                (self.tree.node(slider)?.widget().as_any().is::<Slider>() && self.tree.node(input)?.widget().as_any().is::<TextField>()).then_some(Pair {
                    row,
                    slider,
                    input,
                })
            })
            .collect()
    }

    fn pair(&self, raw: &str) -> Pair {
        self.pairs()
            .into_iter()
            .find(|pair| self.raw(pair.input) == raw)
            .unwrap_or_else(|| panic!("missing slider row {raw}"))
    }

    fn raw(&self, input: NodeId) -> String {
        self.tree
            .node(input)
            .unwrap()
            .widget()
            .as_any()
            .downcast_ref::<TextField>()
            .unwrap()
            .text()
            .into()
    }

    fn rect(&self, node: NodeId) -> RectF {
        self.tree.get_absolute_paint_rect(node).unwrap()
    }

    fn route(&mut self, event: FusedInputEvent) {
        self.router
            .route_input_event(&mut self.tree, event, Some(self.root), &mut self.text, None, self.domains.primary_state_mut(), &mut self.bindings);
    }

    fn key(&mut self, key_code: KeyCode, modifiers: Modifiers) {
        self.route(FusedInputEvent::KeyDown {
            window_id: WindowId::PRIMARY,
            time: web_time::Instant::now(),
            key_code,
            physical_key: PhysicalKeyCode::Unknown,
            reservation: None,
            modifiers,
            repeat: false,
        });
        self.route(FusedInputEvent::KeyUp {
            window_id: WindowId::PRIMARY,
            time: web_time::Instant::now(),
            key_code,
            physical_key: PhysicalKeyCode::Unknown,
            reservation: None,
            modifiers,
        });
    }

    fn text_input(&mut self, text: &str, modifiers: Modifiers) {
        self.route(FusedInputEvent::TextInput {
            window_id: WindowId::PRIMARY,
            time: web_time::Instant::now(),
            text: text.into(),
            modifiers,
        });
    }

    fn edit(&mut self, input: NodeId, raw: &str) {
        let owner = self.tree.widget_id_for_node(input).unwrap();
        self.router.request_focus_for_widget(&mut self.tree, owner, self.domains.primary_state_mut());
        assert!(self.router.handle_engine_action(
            &mut self.tree,
            ActionId::ENTER_WIDGET,
            Some(self.root),
            self.domains.primary_state_mut(),
            &mut self.text,
            None
        ));
        assert_eq!(self.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
        self.key(KeyCode::Home, Modifiers::default());
        self.key(
            KeyCode::End,
            Modifiers {
                shift: true,
                ..Default::default()
            },
        );
        let field = self.tree.node(input).unwrap().widget().as_any().downcast_ref::<TextField>().unwrap();
        let state = field.capture_edit_handoff().unwrap();
        assert_eq!(state.selection_anchor_byte(), 0);
        assert_eq!(state.selection_head_byte(), state.text().len(), "selection includes only the real value, never the suffix");
        self.text_input(raw, Modifiers::default());
        assert_eq!(self.raw(input), raw);
    }

    fn drag(&mut self, slider: NodeId) {
        let rect = self.rect(slider);
        let from = Point::new(rect.x + rect.width * 0.3, rect.center().y);
        let to = Point::new(rect.x + rect.width * 0.8, rect.center().y);
        assert_eq!(self.tree.hit_test(from.x, from.y).unwrap().widget_id, self.tree.widget_id_for_node(slider).unwrap());
        self.route(FusedInputEvent::PointerDown {
            window_id:   WindowId::PRIMARY,
            time:        web_time::Instant::now(),
            pos:         from,
            device:      PointerDevice::Mouse,
            button:      PointerButton::Primary,
            click_count: 1,
        });
        self.route(FusedInputEvent::PointerMove {
            window_id: WindowId::PRIMARY,
            time:      web_time::Instant::now(),
            pos:       to,
            delta:     (to.x - from.x, 0.0),
            device:    PointerDevice::Mouse,
            buttons:   PointerButtonsState {
                primary: true,
                ..Default::default()
            },
        });
        self.route(FusedInputEvent::PointerUp {
            window_id: WindowId::PRIMARY,
            time:      web_time::Instant::now(),
            pos:       to,
            device:    PointerDevice::Mouse,
            button:    PointerButton::Primary,
        });
    }

    fn apply_requests(&mut self) {
        let requests = std::mem::take(&mut *self.requests.borrow_mut());
        let mut model = self.shared.lock().unwrap();
        for request in requests {
            match request {
                Command::Text(key, raw) => {
                    model.edit_text(key, raw).unwrap();
                }
                Command::Value(key, value) => {
                    model.set_value(key, value).unwrap();
                }
                Command::NumericInput(key, origin, raw) => model.input_numeric(key, origin, raw).unwrap(),
                Command::NumericSubmit(key, origin, raw) => model.submit_numeric(key, origin, raw).unwrap(),
                Command::NumericCancel(key, origin) => model.cancel_numeric(key, origin).unwrap(),
                Command::InspectorValue(point, property, value) => {
                    model.edit_inspector_value(point, property, value).unwrap();
                }
                _ => panic!("unrelated command from slider row"),
            }
        }
    }
}

#[test]
fn control_room_slider_row_full_offers_fixed_editors_and_retained_resize() {
    use super::form_columns::{affix_run_fits, close};
    for (page, specs) in [
        (
            Page::Rows,
            vec![
                ("48.0", "%", 96.0),
                ("1.50", "", 96.0),
                ("144", "s", 96.0),
                ("4.0", "s", 96.0),
                ("0", "s", 96.0),
            ],
        ),
        (Page::Forms, vec![("2.5", "s", 96.0)]),
        (Page::Console, vec![("5.0", "%", 96.0), ("48.0", "%", 78.0)]),
    ] {
        let mut f = Fixture::new(page);
        f.frame(&Theme::dark(), Size::new(1920.0, 1080.0));
        assert_eq!(f.pairs().len(), specs.len());
        let pairs: Vec<_> = specs.iter().map(|(raw, _, _)| f.pair(raw)).collect();
        let identities: Vec<_> = pairs
            .iter()
            .map(|pair| (f.tree.widget_id_for_node(pair.slider), f.tree.widget_id_for_node(pair.input)))
            .collect();
        for theme in [Theme::dark(), Theme::light()] {
            let mut previous: Option<Vec<(f32, f32)>> = None;
            for (width, height) in [(1440.0, 960.0), (1920.0, 1080.0), (3008.0, 1630.0), (1024.0, 700.0), (1600.5, 1000.25)] {
                f.frame(&theme, Size::new(width, height));
                assert!(f.requests.borrow().is_empty(), "projection is silent");
                let mut current = Vec::new();
                for (index, ((raw, unit, editor_width), pair)) in specs.iter().zip(&pairs).enumerate() {
                    assert_eq!((f.tree.widget_id_for_node(pair.slider), f.tree.widget_id_for_node(pair.input)), identities[index]);
                    let row = f.rect(pair.row);
                    let slider = f.rect(pair.slider);
                    let input = f.rect(pair.input);
                    close(slider.x, row.x);
                    close(input.right(), row.right());
                    close(input.x - slider.right(), 6.0);
                    close(input.width, *editor_width);
                    close(slider.height, 26.0);
                    close(input.height, 26.0);
                    close(slider.y, input.y);
                    assert_eq!(f.raw(pair.input), *raw);
                    let field = f.tree.node(pair.input).unwrap().widget().as_any().downcast_ref::<TextField>().unwrap();
                    assert_eq!(field.affixes().suffix, *unit);
                    assert!(field.affixes().prefix.is_empty());
                    if !unit.is_empty() {
                        affix_run_fits(&f.tree, pair.input, &theme, &mut f.text, unit);
                    }
                    if let Some(previous) = &previous {
                        close(slider.width - previous[index].1, row.width - previous[index].0);
                    }
                    current.push((row.width, slider.width));
                    if page == Page::Console && index == 0 {
                        let mut pane = pair.row;
                        while !f.tree.node(pane).unwrap().widget().as_any().is::<halcyon::widgets::scroll_area::ScrollArea>() {
                            pane = f.tree.parent(pane).unwrap();
                        }
                        let within = |id| {
                            let mut current = Some(id);
                            while let Some(node) = current {
                                if node == pane {
                                    return true;
                                }
                                current = f.tree.parent(node);
                            }
                            false
                        };
                        let strategies: Vec<_> = f
                            .tree
                            .iter_nodes()
                            .filter_map(|(id, node)| (within(id) && node.widget().as_any().is::<SegmentedControl>()).then_some(id))
                            .collect();
                        assert_eq!(strategies.len(), 1, "the detail pane's actual Strategy control");
                        let strategy = f.rect(strategies[0]);
                        close(row.x, strategy.x);
                        close(row.right(), strategy.right());
                        let deadband_raw = f.shared.lock().unwrap().fields[&model::FieldKey("console.deadband")].raw.clone();
                        let deadbands: Vec<_> = f
                            .tree
                            .iter_nodes()
                            .filter_map(|(id, _)| within(id).then_some(id))
                            .filter(|&id| {
                                f.tree
                                    .node(id)
                                    .unwrap()
                                    .widget()
                                    .as_any()
                                    .downcast_ref::<TextField>()
                                    .is_some_and(|field| field.text() == deadband_raw && field.affixes().prefix.is_empty() && field.affixes().suffix == "%")
                            })
                            .collect();
                        assert_eq!(deadbands.len(), 1, "the detail grid's authored Deadband percent input");
                        let deadband = f.rect(deadbands[0]);
                        close(input.right(), deadband.right());
                    }
                }
                previous = Some(current);
            }
        }
    }
}

#[test]
fn control_room_slider_row_real_drag_raw_edit_undo_redo_and_suffix() {
    for (page, specs) in [
        (Page::Rows, vec![("rows.output", "48.0"), ("rows.kp", "1.50"), ("rows.ti", "144"), ("rows.filter", "4.0")]),
        (Page::Forms, vec![("loop.filter", "2.5")]),
        (Page::Console, vec![("console.bias", "5.0")]),
    ] {
        let mut f = Fixture::new(page);
        for (name, initial) in specs {
            f.frame(&Theme::dark(), Size::new(1920.0, 1080.0));
            let pair = f.pair(initial);
            f.requests.borrow_mut().clear();
            f.drag(pair.slider);
            assert!(!f.requests.borrow().is_empty());
            assert!(
                f.requests
                    .borrow()
                    .iter()
                    .all(|request| matches!(request, Command::Value(key, model::Value::Number(_)) if key.0 == name))
            );
            f.apply_requests();
            f.frame(&Theme::dark(), Size::new(1920.0, 1080.0));
            let before = f.raw(pair.input);
            f.edit(pair.input, "1.");
            assert!(matches!(&f.requests.borrow()[..], [Command::Text(key, raw)] if key.0 == name && raw == "1."));
            f.apply_requests();
            f.frame(&Theme::light(), Size::new(1920.0, 1080.0));
            assert_eq!(f.raw(pair.input), "1.");
            assert_eq!(f.shared.lock().unwrap().fields[&model::FieldKey(name)].raw, "1.");
            f.text_input(
                "z",
                Modifiers {
                    meta: true,
                    ..Default::default()
                },
            );
            assert_eq!(f.raw(pair.input), before);
            f.apply_requests();
            f.frame(&Theme::light(), Size::new(1920.0, 1080.0));
            f.text_input(
                "z",
                Modifiers {
                    meta: true,
                    shift: true,
                    ..Default::default()
                },
            );
            assert_eq!(f.raw(pair.input), "1.");
            f.apply_requests();
            f.frame(&Theme::dark(), Size::new(1920.0, 1080.0));
            assert_eq!(
                f.tree
                    .node(pair.input)
                    .unwrap()
                    .widget()
                    .as_any()
                    .downcast_ref::<TextField>()
                    .unwrap()
                    .affixes()
                    .suffix
                    .contains('%'),
                name == "rows.output" || name == "console.bias"
            );
        }
    }
}

#[test]
fn control_room_slider_row_inspector_keeps_qualified_draft_and_full_percent() {
    use super::form_columns::affix_run_fits;
    let mut f = Fixture::new(Page::Console);
    f.frame(&Theme::dark(), Size::new(1920.0, 1080.0));
    let pair = f.pair("48.0");
    let identity = f.tree.widget_id_for_node(pair.input);
    let point = f.shared.lock().unwrap().selected_point.unwrap();
    let key = commands::NumericKey {
        point,
        property: model::InspectorProperty::Setting(model::Setting::Output),
    };
    let before = f.shared.lock().unwrap().inspector.value(point, model::Setting::Output).number();
    let before_raw = f.raw(pair.input);
    f.drag(pair.slider);
    assert!(!f.requests.borrow().is_empty(), "the actual Output drag emits a qualified request");
    assert!(
        f.requests
            .borrow()
            .iter()
            .all(|request| matches!(request, Command::InspectorValue(id, property, model::Value::Number(_)) if *id == point && *property == key.property))
    );
    f.apply_requests();
    let after = f.shared.lock().unwrap().inspector.value(point, model::Setting::Output).number();
    assert_ne!(after, before, "the Output drag changes its actual qualified model value");
    f.frame(&Theme::dark(), Size::new(1920.0, 1080.0));
    assert_eq!(f.tree.node(pair.slider).unwrap().widget().as_any().downcast_ref::<Slider>().unwrap().value(), after as f32);
    assert_eq!(f.raw(pair.input), f.shared.lock().unwrap().inspector_text(point, key.property));
    assert_ne!(f.raw(pair.input), before_raw, "the changed Output is projected back to its retained field");
    f.edit(pair.input, "61.");
    assert!(matches!(&f.requests.borrow()[..], [Command::NumericInput(actual, commands::NumericOrigin::Inspector, raw)] if *actual == key && raw == "61."));
    f.apply_requests();
    f.frame(&Theme::light(), Size::new(1440.0, 960.0));
    assert_eq!(f.raw(pair.input), "61.");
    assert!(f.shared.lock().unwrap().numeric_pending(key));
    f.key(KeyCode::Enter, Modifiers::default());
    assert!(matches!(&f.requests.borrow()[..], [Command::NumericSubmit(actual, commands::NumericOrigin::Inspector, raw)] if *actual == key && raw == "61."));
    f.apply_requests();
    f.frame(&Theme::light(), Size::new(1440.0, 960.0));
    assert_eq!(f.shared.lock().unwrap().inspector.value(point, model::Setting::Output).number(), 61.0);
    f.edit(pair.input, "-");
    f.apply_requests();
    f.frame(&Theme::light(), Size::new(1440.0, 960.0));
    f.key(KeyCode::Escape, Modifiers::default());
    assert!(matches!(&f.requests.borrow()[..], [Command::NumericCancel(actual, commands::NumericOrigin::Inspector)] if *actual == key));
    f.apply_requests();
    f.shared
        .lock()
        .unwrap()
        .edit_inspector_value(point, key.property, model::Value::Number(100.0))
        .unwrap();
    for theme in [Theme::dark(), Theme::light()] {
        f.frame(&theme, Size::new(1440.0, 960.0));
        assert_eq!(f.raw(pair.input), "100.0");
        assert_eq!(f.tree.widget_id_for_node(pair.input), identity);
        affix_run_fits(&f.tree, pair.input, &theme, &mut f.text, "%");
    }
    f.shared.lock().unwrap().select_point(Some(model::PointId(1))).unwrap();
    f.frame(&Theme::dark(), Size::new(1920.0, 1080.0));
    assert_eq!(f.raw(pair.input), "48.0");
    assert_eq!(f.tree.widget_id_for_node(pair.input), identity);
    assert!(f.requests.borrow().is_empty(), "rebinding and unit projection cannot submit or cancel");
    assert!(
        f.shared
            .lock()
            .unwrap()
            .input_numeric(key, commands::NumericOrigin::Inspector, "7".into())
            .is_err(),
        "the original subject cannot write the replacement"
    );
}
