use super::*;
use crate::{
    core::{
        event::{KeyCode, KeyState, Modifiers, PhysicalKeyCode, PointerButton, PointerDevice, RawButtonState, ShortcutScope},
        input_fusion::KeyChord,
        inspector::{
            InspectorEvent, InspectorObservation, InspectorProperty, PropertyOutcome, Watch, WatchError, WatchReceiveError, WorkKind, WorkOutcome, WorkPolicy,
        },
        rect_authority::LayoutAuthorityGuard,
        widget::Widget,
        widget_tree::{WidgetAccessError, WidgetHandle},
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::{
        actions::ActionId,
        binding_registry::{Binding, BindingLayer, BindingPriority, InputPattern},
    },
    widgets::{button::Button, label::Label, progress_bar::ProgressBar, text_field::TextField},
};

#[allow(dead_code)]
#[path = "../../../examples/hello_world.rs"]
mod hello_world;

#[allow(dead_code)]
#[path = "../../../examples/local_commands.rs"]
mod ordinary;

#[cfg(target_os = "macos")]
mod gpu;

const SIZE: Size = Size::new(440.0, 260.0);
#[cfg(target_os = "macos")]
const VIEWPORT: RectF = RectF::new(0.0, 0.0, 440.0, 260.0);
const CHORD: Modifiers = Modifiers {
    ctrl:  true,
    shift: true,
    alt:   false,
    meta:  false,
};

struct AppFixture {
    app:         AppRoot,
    tree:        WidgetTree,
    root:        NodeId,
    constraints: Constraints,
    router:      EventRouter,
    domains:     InteractionDomains,
    text:        FontManagerTextEngine,
    fusion:      InputFusion,
    ticker:      EngineTicker,
    retained:    RetainedSceneTestHarness,
    timeline:    TransitionLayer,
    transitions: ActiveLayoutTransitions,
    tooltip:     crate::model::tooltip::TooltipManager,
    browser:     AppBrowserEditor,
    pointer:     Point,
    pending:     Vec<SessionQualifiedInput>,
}

impl AppFixture {
    fn new(screen: impl Screen + 'static, size: Size) -> Self {
        let mut fixture = Self::mount(screen, size);
        assert!(fixture.paint().scene_built);
        fixture
    }

    fn mount(screen: impl Screen + 'static, size: Size) -> Self {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut app = AppRoot::new(AppContext::new(Theme::light()), root);
        app.push_screen(Box::new(screen));
        app.rebuild_active_view(&mut tree);
        Self {
            app,
            tree,
            root,
            constraints: Constraints::tight(size),
            router: EventRouter::new(),
            domains: InteractionDomains::new(),
            text: FontManagerTextEngine::new_with_system_ui(),
            fusion: InputFusion::new(),
            ticker: EngineTicker::new(Instant::now()),
            retained: RetainedSceneTestHarness::new(),
            timeline: TransitionLayer::new(),
            transitions: ActiveLayoutTransitions::new(),
            tooltip: crate::model::tooltip::TooltipManager::new(Default::default()),
            browser: AppBrowserEditor::default(),
            pointer: Point::zero(),
            pending: Vec::new(),
        }
    }

    fn raw(&mut self, event: RawInputEvent) {
        let state = self.domains.primary_state_mut();
        let gate = EventRouter::relative_ingress_gate(state);
        self.fusion.process_raw_with_gesture_sessions(
            event,
            crate::core::event::InteractionDomainId::PRIMARY,
            &mut state.gesture_registry,
            &self.tree,
            gate.as_ref(),
            &mut self.pending,
        );
    }

    fn center<W: Widget>(&self, handle: &WidgetHandle<W>) -> Point {
        self.tree.get_absolute_paint_rect(self.tree.resolve_widget(handle).unwrap()).unwrap().center()
    }

    fn find<W: Widget>(&self, predicate: impl Fn(&W) -> bool) -> WidgetHandle<W> {
        self.tree
            .iter_nodes()
            .find_map(|(node, _)| {
                let handle = self.tree.widget_handle::<W>(node).ok()?;
                self.tree.read_widget(&handle, &predicate).ok()?.then_some(handle)
            })
            .expect("mounted widget")
    }

    fn hover<W: Widget>(&mut self, handle: &WidgetHandle<W>) {
        self.raw(RawInputEvent::PointerMoved {
            window_id: WindowId::PRIMARY,
            device:    PointerDevice::Mouse,
            position:  self.center(handle),
            time:      Instant::now(),
            delta:     (1.0, 0.0),
        });
        self.deliver();
    }

    fn click<W: Widget>(&mut self, handle: &WidgetHandle<W>) {
        let position = self.center(handle);
        for state in [RawButtonState::Pressed, RawButtonState::Released] {
            self.raw(RawInputEvent::PointerButton {
                window_id: WindowId::PRIMARY,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                state,
                position,
                time: Instant::now(),
            });
        }
        self.deliver();
    }

    fn key(&mut self, key_code: KeyCode, physical_key: PhysicalKeyCode, modifiers: Modifiers, state: KeyState, repeat: bool, time: Instant) {
        self.raw(RawInputEvent::Key {
            window_id: WindowId::PRIMARY,
            time,
            key_code,
            physical_key,
            reservation: None,
            state,
            repeat,
            modifiers,
        });
    }

    fn press(&mut self, key: KeyCode, physical: PhysicalKeyCode, modifiers: Modifiers) {
        for state in [KeyState::Down, KeyState::Up] {
            self.key(key, physical, modifiers, state, false, Instant::now());
        }
        self.deliver();
    }

    fn chord(&mut self, letter: char, physical: PhysicalKeyCode) {
        self.press(KeyCode::Character(letter), physical, CHORD);
    }

    fn deliver(&mut self) {
        let _attempt = self.app.context.local_commands.attempt();
        let frame_time = self.ticker.begin_frame();
        self.fusion
            .process_frame_with_gesture_sessions(&frame_time, &mut self.ticker, &mut self.pending);
        AppInputDelivery {
            app_root:                                                              &mut self.app,
            widget_tree:                                                           &mut self.tree,
            event_router:                                                          &mut self.router,
            interaction_domains:                                                   &mut self.domains,
            input_fusion:                                                          &mut self.fusion,
            text_engine:                                                           &mut self.text,
            transition_layer:                                                      &mut self.timeline,
            active_layout_transitions:                                             &self.transitions,
            tooltip_manager:                                                       &mut self.tooltip,
            last_pointer_pos:                                                      &mut self.pointer,
            window:                                                                None,
            viewport:                                                              RectF::new(
                0.0,
                0.0,
                self.constraints.max_width,
                self.constraints.max_height,
            ),
            browser:                                                               &mut self.browser,
            #[cfg(all(target_os = "macos", debug_assertions))]
            engine_conformance:                                                    None,
        }
        .drain_ready(&mut self.pending, &mut false);
        self.app
            .flush_pending_actions_with_composite_editors(&mut self.tree, &mut self.router, self.domains.primary_state_mut(), &mut self.text);
    }

    fn paint(&mut self) -> RetainedSceneTestFrame {
        test_begin_frame_layout_tracking();
        self.retained
            .frame(&mut self.tree, self.root, self.constraints, &self.app.context.theme, &mut self.text, &crate::core::icons::builtin_registry())
    }
}

struct ProgressScreen;

impl Screen for ProgressScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        cx.mount(crate::core::composition::widget(ProgressBar::new().with_value(0.231))).unwrap();
    }
}

#[test]
fn inspector_names_screen_host_and_preserves_progress_precision() {
    let mut f = AppFixture::new(ProgressScreen, SIZE);
    let progress = f.find::<ProgressBar>(|_| true);
    f.chord('i', PhysicalKeyCode::KeyI);
    assert!(scene_text(&f.paint().scene_root).any(|line| line.starts_with("ScreenHost  #")));

    f.chord('j', PhysicalKeyCode::KeyJ);
    f.chord('p', PhysicalKeyCode::KeyP);
    assert!(scene_text(&f.paint().scene_root).any(|line| line == "Display  ·  0.231"));
    assert_eq!(f.tree.set_progress_value(&progress, 0.232), Ok(true));
    assert!(scene_text(&f.paint().scene_root).any(|line| line == "Display  ·  0.232"));
    assert!(!f.paint().scene_built);
}

fn scene_text(nodes: &[SceneNode]) -> impl Iterator<Item = &str> {
    fn collect<'a>(nodes: &'a [SceneNode], text: &mut Vec<&'a str>) {
        for node in nodes {
            match node {
                SceneNode::Text(run) => text.push(run.text.as_str()),
                SceneNode::RetainedFragment(fragment) => collect(&fragment.children, text),
                SceneNode::Clip(clip) => collect(&clip.children, text),
                SceneNode::Layer(layer) => collect(&layer.children, text),
                SceneNode::Scroll(scroll) => collect(&scroll.children, text),
                _ => {}
            }
        }
    }
    let mut text = Vec::new();
    collect(nodes, &mut text);
    text.into_iter()
}

fn records(watch: &Watch) -> Vec<InspectorEvent> {
    std::iter::from_fn(|| watch.try_recv().ok()).collect()
}

#[test]
fn inspector_routes_untouched_counter_and_reuses_clean_scene() {
    let mut f = AppFixture::new(hello_world::HelloWorld::default(), SIZE);
    let mut other = AppFixture::new(hello_world::HelloWorld::default(), SIZE);
    let button = f.find::<Button>(|_| true);
    let count = f.find::<Label>(|label| label.text == "Clicks: 0");
    let watch = f.tree.inspector().watch(&count).unwrap();
    let count_id = f.tree.widget_id_for_node(f.tree.resolve_widget(&count).unwrap()).unwrap();

    f.hover(&button);
    f.chord('I', PhysicalKeyCode::KeyI);
    assert!(f.tree.inspector().is_enabled());
    assert!(!other.tree.inspector().is_enabled());
    assert!(!other.paint().scene_built);
    let opened = f.paint();
    let text: Vec<_> = scene_text(&opened.scene_root).collect();
    assert!(opened.visual_changed && text.contains(&"Halcyon Inspector"));
    assert!(text.iter().any(|text| text.starts_with("Button  #")), "{text:?}");
    assert!(
        text.iter()
            .any(|line| line.contains("Ctrl+Shift+I Close") && line.contains("Ctrl+Shift+U Select hover"))
    );
    assert!(
        text.iter()
            .any(|line| line.contains("Ctrl+Shift+J/K Browse") && line.contains("Ctrl+Shift+P Preview"))
    );

    f.chord('j', PhysicalKeyCode::KeyJ);
    let selected = f.paint();
    let name = format!("Label  #{}", count_id.0);
    assert!(scene_text(&selected.scene_root).any(|line| line == name));
    f.chord('k', PhysicalKeyCode::KeyK);
    assert!(scene_text(&f.paint().scene_root).any(|text| text.starts_with("Button  #")));
    f.chord('j', PhysicalKeyCode::KeyJ);
    f.chord('P', PhysicalKeyCode::KeyP);
    f.click(&button);
    let changed = f.paint();
    let text: Vec<_> = scene_text(&changed.scene_root).collect();
    assert_eq!(f.tree.read_widget(&count, |label| label.text.clone()).unwrap(), "Clicks: 1");
    assert!(text.iter().any(|text| text.starts_with(&name)), "{text:?}");
    assert!(text.iter().any(|text| text.contains("Label text") && text.contains("changed")), "{text:?}");
    assert!(text.iter().any(|text| text.contains("readout") && text.contains("complete")), "{text:?}");
    assert!(text.iter().any(|text| text.contains("Display") && text.contains("Clicks: 1")), "{text:?}");
    let events = records(&watch);
    assert!(events.iter().any(|event| matches!(event.observation, InspectorObservation::Layout { .. })));
    assert!(events.iter().any(|event| matches!(event.observation, InspectorObservation::LocalPaint { .. })));
    assert!(events.iter().any(|event| {
        event.observation
            == InspectorObservation::Property {
                property: InspectorProperty::LabelText,
                outcome:  PropertyOutcome::Changed,
            }
            && event
                .work
                .is_some_and(|work| work.kind == WorkKind::Command && work.policy == WorkPolicy::Readout)
    }));
    assert!(events.iter().all(|event| event.display.is_none()));
    assert!(!f.paint().scene_built, "stable panel takes the clean-scene fast path");
    assert_eq!(watch.try_recv(), Err(WatchReceiveError::Empty));

    f.chord('u', PhysicalKeyCode::KeyU);
    assert!(scene_text(&f.paint().scene_root).any(|line| line.starts_with("Button  #")));
    f.chord('j', PhysicalKeyCode::KeyJ);
    assert!(scene_text(&f.paint().scene_root).any(|line| line == "Display  ·  off"));
    let count_node = f.tree.resolve_widget(&count).unwrap();
    f.tree.replace_widget_only(count_node, Box::new(Label::new("Successor")));
    assert_eq!(watch.try_recv(), Err(WatchReceiveError::Disconnected));
    assert!(scene_text(&f.paint().scene_root).any(|line| line.contains("Retired")));
    f.chord('u', PhysicalKeyCode::KeyU);
    assert!(scene_text(&f.paint().scene_root).any(|line| line.starts_with("Button  #")));
    f.chord('i', PhysicalKeyCode::KeyI);
    assert!(!f.tree.inspector().is_enabled());
    let closed = f.paint();
    assert!(closed.visual_changed);
    assert!(!scene_text(&closed.scene_root).any(|line| line == "Halcyon Inspector"));
    assert!(!f.paint().scene_built);
}

#[test]
fn inspector_keeps_watches_across_layout_leases() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Label::new("mounted")), None, 0);
    let label = tree.widget_handle::<Label>(root).unwrap();
    let watch = tree.inspector().watch(&label).unwrap();
    tree.inspector().set_enabled(true);
    {
        let _layout = LayoutAuthorityGuard::enter();
        let (widget, _, rect) = tree.take_widget(root).unwrap();
        assert!(matches!(tree.inspector().watch(&label), Err(WatchError::Access(WidgetAccessError::TemporarilyUnavailable))));
        assert_eq!(watch.try_recv(), Err(WatchReceiveError::Empty));
        tree.restore_widget(root, widget, rect);
    }
    assert_eq!(tree.set_label_text(&label, "restored"), Ok(true));
    let events = records(&watch);
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].target, events[1].target);
}

#[derive(Default)]
struct RawKeys {
    downs: usize,
    ups:   usize,
    text:  usize,
}

struct KeyScreen {
    seen: Rc<RefCell<RawKeys>>,
}

impl Screen for KeyScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        cx.mount(crate::core::composition::widget(TextField::new().with_text("ordinary editor")))
            .unwrap();
    }

    fn handle_input(&mut self, event: &FusedInputEvent, _: &mut ScreenContext<'_>) -> bool {
        let mut seen = self.seen.borrow_mut();
        match event {
            FusedInputEvent::KeyDown {
                key_code: KeyCode::Character('i' | 'y'),
                ..
            } => seen.downs += 1,
            FusedInputEvent::KeyUp { .. } => seen.ups += 1,
            FusedInputEvent::TextInput { .. } => seen.text += 1,
            _ => {}
        }
        false
    }
}

#[test]
fn inspector_keyboard_leaves_bindings_capture_and_modal_in_charge() {
    let seen = Rc::new(RefCell::new(RawKeys::default()));
    let mut f = AppFixture::new(KeyScreen { seen: seen.clone() }, SIZE);
    let i = KeyCode::Character('i');
    let physical = PhysicalKeyCode::KeyI;
    let field = f.find::<TextField>(|_| true);
    let node = f.tree.resolve_widget(&field).unwrap();
    let id = f.tree.widget_id_for_node(node).unwrap();
    f.press(i, physical, Modifiers { alt: true, ..CHORD });
    f.press(i, physical, Modifiers::default());
    assert!(!f.tree.inspector().is_enabled());

    let global = f.fusion.register_shortcut(ShortcutScope::Global, KeyChord::new(i, CHORD));
    f.chord('i', physical);
    assert!(!f.tree.inspector().is_enabled(), "registered global keeps the chord");
    f.fusion.unregister_shortcut(global);

    let engine_binding = "inspector engine priority control";
    f.app.context.registry.binding_registry.add(Binding {
        pattern:   InputPattern::from_key_modifiers(i, CHORD),
        action_id: ActionId::FOCUS_NEXT,
        layer:     BindingLayer::Runtime,
        priority:  BindingPriority::Normal,
        tag:       Some(engine_binding),
    });
    f.chord('i', physical);
    assert!(!f.tree.inspector().is_enabled());
    f.app.context.registry.binding_registry.remove_by_tag(engine_binding);

    f.domains.handle_focus_changed(WindowId::PRIMARY, false);
    f.chord('i', physical);
    assert!(!f.tree.inspector().is_enabled());
    f.domains.handle_focus_changed(WindowId::PRIMARY, true);

    let state = f.domains.primary_state_mut();
    f.router.request_focus_for_widget(&mut f.tree, id, state);
    assert!(
        f.router
            .handle_engine_action(&mut f.tree, ActionId::ENTER_WIDGET, Some(f.root), state, &mut f.text, None)
    );
    assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Capture);
    f.chord('i', physical);
    assert!(!f.tree.inspector().is_enabled());
    assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(id));
    f.press(KeyCode::Escape, PhysicalKeyCode::Escape, Modifiers::default());
    assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);

    f.app.open_modal(Box::new(KeyScreen {
        seen: Rc::new(RefCell::new(RawKeys::default())),
    }));
    f.app.rebuild_active_view(&mut f.tree);
    f.chord('i', physical);
    assert!(!f.tree.inspector().is_enabled());
    assert!(f.app.close_modal());
    f.app.rebuild_active_view(&mut f.tree);
    f.paint();

    *seen.borrow_mut() = RawKeys::default();
    let stamp = Instant::now();
    f.key(i, physical, CHORD, KeyState::Down, false, stamp);
    f.raw(RawInputEvent::TextInput {
        window_id: WindowId::PRIMARY,
        text:      "i".into(),
        time:      stamp,
        modifiers: CHORD,
    });
    f.key(i, physical, CHORD, KeyState::Down, true, Instant::now());
    f.key(KeyCode::Unknown, physical, Modifiers::default(), KeyState::Up, false, Instant::now());
    f.deliver();
    assert!(f.tree.inspector().is_enabled(), "a repeat cannot toggle the tool again");
    {
        let seen = seen.borrow();
        assert_eq!((seen.downs, seen.ups, seen.text), (1, 0, 0));
    }

    f.paint();
    f.chord('y', PhysicalKeyCode::KeyY);
    {
        let seen = seen.borrow();
        assert_eq!((seen.downs, seen.ups, seen.text), (2, 1, 0), "unreserved Y reaches the Screen");
    }
    assert!(!f.paint().scene_built, "unreserved Y leaves the Inspector preview off");

    // SPEC-HAL-176 delivers the clipboard reservation on the original Y events
    // on desktop targets whose primary editing modifier is Control.
    for state in [KeyState::Down, KeyState::Up] {
        f.raw(RawInputEvent::Key {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            key_code: KeyCode::Character('y'),
            physical_key: PhysicalKeyCode::KeyY,
            reservation: Some(crate::core::event::KeyboardKeyReservation::Clipboard),
            state,
            repeat: false,
            modifiers: CHORD,
        });
    }
    f.deliver();
    {
        let seen = seen.borrow();
        assert_eq!((seen.downs, seen.ups, seen.text), (2, 1, 0), "clipboard keeps its reservation on both events");
    }
    assert!(!f.paint().scene_built, "reserved Y also leaves preview off");
    f.tree.inspector().set_enabled(false);

    let bound = Rc::new(std::cell::Cell::new(0));
    let hits = bound.clone();
    f.app.bind_shortcut(Shortcut::new(i, CHORD), move |_| {
        hits.set(hits.get() + 1);
        true
    });
    f.chord('i', physical);
    assert_eq!(bound.get(), 1);
    assert!(!f.tree.inspector().is_enabled());
}

struct EditorScreen {
    ordinary:   ordinary::LocalCommandsScreen,
    substitute: Rc<RefCell<Option<WidgetHandle<Label>>>>,
    clear:      Rc<RefCell<Option<WidgetHandle<Button>>>>,
}

impl Screen for EditorScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        self.ordinary.mount(cx);
        self.clear.borrow_mut().clone_from(&self.ordinary.editor.clear);
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let original = self.ordinary.editor.output.clone();
        if let Some(substitute) = self.substitute.borrow().as_ref() {
            self.ordinary.editor.output = Some(substitute.clone());
        }
        self.ordinary.flush_pending_actions(cx);
        self.ordinary.editor.output = original;
    }
}

#[test]
fn inspector_observes_ordinary_editor_command_and_projection_only_recovery() {
    let substitute = Rc::new(RefCell::new(None));
    let clear = Rc::new(RefCell::new(None));
    let screen = EditorScreen {
        ordinary:   ordinary::LocalCommandsScreen::default(),
        substitute: substitute.clone(),
        clear:      clear.clone(),
    };
    let mut f = AppFixture::new(screen, Size::new(620.0, 600.0));
    let field = f.find::<TextField>(|_| true);
    let output = f.find::<Label>(|label| label.text.starts_with("Draft:"));
    let clear = clear.borrow().clone().unwrap();
    f.click(&field);
    f.raw(RawInputEvent::TextInput {
        window_id: WindowId::PRIMARY,
        text:      "hello".into(),
        time:      Instant::now(),
        modifiers: Modifiers::default(),
    });
    f.deliver();
    assert_eq!(f.tree.read_widget(&field, |field| field.text().to_owned()).unwrap(), "hello");
    assert!(f.tree.read_widget(&output, |label| label.text.contains("Draft: hello")).unwrap());
    let field_events = f.tree.inspector().watch_values(&field).unwrap();
    let output_events = f.tree.inspector().watch(&output).unwrap();
    f.tree.inspector().set_enabled(true);
    f.deliver();
    assert_eq!(field_events.try_recv(), Err(WatchReceiveError::Empty));
    assert_idle_editor_readout(&output_events);

    let mut foreign = WidgetTree::new();
    let wrong = foreign.create_root(Box::new(Label::new("other tree")), None, 0);
    *substitute.borrow_mut() = Some(foreign.widget_handle(wrong).unwrap());
    f.click(&clear);
    assert!(f.tree.read_widget(&field, |field| field.text().is_empty()).unwrap());
    let original = records(&field_events);
    let finished = original.last().unwrap();
    assert_eq!(finished.observation, InspectorObservation::WorkFinished(WorkOutcome::Refused));
    let work = finished.work.unwrap();
    assert_eq!((work.kind, work.policy), (WorkKind::Command, WorkPolicy::Required));
    assert_eq!(original.len(), 3);
    assert!(original.iter().all(|record| record.work == Some(work) && record.display.is_none()));
    assert_eq!(output_events.try_recv(), Err(WatchReceiveError::Empty));

    // The real editor already completed the field write. Recovery must not reduce Clear again.
    f.tree.set_text_field_text(&field, "separate retained value").unwrap();
    assert!(records(&field_events).iter().all(|event| event.work.is_none()));
    *substitute.borrow_mut() = None;
    f.press(KeyCode::Escape, PhysicalKeyCode::Escape, Modifiers::default());
    assert_eq!(f.tree.read_widget(&field, |field| field.text().to_owned()).unwrap(), "separate retained value");
    assert!(f.tree.read_widget(&output, |label| !label.text.contains("hello")).unwrap());
    assert_eq!(field_events.try_recv(), Err(WatchReceiveError::Empty));
    let recovery: Vec<_> = records(&output_events).into_iter().filter(|event| event.work.is_some()).collect();
    let finished = recovery.last().unwrap();
    assert_eq!(finished.observation, InspectorObservation::WorkFinished(WorkOutcome::Complete));
    let retry = finished.work.unwrap();
    assert_eq!((retry.kind, retry.policy), (WorkKind::ProjectOnly, WorkPolicy::Required));
    assert_ne!(retry.id, work.id);
    assert!(recovery.iter().all(|event| event.work == Some(retry)));
    f.deliver();
    assert_idle_editor_readout(&output_events);
}

fn assert_idle_editor_readout(watch: &Watch) {
    let idle = records(watch);
    assert!(!idle.is_empty(), "the ordinary editor still attempts its value-only projection");
    for event in idle {
        assert_eq!(event.work, None);
        assert_eq!(
            event.observation,
            InspectorObservation::Property {
                property: InspectorProperty::LabelText,
                outcome:  PropertyOutcome::Unchanged,
            }
        );
    }
}
