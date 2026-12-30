use super::*;
use crate::{
    core::{
        app::{EngineTicker, compute_absolute_paint_rects, compute_absolute_positions, layout_tree},
        event::{FusedInputEvent, InteractionDomains, Modifiers, PhysicalKeyCode, PointerButtonsState, PointerDevice, WindowId},
        event_router::EventRouter,
        math::Point,
        rect_authority::LayoutAuthorityGuard,
        theme::Theme,
        widget_tree::WidgetTree,
    },
    model::menu_item::MenuItem,
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::binding_registry::BindingRegistry,
    widgets::{
        button::Button,
        flex::Flex,
        menu_list::{MenuList, MenuListError},
    },
};
use std::{cell::RefCell, rc::Rc};

pub(super) fn offer() -> [ChoiceMenuRow<'static>; 5] {
    [
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(11),
            label:    "Shared caption",
            trailing: Some("A"),
        },
        ChoiceMenuRow::Separator,
        ChoiceMenuRow::Unavailable { label: "Unavailable" },
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(22),
            label:    "Shared caption",
            trailing: Some("B"),
        },
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(33),
            label:    "Last",
            trailing: None,
        },
    ]
}

pub(super) struct Fixture {
    pub(super) tree:     WidgetTree,
    pub(super) root:     NodeId,
    pub(super) target:   NodeId,
    pub(super) theme:    Theme,
    pub(super) text:     FontManagerTextEngine,
    pub(super) ticker:   EngineTicker,
    pub(super) router:   EventRouter,
    pub(super) domains:  InteractionDomains,
    pub(super) bindings: BindingRegistry,
    pub(super) size:     Size,
}

impl Fixture {
    pub(super) fn new(widget: impl Widget + 'static, theme: Theme) -> Self {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let target = tree.add_child(root, Box::new(widget), None, 0);
        tree.add_child(root, Box::new(Button::with_text("Next target")), None, 0);
        Self::from_tree(tree, root, target, theme, Size::new(230.0, 220.0))
    }
    pub(super) fn from_tree(tree: WidgetTree, root: NodeId, target: NodeId, theme: Theme, size: Size) -> Self {
        let mut fixture = Self {
            tree,
            root,
            target,
            theme,
            text: FontManagerTextEngine::new(),
            ticker: EngineTicker::new(web_time::Instant::now()),
            router: EventRouter::new(),
            domains: InteractionDomains::new(),
            bindings: BindingRegistry::new(),
            size,
        };
        fixture.frame();
        fixture
    }
    pub(super) fn frame(&mut self) {
        self.ticker.begin_frame();
        let _layout = LayoutAuthorityGuard::enter();
        layout_tree(&mut self.tree, self.root, Constraints::tight(self.size), &self.theme, &mut self.text, None);
        compute_absolute_positions(&mut self.tree, self.root, Point::zero());
        compute_absolute_paint_rects(&mut self.tree, self.root, Point::zero());
        self.tree.compute_viewports(self.root);
        self.tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, self.size.width, self.size.height));
    }
    fn route(&mut self, event: FusedInputEvent) {
        self.router
            .route_input_event(&mut self.tree, event, Some(self.root), &mut self.text, None, self.domains.primary_state_mut(), &mut self.bindings);
    }
    pub(super) fn pointer(&mut self, x: f32, y: f32, down: bool) {
        let pos = Point::new(x, y);
        self.route(if down {
            FusedInputEvent::PointerDown {
                window_id: WindowId::PRIMARY,
                time: web_time::Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                click_count: 1,
            }
        } else {
            FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time: web_time::Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
            }
        });
    }
    fn click(&mut self, y: f32) {
        self.pointer(16.0, y, true);
        self.pointer(16.0, y, false);
    }
    pub(super) fn motion(&mut self, y: f32) {
        self.motion_at(16.0, y);
    }
    pub(super) fn motion_at(&mut self, x: f32, y: f32) {
        self.route(FusedInputEvent::PointerMove {
            window_id: WindowId::PRIMARY,
            time:      web_time::Instant::now(),
            pos:       Point::new(x, y),
            delta:     (0.0, 0.0),
            device:    PointerDevice::Mouse,
            buttons:   PointerButtonsState::default(),
        });
    }
    pub(super) fn key(&mut self, key_code: KeyCode) {
        self.key_with(key_code, Modifiers::default());
    }
    pub(super) fn key_with(&mut self, key_code: KeyCode, modifiers: Modifiers) {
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
}

#[test]
fn choice_list_atomic_projection_and_controlled_duplicate_caption_identity() {
    let mut list = ChoiceList::new(&offer()).unwrap();
    assert!(list.set_current(Some(OptionId::from_raw(22))).unwrap());
    assert!(!list.set_current(Some(OptionId::from_raw(22))).unwrap());
    assert!(list.set_current(Some(OptionId::from_raw(99))).is_err());
    assert_eq!(list.current(), Some(OptionId::from_raw(22)));
    assert_eq!(list.set_rows(&[ChoiceMenuRow::Separator]), Err(ChoiceMenuError::InvalidSeparator));
    assert_eq!(list.current(), Some(OptionId::from_raw(22)));
    list.set_rows(&offer()[3..]).unwrap();
    assert_eq!(list.current(), Some(OptionId::from_raw(22)));
    list.set_rows(&offer()[4..]).unwrap();
    assert_eq!(list.current(), None);
}

#[test]
fn choice_list_menu_list_nonzero_origin_fractional_clip_qualification() {
    use crate::{
        core::layout::{Alignment, FlexParams},
        widgets::fixed_spacer::FixedSpacer,
    };
    for theme in [Theme::dark(), Theme::light()] {
        for menu in [false, true] {
            let requests = Rc::new(RefCell::new(Vec::new()));
            let sink = requests.clone();
            let control: Box<dyn Widget> = if menu {
                Box::new(MenuList::new(&commands()).unwrap().on_activate(move |id| sink.borrow_mut().push(u64::from(id))))
            } else {
                Box::new(ChoiceList::new(&offer()).unwrap().on_activate(move |id| sink.borrow_mut().push(id.raw())))
            };
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(Flex::row().with_align_items(Alignment::Stretch)), None, 0);
            let spacer = tree.add_child(root, Box::new(FixedSpacer::new(1363.0, 1.0)), None, 0);
            tree.set_flex(spacer, FlexParams::fixed(1363.0));
            let target = tree.add_child(root, control, None, 0);
            tree.set_flex(target, FlexParams::fixed(220.0));
            let mut f = Fixture::from_tree(tree, root, target, theme.clone(), Size::new(1583.0, 60.5));
            let bounds = f.tree.get_absolute_paint_rect(target).unwrap();
            assert_eq!(bounds.x, 1363.0);
            assert_eq!(bounds.right(), 1583.0);
            let region = f.tree.local_input_region(f.tree.widget_id_for_node(target).unwrap()).unwrap();
            assert_eq!(region, RectF::new(0.0, 0.0, 220.0, 60.5));

            // Ordinary routed input must not reject the flush row by rounding an
            // interior local probe onto the excluded absolute right boundary.
            f.pointer(1379.0, 16.0, true);
            f.pointer(1379.0, 16.0, false);
            assert_eq!(&*requests.borrow(), &[if menu { 101 } else { 11 }]);
            f.pointer(1583.0, 16.0, true);
            f.pointer(1583.0, 16.0, false);
            f.pointer(1379.0, 59.0, true);
            f.pointer(1379.0, 59.0, false);
            assert_eq!(requests.borrow().len(), 1, "half-open edge and partially painted row remain inert");
            f.key(KeyCode::Down);
            f.key(KeyCode::Down);
            f.key(KeyCode::Enter);
            assert_eq!(&*requests.borrow(), &[if menu { 101 } else { 11 }; 2]);
        }
    }
}

#[test]
fn choice_list_routed_requests_do_not_select_and_exit_replacement_and_blur_disarm() {
    for theme in [Theme::dark(), Theme::light()] {
        let requests = Rc::new(RefCell::new(Vec::new()));
        let sink = requests.clone();
        let list = ChoiceList::new(&offer()).unwrap().on_activate(move |id| sink.borrow_mut().push(id));
        let mut f = Fixture::new(list, theme);
        f.motion(16.0);
        assert!(requests.borrow().is_empty());
        f.click(16.0);
        assert_eq!(&*requests.borrow(), &[OptionId::from_raw(11)]);
        let handle = f.tree.widget_handle::<ChoiceList>(f.target).unwrap();
        assert_eq!(f.tree.read_widget(&handle, |list| list.current()).unwrap(), None);
        f.click(46.0); // Unavailable; no identity.
        assert_eq!(requests.borrow().len(), 1);
        f.key(KeyCode::Down);
        f.key(KeyCode::Enter);
        assert_eq!(requests.borrow().last(), Some(&OptionId::from_raw(11)));
        f.key(KeyCode::Down);
        f.key(KeyCode::Space);
        assert_eq!(requests.borrow().last(), Some(&OptionId::from_raw(22)));
        let before = requests.borrow().len();
        f.pointer(16.0, 16.0, true);
        f.motion(130.0);
        f.motion(16.0);
        f.pointer(16.0, 16.0, false);
        assert_eq!(requests.borrow().len(), before);
        f.pointer(16.0, 16.0, true);
        f.tree
            .update_widget(&handle, |list, effects| {
                list.set_rows(&offer()[3..]).unwrap();
                effects.invalidate_layout();
            })
            .unwrap();
        f.frame();
        f.pointer(16.0, 16.0, false);
        assert_eq!(requests.borrow().len(), before);
        f.pointer(16.0, 16.0, true);
        f.key(KeyCode::Tab);
        f.pointer(16.0, 16.0, false);
        assert_eq!(requests.borrow().len(), before);
    }
}

#[test]
fn choice_list_shared_projection_geometry_and_constrained_hits() {
    let rows = ChoiceRows::copy(&offer()).unwrap();
    for theme in [Theme::dark(), Theme::light()] {
        let mut tree = WidgetTree::new();
        let mut text = FontManagerTextEngine::new();
        let natural = rows.measure(&mut LayoutContext::new(&mut tree, &mut text, &theme));
        assert_eq!(natural.height, 110.0);
        assert_eq!(rows.hit((8.0, 29.0), natural), None); // Divider.
        assert_eq!(rows.hit((8.0, 46.0), natural), None); // Unavailable.
        assert_eq!(rows.hit((8.0, 76.0), natural), Some(OptionId::from_raw(22)));
        assert_eq!(rows.hit((8.0, 76.0), Size::new(230.0, 80.0)), None); // Partial row.
        assert_eq!(rows.hit((0.0, 16.0), natural), None);
        assert_eq!(rows.hit((8.0, 1.0), natural), None);
    }
}

pub(super) fn commands() -> Vec<MenuItem> {
    vec![
        MenuItem::ActionRow {
            id:       101,
            label:    "Inspect".into(),
            icon:     Some(crate::core::icon::IconId::CHECK),
            shortcut: Some("Enter".into()),
            disabled: false,
            submenu:  None,
        },
        MenuItem::Separator,
        MenuItem::ActionRow {
            id:       202,
            label:    "Unavailable".into(),
            icon:     None,
            shortcut: None,
            disabled: true,
            submenu:  None,
        },
        MenuItem::ActionRow {
            id:       303,
            label:    "Repeat".into(),
            icon:     None,
            shortcut: Some("Ctrl+R".into()),
            disabled: false,
            submenu:  None,
        },
    ]
}

#[test]
fn menu_list_atomic_flat_validation_and_empty_declaration() {
    let mut list = MenuList::new(&commands()).unwrap();
    let mut duplicate = commands();
    duplicate.push(duplicate[0].clone());
    assert_eq!(list.set_items(&duplicate), Err(MenuListError::DuplicateId(101)));
    assert_eq!(list.items().len(), 4);
    assert_eq!(list.set_items(&[MenuItem::Separator]), Err(MenuListError::InvalidSeparator));
    let mut nested = commands();
    if let MenuItem::ActionRow { submenu, .. } = &mut nested[0] {
        *submenu = Some(vec![]);
    }
    assert_eq!(list.set_items(&nested), Err(MenuListError::Submenu));
    list.set_items(&[]).unwrap();
    assert!(list.items().is_empty());
}

#[test]
fn menu_list_routed_repeat_use_keyboard_disabled_exit_and_stale_offer() {
    for theme in [Theme::dark(), Theme::light()] {
        let requests = Rc::new(RefCell::new(Vec::new()));
        let sink = requests.clone();
        let mut f = Fixture::new(MenuList::new(&commands()).unwrap().on_activate(move |id| sink.borrow_mut().push(id)), theme);
        f.click(15.0);
        f.click(15.0);
        assert_eq!(&*requests.borrow(), &[101, 101]);
        f.click(45.0);
        assert_eq!(requests.borrow().len(), 2);
        f.key(KeyCode::Down);
        f.key(KeyCode::Enter);
        assert_eq!(requests.borrow().last(), Some(&101));
        f.key(KeyCode::Down);
        f.key(KeyCode::Space);
        assert_eq!(requests.borrow().last(), Some(&303));
        let before = requests.borrow().len();
        f.pointer(16.0, 15.0, true);
        f.motion(160.0);
        f.motion(15.0);
        f.pointer(16.0, 15.0, false);
        assert_eq!(requests.borrow().len(), before);
        let handle = f.tree.widget_handle::<MenuList>(f.target).unwrap();
        f.pointer(16.0, 15.0, true);
        f.tree
            .update_widget(&handle, |list, effects| {
                list.set_items(&commands()[2..]).unwrap();
                effects.invalidate_layout();
            })
            .unwrap();
        f.frame();
        f.pointer(16.0, 15.0, false);
        assert_eq!(requests.borrow().len(), before);
        f.key(KeyCode::Escape);
        assert_eq!(f.tree.read_widget(&handle, |list| list.items().len()).unwrap(), 2);
    }
}
