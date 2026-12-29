use super::*;
use crate::{
    core::{
        composition::{build, flex, widget},
        event::{KeyCode, KeyState, Modifiers, PhysicalKeyCode, PointerButton, PointerDevice, RawButtonState},
        paint::Color,
        widget_tree::{WidgetAccessError, WidgetHandle},
    },
    model::local_commands::*,
    platform::font_manager_text_engine::FontManagerTextEngine,
    widgets::{button::Button, flex::Flex, label::Label, text_field::TextField},
};

#[path = "../../../examples/local_commands.rs"]
mod ordinary;

#[path = "../../../examples/hello_world.rs"]
mod hello;

#[path = "../../../examples/command_order.rs"]
mod ordered;

#[derive(Default)]
struct Observed {
    counts:    [u64; 2],
    draft:     String,
    submitted: String,
    buttons:   Vec<WidgetHandle<Button>>,
    field:     Option<WidgetHandle<TextField>>,
    labels:    Vec<WidgetHandle<Label>>,
    updates:   usize,
    escapes:   Vec<KeyState>,

    editor_readout:       Option<WidgetHandle<Label>>,
    next_counter_readout: Option<WidgetHandle<Label>>,
    next_editor_field:    Option<WidgetHandle<TextField>>,
    next_editor_readout:  Option<WidgetHandle<Label>>,
}

struct PublicScreen {
    ordinary: ordinary::LocalCommandsScreen,
    observed: Rc<RefCell<Observed>>,
}

impl Screen for PublicScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        self.ordinary.mount(cx);
        let mut observed = self.observed.borrow_mut();
        observed.buttons = self
            .ordinary
            .counters
            .iter()
            .flat_map(|counter| [counter.increment.clone().unwrap(), counter.reset.clone().unwrap()])
            .collect();
        observed
            .buttons
            .extend([self.ordinary.editor.submit.clone().unwrap(), self.ordinary.editor.clear.clone().unwrap()]);
        observed.field = self.ordinary.editor.field.clone();
        observed.labels = self.ordinary.counters.iter().map(|counter| counter.output.clone().unwrap()).collect();
        observed.editor_readout = self.ordinary.editor.output.clone();
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        if let Some(readout) = self.observed.borrow_mut().next_counter_readout.take() {
            self.ordinary.counters[0].output = Some(readout);
        }

        if let Some(field) = self.observed.borrow_mut().next_editor_field.take() {
            self.ordinary.editor.field = Some(field);
        }

        if let Some(readout) = self.observed.borrow_mut().next_editor_readout.take() {
            self.ordinary.editor.output = Some(readout);
        }

        self.ordinary.flush_pending_actions(cx);
        let mut observed = self.observed.borrow_mut();
        observed.counts = self.ordinary.counters.each_ref().map(|counter| counter.state.count);
        observed.draft.clone_from(&self.ordinary.editor.draft);
        observed.submitted.clone_from(&self.ordinary.editor.submitted);
    }

    fn update(&mut self, _: &mut WidgetTree) {
        self.observed.borrow_mut().updates += 1;
    }

    fn handle_input(&mut self, event: &FusedInputEvent, _: &mut ScreenContext<'_>) -> bool {
        match event {
            FusedInputEvent::KeyDown { key_code: KeyCode::Escape, .. } => self.observed.borrow_mut().escapes.push(KeyState::Down),
            FusedInputEvent::KeyUp { key_code: KeyCode::Escape, .. } => self.observed.borrow_mut().escapes.push(KeyState::Up),
            _ => {}
        }

        false
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

struct Fixture {
    app:         AppRoot,
    tree:        WidgetTree,
    root:        NodeId,
    observed:    Rc<RefCell<Observed>>,
    router:      EventRouter,
    domains:     InteractionDomains,
    fusion:      InputFusion,
    text:        FontManagerTextEngine,
    timeline:    TransitionLayer,
    transitions: ActiveLayoutTransitions,
    tooltip:     crate::model::tooltip::TooltipManager,
    pointer:     Point,
    ticker:      EngineTicker,
    browser:     AppBrowserEditor,
    fused:       Vec<SessionQualifiedInput>,
    retained:    RetainedSceneTestHarness,
    frame_time:  FrameTime,
}

impl Fixture {
    fn new() -> Self {
        let observed = Rc::new(RefCell::new(Observed::default()));
        Self::with_screen(
            Box::new(PublicScreen {
                ordinary: ordinary::LocalCommandsScreen::default(),
                observed: observed.clone(),
            }),
            observed,
        )
    }

    fn with_screen(screen: Box<dyn Screen>, observed: Rc<RefCell<Observed>>) -> Self {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut app = AppRoot::new(AppContext::new(Theme::light()), root);
        app.push_screen(screen);
        app.rebuild_active_view(&mut tree);
        let mut ticker = EngineTicker::new(Instant::now());
        let frame_time = ticker.begin_frame();
        let mut fixture = Self {
            app,
            tree,
            root,
            observed,
            router: EventRouter::new(),
            domains: InteractionDomains::new(),
            fusion: InputFusion::new(),
            text: FontManagerTextEngine::new_with_system_ui(),
            timeline: TransitionLayer::new(),
            transitions: ActiveLayoutTransitions::new(),
            tooltip: crate::model::tooltip::TooltipManager::new(Default::default()),
            pointer: Point::zero(),
            ticker,
            browser: AppBrowserEditor::default(),
            fused: Vec::new(),
            retained: RetainedSceneTestHarness::new(),
            frame_time,
        };
        fixture.paint();

        fixture
    }

    fn paint(&mut self) -> RetainedSceneTestFrame {
        test_begin_frame_layout_tracking();
        self.retained.frame_with_gesture_sessions(
            &mut self.tree,
            self.root,
            Constraints::tight(Size::new(620.0, 600.0)),
            &self.app.context.theme,
            &mut self.text,
            &crate::core::icons::builtin_registry(),
            &self.frame_time,
            None,
            &mut self.domains,
            WindowId::PRIMARY,
            &mut self.router,
            &mut self.fusion,
        )
    }

    fn center<W: crate::core::widget::Widget>(&self, handle: &crate::core::widget_tree::WidgetHandle<W>) -> Point {
        self.tree.get_absolute_paint_rect(self.tree.resolve_widget(handle).unwrap()).unwrap().center()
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
            &mut self.fused,
        );
    }

    fn click(&mut self, button: &crate::core::widget_tree::WidgetHandle<Button>) {
        self.click_point(self.center(button));
    }

    fn click_point(&mut self, pos: Point) {
        for state in [RawButtonState::Pressed, RawButtonState::Released] {
            self.raw(RawInputEvent::PointerButton {
                window_id: WindowId::PRIMARY,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                state,
                position: pos,
                time: Instant::now(),
            });
        }
    }

    fn text(&mut self, text: &str) {
        self.raw(RawInputEvent::TextInput {
            window_id: WindowId::PRIMARY,
            text:      text.into(),
            time:      Instant::now(),
            modifiers: Modifiers::default(),
        });
    }

    fn escape(&mut self) {
        for state in [KeyState::Down, KeyState::Up] {
            self.raw(RawInputEvent::Key {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                key_code: KeyCode::Escape,
                physical_key: PhysicalKeyCode::Escape,
                reservation: None,
                state,
                repeat: false,
                modifiers: Modifiers::default(),
            });
        }
    }

    fn frame(&mut self) {
        let _attempt = self.app.context.local_commands.attempt();
        let time = self.ticker.begin_frame();
        self.frame_time = time;
        self.fusion.process_frame_with_gesture_sessions(&time, &mut self.ticker, &mut self.fused);
        self.drain_input();
        self.app
            .flush_pending_actions_with_composite_editors(&mut self.tree, &mut self.router, self.domains.primary_state_mut(), &mut self.text);
        self.app
            .process_nav_queue_with_actions(&mut self.tree, &mut self.router, self.domains.primary_state_mut(), &mut self.text);
        self.app.rebuild_active_view(&mut self.tree);
        self.paint();
    }

    fn drain_input(&mut self) -> AppInputDrain {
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
            viewport:                                                              RectF::new(0.0, 0.0, 620.0, 600.0),
            browser:                                                               &mut self.browser,
            #[cfg(all(target_os = "macos", debug_assertions))]
            engine_conformance:                                                    None,
        }
        .drain_ready(&mut self.fused, &mut false)
    }

    fn checkpoint(&mut self) {
        self.app
            .flush_pending_actions_with_composite_editors(&mut self.tree, &mut self.router, self.domains.primary_state_mut(), &mut self.text);
    }
}

#[test]
fn ordinary_public_counter_commands_keep_order_instances_and_actual_retained_output() {
    let mut f = Fixture::new();
    let buttons = f.observed.borrow().buttons.clone();
    let labels = f.observed.borrow().labels.clone();
    let field = f.observed.borrow().field.clone().unwrap();
    let original_field = f.tree.resolve_widget(&field).unwrap();
    for index in [0, 0, 1, 0, 2, 2] {
        f.click(&buttons[index]);
    }
    let updates = f.observed.borrow().updates;
    f.frame();
    assert_eq!(f.observed.borrow().counts, [1, 2]);
    assert_eq!(f.observed.borrow().updates, updates + 1);
    assert_eq!(f.tree.read_widget(&labels[0], |label| label.text.clone()).unwrap(), "First counter: 1");
    assert_eq!(f.tree.read_widget(&labels[1], |label| label.text.clone()).unwrap(), "Second counter: 2");
    assert_eq!(f.tree.resolve_widget(&field).unwrap(), original_field);
    assert!(f.fused.is_empty());
    assert!(!f.app.has_pending_local_commands());
}

#[test]
fn editor_clear_projects_before_later_same_batch_input_without_an_extra_update() {
    let mut f = Fixture::new();
    let buttons = f.observed.borrow().buttons.clone();
    let field = f.observed.borrow().field.clone().unwrap();
    let center = f.center(&field);
    f.click_point(center);
    f.frame();
    f.text("ab");
    f.click(&buttons[5]);
    f.click_point(center);
    f.text("x");
    let updates = f.observed.borrow().updates;
    f.frame();
    assert_eq!(f.observed.borrow().draft, "x");
    assert_eq!(f.tree.read_widget(&field, |field| field.text().to_owned()).unwrap(), "x");
    assert_eq!(f.observed.borrow().updates, updates + 1);
    f.click(&buttons[4]);
    f.frame();
    assert_eq!(f.observed.borrow().submitted, "x");
}

#[test]
fn ordinary_editor_recovers_only_the_readout_after_clear_replaces_the_field() {
    let mut f = Fixture::new();
    let (field, clear, readout) = {
        let observed = f.observed.borrow();
        (observed.field.clone().unwrap(), observed.buttons[5].clone(), observed.editor_readout.clone().unwrap())
    };
    let field_node = f.tree.resolve_widget(&field).unwrap();
    let readout_node = f.tree.resolve_widget(&readout).unwrap();
    f.click_point(f.center(&field));
    f.frame();
    f.text("ab");
    f.frame();
    let previous = f.tree.read_widget(&readout, |label| label.text.clone()).unwrap();
    assert_eq!(previous, "Draft: ab\nSubmitted: ");

    let mut wrong_tree = WidgetTree::new();
    let wrong_node = wrong_tree.create_root(Box::new(Label::new("Other tree")), None, 0);
    f.observed.borrow_mut().next_editor_readout = Some(wrong_tree.widget_handle(wrong_node).unwrap());
    f.click(&clear);
    f.frame();

    assert_eq!(f.app.local_command_input_fence(), local_commands::InputFence::ProjectionRefused);
    assert!(f.observed.borrow().draft.is_empty(), "Clear reduced the actual draft");
    assert!(f.tree.read_widget(&field, |field| field.text().is_empty()).unwrap(), "the first retained write succeeded");
    assert_eq!(f.tree.read_widget(&readout, |label| label.text.clone()).unwrap(), previous);
    assert!(!f.app.has_pending_local_commands());

    // A checked programmatic write leaves the draft alone. Repeating Clear or
    // its already completed field write would overwrite this probe on recovery.
    let probe = "Retained field probe";
    assert!(f.tree.set_text_field_text(&field, probe).unwrap());
    f.observed.borrow_mut().next_editor_readout = Some(readout.clone());
    f.checkpoint();
    assert_eq!(f.app.local_command_input_fence(), local_commands::InputFence::ProjectionRefused);
    assert_eq!(f.tree.read_widget(&readout, |label| label.text.clone()).unwrap(), previous);

    // Fresh routed input supplies a lawful ProjectOnly opportunity.
    f.escape();
    f.frame();
    assert_ne!(f.app.local_command_input_fence(), local_commands::InputFence::ProjectionRefused);
    assert!(f.observed.borrow().draft.is_empty());
    assert_eq!(f.tree.read_widget(&field, |field| field.text().to_owned()).unwrap(), probe);
    assert_eq!(f.tree.read_widget(&readout, |label| label.text.clone()).unwrap(), "Draft: \nSubmitted: \nEditor view unavailable");
    assert_eq!(f.tree.resolve_widget(&field).unwrap(), field_node);
    assert_eq!(f.tree.resolve_widget(&readout).unwrap(), readout_node);
    assert!(!f.app.has_pending_local_commands());
}

#[test]
fn hello_world_routes_real_clicks_retains_output_and_shows_checked_overflow() {
    let mut f = Fixture::with_screen(Box::new(hello::tests::screen(0)), Rc::default());
    let children = f.tree.children(f.app.base_screen_node.unwrap());
    assert_eq!(children.len(), 3);
    let button = f.tree.widget_handle::<Button>(children[1]).unwrap();
    let output = f.tree.widget_handle::<Label>(children[2]).unwrap();
    let original = f.tree.resolve_widget(&output).unwrap();

    for _ in 0..3 {
        f.click(&button);
    }
    f.frame();

    assert_eq!(f.tree.read_widget(&output, |label| label.text.clone()).unwrap(), "Clicks: 3");
    assert_eq!(f.tree.resolve_widget(&output).unwrap(), original);
    assert!(!f.app.has_pending_local_commands());

    f.frame();
    assert_eq!(f.tree.read_widget(&output, |label| label.text.clone()).unwrap(), "Clicks: 3");

    let mut overflow = Fixture::with_screen(Box::new(hello::tests::screen(u64::MAX)), Rc::default());
    let children = overflow.tree.children(overflow.app.base_screen_node.unwrap());
    let button = overflow.tree.widget_handle::<Button>(children[1]).unwrap();
    let output = overflow.tree.widget_handle::<Label>(children[2]).unwrap();

    overflow.click(&button);
    overflow.click(&button);
    overflow.frame();
    assert_eq!(overflow.tree.read_widget(&output, |label| label.text.clone()).unwrap(), format!("Clicks: {} — Count limit reached", u64::MAX));
    assert!(!overflow.app.has_pending_local_commands());
}

#[test]
fn checked_projection_reports_absence_changed_equal_and_original_widget_error() {
    use crate::core::widget_tree::WidgetAccessError;

    let mut app = AppContext::new(Theme::light());
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let mut writes = 0;
    let mut errors = Vec::new();
    let mut absent = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
    let outcome = LocalCommandProjection::checked(
        &mut absent,
        |_| {
            writes += 1;
            Ok(true)
        },
        |error| errors.push(error),
    );
    assert_eq!(outcome, LocalCommandProjection::Refused);
    assert_eq!(writes, 0);
    assert!(errors.is_empty());

    let mut tree = WidgetTree::new();
    let node = tree.create_root(Box::new(Label::new("7")), None, 0);
    let handle = tree.widget_handle::<Label>(node).unwrap();
    let mut foreign = WidgetTree::new();
    let foreign_node = foreign.create_root(Box::new(Label::new("Foreign")), None, 0);
    let foreign_handle = foreign.widget_handle::<Label>(foreign_node).unwrap();
    let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, Some(&mut tree));

    for (prior_writes, changed) in [true, false].into_iter().enumerate() {
        let outcome = LocalCommandProjection::checked(
            &mut cx,
            |tree| {
                writes += 1;
                let result = tree.set_label_text(&handle, "8");
                assert_eq!(result, Ok(changed));

                result
            },
            |error| errors.push(error),
        );
        assert_eq!(outcome, LocalCommandProjection::Complete);
        assert_eq!(writes, prior_writes + 1);
        assert!(errors.is_empty());
    }

    let outcome = LocalCommandProjection::checked(
        &mut cx,
        |tree| {
            writes += 1;
            tree.set_label_text(&foreign_handle, "9")
        },
        |error| errors.push(error),
    );
    assert_eq!(outcome, LocalCommandProjection::Refused);
    assert_eq!(writes, 3);
    assert_eq!(errors, [WidgetAccessError::WrongTree]);
    assert_eq!(tree.resolve_widget(&handle).unwrap(), node);
    assert_eq!(tree.read_widget(&handle, |label| label.text.clone()).unwrap(), "8");
    assert_eq!(foreign.read_widget(&foreign_handle, |label| label.text.clone()).unwrap(), "Foreign");
}

#[test]
fn command_order_routes_noncommuting_sequences_and_reset_clears_domain_failure() {
    let mut f = Fixture::with_screen(Box::new(ordered::tests::screen(0)), Rc::default());
    let children = f.tree.children(f.app.base_screen_node.unwrap());
    assert_eq!(children.len(), 4);
    let buttons: Vec<_> = children[..3].iter().map(|&node| f.tree.widget_handle::<Button>(node).unwrap()).collect();
    let output = f.tree.widget_handle::<Label>(children[3]).unwrap();
    let original = f.tree.resolve_widget(&output).unwrap();

    for index in [2, 0, 1] {
        f.click(&buttons[index]);
    }
    f.frame();
    assert_eq!(f.tree.read_widget(&output, |label| label.text.clone()).unwrap(), "Count: 2");

    for index in [2, 1, 0] {
        f.click(&buttons[index]);
    }
    f.frame();
    assert_eq!(f.tree.read_widget(&output, |label| label.text.clone()).unwrap(), "Count: 1");
    assert_eq!(f.tree.resolve_widget(&output).unwrap(), original);
    assert!(!f.app.has_pending_local_commands());

    let mut overflow = Fixture::with_screen(Box::new(ordered::tests::screen(u64::MAX)), Rc::default());
    let children = overflow.tree.children(overflow.app.base_screen_node.unwrap());
    let double = overflow.tree.widget_handle::<Button>(children[1]).unwrap();
    let reset = overflow.tree.widget_handle::<Button>(children[2]).unwrap();
    let output = overflow.tree.widget_handle::<Label>(children[3]).unwrap();

    overflow.click(&double);
    overflow.frame();
    assert_eq!(overflow.tree.read_widget(&output, |label| label.text.clone()).unwrap(), format!("Count: {} — Count limit reached", u64::MAX));

    overflow.click(&reset);
    overflow.frame();
    assert_eq!(overflow.tree.read_widget(&output, |label| label.text.clone()).unwrap(), "Count: 0");
}

struct CommandScreen<C: 'static> {
    commands:    LocalCommands<C>,
    emitter:     Rc<RefCell<Option<LocalCommandEmitter<C>>>>,
    forward:     Rc<Cell<bool>>,
    reduce:      Box<dyn FnMut(LocalCommandWork<C>, &mut ScreenContext<'_>) -> LocalCommandProjection>,
    settlements: Rc<RefCell<Vec<LocalCommandSettlement>>>,
}

impl<C: 'static> Screen for CommandScreen<C> {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let emitter = cx.bind_local_commands(&mut self.commands).unwrap();
        *self.emitter.borrow_mut() = Some(emitter);
        cx.mount(crate::core::composition::widget(Label::new("Command owner"))).unwrap();
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        if self.forward.get() {
            let reduce = &mut self.reduce;
            let settlement = self.commands.settle(cx, |work, cx| reduce(work, cx)).unwrap();
            self.settlements.borrow_mut().push(settlement);
        }
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

fn command_screen<C: 'static>(
    commands: LocalCommands<C>,
    reduce: impl FnMut(LocalCommandWork<C>, &mut ScreenContext<'_>) -> LocalCommandProjection + 'static,
) -> (CommandScreen<C>, Rc<RefCell<Option<LocalCommandEmitter<C>>>>, Rc<RefCell<Vec<LocalCommandSettlement>>>) {
    let emitter = Rc::new(RefCell::new(None));
    let settlements = Rc::new(RefCell::new(Vec::new()));

    (
        CommandScreen {
            commands,
            emitter: emitter.clone(),
            forward: Rc::new(Cell::new(true)),
            reduce: Box::new(reduce),
            settlements: settlements.clone(),
        },
        emitter,
        settlements,
    )
}

#[test]
fn admitted_prefix_has_one_window_budget_and_freezes_peer_emission_before_reducers() {
    struct Pair {
        commands: [LocalCommands<u8>; 2],
        emitters: Rc<RefCell<Vec<LocalCommandEmitter<u8>>>>,
        counts:   Rc<Cell<[usize; 2]>>,
    }
    impl Screen for Pair {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            for commands in &mut self.commands {
                self.emitters.borrow_mut().push(cx.bind_local_commands(commands).unwrap());
            }
            cx.mount(crate::core::composition::widget(Label::new("Two ordinary participants"))).unwrap();
        }

        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            for index in 0..2 {
                let counts = &self.counts;
                let peer = self.emitters.borrow()[1].clone();
                self.commands[index]
                    .settle(cx, |work, _| {
                        if let LocalCommandWork::Command(_) = work {
                            let mut next = counts.get();
                            next[index] += 1;
                            counts.set(next);
                            if index == 0 && next[0] == 1 {
                                peer.try_emit(9).unwrap();
                            }
                        }

                        LocalCommandProjection::Complete
                    })
                    .unwrap();
            }
        }

        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }
    let emitters = Rc::new(RefCell::new(Vec::new()));
    let counts = Rc::new(Cell::new([0, 0]));
    let mut f = Fixture::with_screen(
        Box::new(Pair {
            commands: [LocalCommands::new(), LocalCommands::new()],
            emitters: emitters.clone(),
            counts:   counts.clone(),
        }),
        Rc::default(),
    );
    emitters.borrow()[0].try_emit(1).unwrap();
    {
        let _attempt = f.app.context.local_commands.attempt();
        f.checkpoint();
        assert_eq!(counts.get(), [1, 0], "a newly emitted peer command was outside this frozen checkpoint");
        f.checkpoint();
        assert_eq!(counts.get(), [1, 1], "a later lawful checkpoint may receive that command");
    }
    for emitter in emitters.borrow().iter() {
        for _ in 0..100 {
            emitter.try_emit(1).unwrap();
        }
    }
    {
        let _attempt = f.app.context.local_commands.attempt();
        f.checkpoint();
        assert_eq!(counts.get(), [33, 33], "one shared 64-item allocation");
        f.checkpoint();
        assert_eq!(counts.get(), [33, 33], "another checkpoint cannot reset the attempt budget");
    }
    f.frame();
    assert_eq!(counts.get(), [65, 65]);
    f.frame();
    f.frame();
    assert_eq!(counts.get(), [101, 101]);
    assert!(!f.app.has_pending_local_commands());
}

#[test]
fn callback_overload_reports_refusal_and_direct_owned_payload_is_returned() {
    struct Payload {
        data: Vec<u8>,
        cost: Option<usize>,
    }
    let consumed = Rc::new(Cell::new(0));
    let count = consumed.clone();
    let limits = LocalCommandLimits::new(2, 64, 80, 64).unwrap();
    let (screen, emitter, settlements) = command_screen(LocalCommands::with_payload_cost(limits, |payload: &Payload| payload.cost), move |work, _| {
        if let LocalCommandWork::Command(payload) = work {
            assert_eq!(payload.data, [3]);
            count.set(count.get() + 1);
        }

        LocalCommandProjection::Complete
    });
    let mut f = Fixture::with_screen(Box::new(screen), Rc::default());
    let emit = emitter.borrow().as_ref().unwrap().clone();
    let size = std::mem::size_of::<Payload>();
    assert!(size <= 64);
    let unavailable = emit.try_emit(Payload { data: vec![1], cost: None }).err().unwrap();
    assert_eq!(unavailable.reason, LocalCommandRefusal::PayloadCostUnavailable);
    assert_eq!(unavailable.command.data, [1]);
    assert_eq!(
        emit.try_emit(Payload {
            data: vec![1],
            cost: Some(usize::MAX),
        })
        .err()
        .unwrap()
        .reason,
        LocalCommandRefusal::PayloadCostOverflow
    );
    assert_eq!(emit.try_emit(Payload { data: vec![1], cost: Some(65) }).err().unwrap().reason, LocalCommandRefusal::PayloadLimit);
    emit.try_emit(Payload {
        data: vec![3],
        cost: Some(48 - size),
    })
    .unwrap();
    let full = emit
        .try_emit(Payload {
            data: vec![2],
            cost: Some(48 - size),
        })
        .err()
        .unwrap();
    assert_eq!(full.reason, LocalCommandRefusal::QueuedResourceLimit);
    assert_eq!(full.command.data, [2]);
    emit.emit(Payload {
        data: vec![2],
        cost: Some(48 - size),
    });
    f.frame();
    assert_eq!(consumed.get(), 1);
    let reports = settlements.borrow();
    assert_eq!(reports[0].report.refused(LocalCommandRefusal::QueuedResourceLimit), LocalCommandCount::Exact(2));
    assert!(reports[0].report.has_failures());
    assert!(reports.iter().skip(1).all(|settlement| settlement.report.is_empty()));
}

#[test]
fn mount_retirement_and_entry_loss_refuse_original_emitters_without_successor_rebinding() {
    struct Remount {
        commands:   LocalCommands<u8>,
        emitters:   Rc<RefCell<Vec<LocalCommandEmitter<u8>>>>,
        delivered:  Rc<Cell<usize>>,
        reports:    Rc<RefCell<Vec<LocalCommandSettlement>>>,
        generation: u8,
    }
    impl Screen for Remount {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            for old in self.emitters.borrow().iter() {
                assert_eq!(old.try_emit(99).err().unwrap().reason, LocalCommandRefusal::Retired);
            }
            self.generation += 1;
            let fresh = cx.bind_local_commands(&mut self.commands).unwrap();
            assert_eq!(fresh.try_emit(self.generation).unwrap(), LocalCommandAdmission::Queued);
            assert!(!cx.app.local_commands.has_work(None), "accepted pending construction cannot execute yet");
            cx.mount(crate::core::composition::widget(Label::new(format!("Mount {}", self.generation))))
                .unwrap();
            assert_eq!(fresh.try_emit(0).unwrap(), LocalCommandAdmission::Queued);
            assert!(!cx.app.local_commands.has_work(None), "insertion is not final until the actual owner delta is checked");
            self.emitters.borrow_mut().push(fresh);
        }

        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            let count = &self.delivered;
            let settled = self
                .commands
                .settle(cx, |work, _| {
                    if let LocalCommandWork::Command(value) = work {
                        count.set(count.get() + usize::from(value));
                    }

                    LocalCommandProjection::Complete
                })
                .unwrap();
            self.reports.borrow_mut().push(settled);
        }

        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }
    let delivered = Rc::new(Cell::new(0));
    let emitters = Rc::new(RefCell::new(Vec::new()));
    let reports = Rc::new(RefCell::new(Vec::new()));
    let mut f = Fixture::with_screen(
        Box::new(Remount {
            commands:   LocalCommands::new(),
            emitters:   emitters.clone(),
            delivered:  delivered.clone(),
            reports:    reports.clone(),
            generation: 0,
        }),
        Rc::default(),
    );
    let old = emitters.borrow()[0].clone();
    f.frame();
    assert_eq!(delivered.get(), 1);
    old.try_emit(9).unwrap();
    f.app.screens.mark_top_rebuild();
    f.app.rebuild_active_view(&mut f.tree);
    let fresh = emitters.borrow()[1].clone();
    assert!(f.app.has_pending_local_commands());
    assert_eq!(old.try_emit(99).err().unwrap().reason, LocalCommandRefusal::Retired);
    f.frame();
    assert_eq!(delivered.get(), 3, "mount-two work was accepted before finalization; old queued nine was cancelled");
    assert!(reports.borrow().iter().any(|settled| settled.report.cancelled() == LocalCommandCount::Exact(1)));
    f.tree.remove_node(f.app.base_screen_node.unwrap());
    assert_eq!(fresh.try_emit(99).err().unwrap().reason, LocalCommandRefusal::Retired);
    f.app.pop_screen();
    assert_eq!(fresh.try_emit(99).err().unwrap().reason, LocalCommandRefusal::Retired);
}

#[test]
fn covered_modal_suspends_work_and_missing_forwarding_blocks_without_continuation_spin() {
    let counts = Rc::new(Cell::new(0));
    let count = counts.clone();
    let (screen, emitter, _) = command_screen(LocalCommands::<u8>::new(), move |work, _| {
        if matches!(work, LocalCommandWork::Command(_)) {
            count.set(count.get() + 1);
        }

        LocalCommandProjection::Complete
    });
    let forward = screen.forward.clone();
    let mut f = Fixture::with_screen(
        Box::new(PublicScreen {
            ordinary: ordinary::LocalCommandsScreen::default(),
            observed: Rc::default(),
        }),
        Rc::default(),
    );
    f.app.open_modal(Box::new(screen));
    f.app.rebuild_active_view(&mut f.tree);
    let emit = emitter.borrow().as_ref().unwrap().clone();
    emit.try_emit(1).unwrap();
    let (cover, _, _) = command_screen(LocalCommands::<u8>::new(), |_, _| LocalCommandProjection::Complete);
    f.app.open_modal(Box::new(cover));
    f.app.rebuild_active_view(&mut f.tree);
    assert_eq!(emit.try_emit(2).err().unwrap().reason, LocalCommandRefusal::Suspended);
    f.frame();
    assert_eq!(counts.get(), 0);
    assert!(!f.app.has_pending_local_commands());
    f.app.close_modal();
    forward.set(false);
    f.frame();
    assert_eq!(counts.get(), 0);
    assert!(!f.app.has_pending_local_commands(), "omitted forwarding cannot busy-spin the pacer");
    assert_eq!(emit.try_emit(3).err().unwrap().reason, LocalCommandRefusal::CheckpointBlocked);
    forward.set(true);
    f.click_point(Point::new(5.0, 5.0));
    f.frame();
    assert_eq!(counts.get(), 1, "actual reveal/recovery settles the original scope");
}

#[test]
fn one_inflight_command_releases_capacity_and_reentrant_work_waits_for_the_next_cutoff() {
    let emitter_slot = Rc::new(RefCell::new(None::<LocalCommandEmitter<u8>>));
    let producer = emitter_slot.clone();
    let delivered = Rc::new(Cell::new(0));
    let count = delivered.clone();
    let limits = LocalCommandLimits::new(1, 1, 1, 1).unwrap();
    let (screen, emitter, settlements) = command_screen(LocalCommands::with_limits(limits), move |work, _| {
        if let LocalCommandWork::Command(value) = work {
            count.set(count.get() + 1);
            if value == 1 {
                producer.borrow().as_ref().unwrap().try_emit(2).unwrap();
            }
        }

        LocalCommandProjection::Complete
    });
    let mut f = Fixture::with_screen(Box::new(screen), Rc::default());
    let emit = emitter.borrow().as_ref().unwrap().clone();
    *emitter_slot.borrow_mut() = Some(emit.clone());
    emit.try_emit(1).unwrap();
    assert_eq!(emit.try_emit(9).err().unwrap().reason, LocalCommandRefusal::ItemLimit);
    emit.emit(9);
    {
        let _attempt = f.app.context.local_commands.attempt();
        f.checkpoint();
        assert_eq!(delivered.get(), 1);
        assert_eq!(settlements.borrow().last().unwrap().state, LocalCommandSettlementState::Pending);
        assert_eq!(settlements.borrow().last().unwrap().report.refused(LocalCommandRefusal::ItemLimit), LocalCommandCount::Exact(2));
        f.checkpoint();
        assert_eq!(delivered.get(), 2);
    }
    assert!(!f.app.has_pending_local_commands());
}

#[test]
fn independent_counter_readout_refusal_keeps_routed_input_and_recovers_the_latest_count() {
    let mut f = Fixture::new();
    let (buttons, labels, field) = {
        let observed = f.observed.borrow();
        (observed.buttons.clone(), observed.labels.clone(), observed.field.clone().unwrap())
    };
    let increment = f.tree.resolve_widget(&buttons[0]).unwrap();
    let peer = f.tree.resolve_widget(&buttons[2]).unwrap();
    let input = f.tree.resolve_widget(&field).unwrap();
    let removed = f.tree.resolve_widget(&labels[0]).unwrap();
    let parent = f.tree.parent(removed).unwrap();
    f.tree.remove_node(removed);
    assert!(!f.domains.primary_state().focus_manager.navigation_cue_dismissed(&f.tree));

    f.click(&buttons[0]);
    f.click(&buttons[2]);
    f.escape();
    f.frame();

    assert_eq!(f.observed.borrow().counts, [1, 1]);
    let focus = &f.domains.primary_state().focus_manager;
    assert_eq!(focus.focused(), f.tree.widget_id_for_node(peer));
    assert!(focus.navigation_cue_dismissed(&f.tree), "Escape down reached the existing focus-cue owner");
    assert_eq!(f.observed.borrow().escapes, [KeyState::Up], "Escape up reached the Screen");
    assert_eq!(f.tree.read_widget(&labels[1], |label| label.text.clone()).unwrap(), "Second counter: 1");
    assert_eq!(f.app.local_command_input_fence(), local_commands::InputFence::Ready);
    assert!(f.fused.is_empty());
    assert!(!f.app.has_pending_local_commands());
    assert!(!f.domains.primary_state().pointer_capture_manager.is_any_captured());

    f.click(&buttons[0]);
    f.frame();
    assert_eq!(f.observed.borrow().counts, [2, 1]);
    assert!(!f.app.has_pending_local_commands());
    assert!(!f.domains.primary_state().focus_manager.navigation_cue_dismissed(&f.tree));

    let slot = f.tree.add_child(parent, Box::new(Label::new("stale readout")), None, 0);
    let current = f.tree.widget_handle::<Label>(slot).unwrap();
    f.observed.borrow_mut().next_counter_readout = Some(current.clone());
    f.checkpoint();
    assert_eq!(f.tree.read_widget(&current, |label| label.text.clone()).unwrap(), "stale readout");
    assert!(!f.app.has_pending_local_commands());

    f.escape();
    f.frame();
    assert_eq!(f.observed.borrow().counts, [2, 1]);
    let focus = &f.domains.primary_state().focus_manager;
    assert_eq!(focus.focused(), f.tree.widget_id_for_node(increment));
    assert!(focus.navigation_cue_dismissed(&f.tree));
    assert_eq!(f.observed.borrow().escapes, [KeyState::Up, KeyState::Up]);
    assert_eq!(f.tree.read_widget(&current, |label| label.text.clone()).unwrap(), "First counter: 2");
    assert_eq!(f.tree.read_widget(&labels[1], |label| label.text.clone()).unwrap(), "Second counter: 1");
    assert!(f.tree.resolve_widget(&labels[0]).is_err());
    assert_eq!(f.tree.resolve_widget(&current).unwrap(), slot);
    assert_eq!(f.tree.resolve_widget(&buttons[0]).unwrap(), increment);
    assert_eq!(f.tree.resolve_widget(&field).unwrap(), input);
    assert!(f.fused.is_empty());
    assert!(!f.app.has_pending_local_commands());
}

#[test]
fn actual_retained_projection_refusal_cancels_the_dependent_tail_but_not_top_modal_input() {
    let mut f = Fixture::new();
    f.escape();
    f.frame();
    let escape_pair = [KeyState::Down, KeyState::Up];
    assert_eq!(f.observed.borrow().escapes, escape_pair, "unblocked ordinary Escape reaches the actual Screen path");
    let buttons = f.observed.borrow().buttons.clone();
    let field = f.observed.borrow().field.clone().unwrap();
    let readout = f.observed.borrow().editor_readout.clone().unwrap();
    let center = f.center(&field);
    f.click_point(center);
    f.frame();
    f.text("ab");
    f.frame();
    assert_eq!(f.observed.borrow().draft, "ab");
    assert_eq!(f.tree.read_widget(&readout, |label| label.text.clone()).unwrap(), "Draft: ab\nSubmitted: ");

    // Keep the mounted editor and binder. Make only its checked replacement refuse.
    let mut wrong_tree = WidgetTree::new();
    let wrong = wrong_tree.create_root(Box::new(TextField::new().with_text("Other tree")), None, 0);
    f.observed.borrow_mut().next_editor_field = Some(wrong_tree.widget_handle(wrong).unwrap());

    f.click(&buttons[5]);
    f.click(&buttons[0]);
    f.click_point(center);
    f.text("cancelled");
    f.escape();
    f.frame();

    assert_eq!(f.observed.borrow().counts, [0, 0]);
    assert!(f.observed.borrow().draft.is_empty(), "Clear reduced before its required replacement refused");
    assert_eq!(f.tree.read_widget(&field, |field| field.text().to_owned()).unwrap(), "ab");
    assert_eq!(f.tree.read_widget(&readout, |label| label.text.clone()).unwrap(), "Draft: ab\nSubmitted: ");
    assert!(f.fused.is_empty(), "refused dependent input is cancelled, not stored for replay");
    assert_eq!(f.app.local_command_input_fence(), local_commands::InputFence::ProjectionRefused);
    assert!(!f.app.has_pending_local_commands(), "projection refusal alone cannot drive continuation");
    assert!(!f.domains.primary_state().pointer_capture_manager.is_any_captured());
    assert_eq!(f.observed.borrow().escapes, escape_pair, "the refused tail cannot introduce an Escape shortcut");
    f.escape();
    f.frame();
    assert_eq!(f.observed.borrow().escapes, escape_pair, "fresh ordinary Escape still cannot cross a refused projection");

    let modal = Rc::new(RefCell::new(Observed::default()));
    f.app.open_modal(Box::new(PublicScreen {
        ordinary: ordinary::LocalCommandsScreen::default(),
        observed: modal.clone(),
    }));
    f.app.rebuild_active_view(&mut f.tree);
    f.paint();
    let current = modal.borrow().buttons[0].clone();
    f.click(&current);
    f.frame();
    assert_eq!(modal.borrow().counts, [1, 0]);
    assert_eq!(f.observed.borrow().counts, [0, 0], "modal input must not run the cancelled base command");
    assert_eq!(f.tree.read_widget(&field, |field| field.text().to_owned()).unwrap(), "ab");

    assert!(f.app.close_modal());
    f.app.rebuild_active_view(&mut f.tree);
    f.observed.borrow_mut().next_editor_field = Some(field.clone());
    f.checkpoint();
    assert_eq!(f.app.local_command_input_fence(), local_commands::InputFence::ProjectionRefused);

    f.escape();
    f.frame();
    assert_eq!(f.app.local_command_input_fence(), local_commands::InputFence::Ready);
    assert_eq!(f.observed.borrow().escapes, [KeyState::Down, KeyState::Up, KeyState::Down, KeyState::Up]);
    assert_eq!(f.observed.borrow().counts, [0, 0]);
    assert!(f.observed.borrow().draft.is_empty());
    assert_eq!(f.tree.read_widget(&field, |field| field.text().to_owned()).unwrap(), "");
    assert_eq!(f.tree.read_widget(&readout, |label| label.text.clone()).unwrap(), "Draft: \nSubmitted: \nEditor view unavailable");
    assert!(f.fused.is_empty());
    assert!(!f.app.has_pending_local_commands());

    use crate::{
        core::{
            event::{Event, EventPhase, GestureKind, PointerEventKind},
            layout::LayoutResult,
            relative_pointer::{CursorRestorePolicy, PointerMotionPolicy, RelativePointerNormalizationEpoch, RelativePointerTerminalOutcome},
            relative_pointer_authority::RelativePointerLeaseAuthority,
            widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        },
        platform::relative_pointer::{RelativePointerPlatform, RelativePointerPlatformError, RelativePointerPlatformSupport},
        utils::id::WidgetInternalId,
    };

    struct Platform(Rc<Cell<usize>>);
    impl RelativePointerPlatform for Platform {
        fn support(&self, _: WindowId) -> RelativePointerPlatformSupport {
            RelativePointerPlatformSupport::Supported {
                normalization_epoch: RelativePointerNormalizationEpoch::new(1).unwrap(),
                restore_down_anchor: true,
            }
        }
        fn acquire(&mut self, _: WindowId) -> Result<(), RelativePointerPlatformError> {
            Ok(())
        }
        fn release(&mut self, _: WindowId) -> Result<(), RelativePointerPlatformError> {
            self.0.set(self.0.get() + 1);

            Ok(())
        }
        fn hide_cursor(&mut self, _: WindowId) -> Result<(), RelativePointerPlatformError> {
            Ok(())
        }
        fn show_cursor(&mut self, _: WindowId) -> Result<(), RelativePointerPlatformError> {
            Ok(())
        }
        fn restore_cursor(&mut self, _: WindowId, _: Point) -> Result<(), RelativePointerPlatformError> {
            Ok(())
        }
    }

    struct RelativeOwner {
        id:        WidgetInternalId,
        terminals: Rc<RefCell<Vec<RelativePointerTerminalOutcome>>>,
        trace:     Rc<RefCell<Vec<String>>>,
    }
    impl WidgetDowncast for RelativeOwner {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }
    impl Widget for RelativeOwner {
        fn id(&self) -> WidgetInternalId {
            self.id
        }
        fn layout(&mut self, _: &mut LayoutContext, _: Constraints, _: &[NodeId]) -> LayoutResult {
            LayoutResult::fit(Size::new(100.0, 100.0))
        }
        fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}
        fn gesture_surface(&self) -> &'static [GestureKind] {
            &[GestureKind::Drag]
        }
        fn pointer_motion_policy(&self, _: GestureKind) -> PointerMotionPolicy {
            PointerMotionPolicy::RelativeLocked {
                restore: CursorRestorePolicy::DownAnchor,
            }
        }
        fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
            self.trace.borrow_mut().push(format!("{phase:?} {event:?}"));
            if phase == EventPhase::Target
                && matches!(event, Event::Pointer(pointer) if matches!(pointer.kind, PointerEventKind::Move | PointerEventKind::DragStart))
            {
                cx.request_gesture_commit();
            }

            false
        }
        fn on_relative_pointer_terminal(&mut self, _: &mut EventContext, _: GestureKind, outcome: RelativePointerTerminalOutcome) {
            self.terminals.borrow_mut().push(outcome);
        }
    }

    struct RelativeScreen {
        commands:  LocalCommands<()>,
        emitter:   Rc<RefCell<Option<LocalCommandEmitter<()>>>>,
        terminals: Rc<RefCell<Vec<RelativePointerTerminalOutcome>>>,
        trace:     Rc<RefCell<Vec<String>>>,
        ready:     Rc<Cell<bool>>,
        escapes:   Rc<Cell<usize>>,
        keys:      Rc<Cell<usize>>,
    }
    impl Screen for RelativeScreen {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            *self.emitter.borrow_mut() = Some(cx.bind_local_commands(&mut self.commands).unwrap());
            cx.mount(crate::core::composition::widget(RelativeOwner {
                id:        WidgetInternalId::new(),
                terminals: self.terminals.clone(),
                trace:     self.trace.clone(),
            }))
            .unwrap();
        }
        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            self.commands
                .settle(cx, |_, _| if self.ready.get() { LocalCommandProjection::Complete } else { LocalCommandProjection::Refused })
                .unwrap();
        }
        fn handle_input(&mut self, event: &FusedInputEvent, _: &mut ScreenContext<'_>) -> bool {
            if event.key_event().is_some() {
                self.keys.set(self.keys.get() + 1);
            }

            if matches!(event, FusedInputEvent::KeyDown { key_code: KeyCode::Escape, .. } | FusedInputEvent::KeyUp { key_code: KeyCode::Escape, .. }) {
                self.escapes.set(self.escapes.get() + 1);
            }

            false
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }

    let emitter = Rc::new(RefCell::new(None));
    let terminals = Rc::new(RefCell::new(Vec::new()));
    let trace = Rc::new(RefCell::new(Vec::new()));
    let ready = Rc::new(Cell::new(true));
    let escapes = Rc::new(Cell::new(0));
    let keys = Rc::new(Cell::new(0));
    let releases = Rc::new(Cell::new(0));
    let mut relative = Fixture::with_screen(
        Box::new(RelativeScreen {
            commands:  LocalCommands::new(),
            emitter:   emitter.clone(),
            terminals: terminals.clone(),
            trace:     trace.clone(),
            ready:     ready.clone(),
            escapes:   escapes.clone(),
            keys:      keys.clone(),
        }),
        Rc::default(),
    );
    relative.domains.primary_state_mut().relative_pointer_authority =
        Some(Box::new(RelativePointerLeaseAuthority::new(WindowId::PRIMARY, crate::core::event::InteractionDomainId::PRIMARY, Platform(releases.clone()))));
    let down = relative.tree.get_absolute_paint_rect(relative.app.base_screen_node.unwrap()).unwrap().center();
    let activate = |f: &mut Fixture, down: Point| {
        f.raw(RawInputEvent::PointerButton {
            window_id: WindowId::PRIMARY,
            time:      Instant::now(),
            device:    PointerDevice::Mouse,
            button:    PointerButton::Primary,
            state:     RawButtonState::Pressed,
            position:  down,
        });
        assert!(
            matches!(f.fused.last().unwrap().event(), FusedInputEvent::PointerDown { click_count: 1, .. }),
            "the relative witness needs a fresh press, not DoubleClick"
        );
        f.raw(RawInputEvent::PointerMoved {
            window_id: WindowId::PRIMARY,
            time:      Instant::now(),
            device:    PointerDevice::Mouse,
            position:  Point::new(down.x + 16.0, down.y),
            delta:     (16.0, 0.0),
        });
        f.frame();
        assert!(
            EventRouter::relative_ingress_gate(f.domains.primary_state()).is_some(),
            "actual relative routing: {:?}; target bounds: {:?}",
            trace.borrow(),
            f.tree.get_absolute_paint_rect(f.app.base_screen_node.unwrap())
        );
    };
    activate(&mut relative, down);

    {
        let _attempt = relative.app.context.local_commands.attempt();
        for _ in 0..65 {
            emitter.borrow().as_ref().unwrap().try_emit(()).unwrap();
        }

        for state in [KeyState::Down, KeyState::Up] {
            relative.raw(RawInputEvent::Key {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                key_code: KeyCode::Left,
                physical_key: PhysicalKeyCode::ArrowLeft,
                reservation: None,
                state,
                repeat: false,
                modifiers: Modifiers::default(),
            });
        }
        relative.escape();
        let original: Vec<_> = relative
            .fused
            .iter()
            .map(|input| {
                let key = input.event().key_event().unwrap();

                (key.key_code, key.is_down)
            })
            .collect();
        let gate = EventRouter::relative_ingress_gate(relative.domains.primary_state()).unwrap();
        relative.raw(RawInputEvent::RelativePointerMotion {
            lease_id:            gate.lease_id(),
            normalization_epoch: gate.normalization_epoch(),
            window_id:           gate.window_id(),
            pointer_id:          gate.pointer_id(),
            time:                Instant::now(),
            delta:               (1.0, 2.0),
        });

        // The real intake exhausts this window's budget before the leading key.
        // Relative-owner cancellation must not deliver any ordinary envelope.
        assert!(matches!(relative.drain_input(), AppInputDrain::LocalCommandsPending));
        assert_eq!(relative.app.local_command_input_fence(), local_commands::InputFence::BudgetPending);
        assert_eq!(escapes.get(), 0);
        assert_eq!(keys.get(), 0, "ordinary key intake stays fenced even when its relative cancellation runs");
        assert_eq!(releases.get(), 1);
        assert!(EventRouter::relative_ingress_gate(relative.domains.primary_state()).is_none());
        assert!(relative.fused.iter().all(|input| !input.is_replayed()));
        let preserved: Vec<_> = relative
            .fused
            .iter()
            .map(|input| {
                let key = input.event().key_event().unwrap();

                (key.key_code, key.is_down)
            })
            .collect();
        assert_eq!(original.len(), 4);
        assert_eq!(preserved, original);

        let mut buffered = Vec::new();
        relative.fusion.flush_with_gesture_sessions(&mut buffered);
        assert!(
            buffered
                .iter()
                .all(|input| !matches!(input.event(), FusedInputEvent::RelativePointerMotion { lease_id, .. } if *lease_id == gate.lease_id())),
            "cancelled relative ingress cannot survive the fenced suffix"
        );
    }

    relative.raw(RawInputEvent::PointerButton {
        window_id: WindowId::PRIMARY,
        time:      Instant::now(),
        device:    PointerDevice::Mouse,
        button:    PointerButton::Primary,
        state:     RawButtonState::Released,
        position:  down,
    });
    relative.frame();
    assert!(relative.fused.is_empty());
    let ordinary_escapes = escapes.get();
    activate(&mut relative, Point::new(down.x * 0.5, down.y * 0.5));
    ready.set(false);
    emitter.borrow().as_ref().unwrap().try_emit(()).unwrap();
    relative.escape();
    relative.frame();
    assert_eq!(terminals.borrow().len(), 2);
    assert!(terminals.borrow().iter().all(|terminal| matches!(
        terminal,
        RelativePointerTerminalOutcome::Cancelled {
            reason: RelativePointerCancellationReason::ExplicitSemanticCancel,
            ..
        }
    )));
    assert_eq!(releases.get(), 2);
    assert_eq!(escapes.get(), ordinary_escapes, "relative cancellation grants no ordinary Escape delivery");
    assert!(EventRouter::relative_ingress_gate(relative.domains.primary_state()).is_none());
    assert!(!relative.domains.primary_state().pointer_capture_manager.is_any_captured());

    ready.set(true);
    relative.raw(RawInputEvent::PointerButton {
        window_id: WindowId::PRIMARY,
        time:      Instant::now(),
        device:    PointerDevice::Mouse,
        button:    PointerButton::Primary,
        state:     RawButtonState::Released,
        position:  down,
    });
    relative.frame();
    activate(&mut relative, Point::new(down.x * 1.5, down.y * 0.5));

    {
        let _attempt = relative.app.context.local_commands.attempt();
        let keys_before_focus = keys.get();
        for _ in 0..65 {
            emitter.borrow().as_ref().unwrap().try_emit(()).unwrap();
        }

        for state in [KeyState::Down, KeyState::Up] {
            relative.raw(RawInputEvent::Key {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                key_code: KeyCode::Left,
                physical_key: PhysicalKeyCode::ArrowLeft,
                reservation: None,
                state,
                repeat: false,
                modifiers: Modifiers::default(),
            });
        }
        relative.raw(RawInputEvent::FocusChanged {
            window_id: WindowId::PRIMARY,
            time:      Instant::now(),
            focused:   false,
        });
        relative.escape();
        let original: Vec<_> = relative
            .fused
            .iter()
            .filter_map(|input| input.event().key_event())
            .map(|key| (key.key_code, key.is_down))
            .collect();

        // Focus loss must settle in the original intake before the later
        // Escape obtains facts; it is not an explicit relative-key cancel.
        assert!(matches!(relative.drain_input(), AppInputDrain::LocalCommandsPending));
        assert!(
            relative
                .fused
                .iter()
                .all(|input| !matches!(input.event(), FusedInputEvent::FocusChanged { .. })),
            "the focus envelope belongs to its existing owner, not the deferred ordinary keys"
        );
        assert_eq!(relative.app.local_command_input_fence(), local_commands::InputFence::BudgetPending);
        assert_eq!(relative.domains.active_window(), None);
        assert_eq!(escapes.get(), ordinary_escapes);
        assert_eq!(keys.get(), keys_before_focus, "focus cancellation must not dispatch any fenced ordinary key");
        assert_eq!(releases.get(), 3);
        assert_eq!(terminals.borrow().len(), 3);
        assert!(matches!(
            terminals.borrow().last(),
            Some(RelativePointerTerminalOutcome::Cancelled {
                reason: RelativePointerCancellationReason::FocusLost,
                ..
            })
        ));
        assert!(EventRouter::relative_ingress_gate(relative.domains.primary_state()).is_none());
        assert!(relative.fused.iter().all(|input| !input.is_replayed()));
        let preserved: Vec<_> = relative
            .fused
            .iter()
            .map(|input| {
                let key = input.event().key_event().unwrap();

                (key.key_code, key.is_down)
            })
            .collect();
        assert_eq!(original.len(), 4);
        assert_eq!(preserved, original, "only the original ordinary envelopes remain in their exact order");
    }

    relative.raw(RawInputEvent::FocusChanged {
        window_id: WindowId::PRIMARY,
        time:      Instant::now(),
        focused:   true,
    });
    relative.raw(RawInputEvent::PointerButton {
        window_id: WindowId::PRIMARY,
        time:      Instant::now(),
        device:    PointerDevice::Mouse,
        button:    PointerButton::Primary,
        state:     RawButtonState::Released,
        position:  down,
    });
    relative.frame();
    assert!(relative.fused.is_empty());
    activate(&mut relative, Point::new(down.x * 1.5, down.y * 1.5));
    ready.set(false);
    emitter.borrow().as_ref().unwrap().try_emit(()).unwrap();
    relative.raw(RawInputEvent::FocusChanged {
        window_id: WindowId::PRIMARY,
        time:      Instant::now(),
        focused:   false,
    });
    relative.escape();
    relative.frame();
    assert!(matches!(
        terminals.borrow().last(),
        Some(RelativePointerTerminalOutcome::Cancelled {
            reason: RelativePointerCancellationReason::FocusLost,
            ..
        })
    ));
    assert_eq!(releases.get(), 4);
    assert_eq!(relative.domains.active_window(), None, "the actual focus-loss owner still settles after the cancelled drag");
    assert_eq!(escapes.get(), ordinary_escapes);
    assert!(EventRouter::relative_ingress_gate(relative.domains.primary_state()).is_none());
}

#[test]
fn budget_exhaustion_preserves_genuine_qualified_input_instead_of_cancelling_it() {
    struct Backlog {
        commands:  LocalCommands<u8>,
        emitter:   Rc<RefCell<Option<LocalCommandEmitter<u8>>>>,
        delivered: Rc<Cell<usize>>,
        field:     Rc<RefCell<Option<WidgetHandle<TextField>>>>,
    }
    impl Screen for Backlog {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            *self.emitter.borrow_mut() = Some(cx.bind_local_commands(&mut self.commands).unwrap());
            *self.field.borrow_mut() = Some(cx.mount(crate::core::composition::widget(TextField::new()).capture()).unwrap());
        }
        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            self.commands
                .settle(cx, |work, _| {
                    if matches!(work, LocalCommandWork::Command(_)) {
                        self.delivered.set(self.delivered.get() + 1);
                    }

                    LocalCommandProjection::Complete
                })
                .unwrap();
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }
    let emitter = Rc::new(RefCell::new(None));
    let delivered = Rc::new(Cell::new(0));
    let field = Rc::new(RefCell::new(None));
    let mut f = Fixture::with_screen(
        Box::new(Backlog {
            commands:  LocalCommands::new(),
            emitter:   emitter.clone(),
            delivered: delivered.clone(),
            field:     field.clone(),
        }),
        Rc::default(),
    );
    let handle = field.borrow().as_ref().unwrap().clone();
    f.click_point(f.center(&handle));
    f.frame();
    for _ in 0..65 {
        emitter.borrow().as_ref().unwrap().try_emit(1).unwrap();
    }
    f.text("x");
    f.frame();
    assert_eq!(delivered.get(), 64);
    assert_eq!(f.tree.read_widget(&handle, |field| field.text().to_owned()).unwrap(), "");
    assert!(!f.fused.is_empty());
    f.frame();
    assert_eq!(delivered.get(), 65);
    assert_eq!(f.tree.read_widget(&handle, |field| field.text().to_owned()).unwrap(), "x");
    assert!(f.fused.is_empty());

    for _ in 0..65 {
        emitter.borrow().as_ref().unwrap().try_emit(1).unwrap();
    }
    let before_escape = f.domains.primary_state().keyboard_mode;
    f.escape();
    f.frame();
    assert_eq!(delivered.get(), 129);
    assert_eq!(f.fused.len(), 2);
    assert!(f.fused.iter().all(|input| !input.is_replayed()), "budget deferral has no terminal delivery guard");
    assert_eq!(f.domains.primary_state().keyboard_mode, before_escape, "budget deferral does not dispatch the ordinary key");
    f.frame();
    assert_eq!(delivered.get(), 130);
    assert!(f.fused.is_empty());
    assert!(EventRouter::physical_keyboard_capture_owner(&f.tree, f.domains.primary_state()).is_none());
    assert_eq!(f.tree.read_widget(&handle, |field| field.text().to_owned()).unwrap(), "x");
}

#[test]
fn subject_retarget_keeps_outer_screen_scroll_and_form_but_retires_all_old_callbacks() {
    use crate::{
        core::composition::{scroll_area, widget},
        model::form_binder::{FormBinder, ValueSlot, ValueWriter},
        widgets::flex::Flex,
    };
    #[derive(Default)]
    struct View {
        emitter:   Option<LocalCommandEmitter<()>>,
        writer:    Option<ValueWriter<String>>,
        field:     Option<WidgetHandle<TextField>>,
        submit:    Option<WidgetHandle<Button>>,
        retarget:  Option<WidgetHandle<Button>>,
        outer:     Vec<WidgetHandle<dyn crate::core::widget::Widget>>,
        submitted: Vec<(u8, String)>,
        leaves:    usize,
    }
    struct SubjectForm {
        commands:    LocalCommands<()>,
        binder:      FormBinder,
        value:       ValueSlot<String>,
        parent:      Option<WidgetHandle<Flex>>,
        descendants: Vec<WidgetHandle<dyn crate::core::widget::Widget>>,
        subject:     u8,
        draft:       String,
        view:        Rc<RefCell<View>>,
    }
    impl SubjectForm {
        fn mount_fields(&mut self, cx: &mut ScreenFrameContext<'_>) {
            let group = cx.mount(widget(Flex::column()).capture()).unwrap();
            let emitter = cx.bind_local_commands_to(&mut self.commands, &group).unwrap();
            let parent_node = cx.tree.resolve_widget(&group).unwrap();
            let mut fields = ScreenFrameContext {
                app: cx.app,
                tree: cx.tree,
                parent_node,
            };
            let writer = self.value.writer();
            let callback = writer.clone();
            let mut input = TextField::new().with_text(&self.draft);
            input.set_on_change(move |text| callback.set(text.to_owned()));
            let field = fields.mount(widget(input).capture()).unwrap();
            let submit = fields
                .mount(widget(Button::with_text("Submit subject").on_click(emitter.callback(()))).capture())
                .unwrap();
            self.descendants = vec![group.erase()];
            let mut view = self.view.borrow_mut();
            view.emitter = Some(emitter);
            view.writer = Some(writer);
            view.field = Some(field);
            view.submit = Some(submit);
        }

        fn flush(&mut self, cx: &mut ScreenContext<'_>) {
            let mut value = None;
            self.binder.bind(cx, |binding| value = binding.take(&self.value).unwrap());
            if let Some(value) = value {
                self.draft = value;
            }
            let subject = self.subject;
            let draft = &self.draft;
            let view = &self.view;
            self.commands
                .settle(cx, |work, _| {
                    if matches!(work, LocalCommandWork::Command(())) {
                        view.borrow_mut().submitted.push((subject, draft.clone()));
                    }

                    LocalCommandProjection::Complete
                })
                .unwrap();
        }

        fn retarget(&mut self, cx: &mut ScreenContext<'_>) -> LocalCommandProjection {
            let retired = self.commands.retire();
            assert_eq!(retired.cancelled, 0, "A was settled against A before retarget");
            let tree = cx.tree.as_deref_mut().unwrap();
            let descendants = std::mem::take(&mut self.descendants);
            for descendant in descendants {
                tree.remove_node(tree.resolve_widget(&descendant).unwrap());
            }
            self.subject = 1;
            self.draft = "B draft".into();
            self.binder = FormBinder::new();
            self.value = self.binder.slot();
            let parent_node = tree.resolve_widget(self.parent.as_ref().unwrap()).unwrap();
            let mut fields = ScreenFrameContext {
                app: cx.app,
                tree,
                parent_node,
            };
            self.mount_fields(&mut fields);

            LocalCommandProjection::Complete
        }
    }
    struct RetargetScreen {
        control: LocalCommands<()>,
        form:    SubjectForm,
    }
    impl Screen for RetargetScreen {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            let retarget = cx.bind_local_commands(&mut self.control).unwrap();
            let content = cx.mount(scroll_area(widget(Flex::column()).capture())).unwrap();
            let content_node = cx.tree.resolve_widget(&content).unwrap();
            let scroll = cx.tree.any_widget_handle(cx.tree.parent(content_node).unwrap()).unwrap();
            let mut children = ScreenFrameContext {
                app:         cx.app,
                tree:        cx.tree,
                parent_node: content_node,
            };
            let peer = children.mount(widget(Label::new("Unrelated peer")).capture()).unwrap();
            let button = children
                .mount(widget(Button::with_text("Open subject B").on_click(retarget.callback(()))).capture())
                .unwrap();
            let form = children.mount(widget(Flex::column()).capture()).unwrap();
            self.form.parent = Some(form.clone());
            let parent_node = children.tree.resolve_widget(&form).unwrap();
            self.form.mount_fields(&mut ScreenFrameContext {
                app: children.app,
                tree: children.tree,
                parent_node,
            });
            let mut view = self.form.view.borrow_mut();
            view.retarget = Some(button);
            view.outer = vec![scroll, content.erase(), form.erase(), peer.erase()];
        }

        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            self.form.flush(cx);
            self.control
                .settle(cx, |work, cx| match work {
                    LocalCommandWork::Command(()) => self.form.retarget(cx),
                    LocalCommandWork::ProjectOnly => LocalCommandProjection::Complete,
                })
                .unwrap();
        }
        fn on_leave(&mut self, _: &mut ScreenContext<'_>) {
            self.form.view.borrow_mut().leaves += 1;
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }
    let view = Rc::new(RefCell::new(View::default()));
    let binder = FormBinder::new();
    let value = binder.slot();
    let screen = RetargetScreen {
        control: LocalCommands::new(),
        form:    SubjectForm {
            commands: LocalCommands::new(),
            binder,
            value,
            parent: None,
            descendants: Vec::new(),
            subject: 0,
            draft: "A draft".into(),
            view: view.clone(),
        },
    };
    let mut f = Fixture::with_screen(Box::new(screen), Rc::default());
    let old = view.borrow().emitter.clone().unwrap();
    let old_writer = view.borrow().writer.clone().unwrap();
    let old_field = view.borrow().field.clone().unwrap();
    let old_button = view.borrow().submit.clone().unwrap();
    let outer = view.borrow().outer.clone();
    let root = f.app.base_screen_node;
    f.click(&old_button);
    f.click(&view.borrow().retarget.clone().unwrap());
    f.frame();
    assert_eq!(view.borrow().submitted, [(0, "A draft".into())]);
    assert_eq!(view.borrow().leaves, 0);
    assert_eq!(f.app.base_screen_node, root);
    for handle in outer {
        assert!(f.tree.resolve_widget(&handle).is_ok());
    }
    assert!(matches!(f.tree.resolve_widget(&old_field), Err(crate::core::widget_tree::WidgetAccessError::RetiredMount)));
    assert!(matches!(f.tree.resolve_widget(&old_button), Err(crate::core::widget_tree::WidgetAccessError::RetiredMount)));
    assert_eq!(old.try_emit(()).err().unwrap().reason, LocalCommandRefusal::Retired);
    old_writer.set("obsolete A value".into());
    let fresh = view.borrow().submit.clone().unwrap();
    f.click(&fresh);
    f.frame();
    assert_eq!(view.borrow().submitted, [(0, "A draft".into()), (1, "B draft".into())]);
    let field = view.borrow().field.clone().unwrap();
    assert_eq!(f.tree.read_widget(&field, |field| field.text().to_owned()).unwrap(), "B draft");
}

#[test]
fn actual_ui_thread_loop_continues_a_startup_backlog_without_native_waker_or_caret() {
    struct Burst {
        commands:     LocalCommands<u8>,
        emitter:      Option<LocalCommandEmitter<u8>>,
        count:        usize,
        last:         usize,
        observations: std::sync::mpsc::Sender<(usize, usize, bool)>,
        output:       Option<WidgetHandle<Label>>,
    }
    impl Screen for Burst {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            let emitter = cx.bind_local_commands(&mut self.commands).unwrap();
            self.output = Some(
                cx.mount(crate::core::composition::widget(Label::new("Logical continuation")).capture())
                    .unwrap(),
            );
            for _ in 0..150 {
                emitter.try_emit(1).unwrap();
            }
            self.emitter = Some(emitter);
        }
        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            let count = &mut self.count;
            let Some(producer) = self.emitter.as_ref() else {
                return;
            };
            let result = self
                .commands
                .settle(cx, |work, _| {
                    if let LocalCommandWork::Command(_) = work {
                        *count += 1;
                        if *count == 1 {
                            producer.try_emit(2).unwrap();
                        }
                    }

                    LocalCommandProjection::Complete
                })
                .unwrap();
            assert!(!result.report.has_failures());
        }
        fn update(&mut self, tree: &mut WidgetTree) {
            if self.count != self.last {
                let node = tree.resolve_widget(self.output.as_ref().unwrap()).unwrap();
                self.observations
                    .send((self.count, self.count - self.last, tree.node(node).unwrap().dirty_layout))
                    .unwrap();
                self.last = self.count;
            }
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }
    let (observations, received) = std::sync::mpsc::channel();
    let mut config = UiThreadConfig::new(Theme::light(), Box::new(FontManagerTextEngine::new_with_system_ui()), Constraints::tight(Size::new(300.0, 100.0)));
    config.initial_screen = Some(Box::new(move || {
        Box::new(Burst {
            commands: LocalCommands::new(),
            emitter: None,
            count: 0,
            last: 0,
            observations,
            output: None,
        })
    }));
    let (input, events) = std::sync::mpsc::channel();
    let scenes = SceneSwapchain::new();
    let thread = spawn_ui_thread(
        config,
        || {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);

            (tree, root)
        },
        events,
        scenes.clone(),
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
    let mut last = 0;
    while last != 151 {
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        let (count, delivered, dirty) = received.recv_timeout(remaining).unwrap();
        assert!(delivered <= 64);
        if last != 0 {
            assert!(!dirty, "logical backlog did not manufacture a layout effect");
        }
        assert!(count > last);
        last = count;
    }
    assert!(received.recv_timeout(std::time::Duration::from_millis(80)).is_err(), "finished logical work quiesces");
    assert!(scenes.latest().is_some());
    drop(input);
    thread.join().unwrap();
}

#[test]
fn local_command_projection_uses_the_registered_composite_transaction_and_refuses_its_child_as_anchor() {
    use crate::{
        core::composite_text_edit::CompositeEditOutcome,
        widgets::{combo_box::ComboBox, flex::Flex},
    };
    #[derive(Default)]
    struct State {
        combo:        Option<WidgetHandle<ComboBox>>,
        clear:        Option<WidgetHandle<Button>>,
        host:         Option<TreeWidgetId>,
        snapshot:     Option<String>,
        anchor_error: Option<LocalCommandBindError>,
    }
    struct CompositeScreen {
        commands: LocalCommands<()>,
        refused:  LocalCommands<()>,
        state:    Rc<RefCell<State>>,
    }
    impl Screen for CompositeScreen {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            let emitter = cx.bind_local_commands(&mut self.commands).unwrap();
            let root = cx.mount(crate::core::composition::widget(Flex::column()).capture()).unwrap();
            let parent_node = cx.tree.resolve_widget(&root).unwrap();
            let mut children = ScreenFrameContext {
                app: cx.app,
                tree: cx.tree,
                parent_node,
            };
            let mut combo = ComboBox::simple(vec!["Alpha".into(), "Beta".into()]);
            combo.set_input_text("ab".into()).unwrap();
            let combo = children.mount(crate::core::composition::widget(combo).capture()).unwrap();
            let clear = children
                .mount(crate::core::composition::widget(Button::with_text("Clear composite").on_click(emitter.callback(()))).capture())
                .unwrap();
            let host = children.tree.widget_id_for_node(children.tree.resolve_widget(&combo).unwrap()).unwrap();
            *self.state.borrow_mut() = State {
                combo:        Some(combo),
                clear:        Some(clear),
                host:         Some(host),
                snapshot:     None,
                anchor_error: None,
            };
        }
        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            let host = self.state.borrow().host.unwrap();
            // This private observation only constructs the hostile anchor; the
            // normal consuming operation below uses the public host transaction.
            let id = cx.with_composite_editors(|owner| owner.resolve(host)).unwrap().unwrap();
            let tree = cx.tree.as_deref().unwrap();
            let child = tree.widget_handle::<TextField>(tree.find_by_id(id.child).unwrap()).unwrap();
            self.state.borrow_mut().anchor_error = cx.bind_local_commands_to(&mut self.refused, &child).err();
            let state = &self.state;
            self.commands
                .settle(cx, |_, cx| {
                    let result = cx.with_composite_editors(|owner| {
                        let id = owner.resolve(host)?;
                        let outcome = owner.replace_text(&id, String::new()).outcome;
                        if !matches!(outcome, CompositeEditOutcome::Applied | CompositeEditOutcome::Unchanged) {
                            return Err(outcome);
                        }
                        state.borrow_mut().snapshot = Some(owner.snapshot(&id)?.text);

                        Ok(())
                    });

                    if matches!(result, Ok(Ok(()))) {
                        LocalCommandProjection::Complete
                    } else {
                        LocalCommandProjection::Refused
                    }
                })
                .unwrap();
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }
    let state = Rc::new(RefCell::new(State::default()));
    let mut f = Fixture::with_screen(
        Box::new(CompositeScreen {
            commands: LocalCommands::new(),
            refused:  LocalCommands::new(),
            state:    state.clone(),
        }),
        Rc::default(),
    );
    let clear = state.borrow().clear.clone().unwrap();
    f.click(&clear);
    f.frame();
    assert_eq!(state.borrow().snapshot.as_deref(), Some(""));
    assert_eq!(state.borrow().anchor_error, Some(LocalCommandBindError::Anchor(crate::core::widget_tree::WidgetAccessError::OwnerContextRequired)));
    let combo = state.borrow().combo.clone().unwrap();
    assert_eq!(f.tree.read_widget(&combo, |combo| combo.input_text().to_owned()).unwrap(), "");
}

#[test]
fn binding_uses_actual_owner_and_typed_anchor_and_absent_manual_context_refuses() {
    use crate::core::widget_tree::WidgetAccessError;
    let mut app = AppContext::new(Theme::light());
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
    let mut commands = LocalCommands::<u8>::new();
    {
        let mut frame = ScreenFrameContext {
            app:         &mut app,
            tree:        &mut tree,
            parent_node: root,
        };
        assert!(matches!(frame.bind_local_commands(&mut commands), Err(LocalCommandBindError::NoOwner)));
        let _layout = LayoutAuthorityGuard::enter();
        assert!(matches!(frame.bind_local_commands(&mut commands), Err(LocalCommandBindError::WrongPhase)));
    }
    let mut foreign = WidgetTree::new();
    let foreign_node = foreign.create_root(Box::new(Label::new("Foreign")), None, 0);
    let foreign_handle = foreign.widget_handle::<Label>(foreign_node).unwrap();
    struct BindScreen {
        commands: LocalCommands<u8>,
        anchor:   WidgetHandle<Label>,
        observed: Rc<RefCell<Option<LocalCommandBindError>>>,
    }
    impl Screen for BindScreen {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            *self.observed.borrow_mut() = cx.bind_local_commands_to(&mut self.commands, &self.anchor).err();
            cx.bind_local_commands(&mut self.commands).unwrap();
            assert!(matches!(cx.bind_local_commands(&mut self.commands), Err(LocalCommandBindError::AlreadyBound)));
            cx.mount(crate::core::composition::widget(Label::new("Actual owner"))).unwrap();
        }
        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            self.commands.settle(cx, |_, _| LocalCommandProjection::Complete).unwrap();
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }
    let observed = Rc::new(RefCell::new(None));
    let mut f = Fixture::with_screen(
        Box::new(BindScreen {
            commands,
            anchor: foreign_handle,
            observed: observed.clone(),
        }),
        Rc::default(),
    );
    assert_eq!(*observed.borrow(), Some(LocalCommandBindError::Anchor(WidgetAccessError::WrongTree)));
    let base = f.tree.widget_handle::<Label>(f.app.base_screen_node.unwrap()).unwrap();
    f.app.open_modal(Box::new(BindScreen {
        commands: LocalCommands::new(),
        anchor:   base,
        observed: observed.clone(),
    }));
    f.app.rebuild_active_view(&mut f.tree);
    assert_eq!(*observed.borrow(), Some(LocalCommandBindError::WrongOwner));
}

#[test]
fn projection_only_recovery_never_replays_commands_or_periodically_retries_a_block() {
    let delivered = Rc::new(Cell::new(0));
    let projected = Rc::new(Cell::new(0));
    let ready = Rc::new(Cell::new(false));
    let (d, p, r) = (delivered.clone(), projected.clone(), ready.clone());
    let (screen, emitter, settlements) = command_screen(LocalCommands::<u8>::new(), move |work, _| {
        match work {
            LocalCommandWork::Command(_) => d.set(d.get() + 1),
            LocalCommandWork::ProjectOnly => p.set(p.get() + 1),
        }

        if r.get() { LocalCommandProjection::Complete } else { LocalCommandProjection::Refused }
    });
    let mut f = Fixture::with_screen(Box::new(screen), Rc::default());
    let emit = emitter.borrow().as_ref().unwrap().clone();
    emit.try_emit(1).unwrap();
    emit.try_emit(2).unwrap();
    f.checkpoint();
    assert_eq!(delivered.get(), 1);
    assert_eq!(emit.try_emit(3).err().unwrap().reason, LocalCommandRefusal::CheckpointBlocked);
    assert!(!f.app.has_pending_local_commands());
    let before_idle = settlements.borrow().len();
    f.checkpoint();
    f.ticker.notify_reason(FrameReason::Animation);
    f.frame();
    f.frame();
    assert_eq!(projected.get(), 0, "idle traversal is not a projection retry signal");
    assert!(settlements.borrow().len() >= before_idle + 3, "ordinary nonlocal Screen settlement is not skipped");
    ready.set(true);
    f.click_point(Point::new(5.0, 5.0));
    f.frame();
    assert_eq!(projected.get(), 1);
    assert_eq!(delivered.get(), 2, "only the previously undelivered command runs after ProjectOnly");

    ready.set(false);
    emit.try_emit(4).unwrap();
    f.checkpoint();
    assert_eq!(delivered.get(), 3);
    assert_eq!(projected.get(), 1);
    let mut published = f.app.context.theme.clone();
    f.app.context.set_theme(published.clone());
    assert!(!f.app.context.publish_pending_theme(&mut published, &mut f.tree, f.root));
    f.checkpoint();
    assert_eq!(projected.get(), 1, "an equivalent theme request supplies no dependency recovery");
    ready.set(true);
    f.app.context.set_theme(Theme::dark());
    assert!(f.app.context.publish_pending_theme(&mut published, &mut f.tree, f.root));
    assert!(f.app.has_pending_local_commands(), "actual recovery retains one paced owner opportunity");
    f.checkpoint();
    assert_eq!(projected.get(), 2);
    assert!(!f.app.has_pending_local_commands());
    f.checkpoint();
    assert_eq!(projected.get(), 2, "the consumed recovery epoch is not another retry");
}

#[test]
fn settle_with_keeps_call_scoped_state_fifo_receipts_guards_and_projection_only_retry() {
    struct CallState<'a> {
        order:       &'a mut Vec<u8>,
        projections: &'a mut usize,
        ready:       bool,
    }

    impl CallState<'_> {
        fn reduce(&mut self, command: u8) {
            self.order.push(command);
        }

        fn project(&mut self, _: &mut ScreenContext<'_>) -> LocalCommandProjection {
            *self.projections += 1;

            if self.ready { LocalCommandProjection::Complete } else { LocalCommandProjection::Refused }
        }
    }

    #[derive(Default)]
    struct Observations {
        order:       Vec<u8>,
        projections: usize,
        settlements: Vec<LocalCommandSettlement>,
        error:       Option<LocalCommandSettleError>,
    }

    struct AdapterScreen {
        commands:    LocalCommands<u8>,
        order:       Vec<u8>,
        projections: usize,
        emitter:     Rc<RefCell<Option<LocalCommandEmitter<u8>>>>,
        observed:    Rc<RefCell<Observations>>,
        ready:       Rc<Cell<bool>>,
        bind:        bool,
    }

    impl Screen for AdapterScreen {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            if self.bind {
                *self.emitter.borrow_mut() = Some(cx.bind_local_commands(&mut self.commands).unwrap());
            }

            cx.mount(crate::core::composition::widget(Label::new("State adapter owner"))).unwrap();
        }

        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            // This state has borrowed fields and implements no framework or derived traits.
            let mut state = CallState {
                order:       &mut self.order,
                projections: &mut self.projections,
                ready:       self.ready.get(),
            };
            let first = self.commands.settle_with(cx, &mut state, CallState::reduce, CallState::project);
            let before_second = (state.order.len(), *state.projections);
            let second = self.commands.settle_with(cx, &mut state, CallState::reduce, CallState::project);
            assert_eq!((state.order.len(), *state.projections), before_second, "forwarding twice adds no callback");
            assert_eq!(first.err(), second.err());

            if let Ok(second) = second {
                assert_eq!(second.delivered, 0);
                assert!(second.report.is_empty());
            }

            let mut observed = self.observed.borrow_mut();
            observed.order.clone_from(&self.order);
            observed.projections = self.projections;
            observed.error = first.err();

            if let Ok(settlement) = first {
                observed.settlements.push(settlement);
            }
        }

        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }

    let unbound = Rc::new(RefCell::new(Observations::default()));
    let mut f = Fixture::with_screen(
        Box::new(AdapterScreen {
            commands:    LocalCommands::new(),
            order:       Vec::new(),
            projections: 0,
            emitter:     Rc::default(),
            observed:    unbound.clone(),
            ready:       Rc::new(Cell::new(true)),
            bind:        false,
        }),
        Rc::default(),
    );
    f.checkpoint();
    assert_eq!(unbound.borrow().error, Some(LocalCommandSettleError::NoSettlementOwner));
    assert!(unbound.borrow().order.is_empty());
    assert_eq!(unbound.borrow().projections, 0);

    let observed = Rc::new(RefCell::new(Observations::default()));
    let emitter = Rc::new(RefCell::new(None));
    let ready = Rc::new(Cell::new(false));
    let mut f = Fixture::with_screen(
        Box::new(AdapterScreen {
            commands:    LocalCommands::new(),
            order:       Vec::new(),
            projections: 0,
            emitter:     emitter.clone(),
            observed:    observed.clone(),
            ready:       ready.clone(),
            bind:        true,
        }),
        Rc::default(),
    );
    f.checkpoint();
    assert_eq!(observed.borrow().projections, 0, "an empty checkpoint adds no projection");

    let emit = emitter.borrow().as_ref().unwrap().clone();
    emit.try_emit(1).unwrap();
    emit.try_emit(2).unwrap();
    f.checkpoint();

    {
        let observed = observed.borrow();
        assert_eq!(observed.order, [1]);
        assert_eq!(observed.projections, 1);
        let receipt = observed.settlements.last().unwrap();
        assert_eq!(receipt.delivered, 1);
        assert_eq!(receipt.report.accepted(), LocalCommandCount::Exact(2));
        assert_eq!(receipt.report.delivered(), LocalCommandCount::Exact(1));
        assert_eq!(receipt.state, LocalCommandSettlementState::ProjectionRefused);
    }

    assert_eq!(emit.try_emit(3).err().unwrap().reason, LocalCommandRefusal::CheckpointBlocked);
    f.checkpoint();
    assert_eq!(observed.borrow().projections, 1, "an idle checkpoint does not retry");
    assert_eq!(
        observed
            .borrow()
            .settlements
            .last()
            .unwrap()
            .report
            .refused(LocalCommandRefusal::CheckpointBlocked),
        LocalCommandCount::Exact(1),
    );

    ready.set(true);
    f.click_point(Point::new(5.0, 5.0));
    f.frame();
    assert_eq!(observed.borrow().order, [1, 2], "ProjectOnly never reduces the first command again");
    assert_eq!(observed.borrow().projections, 3, "one retry plus the previously undelivered command");
    assert!(!f.app.has_pending_local_commands());

    f.checkpoint();
    let observed = observed.borrow();
    assert_eq!(observed.projections, 3, "an empty checkpoint must not project");
    assert!(observed.settlements.last().unwrap().report.is_empty(), "the previous report was consumed");
}

#[test]
fn nested_ordinary_screen_forwards_once_under_its_actual_containing_entry() {
    struct Nested {
        child: PublicScreen,
    }
    impl Screen for Nested {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            let root = cx
                .mount(crate::core::composition::widget(crate::widgets::flex::Flex::column()).capture())
                .unwrap();
            let parent_node = cx.tree.resolve_widget(&root).unwrap();
            self.child.mount(&mut ScreenFrameContext {
                app: cx.app,
                tree: cx.tree,
                parent_node,
            });
        }
        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            self.child.flush_pending_actions(cx);
        }
        fn update(&mut self, tree: &mut WidgetTree) {
            self.child.update(tree);
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }
    let observed = Rc::new(RefCell::new(Observed::default()));
    let mut f = Fixture::with_screen(
        Box::new(Nested {
            child: PublicScreen {
                ordinary: ordinary::LocalCommandsScreen::default(),
                observed: observed.clone(),
            },
        }),
        observed.clone(),
    );
    let button = observed.borrow().buttons[0].clone();
    f.click(&button);
    let updates = observed.borrow().updates;
    f.frame();
    assert_eq!(observed.borrow().counts, [1, 0]);
    assert_eq!(observed.borrow().updates, updates + 1);
}

#[test]
fn actual_window_compositions_have_independent_budgets_and_closing_retires_only_the_original_scope() {
    struct Opening {
        child:    Option<Box<dyn Screen>>,
        commands: CommandScreen<u8>,
    }
    impl Screen for Opening {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            self.commands.mount(cx);
        }
        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            self.commands.flush_pending_actions(cx);
            if let Some(child) = self.child.take() {
                cx.open_boxed_window(WindowOptions::new("Local child", 300, 180), child).unwrap();
            }
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }
    let counts = Rc::new(Cell::new([0usize; 2]));
    let a = counts.clone();
    let (primary, primary_emit, _) = command_screen(LocalCommands::<u8>::new(), move |work, _| {
        if matches!(work, LocalCommandWork::Command(_)) {
            let mut n = a.get();
            n[0] += 1;
            a.set(n);
        }

        LocalCommandProjection::Complete
    });
    let b = counts.clone();
    let (child, child_emit, _) = command_screen(LocalCommands::<u8>::new(), move |work, _| {
        if matches!(work, LocalCommandWork::Command(_)) {
            let mut n = b.get();
            n[1] += 1;
            b.set(n);
        }

        LocalCommandProjection::Complete
    });
    let mut tree = WidgetTree::new();
    let topology = tree.create_root(Box::new(window_views::WindowTopologyRoot::new()), None, 0);
    let primary_host = tree.add_child(topology, Box::new(ScreenHost::new()), None, 0);
    let mut context = AppContext::new(Theme::light());
    context.window_views.bind_native_primary();
    let mut app = AppRoot::new(context, primary_host);
    app.push_screen(Box::new(Opening {
        child:    Some(Box::new(child)),
        commands: primary,
    }));
    app.rebuild_active_view(&mut tree);
    app.flush_pending_actions_all(&mut tree);
    let request = app.context.window_views.opens.pop_front().unwrap();
    assert!(app.window_origin_is_live(&request.origin));
    let window = request.handle.window_id();
    let mut domains = InteractionDomains::new();
    let domain = domains.register_window(window);
    let life = app.context.window_views.lifecycle.clone();
    life.borrow_mut().register_window(window);
    life.borrow_mut().register_domain(domain);
    life.borrow_mut().activate_window(window);
    life.borrow_mut().activate_domain(domain);
    let host = tree.add_child(topology, Box::new(ScreenHost::new()), None, 0);
    app.add_window_composition(window, domain, host, &tree);
    app.with_window_composition(window, &mut tree, |root, tree| {
        root.push_screen(request.screen);
        root.rebuild_active_view(tree);
    })
    .unwrap();
    let primary_emit = primary_emit.borrow().as_ref().unwrap().clone();
    let child_emit = child_emit.borrow().as_ref().unwrap().clone();
    for _ in 0..100 {
        primary_emit.try_emit(1).unwrap();
        child_emit.try_emit(1).unwrap();
    }
    {
        let _attempt = app.context.local_commands.attempt();
        app.flush_pending_actions_all(&mut tree);
        app.with_window_composition(window, &mut tree, |root, tree| root.flush_pending_actions_all(tree))
            .unwrap();
    }
    assert_eq!(counts.get(), [64, 64]);
    life.borrow_mut().begin_window_teardown(window);
    assert_eq!(child_emit.try_emit(1).err().unwrap().reason, LocalCommandRefusal::Retired);
    {
        let _attempt = app.context.local_commands.attempt();
        app.flush_pending_actions_all(&mut tree);
    }
    assert_eq!(counts.get(), [100, 64]);
    assert!(!app.context.local_commands.has_work(None));
}

#[test]
fn retirement_marks_the_scope_before_dropping_owned_payloads_and_reports_later_observations_once() {
    struct Payload {
        reenter: Option<LocalCommandEmitter<Payload>>,
        dropped: Rc<Cell<usize>>,
    }
    impl Drop for Payload {
        fn drop(&mut self) {
            self.dropped.set(self.dropped.get() + 1);
            if let Some(emitter) = self.reenter.take() {
                let returned = emitter
                    .try_emit(Payload {
                        reenter: None,
                        dropped: self.dropped.clone(),
                    })
                    .err()
                    .unwrap();
                assert_eq!(returned.reason, LocalCommandRefusal::Retired);
            }
        }
    }
    struct Retiring {
        commands: LocalCommands<Payload>,
        emitter:  Rc<RefCell<Option<LocalCommandEmitter<Payload>>>>,
        report:   Rc<RefCell<Option<LocalCommandRetirement>>>,
    }
    impl Screen for Retiring {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            *self.emitter.borrow_mut() = Some(cx.bind_local_commands(&mut self.commands).unwrap());
            cx.mount(crate::core::composition::widget(Label::new("Retiring owner"))).unwrap();
        }
        fn flush_pending_actions(&mut self, _: &mut ScreenContext<'_>) {
            *self.report.borrow_mut() = Some(self.commands.retire());
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }
    let emitter = Rc::new(RefCell::new(None));
    let report = Rc::new(RefCell::new(None));
    let mut f = Fixture::with_screen(
        Box::new(Retiring {
            commands: LocalCommands::with_payload_cost(LocalCommandLimits::default(), |_| Some(64)),
            emitter:  emitter.clone(),
            report:   report.clone(),
        }),
        Rc::default(),
    );
    let emit = emitter.borrow().as_ref().unwrap().clone();
    let dropped = Rc::new(Cell::new(0));
    emit.try_emit(Payload {
        reenter: Some(emit.clone()),
        dropped: dropped.clone(),
    })
    .unwrap();
    f.checkpoint();
    assert_eq!(dropped.get(), 2);
    let first = report.borrow().as_ref().unwrap().clone();
    assert_eq!(first.cancelled, 1);
    assert_eq!(first.report.cancelled(), LocalCommandCount::Exact(1));
    assert_eq!(first.report.refused(LocalCommandRefusal::Retired), LocalCommandCount::Exact(1));
    emit.emit(Payload {
        reenter: None,
        dropped: dropped.clone(),
    });
    f.checkpoint();
    let second = report.borrow().as_ref().unwrap().clone();
    assert_eq!(second.cancelled, 0);
    assert_eq!(second.report.refused(LocalCommandRefusal::Retired), LocalCommandCount::Exact(1));
    f.checkpoint();
    assert!(report.borrow().as_ref().unwrap().report.is_empty());
}

#[test]
fn checked_command_projection_keeps_noop_paint_and_layout_effects_distinct_without_disturbing_editor_state() {
    #[derive(Clone, Copy)]
    enum Effect {
        Equal,
        Color,
        Text,
    }
    struct Effects {
        commands: LocalCommands<Effect>,
        emitter:  Rc<RefCell<Option<LocalCommandEmitter<Effect>>>>,
        observed: Rc<RefCell<Observed>>,
        output:   Option<WidgetHandle<Label>>,
    }
    impl Screen for Effects {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            use crate::core::composition::widget;
            let root = cx.mount(widget(crate::widgets::flex::Flex::column().with_spacing(12.0)).capture()).unwrap();
            *self.emitter.borrow_mut() = Some(cx.bind_local_commands_to(&mut self.commands, &root).unwrap());
            let parent_node = cx.tree.resolve_widget(&root).unwrap();
            let mut children = ScreenFrameContext {
                app: cx.app,
                tree: cx.tree,
                parent_node,
            };
            let output = children.mount(widget(Label::new("Current")).capture()).unwrap();
            let peer = children.mount(widget(Label::new("Unrelated peer")).capture()).unwrap();
            let field = children.mount(widget(TextField::new().with_text("draft")).capture()).unwrap();
            self.output = Some(output.clone());
            let mut observed = self.observed.borrow_mut();
            observed.labels = vec![output, peer];
            observed.field = Some(field);
        }

        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            let output = self.output.as_ref().unwrap();
            self.commands
                .settle(cx, |work, cx| {
                    let Some(tree) = cx.tree.as_deref_mut() else {
                        return LocalCommandProjection::Refused;
                    };
                    let result = match work {
                        LocalCommandWork::Command(Effect::Equal) => tree.set_label_text(output, "Current").map(|_| ()),
                        LocalCommandWork::Command(Effect::Color) => tree.update_widget(output, |label, effects| {
                            label.color = Some(Color::from_hex(0xB31A33));
                            effects.invalidate_paint();
                        }),
                        LocalCommandWork::Command(Effect::Text) => tree.set_label_text(output, "A genuinely longer retained readout").map(|_| ()),
                        LocalCommandWork::ProjectOnly => Ok(()),
                    };

                    match result {
                        Ok(()) => LocalCommandProjection::Complete,
                        Err(_) => LocalCommandProjection::Refused,
                    }
                })
                .unwrap();
        }

        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }
    fn contains_text(nodes: &[SceneNode], text: &str, color: Option<crate::core::scene::Color>) -> bool {
        nodes.iter().any(|node| match node {
            SceneNode::Text(value) => value.text == text && color.is_none_or(|color| value.color == color),
            SceneNode::Clip(value) => contains_text(&value.children, text, color),
            SceneNode::Layer(value) => contains_text(&value.children, text, color),
            SceneNode::RetainedFragment(value) => contains_text(&value.children, text, color),
            _ => false,
        })
    }
    let emitter = Rc::new(RefCell::new(None));
    let observed = Rc::new(RefCell::new(Observed::default()));
    let mut f = Fixture::with_screen(
        Box::new(Effects {
            commands: LocalCommands::new(),
            emitter:  emitter.clone(),
            observed: observed.clone(),
            output:   None,
        }),
        observed.clone(),
    );
    let emit = emitter.borrow().as_ref().unwrap().clone();
    let labels = observed.borrow().labels.clone();
    let field = observed.borrow().field.clone().unwrap();
    f.click_point(f.center(&field));
    f.frame();
    f.text("x");
    f.frame();
    let field_node = f.tree.resolve_widget(&field).unwrap();
    let field_owner = f.tree.widget_id_for_node(field_node).unwrap();
    let field_mount = f.tree.concrete_mount(field_owner).unwrap();
    let editor = f
        .tree
        .read_widget(&field, |field| (field.text().to_owned(), field.cursor_pos(), field.selection().anchor, field.selection().head))
        .unwrap();
    assert!(editor.0.contains('x'));
    assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(field_owner));
    let keyboard = f.domains.primary_state().keyboard_mode;
    let node = f.tree.resolve_widget(&labels[0]).unwrap();
    let owner = f.tree.widget_id_for_node(node).unwrap();
    let peer = f.tree.widget_id_for_node(f.tree.resolve_widget(&labels[1]).unwrap()).unwrap();
    let epoch = f.tree.node(node).unwrap().layout_epoch;
    let original = f.retained.local_fragment(owner).unwrap();
    let peer_fragment = f.retained.local_fragment(peer).unwrap();

    emit.try_emit(Effect::Equal).unwrap();
    f.checkpoint();
    f.paint();
    assert_eq!(f.tree.node(node).unwrap().layout_epoch, epoch);
    assert!(Arc::ptr_eq(&original, &f.retained.local_fragment(owner).unwrap()));

    emit.try_emit(Effect::Color).unwrap();
    f.checkpoint();
    f.paint();
    let colored = f.retained.local_fragment(owner).unwrap();
    assert!(!Arc::ptr_eq(&original, &colored));
    assert!(contains_text(&colored, "Current", Some(crate::core::scene::Color::from_hex(0xB31A33))));
    assert_eq!(f.tree.node(node).unwrap().layout_epoch, epoch);
    assert!(Arc::ptr_eq(&peer_fragment, &f.retained.local_fragment(peer).unwrap()));

    emit.try_emit(Effect::Text).unwrap();
    f.checkpoint();
    f.paint();
    assert!(f.tree.node(node).unwrap().layout_epoch > epoch);
    assert!(contains_text(&f.retained.local_fragment(owner).unwrap(), "A genuinely longer retained readout", None));
    assert_eq!(
        f.tree
            .read_widget(&field, |field| (field.text().to_owned(), field.cursor_pos(), field.selection().anchor, field.selection().head))
            .unwrap(),
        editor
    );
    assert_eq!(f.tree.concrete_mount(field_owner), Some(field_mount));
    assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(field_owner));
    assert_eq!(f.domains.primary_state().keyboard_mode, keyboard);
    assert!(!f.app.has_pending_local_commands());
}

#[path = "../../../examples/shipment_review.rs"]
mod shipment;

struct ShipmentWidgets {
    quantity:  WidgetHandle<TextField>,
    available: WidgetHandle<crate::widgets::readout::LabelValueReadout>,
    status:    WidgetHandle<Label>,
    back:      WidgetHandle<Button>,
    review:    WidgetHandle<Button>,
    reserve:   WidgetHandle<Button>,
}

fn mounted_shipment() -> (Fixture, ShipmentWidgets) {
    let f = Fixture::with_screen(Box::new(shipment::ShipmentScreen::new(8)), Rc::default());
    let children = f.tree.children(f.app.base_screen_node.unwrap());
    assert_eq!(children.len(), 6);
    let buttons = f.tree.children(children[4]);
    assert_eq!(buttons.len(), 3);
    let widgets = ShipmentWidgets {
        quantity:  f.tree.widget_handle(children[3]).unwrap(),
        available: f.tree.widget_handle(children[1]).unwrap(),
        status:    f.tree.widget_handle(children[5]).unwrap(),
        back:      f.tree.widget_handle(buttons[0]).unwrap(),
        review:    f.tree.widget_handle(buttons[1]).unwrap(),
        reserve:   f.tree.widget_handle(buttons[2]).unwrap(),
    };

    (f, widgets)
}

fn assert_shipment_view(f: &Fixture, form: &ShipmentWidgets, quantity: &str, available: &str, status: &str) {
    assert_eq!(f.tree.read_widget(&form.quantity, |field| field.text().to_owned()).unwrap(), quantity);
    assert_eq!(f.tree.read_widget(&form.available, |readout| readout.value().to_owned()).unwrap(), available);
    assert_eq!(f.tree.read_widget(&form.status, |label| label.text.clone()).unwrap(), status);
}

#[test]
fn shipment_review_reserves_once_and_back_keeps_field_and_stock() {
    let (mut f, form) = mounted_shipment();
    let mounts = [
        f.tree.resolve_widget(&form.quantity).unwrap(),
        f.tree.resolve_widget(&form.available).unwrap(),
        f.tree.resolve_widget(&form.status).unwrap(),
    ];
    f.click_point(f.center(&form.quantity));
    f.frame();

    // The edit and both commands enter the same routed input batch.
    f.text("3");
    f.click(&form.review);
    f.click(&form.reserve);
    f.frame();
    let receipt = "Reserved 3. 5 left. Back starts a new request.";
    assert_shipment_view(&f, &form, "3", "5", receipt);

    f.click(&form.reserve);
    f.frame();
    assert_shipment_view(&f, &form, "3", "5", receipt);

    f.click(&form.back);
    f.frame();
    assert_shipment_view(&f, &form, "3", "5", "Enter a quantity and choose Review.");

    f.frame();
    assert_shipment_view(&f, &form, "3", "5", "Enter a quantity and choose Review.");
    assert_eq!(f.tree.resolve_widget(&form.quantity), Ok(mounts[0]));
    assert_eq!(f.tree.resolve_widget(&form.available), Ok(mounts[1]));
    assert_eq!(f.tree.resolve_widget(&form.status), Ok(mounts[2]));
    assert!(!f.app.has_pending_local_commands());
}

#[test]
fn shipment_review_refuses_a_shortage_without_losing_the_draft() {
    let (mut f, form) = mounted_shipment();
    f.click_point(f.center(&form.quantity));
    f.frame();

    f.text("12");
    f.click(&form.review);
    f.click(&form.reserve);
    f.frame();

    assert_shipment_view(&f, &form, "12", "8", "Only 8 available. Edit the quantity and review again.");
    assert!(!f.app.has_pending_local_commands());
}

#[test]
fn shipment_review_edited_confirmation_requires_another_review() {
    let (mut f, form) = mounted_shipment();
    f.click_point(f.center(&form.quantity));
    f.frame();
    f.text("2");
    f.click(&form.review);
    f.frame();
    assert_shipment_view(&f, &form, "2", "8", "Quantity 2. Choose Reserve or go Back.");

    // Route the changed quantity and Reserve before another ordinary update.
    f.click_point(f.center(&form.quantity));
    for state in [KeyState::Down, KeyState::Up] {
        f.raw(RawInputEvent::Key {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            key_code: KeyCode::Backspace,
            physical_key: PhysicalKeyCode::Backspace,
            reservation: None,
            state,
            repeat: false,
            modifiers: Modifiers::default(),
        });
    }
    f.text("3");
    f.click(&form.reserve);
    f.frame();
    assert_shipment_view(&f, &form, "3", "8", "Review the current quantity before reserving.");

    f.click(&form.review);
    f.click(&form.reserve);
    f.frame();
    assert_shipment_view(&f, &form, "3", "5", "Reserved 3. 5 left. Back starts a new request.");
    assert!(!f.app.has_pending_local_commands());
}

#[path = "../../../examples/form_field.rs"]
mod title_form;

struct FormFieldWidgets {
    title:    WidgetHandle<TextField>,
    help:     WidgetHandle<crate::widgets::text_block::TextBlock>,
    feedback: WidgetHandle<crate::widgets::text_block::TextBlock>,
    save:     WidgetHandle<Button>,
}

fn mounted_form_field() -> (Fixture, FormFieldWidgets) {
    let f = Fixture::with_screen(Box::new(title_form::TitleScreen::new()), Rc::default());
    let children = f.tree.children(f.app.base_screen_node.unwrap());
    assert_eq!(children.len(), 2);
    let field = f.tree.children(children[0]);
    assert_eq!(field.len(), 4);
    let widgets = FormFieldWidgets {
        title:    f.tree.widget_handle(field[1]).unwrap(),
        help:     f.tree.widget_handle(field[2]).unwrap(),
        feedback: f.tree.widget_handle(field[3]).unwrap(),
        save:     f.tree.widget_handle(children[1]).unwrap(),
    };
    assert_eq!(f.tree.read_widget(&widgets.save, |button| button.text.clone()).unwrap().as_deref(), Some("Save"));

    (f, widgets)
}

#[test]
fn form_field_save_preserves_the_submitted_title_decision_in_one_batch() {
    let (mut f, form) = mounted_form_field();
    assert!(f.tree.read_widget(&form.help, |help| !help.text().is_empty()).unwrap());
    assert!(f.tree.read_widget(&form.title, |field| field.text().is_empty()).unwrap());
    assert!(f.tree.read_widget(&form.feedback, |message| message.text().is_empty()).unwrap());
    f.click_point(f.center(&form.title));
    f.frame();

    let title_node = f.tree.resolve_widget(&form.title).unwrap();
    let rect = f.tree.get_absolute_paint_rect(title_node).unwrap();
    let after_title = Point::new(rect.right() - 8.0, rect.center().y);

    f.text("ab");
    f.click(&form.save);
    f.click_point(after_title);
    f.text("c");
    f.frame();

    let title = f.tree.read_widget(&form.title, |field| field.text().to_owned()).unwrap();
    assert_eq!(title, "abc");
    let feedback = f.tree.read_widget(&form.feedback, |message| message.text().to_owned()).unwrap();
    assert!(!feedback.is_empty(), "Save of ab lost its diagnostic after the retained title became {title:?}");

    f.click(&form.save);
    f.frame();
    assert_eq!(f.tree.read_widget(&form.title, |field| field.text().to_owned()).unwrap(), "abc");
    assert!(f.tree.read_widget(&form.feedback, |message| message.text().is_empty()).unwrap());
    assert!(!f.app.has_pending_local_commands());
}

#[test]
fn form_field_save_keeps_padded_title_and_last_feedback_until_another_save() {
    let (mut f, form) = mounted_form_field();
    let title_node = f.tree.resolve_widget(&form.title).unwrap();
    let feedback_node = f.tree.resolve_widget(&form.feedback).unwrap();
    let title_text = |f: &Fixture| f.tree.read_widget(&form.title, |field| field.text().to_owned()).unwrap();
    let feedback = |f: &Fixture| {
        f.tree
            .read_widget(&form.feedback, |message| (message.text().to_owned(), message.text().as_ptr() as usize))
            .unwrap()
    };
    assert_eq!(f.tree.read_widget(&form.help, |help| help.text().to_owned()).unwrap(), "Use at least 3 characters.");
    f.click_point(f.center(&form.title));
    f.frame();

    f.text("  ab  ");
    f.click(&form.save);
    f.frame();
    assert_eq!(title_text(&f), "  ab  ");
    let invalid = feedback(&f);
    assert_eq!(invalid.0, "Enter at least 3 characters.");

    f.click(&form.save);
    f.frame();
    assert_eq!(title_text(&f), "  ab  ");
    assert_eq!(feedback(&f), invalid);

    let rect = f.tree.get_absolute_paint_rect(title_node).unwrap();
    f.click_point(Point::new(rect.right() - 8.0, rect.center().y));
    for _ in 0..2 {
        for state in [KeyState::Down, KeyState::Up] {
            f.raw(RawInputEvent::Key {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                key_code: KeyCode::Left,
                physical_key: PhysicalKeyCode::ArrowLeft,
                reservation: None,
                state,
                repeat: false,
                modifiers: Modifiers::default(),
            });
        }
    }
    f.text("c");
    f.frame();
    assert_eq!(title_text(&f), "  abc  ");
    assert_eq!(feedback(&f), invalid);

    f.click(&form.save);
    f.frame();
    assert_eq!(title_text(&f), "  abc  ");
    assert!(feedback(&f).0.is_empty());
    assert_eq!(f.tree.resolve_widget(&form.title), Ok(title_node));
    assert_eq!(f.tree.resolve_widget(&form.feedback), Ok(feedback_node));
    assert!(!f.app.has_pending_local_commands());
}

#[derive(Default)]
struct ReadoutProbe {
    emitter:         Option<LocalCommandEmitter<u8>>,
    output:          Option<WidgetHandle<Label>>,
    reduced:         Vec<u8>,
    projected:       Vec<u8>,
    changed:         Vec<bool>,
    errors:          Vec<WidgetAccessError>,
    settlements:     Vec<LocalCommandSettlement>,
    required:        bool,
    skip_forwarding: bool,
}

impl ReadoutProbe {
    fn project(&mut self, cx: &mut ScreenContext<'_>) -> LocalCommandProjection {
        let value = self.reduced.last().copied().unwrap_or(0);
        self.projected.push(value);
        let output = self.output.as_ref().unwrap();

        LocalCommandProjection::checked(
            cx,
            |tree| tree.set_label_text(output, value.to_string()).inspect(|changed| self.changed.push(*changed)),
            |error| self.errors.push(error),
        )
    }

    fn refuse_writes(&mut self) -> WidgetTree {
        let mut other = WidgetTree::new();
        let root = other.create_root(Box::new(Label::new("other tree")), None, 0);
        self.output = Some(other.widget_handle(root).unwrap());

        other
    }
}

struct ReadoutProbeScreen {
    commands: LocalCommands<u8>,
    probe:    Rc<RefCell<ReadoutProbe>>,
}

impl Screen for ReadoutProbeScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let output = cx
            .mount(flex(Flex::column(), build(|scope| scope.mount(widget(Label::new("0")).capture()))))
            .unwrap();
        let emitter = cx.bind_local_commands_to(&mut self.commands, &output).unwrap();
        let mut probe = self.probe.borrow_mut();
        probe.emitter = Some(emitter);
        probe.output = Some(output);
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let mut probe = self.probe.borrow_mut();
        if probe.skip_forwarding {
            return;
        }

        let reduce = |probe: &mut ReadoutProbe, command| probe.reduced.push(command);
        let result = if probe.required {
            self.commands.settle_with(cx, &mut *probe, reduce, ReadoutProbe::project)
        } else {
            self.commands.settle_readout_with(cx, &mut *probe, reduce, ReadoutProbe::project)
        };
        probe.settlements.push(result.unwrap());
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

fn readout_probe() -> (Fixture, Rc<RefCell<ReadoutProbe>>) {
    let probe = Rc::new(RefCell::new(ReadoutProbe::default()));
    let screen = ReadoutProbeScreen {
        commands: LocalCommands::new(),
        probe:    probe.clone(),
    };

    (Fixture::with_screen(Box::new(screen), Rc::default()), probe)
}

#[test]
fn readout_refusal_keeps_fifo_budget_and_recovers_latest_state_with_an_equal_write() {
    let (mut f, probe) = readout_probe();
    let (emit, output) = {
        let probe = probe.borrow();
        (probe.emitter.clone().unwrap(), probe.output.clone().unwrap())
    };
    let _wrong_tree = probe.borrow_mut().refuse_writes();

    {
        let _attempt = f.app.context.local_commands.attempt();
        for value in 1..=65 {
            assert_eq!(emit.try_emit(value).unwrap(), LocalCommandAdmission::Queued);
        }
        f.checkpoint();
        {
            let probe = probe.borrow();
            let cut: Vec<_> = (1..=64).collect();
            assert_eq!(probe.reduced, cut);
            assert_eq!(probe.projected, cut);
            let receipt = probe.settlements.last().unwrap();
            assert_eq!(receipt.delivered, 64);
            assert_eq!(receipt.report.accepted(), LocalCommandCount::Exact(65));
            assert_eq!(receipt.report.delivered(), LocalCommandCount::Exact(64));
            assert_eq!(receipt.state, LocalCommandSettlementState::ProjectionRefused);
        }
        assert!(f.app.has_pending_local_commands());
        assert_eq!(f.app.local_command_input_fence(), local_commands::InputFence::BudgetPending);

        assert_eq!(emit.try_emit(66).unwrap(), LocalCommandAdmission::Queued);
        f.checkpoint();
        let probe = probe.borrow();
        let receipt = probe.settlements.last().unwrap();
        assert_eq!(receipt.delivered, 0);
        assert_eq!(receipt.report.accepted(), LocalCommandCount::Exact(1));
        assert_eq!(receipt.report.delivered(), LocalCommandCount::Exact(0));
        assert_eq!(receipt.state, LocalCommandSettlementState::ProjectionRefused);
        assert_eq!(probe.projected.len(), 64, "another checkpoint cannot create permits or a retry");
    }

    // A genuine input offers a retry first. Its refusal cannot strand the remaining commands.
    let before = probe.borrow().settlements.len();
    f.escape();
    f.frame();
    {
        let probe = probe.borrow();
        assert_eq!(probe.reduced, (1..=66).collect::<Vec<_>>());
        assert_eq!(&probe.projected[64..], &[64, 65, 66]);
        let receipt = &probe.settlements[before];
        assert_eq!(receipt.delivered, 2);
        assert_eq!(receipt.report.accepted(), LocalCommandCount::Exact(0));
        assert_eq!(receipt.report.delivered(), LocalCommandCount::Exact(2));
        assert_eq!(receipt.state, LocalCommandSettlementState::ProjectionRefused);
        assert_eq!(probe.errors, vec![WidgetAccessError::WrongTree; 67]);
    }
    assert_eq!(f.app.local_command_input_fence(), local_commands::InputFence::Ready);
    assert!(!f.app.has_pending_local_commands());

    assert_eq!(f.tree.set_label_text(&output, "66"), Ok(true));
    probe.borrow_mut().output = Some(output.clone());
    f.checkpoint();
    f.ticker.notify_reason(FrameReason::Animation);
    f.frame();
    assert_eq!(probe.borrow().projected.len(), 67, "idle and animation supply no recovery");
    assert_eq!(probe.borrow().settlements.last().unwrap().state, LocalCommandSettlementState::ProjectionRefused);

    let before = probe.borrow().settlements.len();
    f.escape();
    f.frame();
    {
        let probe = probe.borrow();
        assert_eq!(probe.reduced, (1..=66).collect::<Vec<_>>());
        assert_eq!(&probe.projected[64..], &[64, 65, 66, 66]);
        assert_eq!(probe.changed, [false], "a real equal write completes the latest readout");
        assert_eq!(probe.settlements[before].state, LocalCommandSettlementState::Complete);
        assert_eq!(probe.settlements[before].delivered, 0);
        assert!(probe.settlements[before].report.is_empty());
    }
    assert!(!f.app.has_pending_local_commands());

    // A newer command can also finish the readout without a separate recovery opportunity.
    let _wrong_tree = probe.borrow_mut().refuse_writes();
    emit.try_emit(67).unwrap();
    f.checkpoint();
    assert_eq!(probe.borrow().settlements.last().unwrap().state, LocalCommandSettlementState::ProjectionRefused);

    probe.borrow_mut().output = Some(output.clone());
    emit.try_emit(68).unwrap();
    f.checkpoint();
    assert_eq!(probe.borrow().settlements.last().unwrap().state, LocalCommandSettlementState::Complete);
    assert_eq!(f.tree.read_widget(&output, |label| label.text.clone()).unwrap(), "68");

    f.escape();
    f.frame();
    let probe = probe.borrow();
    assert_eq!(probe.reduced, (1..=68).collect::<Vec<_>>());
    assert_eq!(&probe.projected[68..], &[67, 68], "the older readout cannot be retried after a newer write");
    assert_eq!(probe.changed, [false, true]);
    assert!(!f.app.has_pending_local_commands());
}

#[test]
fn refused_readout_retry_cannot_demote_an_outstanding_required_checkpoint() {
    let (mut f, probe) = readout_probe();
    let (emit, output) = {
        let mut probe = probe.borrow_mut();
        probe.required = true;
        (probe.emitter.clone().unwrap(), probe.output.clone().unwrap())
    };
    let _wrong_tree = probe.borrow_mut().refuse_writes();
    emit.try_emit(1).unwrap();
    emit.try_emit(2).unwrap();
    f.checkpoint();
    assert_eq!(probe.borrow().reduced, [1]);
    assert_eq!(f.app.local_command_input_fence(), local_commands::InputFence::ProjectionRefused);

    probe.borrow_mut().required = false;
    f.escape();
    f.frame();
    assert_eq!(probe.borrow().projected, [1, 1]);
    assert_eq!(probe.borrow().reduced, [1]);
    assert_eq!(f.app.local_command_input_fence(), local_commands::InputFence::ProjectionRefused);
    assert_eq!(emit.try_emit(3).unwrap_err().reason, LocalCommandRefusal::CheckpointBlocked);
    assert!(!f.app.has_pending_local_commands());

    probe.borrow_mut().output = Some(output.clone());
    f.escape();
    f.frame();
    assert_eq!(probe.borrow().projected, [1, 1, 1, 2]);
    assert_eq!(probe.borrow().reduced, [1, 2]);
    assert_eq!(f.tree.read_widget(&output, |label| label.text.clone()).unwrap(), "2");
    assert_eq!(f.app.local_command_input_fence(), local_commands::InputFence::Ready);
    assert!(!f.app.has_pending_local_commands());
}

#[test]
fn stale_readout_does_not_excuse_missing_forwarding_or_outlive_its_anchor() {
    for skip_forwarding in [false, true] {
        let (mut f, probe) = readout_probe();
        let (emit, output) = {
            let probe = probe.borrow();
            (probe.emitter.clone().unwrap(), probe.output.clone().unwrap())
        };
        let _wrong_tree = probe.borrow_mut().refuse_writes();
        emit.try_emit(1).unwrap();
        f.checkpoint();
        assert_eq!(probe.borrow().settlements.last().unwrap().state, LocalCommandSettlementState::ProjectionRefused);

        emit.try_emit(2).unwrap();
        assert_eq!(f.app.local_command_input_fence(), local_commands::InputFence::BudgetPending);
        if skip_forwarding {
            probe.borrow_mut().skip_forwarding = true;
            f.checkpoint();
            assert_eq!(f.app.local_command_input_fence(), local_commands::InputFence::ProjectionRefused);
            assert_eq!(emit.try_emit(3).unwrap_err().reason, LocalCommandRefusal::CheckpointBlocked);
            assert!(!f.app.has_pending_local_commands());
        }

        f.tree.remove_node(f.tree.resolve_widget(&output).unwrap());
        probe.borrow_mut().skip_forwarding = false;
        f.checkpoint();
        {
            let probe = probe.borrow();
            let receipt = probe.settlements.last().unwrap();
            assert_eq!(receipt.state, LocalCommandSettlementState::Retired);
            assert_eq!(receipt.delivered, 0);
            assert_eq!(receipt.report.cancelled(), LocalCommandCount::Exact(1));
            assert_eq!(receipt.report.settlement_not_forwarded(), LocalCommandCount::Exact(u64::from(skip_forwarding)));
            assert_eq!(probe.reduced, [1]);
            assert_eq!(probe.projected, [1]);
        }
        assert_eq!(emit.try_emit(4).unwrap_err().reason, LocalCommandRefusal::Retired);
        assert_eq!(f.app.local_command_input_fence(), local_commands::InputFence::Ready);
        assert!(!f.app.has_pending_local_commands());
    }
}

#[path = "local_commands_tests/view_tests.rs"]
mod view_tests;

#[path = "local_commands_tests/view_form_tests.rs"]
mod view_form_tests;

#[path = "local_commands_tests/view_summary_tests.rs"]
mod view_summary_tests;

#[path = "../../../examples/view_form.rs"]
#[allow(dead_code)]
mod view_form_example;
