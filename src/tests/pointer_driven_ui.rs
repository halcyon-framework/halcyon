use crate::{
    core::{
        app::{
            AppConfig, AppContext, AppRoot, RetainedSceneTestHarness, Shortcut, UiThreadConfig,
            app_root_overlay_input_tests::{RecordingInputScreen, dispatch_physical_raw},
        },
        appearance::{AppearanceRole, ButtonPaintCase, FrameworkAppearanceSnapshot},
        event::{
            BindingKey, FusedInputEvent, InteractionDomains, KeyCode, KeyState, KeyboardAuthorityMode, KeyboardKeyReservation, Modifiers, PhysicalKeyCode,
            PointerButton, PointerDevice, RawButtonState, RawInputEvent, UiInteractionPolicy, WindowId,
        },
        event_router::EventRouter,
        icon::IconRegistry,
        input_fusion::InputFusion,
        layout::Constraints,
        math::{Point, Size},
        theme::Theme,
        widget::Widget,
        widget_tree::{NodeId, WidgetTree},
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    widgets::{button::Button, flex::Flex, keybind_editor::KeybindEditor, screen_host::ScreenHost, text_field::TextField},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Instant,
};

#[test]
fn pointer_driven_treeview_activation() {
    use crate::tests::treeview_smoke::TreeActivationFixture;
    for policy in [UiInteractionPolicy::NavigationAndCapture, UiInteractionPolicy::PointerDriven] {
        let mut fixture = TreeActivationFixture::new(policy, true);
        fixture.click(1);
        assert_eq!(&*fixture.pending.borrow(), &[1]);
        assert_eq!(fixture.domains.primary_state().focus_manager.focused(), Some(fixture.owner(fixture.tree_node)));
        fixture.key(KeyCode::Enter, true, false, Modifiers::default());
        let expected = if policy == UiInteractionPolicy::NavigationAndCapture { 2 } else { 1 };
        assert_eq!(fixture.pending.borrow().len(), expected);
        let neighbor = fixture.tree.get_absolute_paint_rect(fixture.neighbor).unwrap();
        let p = Point::new(neighbor.x + neighbor.width * 0.5, neighbor.y + neighbor.height * 0.5);
        fixture.button(p, true);
        fixture.button(p, false);
        assert_eq!(fixture.domains.primary_state().focus_manager.focused(), Some(fixture.owner(fixture.neighbor)));
        fixture.key(KeyCode::Enter, true, false, Modifiers::default());
        assert_eq!(fixture.pending.borrow().len(), expected);
    }
}

struct Fixture {
    tree:          WidgetTree,
    root:          NodeId,
    nodes:         [NodeId; 5],
    domains:       InteractionDomains,
    app:           AppRoot,
    router:        EventRouter,
    fusion:        InputFusion,
    text:          FontManagerTextEngine,
    retained:      RetainedSceneTestHarness,
    clicks:        Rc<Cell<usize>>,
    recordings:    Rc<RefCell<Vec<Option<crate::runtime::actions::Shortcut>>>>,
    screen_events: Rc<RefCell<Vec<FusedInputEvent>>>,
}

impl Fixture {
    fn new(policy: UiInteractionPolicy) -> Self {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let clicks = Rc::new(Cell::new(0));
        let clicked = Rc::clone(&clicks);
        let recordings = Rc::new(RefCell::new(Vec::new()));
        let recorded = Rc::clone(&recordings);
        let nodes = [
            tree.add_child(root, Box::new(Button::with_text("First").on_click(move || clicked.set(clicked.get() + 1))), None, 0),
            tree.add_child(root, Box::new(Button::with_text("Second")), None, 0),
            tree.add_child(root, Box::new(TextField::new().with_text("kept")), None, 0),
            tree.add_child(root, Box::new(TextField::new().with_text("neighbor")), None, 0),
            tree.add_child(
                root,
                Box::new(
                    KeybindEditor::new()
                        .with_physical_keys(true)
                        .on_change(move |value| recorded.borrow_mut().push(value)),
                ),
                None,
                0,
            ),
        ];
        let screen_events = Rc::new(RefCell::new(Vec::new()));
        let mut app = AppRoot::new(AppContext::new(Theme::dark()), root);
        app.push_screen(Box::new(RecordingInputScreen {
            host:   ScreenHost::new(),
            events: Rc::clone(&screen_events),
        }));
        let mut fixture = Self {
            tree,
            root,
            nodes,
            domains: AppConfig::default().with_ui_interaction_policy(policy).interaction_domains(),
            app,
            router: EventRouter::new(),
            fusion: InputFusion::new(),
            text: FontManagerTextEngine::new(),
            retained: RetainedSceneTestHarness::new(),
            clicks,
            recordings,
            screen_events,
        };
        fixture.frame();
        fixture
    }

    fn frame(&mut self) {
        self.retained.frame_with_appearance(
            &mut self.tree,
            self.root,
            Constraints::loose(Size::new(500.0, 500.0)),
            &Theme::dark(),
            &mut self.text,
            &IconRegistry::new(&[]),
            &self.domains,
            WindowId::PRIMARY,
        );
    }

    fn raw(&mut self, event: RawInputEvent) {
        dispatch_physical_raw(&mut self.app, &mut self.tree, &mut self.router, self.domains.primary_state_mut(), &mut self.fusion, &mut self.text, event);
    }

    fn button_event(&mut self, node: usize, state: RawButtonState) {
        let rect = self.tree.get_absolute_paint_rect(self.nodes[node]).unwrap();
        self.raw(RawInputEvent::PointerButton {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
            state,
            position: Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5),
        });
    }

    fn click(&mut self, node: usize) {
        self.button_event(node, RawButtonState::Pressed);
        self.button_event(node, RawButtonState::Released);
    }

    fn key(&mut self, key_code: KeyCode) {
        self.raw(RawInputEvent::Key {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            key_code,
            physical_key: PhysicalKeyCode::Unknown,
            reservation: None,
            state: KeyState::Down,
            repeat: false,
            modifiers: Modifiers::default(),
        });
    }

    fn widget<W: Widget + 'static>(&self, node: usize) -> &W {
        self.tree.node(self.nodes[node]).unwrap().widget.as_any().downcast_ref().unwrap()
    }

    fn owner(&self, node: usize) -> crate::utils::id::TreeWidgetId {
        self.tree.widget_id_for_node(self.nodes[node]).unwrap()
    }

    fn facts(&self, node: usize) -> crate::core::appearance::FrameworkAppearanceFacts {
        FrameworkAppearanceSnapshot::capture(&self.domains, WindowId::PRIMARY, &self.tree)
            .unwrap()
            .for_owner(self.owner(node))
    }
}

#[test]
fn pointer_driven_button_keyboard_only_focus_cue_tracks_the_current_mount() {
    use crate::core::{
        appearance::{
            AppearanceConfigurationId, AppearanceConfigurationOwner, AppearanceFallbackPolicy, ButtonAppearanceConfiguration, ButtonAppearanceContract,
            ButtonAppearanceDefinition, FocusCueModality, ProductAppearanceOwner,
        },
        paint::{Color, LAYER_FOCUS},
        scene::SceneNode,
    };

    let mut f = Fixture::new(UiInteractionPolicy::NavigationAndCapture);
    let contract = ButtonAppearanceContract::standard();
    let selector = contract.selectors()[0].clone();
    let mut values = Theme::dark().button_appearance_values(&contract);
    for paint in [&mut values.resting, &mut values.hovered, &mut values.pressed, &mut values.disabled]
        .into_iter()
        .flatten()
    {
        paint.radius = 6.0;
    }
    let gold = Color::from_hex(0xEBC597);
    values.focus.as_mut().unwrap().color = gold;
    let style = ButtonAppearanceConfiguration::new(
        AppearanceConfigurationId {
            owner:      AppearanceConfigurationOwner::Product(ProductAppearanceOwner(42)),
            generation: 1,
        },
        contract,
        vec![ButtonAppearanceDefinition {
            selector: selector.clone(),
            values,
        }],
        vec![],
    )
    .unwrap()
    .prepare_style(selector, AppearanceFallbackPolicy::Reject)
    .unwrap();
    let clicks = Rc::clone(&f.clicks);
    let logo = || {
        let clicks = Rc::clone(&clicks);
        let mut button = Button::with_text("Home")
            .with_focus_cue_modality(FocusCueModality::KeyboardOnly)
            .on_click(move || clicks.set(clicks.get() + 1));
        button.set_appearance(style.clone(), None).unwrap();
        Box::new(button)
    };
    f.tree.replace_widget_only(f.nodes[0], logo());
    f.frame();
    let owner = f.owner(0);
    let rect = f.tree.get_absolute_paint_rect(f.nodes[0]).unwrap();
    let cue = |f: &Fixture, node| {
        f.retained.local_fragment(f.owner(node)).unwrap().iter().find_map(|node| match node {
            SceneNode::BorderRect(ring) if ring.z_index == LAYER_FOCUS + 1 => Some((ring.rect, ring.radius, ring.border_color)),
            _ => None,
        })
    };
    let gold_ring = Some((rect, 6.0, gold.into()));
    let key = |f: &mut Fixture, key_code, physical_key, state, shift| {
        f.raw(RawInputEvent::Key {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            key_code,
            physical_key,
            reservation: None,
            state,
            repeat: false,
            modifiers: Modifiers { shift, ..Modifiers::default() },
        });
    };
    let tab = |f: &mut Fixture, shift| {
        for state in [KeyState::Down, KeyState::Up] {
            key(f, KeyCode::Tab, PhysicalKeyCode::Tab, state, shift);
        }
        f.frame();
    };
    let off = Point::new(480.0, 480.0);
    let leave = |f: &mut Fixture| {
        f.raw(RawInputEvent::PointerMoved {
            window_id: WindowId::PRIMARY,
            time:      Instant::now(),
            device:    PointerDevice::Mouse,
            position:  off,
            delta:     (400.0, 400.0),
        });
    };

    tab(&mut f, false);
    assert!(f.facts(0).focused());
    assert_eq!(cue(&f, 0), gold_ring);
    f.click(0);
    leave(&mut f);
    f.frame();
    assert_eq!(clicks.get(), 1);
    assert!(f.facts(0).focused());
    assert!(!f.facts(0).pointer_captured());
    assert_eq!(cue(&f, 0), None);

    tab(&mut f, false);
    assert!(f.facts(1).focused());
    f.click(1);
    f.frame();
    assert!(cue(&f, 1).is_some(), "default Button cue still shows after a click");
    tab(&mut f, true);
    assert!(f.facts(0).focused());
    assert_eq!(cue(&f, 0), gold_ring);

    f.button_event(0, RawButtonState::Pressed);
    leave(&mut f);
    f.raw(RawInputEvent::PointerButton {
        window_id: WindowId::PRIMARY,
        time:      Instant::now(),
        device:    PointerDevice::Mouse,
        button:    PointerButton::Primary,
        state:     RawButtonState::Released,
        position:  off,
    });
    f.frame();
    assert_eq!(clicks.get(), 1, "release outside cancels activation");
    assert!(f.facts(0).focused());
    assert!(!f.facts(0).pointer_captured());
    assert_eq!(cue(&f, 0), None);

    for (code, physical) in [(KeyCode::Enter, PhysicalKeyCode::Enter), (KeyCode::Space, PhysicalKeyCode::Space)] {
        assert_eq!(cue(&f, 0), None);
        let before = clicks.get();
        key(&mut f, code, physical, KeyState::Down, false);
        f.frame();
        assert_eq!(clicks.get(), before);
        assert_eq!(f.owner(0), owner);
        assert_eq!(cue(&f, 0), gold_ring, "keyboard cue appears on the same focused owner");
        key(&mut f, code, physical, KeyState::Up, false);
        f.frame();
        assert_eq!(clicks.get(), before + 1);
        assert_eq!(cue(&f, 0), gold_ring);
        if code == KeyCode::Enter {
            f.click(0);
            leave(&mut f);
            f.frame();
        }
    }

    // Replacing the concrete mount retains the logical owner and focus.
    f.tree.replace_widget_only(f.nodes[0], logo());
    f.frame();
    assert_eq!(f.owner(0), owner);
    assert!(f.facts(0).focused());
    assert_eq!(cue(&f, 0), None, "the new mount cannot inherit the old cue");
    tab(&mut f, false);
    tab(&mut f, true);
    assert_eq!(cue(&f, 0), gold_ring);
    for active in [false, true] {
        crate::core::app::handle_window_focus_changed(&mut f.domains, &mut f.router, &mut f.tree, WindowId::PRIMARY, active, &mut f.text);
        f.frame();
        assert_eq!(cue(&f, 0), None);
    }
    f.router.request_focus_for_widget(&mut f.tree, owner, f.domains.primary_state_mut());
    f.frame();
    assert!(f.facts(0).focused());
    assert_eq!(cue(&f, 0), None, "programmatic focus has no keyboard provenance");
}

#[test]
fn pointer_driven_button_pointer_lifecycle_and_keyboard_boundary() {
    let mut fixture = Fixture::new(UiInteractionPolicy::PointerDriven);
    let rect = fixture.tree.get_absolute_paint_rect(fixture.nodes[0]).unwrap();
    fixture.raw(RawInputEvent::PointerMoved {
        window_id: WindowId::PRIMARY,
        time:      Instant::now(),
        device:    PointerDevice::Mouse,
        position:  Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5),
        delta:     (1.0, 1.0),
    });
    fixture.frame();
    assert_eq!(fixture.widget::<Button>(0).resolved_appearance().unwrap().paint_case(), ButtonPaintCase::Hovered);
    fixture.button_event(0, RawButtonState::Pressed);
    fixture.frame();
    let appearance = fixture.widget::<Button>(0).resolved_appearance().unwrap();
    assert_eq!(appearance.paint_case(), ButtonPaintCase::Pressed);
    assert!(appearance.request().input.framework().focused());
    assert!(!appearance.request().input.framework().navigation_cue_eligible());
    assert!(!appearance.composition().iter().any(|layer| layer.role == AppearanceRole::FocusCue));
    fixture.button_event(0, RawButtonState::Released);
    fixture.frame();
    assert_eq!(fixture.clicks.get(), 1);
    assert!(
        !fixture
            .widget::<Button>(0)
            .resolved_appearance()
            .unwrap()
            .composition()
            .iter()
            .any(|layer| layer.role == AppearanceRole::FocusCue)
    );
    for key in [
        KeyCode::Tab,
        KeyCode::Left,
        KeyCode::Right,
        KeyCode::Up,
        KeyCode::Down,
        KeyCode::Home,
        KeyCode::End,
        KeyCode::PageUp,
        KeyCode::PageDown,
        KeyCode::Character('h'),
        KeyCode::Character('j'),
        KeyCode::Character('k'),
        KeyCode::Character('l'),
        KeyCode::Character('i'),
        KeyCode::Enter,
        KeyCode::Space,
    ] {
        let time = Instant::now();
        fixture.raw(RawInputEvent::Key {
            window_id: WindowId::PRIMARY,
            time,
            key_code: key,
            physical_key: PhysicalKeyCode::Unknown,
            reservation: None,
            state: KeyState::Down,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        fixture.raw(RawInputEvent::TextInput {
            window_id: WindowId::PRIMARY,
            time,
            text: "i".into(),
            modifiers: Modifiers::default(),
        });
        fixture.raw(RawInputEvent::Key {
            window_id: WindowId::PRIMARY,
            time,
            key_code: key,
            physical_key: PhysicalKeyCode::Unknown,
            reservation: None,
            state: KeyState::Up,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert_eq!(fixture.domains.primary_state().focus_manager.focused(), Some(fixture.owner(0)));
        assert_eq!(fixture.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
        assert_eq!(fixture.clicks.get(), 1);
        assert!(!fixture.widget::<Button>(0).keyboard_pulse_active.get());
    }
    let commands = Rc::new(Cell::new(0));
    let count = Rc::clone(&commands);
    fixture.app.bind_shortcut(Shortcut::key(KeyCode::Enter), move |_| {
        count.set(count.get() + 1);
        true
    });
    fixture.key(KeyCode::Enter);
    assert_eq!(commands.get(), 1);
    assert_eq!(fixture.clicks.get(), 1);
    let original = Modifiers {
        ctrl: true,
        shift: true,
        ..Default::default()
    };
    fixture.raw(RawInputEvent::Key {
        window_id:    WindowId::PRIMARY,
        time:         Instant::now(),
        key_code:     KeyCode::Character('h'),
        physical_key: PhysicalKeyCode::KeyH,
        reservation:  None,
        state:        KeyState::Down,
        repeat:       true,
        modifiers:    original,
    });
    assert!(matches!(fixture.screen_events.borrow().last(), Some(FusedInputEvent::KeyDown {
        key_code: KeyCode::Character('h'), physical_key: PhysicalKeyCode::KeyH, modifiers, repeat: true, ..
    }) if *modifiers == original));
}

#[test]
fn pointer_driven_preserves_default_navigation_activation_and_cue() {
    let mut fixture = Fixture::new(UiInteractionPolicy::NavigationAndCapture);
    fixture.click(0);
    fixture.frame();
    assert!(
        fixture
            .widget::<Button>(0)
            .resolved_appearance()
            .unwrap()
            .composition()
            .iter()
            .any(|layer| layer.role == AppearanceRole::FocusCue)
    );
    fixture.key(KeyCode::Enter);
    assert!(fixture.widget::<Button>(0).keyboard_pulse_active.get());
    fixture.raw(RawInputEvent::Key {
        window_id:    WindowId::PRIMARY,
        time:         Instant::now(),
        key_code:     KeyCode::Enter,
        physical_key: PhysicalKeyCode::Enter,
        reservation:  None,
        state:        KeyState::Up,
        repeat:       false,
        modifiers:    Modifiers::default(),
    });
    assert_eq!(fixture.clicks.get(), 2);
    fixture.key(KeyCode::Tab);
    assert_eq!(fixture.domains.primary_state().focus_manager.focused(), Some(fixture.owner(1)));
    fixture.click(2);
    assert_eq!(fixture.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
    fixture.key(KeyCode::Tab);
    assert_eq!(fixture.domains.primary_state().focus_manager.focused(), Some(fixture.owner(3)));
    assert_eq!(fixture.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
}

#[test]
fn pointer_driven_text_capture_edit_escape_and_unhandled_tab() {
    let mut fixture = Fixture::new(UiInteractionPolicy::PointerDriven);
    fixture.click(2);
    fixture.frame();
    assert!(fixture.facts(2).keyboard_captured());
    assert!(fixture.facts(2).focus_cue_visible());
    fixture.key(KeyCode::End);
    fixture.raw(RawInputEvent::TextInput {
        window_id: WindowId::PRIMARY,
        time:      Instant::now(),
        text:      "漢x".into(),
        modifiers: Modifiers::default(),
    });
    assert_eq!(fixture.widget::<TextField>(2).text(), "kept漢x");
    fixture.screen_events.borrow_mut().clear();
    fixture.key(KeyCode::Escape);
    assert!(fixture.screen_events.borrow().is_empty());
    assert_eq!(fixture.widget::<TextField>(2).text(), "kept漢x");
    assert_eq!(fixture.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
    assert_eq!(fixture.domains.primary_state().focus_manager.focused(), Some(fixture.owner(2)));
    fixture.key(KeyCode::Character('i'));
    fixture.raw(RawInputEvent::TextInput {
        window_id: WindowId::PRIMARY,
        time:      Instant::now(),
        text:      "leak".into(),
        modifiers: Modifiers::default(),
    });
    assert_eq!(fixture.widget::<TextField>(2).text(), "kept漢x");
    fixture.key(KeyCode::Escape);
    assert_eq!(
        fixture
            .screen_events
            .borrow()
            .iter()
            .filter(|event| matches!(event, FusedInputEvent::KeyDown { key_code: KeyCode::Escape, .. }))
            .count(),
        1
    );
    fixture.click(2);
    fixture.key(KeyCode::Tab);
    assert_eq!(fixture.domains.primary_state().focus_manager.focused(), Some(fixture.owner(2)));
    assert_eq!(fixture.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
    assert_eq!(fixture.widget::<TextField>(2).text(), "kept漢x");
    assert_eq!(fixture.widget::<TextField>(3).text(), "neighbor");
    fixture.frame();
    assert!(fixture.facts(2).focused());
    assert!(!fixture.facts(2).focus_cue_visible());
}

#[test]
fn pointer_driven_physical_editor_records_once_and_preserves_reserved_cancel() {
    let mut fixture = Fixture::new(UiInteractionPolicy::PointerDriven);
    fixture.click(4);
    fixture.frame();
    assert!(fixture.facts(4).keyboard_captured());
    assert!(fixture.facts(4).focus_cue_visible());
    let modifiers = Modifiers {
        ctrl: true,
        shift: true,
        ..Default::default()
    };
    fixture.raw(RawInputEvent::Key {
        window_id: WindowId::PRIMARY,
        time: Instant::now(),
        key_code: KeyCode::Character('ф'),
        physical_key: PhysicalKeyCode::KeyA,
        reservation: None,
        state: KeyState::Down,
        repeat: false,
        modifiers,
    });
    let recorded = fixture.widget::<KeybindEditor>(4).value().unwrap();
    assert_eq!(recorded.key, BindingKey::Physical(PhysicalKeyCode::KeyA));
    assert!(recorded.ctrl && recorded.shift && !recorded.alt && !recorded.meta);
    assert_eq!(fixture.recordings.borrow().as_slice(), &[Some(recorded)]);
    fixture.raw(RawInputEvent::Key {
        window_id: WindowId::PRIMARY,
        time: Instant::now(),
        key_code: KeyCode::Character('ф'),
        physical_key: PhysicalKeyCode::KeyA,
        reservation: None,
        state: KeyState::Down,
        repeat: true,
        modifiers,
    });
    assert_eq!(fixture.recordings.borrow().len(), 1);
    for key in [KeyCode::Tab, KeyCode::Escape] {
        fixture.click(4);
        fixture.key(key);
        assert_eq!(fixture.widget::<KeybindEditor>(4).value(), Some(recorded));
        assert_eq!(fixture.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
        assert_eq!(fixture.domains.primary_state().focus_manager.focused(), Some(fixture.owner(4)));
    }
    fixture.click(4);
    fixture.raw(RawInputEvent::Key {
        window_id:    WindowId::PRIMARY,
        time:         Instant::now(),
        key_code:     KeyCode::F11,
        physical_key: PhysicalKeyCode::F11,
        reservation:  Some(KeyboardKeyReservation::Fullscreen),
        state:        KeyState::Down,
        repeat:       false,
        modifiers:    Modifiers::default(),
    });
    assert_eq!(fixture.widget::<KeybindEditor>(4).value(), Some(recorded));
    assert_eq!(fixture.recordings.borrow().len(), 1);
    assert_eq!(fixture.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
}

#[test]
fn pointer_driven_public_configs_propagate_to_primary_and_registered_domains() {
    for policy in [UiInteractionPolicy::NavigationAndCapture, UiInteractionPolicy::PointerDriven] {
        let app = AppConfig::default().with_ui_interaction_policy(policy);
        let ui = UiThreadConfig::new(Theme::dark(), Box::new(FontManagerTextEngine::new()), Constraints::loose(Size::new(100.0, 100.0)))
            .with_ui_interaction_policy(policy);
        for mut domains in [app.interaction_domains(), ui.interaction_domains()] {
            assert_eq!(domains.primary_state().ui_interaction_policy(), policy);
            let registered = domains.register_window(WindowId(42));
            assert_eq!(domains.state(registered).unwrap().ui_interaction_policy(), policy);
            assert_eq!(domains.state(registered).unwrap().keyboard_mode, KeyboardAuthorityMode::Navigation);
            assert!(!domains.should_route_event(&FusedInputEvent::KeyDown {
                window_id:    WindowId(42),
                time:         Instant::now(),
                key_code:     KeyCode::Enter,
                physical_key: PhysicalKeyCode::Enter,
                reservation:  None,
                modifiers:    Modifiers::default(),
                repeat:       false,
            }));
        }
    }
    assert_eq!(AppConfig::new("default").ui_interaction_policy, UiInteractionPolicy::NavigationAndCapture);
    assert_eq!(
        UiThreadConfig::new(Theme::dark(), Box::new(FontManagerTextEngine::new()), Constraints::loose(Size::new(100.0, 100.0))).ui_interaction_policy,
        UiInteractionPolicy::NavigationAndCapture
    );
}

use crate::{
    core::{
        layout::EdgeInsets,
        math::RectF,
        paint::{Color, LAYER_OVERLAY},
        scene::SceneNode,
    },
    model::{
        date_time::{DateTimeSelection, DateTimeValue},
        date_value::DateValue,
        time_value::TimeValue,
    },
    runtime::binding_registry::BindingRegistry,
    widgets::{
        color_picker_field::ColorPickerField,
        date_picker::{DATEPICKER_H, DatePickerState},
        date_picker_field::{DateFieldCommitMode, DatePickerField},
        date_time_picker::DateTimePicker,
    },
};

#[derive(Clone, Copy, Debug)]
enum NonmodalPickerKind {
    DateTime(DateTimeSelection),
    Color,
    Legacy(DateFieldCommitMode),
}

fn picker_scene_find<T: Copy>(nodes: &[SceneNode], choose: &impl Fn(&SceneNode) -> Option<T>) -> Option<T> {
    for node in nodes {
        if let Some(value) = choose(node) {
            return Some(value);
        }
        let found = match node {
            SceneNode::RetainedFragment(n) => picker_scene_find(&n.children, choose),
            SceneNode::Clip(n) => picker_scene_find(&n.children, choose),
            SceneNode::Layer(n) => picker_scene_find(&n.children, choose),
            SceneNode::Scroll(n) => picker_scene_find(&n.children, choose),
            _ => None,
        };
        if found.is_some() {
            return found;
        }
    }
    None
}

struct NonmodalPickerFixture {
    kind:     NonmodalPickerKind,
    tree:     WidgetTree,
    root:     NodeId,
    name:     NodeId,
    button:   NodeId,
    neighbor: NodeId,
    field:    NodeId,
    domains:  InteractionDomains,
    router:   EventRouter,
    bindings: BindingRegistry,
    text:     FontManagerTextEngine,
    retained: RetainedSceneTestHarness,
    theme:    Theme,
    commits:  Rc<Cell<usize>>,
    cancels:  Rc<Cell<usize>>,
    clicks:   Rc<Cell<usize>>,
}

impl NonmodalPickerFixture {
    fn new(kind: NonmodalPickerKind, policy: UiInteractionPolicy, dark: bool) -> Self {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_spacing(12.0).with_padding(EdgeInsets::all(12.0))), None, 0);
        let name = tree.add_child(root, Box::new(TextField::new().with_text("Name seed")), None, 0);
        let clicks = Rc::new(Cell::new(0));
        let clicked = clicks.clone();
        let button = tree.add_child(root, Box::new(Button::with_text("Act").on_click(move || clicked.set(clicked.get() + 1))), None, 0);
        let neighbor = tree.add_child(root, Box::new(TextField::new().with_text("untouched sibling")), None, 0);
        let commits = Rc::new(Cell::new(0));
        let cancels = Rc::new(Cell::new(0));
        let field: Box<dyn Widget> = match kind {
            NonmodalPickerKind::DateTime(value) => {
                let count = commits.clone();
                Box::new(
                    DateTimePicker::new(value)
                        .unwrap()
                        .with_width(280.0)
                        .on_commit(move |_| count.set(count.get() + 1)),
                )
            }
            NonmodalPickerKind::Color => {
                let mut field = ColorPickerField::new().with_color(Color::from_hex(0xE3A322));
                let count = commits.clone();
                field.set_on_committed(move |_| count.set(count.get() + 1));
                let count = cancels.clone();
                field.set_on_cancelled(move || count.set(count.get() + 1));
                Box::new(field)
            }
            NonmodalPickerKind::Legacy(mode) => Box::new(
                DatePickerField::new()
                    .with_commit_mode(mode)
                    .with_state(DatePickerState::new(Some(DateValue::new(2026, 12, 12).unwrap()), None, None))
                    .with_today(DateValue::new(2026, 12, 6).unwrap()),
            ),
        };
        let field = tree.add_child(root, field, None, 0);
        let mut fixture = Self {
            kind,
            tree,
            root,
            name,
            button,
            neighbor,
            field,
            domains: InteractionDomains::with_ui_interaction_policy(policy),
            router: EventRouter::new(),
            bindings: BindingRegistry::new(),
            text: FontManagerTextEngine::new(),
            retained: RetainedSceneTestHarness::new(),
            theme: if dark { Theme::dark() } else { Theme::light() },
            commits,
            cancels,
            clicks,
        };
        fixture.frame();
        fixture
    }

    fn frame(&mut self) -> crate::core::app::RetainedSceneTestFrame {
        self.retained.frame_with_appearance(
            &mut self.tree,
            self.root,
            Constraints::tight(Size::new(900.0, 760.0)),
            &self.theme,
            &mut self.text,
            &IconRegistry::new(&[]),
            &self.domains,
            WindowId::PRIMARY,
        )
    }

    fn widget<W: Widget + 'static>(&self, node: NodeId) -> &W {
        self.tree.node(node).unwrap().widget.as_any().downcast_ref().unwrap()
    }

    fn owner(&self, node: NodeId) -> crate::utils::id::TreeWidgetId {
        self.tree.widget_id_for_node(node).unwrap()
    }

    fn send(&mut self, event: FusedInputEvent, root: NodeId) {
        self.router.route_input_event(
            &mut self.tree,
            event,
            Some(root),
            &mut self.text,
            Some(self.retained.animation_context()),
            self.domains.primary_state_mut(),
            &mut self.bindings,
        );
    }

    fn pointer(&mut self, pos: Point, down: bool, root: NodeId) {
        let event = if down {
            FusedInputEvent::PointerDown {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                click_count: 1,
            }
        } else {
            FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
            }
        };
        self.send(event, root);
    }

    fn click_point(&mut self, pos: Point, root: NodeId) {
        self.pointer(pos, true, root);
        self.pointer(pos, false, root);
    }

    fn click(&mut self, node: NodeId) {
        let rect = self.tree.get_absolute_paint_rect(node).unwrap();
        self.click_point(rect.center(), self.root);
    }

    fn key(&mut self, key_code: KeyCode) {
        for event in [
            FusedInputEvent::KeyDown {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                key_code,
                physical_key: PhysicalKeyCode::Unknown,
                reservation: None,
                modifiers: Modifiers::default(),
                repeat: false,
            },
            FusedInputEvent::KeyUp {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                key_code,
                physical_key: PhysicalKeyCode::Unknown,
                reservation: None,
                modifiers: Modifiers::default(),
            },
        ] {
            self.send(event, self.root);
        }
    }

    fn type_text(&mut self, marker: &str) {
        self.send(
            FusedInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time:      Instant::now(),
                text:      marker.into(),
                modifiers: Modifiers::default(),
            },
            self.root,
        );
    }

    fn popup_rect(&self) -> RectF {
        let fragment = self.retained.overlay_fragment(self.owner(self.field)).unwrap();
        picker_scene_find(&fragment, &|node| match (self.kind, node) {
            (NonmodalPickerKind::DateTime(_), SceneNode::Clip(n)) if n.rect.height > 100.0 && n.rect.height < 760.0 => Some(n.rect),
            (NonmodalPickerKind::Color, SceneNode::RoundedRect(n)) if n.z_index == LAYER_OVERLAY + 1 => Some(n.rect),
            (NonmodalPickerKind::Legacy(_), SceneNode::BorderRect(n)) if n.z_index == LAYER_OVERLAY && n.rect.height >= DATEPICKER_H => Some(n.rect),
            _ => None,
        })
        .expect("actual retained popup shell")
    }

    fn open(&mut self) -> RectF {
        self.click(self.field);
        self.frame();
        assert_eq!(self.domains.primary_state().focus_manager.focused(), Some(self.owner(self.field)));
        assert_eq!(self.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
        let popup = self.popup_rect();
        for target in [self.name, self.button] {
            assert!(self.tree.get_absolute_paint_rect(target).unwrap().bottom() < popup.y, "the actual target must lie above the real popup");
        }
        let point = popup.center();
        assert_eq!(self.tree.hit_test_for_routing_in_root(point.x, point.y, Some(self.root)).unwrap().0.widget_id, self.owner(self.field));
        popup
    }

    fn sv_point(&self) -> Point {
        let fragment = self.retained.overlay_fragment(self.owner(self.field)).unwrap();
        let rect = picker_scene_find(&fragment, &|node| match node {
            SceneNode::ColorPickerSv(n) => Some(n.rect),
            _ => None,
        })
        .unwrap();
        Point::new(rect.x + rect.width * 0.35, rect.y + rect.height * 0.6)
    }

    fn prepare_pending_value(&mut self) {
        match self.kind {
            NonmodalPickerKind::DateTime(initial) => {
                self.key(KeyCode::Down);
                let field = self.widget::<DateTimePicker>(self.field);
                assert_ne!(field.working(), initial, "ordinary keyboard input must create a real pending selection");
                assert_eq!(field.value(), initial);
            }
            NonmodalPickerKind::Color => {
                let initial = self.widget::<ColorPickerField>(self.field).color();
                self.click_point(self.sv_point(), self.root);
                assert_ne!(self.widget::<ColorPickerField>(self.field).color(), initial, "ordinary SV input must change the preview");
            }
            NonmodalPickerKind::Legacy(mode) if mode != DateFieldCommitMode::CommitOnClick => {
                let fragment = self.retained.overlay_fragment(self.owner(self.field)).unwrap();
                let point = picker_scene_find(&fragment, &|node| match node {
                    SceneNode::Text(n) if n.text == "22" => Some(Point::new(n.position.x + 3.0, n.position.y + 4.0)),
                    _ => None,
                })
                .expect("actual painted day 22");
                self.click_point(point, self.root);
                assert_eq!(self.widget::<DatePickerField>(self.field).state().selected(), Some(DateValue::new(2026, 12, 22).unwrap()));
            }
            _ => {}
        }
        assert_eq!(self.commits.get(), 0);
        assert_eq!(self.cancels.get(), 0);
        self.frame();
    }

    fn assert_retired(&mut self, popup: RectF) {
        let point = popup.center();
        assert!(
            self.tree
                .hit_test_for_routing_in_root(point.x, point.y, Some(self.root))
                .is_none_or(|(hit, _)| hit.widget_id != self.owner(self.field)),
            "retired popup sidecars must not intercept"
        );
        assert!(self.tree.node(self.field).unwrap().dirty_paint);
        assert!(self.frame().visual_changed);
        assert!(
            self.retained
                .overlay_fragment(self.owner(self.field))
                .is_none_or(|fragment| fragment.is_empty())
        );
    }

    fn first_click_name(&mut self, policy: UiInteractionPolicy, dark: bool) {
        let pre_open_color = matches!(self.kind, NonmodalPickerKind::Color).then(|| self.widget::<ColorPickerField>(self.field).color());
        let popup = self.open();
        self.prepare_pending_value();
        let pending = match self.kind {
            NonmodalPickerKind::DateTime(_) => Some(self.widget::<DateTimePicker>(self.field).working()),
            _ => None,
        };
        let neighbor = self.tree.concrete_mount(self.owner(self.neighbor)).unwrap();
        let field_mount = self.tree.concrete_mount(self.owner(self.field)).unwrap();
        self.click(self.name);
        assert_eq!(
            self.domains.primary_state().focus_manager.focused(),
            Some(self.owner(self.name)),
            "{:?}/{policy:?}/dark={dark}: one original outside press must focus Name",
            self.kind
        );
        assert_eq!(self.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
        self.assert_retired(popup);
        self.type_text("name-only-marker");
        let text = self.widget::<TextField>(self.name).text();
        assert!(text.contains("name-only-marker"));
        assert_eq!(text.replace("name-only-marker", ""), "Name seed");
        assert_eq!(self.widget::<TextField>(self.neighbor).text(), "untouched sibling");
        assert_eq!(self.tree.concrete_mount(self.owner(self.neighbor)), Some(neighbor));
        assert_eq!(self.tree.concrete_mount(self.owner(self.field)), Some(field_mount));
        assert_eq!(self.commits.get(), 0);
        match self.kind {
            NonmodalPickerKind::DateTime(initial) => {
                let field = self.widget::<DateTimePicker>(self.field);
                assert_eq!(field.value(), initial);
                assert_eq!(Some(field.working()), pending);
                assert_eq!(field.mode(), initial.mode());
                assert!(!field.window_popup_open());
            }
            NonmodalPickerKind::Color => {
                assert_eq!(Some(self.widget::<ColorPickerField>(self.field).color()), pre_open_color);
                assert!(!self.widget::<ColorPickerField>(self.field).window_popup_open());
                assert_eq!(self.cancels.get(), 1, "normal Capture leave must not cancel the settled popup twice");
            }
            NonmodalPickerKind::Legacy(_) => {
                assert_eq!(self.widget::<DatePickerField>(self.field).state().selected(), Some(DateValue::new(2026, 12, 12).unwrap()))
            }
        }
        self.frame();
        assert_eq!(self.commits.get(), 0);
        assert_eq!(self.cancels.get(), usize::from(matches!(self.kind, NonmodalPickerKind::Color)));
        assert_eq!(self.clicks.get(), 0);
    }
}

#[test]
fn date_time_picker_outside_press_reaches_text_field_on_first_click() {
    let start = DateValue::new(2026, 12, 12).unwrap();
    let end = DateValue::new(2026, 12, 26).unwrap();
    let time = TimeValue::new(10, 15, None);
    let start_time = DateTimeValue::new(start, time).unwrap();
    let end_time = DateTimeValue::new(end, time).unwrap();
    for value in [
        DateTimeSelection::Date(start),
        DateTimeSelection::Time(time),
        DateTimeSelection::DateTime(start_time),
        DateTimeSelection::DateRange { start, end },
        DateTimeSelection::DateTimeRange {
            start: start_time,
            end:   end_time,
        },
    ] {
        for policy in [UiInteractionPolicy::NavigationAndCapture, UiInteractionPolicy::PointerDriven] {
            for dark in [false, true] {
                NonmodalPickerFixture::new(NonmodalPickerKind::DateTime(value), policy, dark).first_click_name(policy, dark);
            }
        }
    }
}

#[test]
fn color_picker_field_outside_press_reaches_text_field_on_first_click() {
    for policy in [UiInteractionPolicy::NavigationAndCapture, UiInteractionPolicy::PointerDriven] {
        for dark in [false, true] {
            NonmodalPickerFixture::new(NonmodalPickerKind::Color, policy, dark).first_click_name(policy, dark);
        }
    }
}

#[test]
fn date_picker_field_outside_press_reaches_text_field_on_first_click() {
    for mode in [
        DateFieldCommitMode::CommitOnClick,
        DateFieldCommitMode::CommitOnDoubleClick,
        DateFieldCommitMode::ExplicitCommit,
    ] {
        for policy in [UiInteractionPolicy::NavigationAndCapture, UiInteractionPolicy::PointerDriven] {
            for dark in [false, true] {
                NonmodalPickerFixture::new(NonmodalPickerKind::Legacy(mode), policy, dark).first_click_name(policy, dark);
            }
        }
    }
}

#[test]
fn nonmodal_picker_outside_press_preserves_target_once_and_interaction_boundary() {
    for policy in [UiInteractionPolicy::NavigationAndCapture, UiInteractionPolicy::PointerDriven] {
        for kind in [
            NonmodalPickerKind::DateTime(DateTimeSelection::Date(DateValue::new(2026, 12, 12).unwrap())),
            NonmodalPickerKind::Color,
            NonmodalPickerKind::Legacy(DateFieldCommitMode::ExplicitCommit),
        ] {
            let mut fixture = NonmodalPickerFixture::new(kind, policy, false);
            let popup = fixture.open();
            fixture.click(fixture.button);
            assert_eq!(fixture.clicks.get(), 1);
            assert_eq!(fixture.domains.primary_state().focus_manager.focused(), Some(fixture.owner(fixture.button)));
            assert_eq!(fixture.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
            fixture.assert_retired(popup);
            assert_eq!(fixture.clicks.get(), 1);

            let mut bounded = NonmodalPickerFixture::new(kind, policy, false);
            bounded.open();
            let point = bounded.tree.get_absolute_paint_rect(bounded.button).unwrap().center();
            assert!(bounded.tree.hit_test_for_routing_in_root(point.x, point.y, Some(bounded.field)).is_none());
            bounded.click_point(point, bounded.field);
            assert_eq!(bounded.clicks.get(), 0);
            assert_ne!(bounded.domains.primary_state().focus_manager.focused(), Some(bounded.owner(bounded.button)));
        }

        let mut captured = NonmodalPickerFixture::new(NonmodalPickerKind::Color, policy, false);
        captured.open();
        captured.pointer(captured.sv_point(), true, captured.root);
        let pointer = captured.domains.primary_state().pointer_capture_manager.active_pointers()[0];
        assert!(
            captured
                .domains
                .primary_state()
                .pointer_capture_manager
                .is_captured_by(pointer, captured.owner(captured.field))
        );
        let point = captured.tree.get_absolute_paint_rect(captured.button).unwrap().center();
        captured.pointer(point, true, captured.root);
        assert!(
            captured
                .domains
                .primary_state()
                .pointer_capture_manager
                .is_captured_by(pointer, captured.owner(captured.field))
        );
        assert_ne!(captured.domains.primary_state().focus_manager.focused(), Some(captured.owner(captured.button)));
        captured.pointer(point, false, captured.root);
        assert_eq!(captured.clicks.get(), 0, "an existing pointer capture keeps the original routing authority");
        assert_eq!(captured.widget::<TextField>(captured.name).text(), "Name seed");
    }
}
