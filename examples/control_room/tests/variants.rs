use super::*;
use halcyon::{
    core::{
        app::{EngineTicker, compute_absolute_paint_rects, compute_absolute_positions, layout_tree},
        appearance::{ProductAppearanceOwner, ProductSelectionFact, ToolbarButtonTone},
        event::{FusedInputEvent, InteractionDomains, KeyCode, Modifiers, PhysicalKeyCode, PointerButton, PointerDevice, WindowId},
        event_router::EventRouter,
        math::Point,
        rect_authority::LayoutAuthorityGuard,
        theme::Theme,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::binding_registry::BindingRegistry,
    widgets::{checkbox::AggregateCheckbox, dropdown_menu::DropdownMenu},
};
use std::cell::RefCell;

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
    theme:    Theme,
}
impl Fixture {
    fn new(theme: Theme) -> Self {
        let mut result = Self::unframed(theme);
        result.frame();
        result
    }
    fn unframed(theme: Theme) -> Self {
        let shared = Model::shared(Page::Anatomy);
        let requests = Rc::new(RefCell::new(Vec::new()));
        let sink = requests.clone();
        let actions: Actions = Rc::new(move |command| sink.borrow_mut().push(command));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let ui = sheets::mount(&mut tree, root, &shared, &actions);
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
            theme,
        }
    }
    fn frame(&mut self) {
        self.frame_with(&mut |tree, root, theme, _, _, text, _| {
            let _layout = LayoutAuthorityGuard::enter();
            layout_tree(tree, root, Constraints::tight(Size::new(1920.0, 1016.0)), theme, text, None);
            compute_absolute_positions(tree, root, Point::zero());
            compute_absolute_paint_rects(tree, root, Point::zero());
            tree.compute_viewports(root);
            tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, 1920.0, 1016.0));
        });
    }
    fn frame_with(
        &mut self,
        frame: &mut impl FnMut(&mut WidgetTree, NodeId, &Theme, &mut EventRouter, &mut InteractionDomains, &mut FontManagerTextEngine, &mut BindingRegistry),
    ) {
        let snapshot = self.shared.lock().unwrap().clone();
        self.ui.project(&mut self.tree, &snapshot);
        self.ui.project_theme(&mut self.tree, &self.theme, &snapshot);
        self.ui.observe_presentations(&mut self.tree);
        self.ticker.begin_frame();
        frame(&mut self.tree, self.root, &self.theme, &mut self.router, &mut self.domains, &mut self.text, &mut self.bindings);
    }
    fn button(&self, label: &str) -> NodeId {
        self.tree
            .iter_nodes()
            .find_map(|(id, node)| {
                node.widget()
                    .as_any()
                    .downcast_ref::<Button>()
                    .filter(|button| button.text.as_deref() == Some(label))
                    .map(|_| id)
            })
            .unwrap()
    }
    fn route(&mut self, event: FusedInputEvent) {
        self.router
            .route_input_event(&mut self.tree, event, Some(self.root), &mut self.text, None, self.domains.primary_state_mut(), &mut self.bindings);
    }
    fn click(&mut self, node: NodeId) {
        let pos = self.tree.get_absolute_paint_rect(node).unwrap().center();
        self.click_at(pos);
    }
    fn click_at(&mut self, pos: Point) {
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
    fn activate_key(&mut self, node: NodeId) {
        let owner = self.tree.widget_id_for_node(node).unwrap();
        self.router.request_focus_for_widget(&mut self.tree, owner, self.domains.primary_state_mut());
        for down in [true, false] {
            self.route(if down {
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
            });
        }
    }
    fn selected(&mut self, label: &str, expected: bool) {
        let node = self.button(label);
        let handle = self.tree.widget_handle::<Button>(node).unwrap();
        self.tree
            .update_widget(&handle, |button, _| {
                assert!(
                    !button.set_toolbar_chrome(
                        ToolbarButtonTone::Neutral,
                        Some(ProductSelectionFact {
                            owner:    ProductAppearanceOwner(0x435256),
                            selected: expected,
                        })
                    ),
                    "the actual retained toolbar selection was already projected"
                );
            })
            .unwrap();
    }
}

pub(crate) fn assert_variant_aggregate_requests(
    mut frame: impl FnMut(&mut WidgetTree, NodeId, &Theme, &mut EventRouter, &mut InteractionDomains, &mut FontManagerTextEngine, &mut BindingRegistry),
) {
    for theme in [Theme::dark(), Theme::light()] {
        let mut f = Fixture::unframed(theme);
        f.frame_with(&mut frame);
        let node = f
            .tree
            .iter_nodes()
            .find_map(|(id, node)| node.widget().as_any().is::<AggregateCheckbox>().then_some(id))
            .unwrap();
        let handle = f.tree.widget_handle::<AggregateCheckbox>(node).unwrap();
        assert_eq!(
            f.tree
                .read_widget(&handle, |control| (control.summary().selected(), control.summary().total()))
                .unwrap(),
            (2, 10)
        );
        let identity = f.tree.widget_id_for_node(node);
        let rect = f.tree.get_absolute_paint_rect(node).unwrap();
        let point = Point::new(rect.x + f.theme.geometry.checkbox.size * 0.5, rect.center().y);
        let hit = f.tree.hit_test(point.x, point.y);
        assert_eq!(hit.map(|hit| hit.widget_id), identity, "actual aggregate allocation {rect:?}");
        f.click_at(point);
        assert_eq!(f.requests.borrow().len(), 1);
        assert!(matches!(f.requests.borrow()[0], Command::EquipmentGroup(true)));
        assert_eq!(f.shared.lock().unwrap().equipment_summary(), (2, 10));
        f.requests.borrow_mut().clear();
        f.shared.lock().unwrap().set_equipment_group(true).unwrap();
        f.frame_with(&mut frame);
        assert!(f.requests.borrow().is_empty());
        assert_eq!(f.tree.read_widget(&handle, |control| control.summary().selected()).unwrap(), 10);
        f.activate_key(node);
        assert!(matches!(&f.requests.borrow()[..], [Command::EquipmentGroup(false)]));
        f.requests.borrow_mut().clear();
        f.shared.lock().unwrap().undo_draft().unwrap();
        f.frame_with(&mut frame);
        assert_eq!(f.tree.read_widget(&handle, |control| control.summary().selected()).unwrap(), 2);
        assert!(f.requests.borrow().is_empty());
        assert_eq!(f.tree.widget_id_for_node(node), identity);
    }
}

#[test]
fn control_room_variant_aggregate_public_mount_has_one_real_request_owner() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut f = Fixture::new(theme);
        let node = f
            .tree
            .iter_nodes()
            .find_map(|(id, node)| node.widget().as_any().is::<AggregateCheckbox>().then_some(id))
            .unwrap();
        let handle = f.tree.widget_handle::<AggregateCheckbox>(node).unwrap();
        assert_eq!(
            f.tree
                .read_widget(&handle, |control| (control.summary().selected(), control.summary().total()))
                .unwrap(),
            (2, 10)
        );
        let rect = f.tree.get_absolute_paint_rect(node).unwrap();
        let point = Point::new(rect.x + f.theme.geometry.checkbox.size * 0.5, rect.center().y);
        assert_eq!(f.tree.hit_test(point.x, point.y).unwrap().widget_id, f.tree.widget_id_for_node(node).unwrap());
        f.click_at(point);
        assert!(matches!(&f.requests.borrow()[..], [Command::EquipmentGroup(true)]));
        assert_eq!(f.shared.lock().unwrap().equipment_summary(), (2, 10));
        f.shared.lock().unwrap().set_equipment_group(true).unwrap();
        f.frame();
        assert_eq!(f.tree.read_widget(&handle, |control| control.summary().selected()).unwrap(), 2, "Layout alone cannot publish the queued summary");
        assert_eq!(f.requests.borrow().len(), 1, "projection never emits another request");
    }
}

#[test]
fn control_room_variant_split_has_two_actual_hit_and_keyboard_owners() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut f = Fixture::new(theme);
        let primary = f.button("Acknowledge all");
        let parent = f.tree.parent(primary).unwrap();
        let siblings = f.tree.children(parent);
        assert_eq!(siblings.len(), 2);
        let menu = siblings
            .into_iter()
            .find(|&node| f.tree.node(node).unwrap().widget().as_any().is::<DropdownMenu>())
            .unwrap();
        let first = f.tree.get_absolute_paint_rect(primary).unwrap();
        let second = f.tree.get_absolute_paint_rect(menu).unwrap();
        assert_eq!(first.height, 26.0);
        assert_eq!(second.height, 26.0);
        assert!(first.right() <= second.x && second.width == 26.0);
        let hit = |tree: &WidgetTree, area: RectF| tree.hit_test(area.center().x, area.center().y).unwrap().widget_id;
        assert_eq!(hit(&f.tree, first), f.tree.widget_id_for_node(primary).unwrap());
        assert_eq!(hit(&f.tree, second), f.tree.widget_id_for_node(menu).unwrap());
        f.click(primary);
        assert!(matches!(&f.requests.borrow()[..], [Command::AcknowledgeAll]));
        assert!(f.ui.take_menu_commands().is_empty());
        f.requests.borrow_mut().clear();
        f.activate_key(primary);
        assert!(matches!(&f.requests.borrow()[..], [Command::AcknowledgeAll]));
        f.requests.borrow_mut().clear();
        f.click(menu);
        assert!(f.requests.borrow().is_empty(), "the menu target does not run the primary action");
        assert!(f.ui.take_menu_commands().is_empty(), "opening does not choose a menu command");
        assert_ne!(f.tree.widget_id_for_node(primary), f.tree.widget_id_for_node(menu));
    }
}

#[test]
fn control_room_variant_toolbar_tracks_independent_hold_and_workbench_selection() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut f = Fixture::new(theme);
        f.selected("Hold", false);
        f.selected("Trend", false);
        f.selected("Alarm", false);
        let hold = f.button("Hold");
        f.click(hold);
        assert!(matches!(&f.requests.borrow()[..], [Command::Pause]));
        f.requests.borrow_mut().clear();
        f.shared.lock().unwrap().telemetry.paused = true;
        f.frame();
        f.selected("Hold", true);
        for (caption, ordinal) in [("Trend", 2), ("Alarm", 1)] {
            let target = f.button(caption);
            f.activate_key(target);
            assert!(matches!(&f.requests.borrow()[..], [Command::Value(model::FieldKey("workbench.tab"), model::Value::Choice(value))] if *value == ordinal));
            f.requests.borrow_mut().clear();
            f.shared
                .lock()
                .unwrap()
                .set_value(model::FieldKey("workbench.tab"), model::Value::Choice(ordinal))
                .unwrap();
            f.frame();
            f.selected("Hold", true);
            f.selected("Trend", ordinal == 2);
            f.selected("Alarm", ordinal == 1);
            assert!(f.requests.borrow().is_empty());
        }
    }
}
