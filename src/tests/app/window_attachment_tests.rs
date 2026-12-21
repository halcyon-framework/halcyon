use super::{window_views::*, *};
#[cfg(target_os = "macos")]
#[path = "hal424_window_geometry_tests.rs"]
mod hal424_window_geometry_tests;
use crate::{
    core::{
        composition::{flex, widget},
        event::{InteractionDomainId, InteractionDomains},
        frame_projection_binding_registry::{FrameProjectionAuthorityAccess, FrameProjectionBinding, FrameProjectionBindingRegistry, ScreenHostProjectionKey},
        navigation_application::NavigationApplicationCoordinator,
        navigation_orchestrator::NavigationRootRegistry,
        overlay_domain_coordinator::OverlayDomainCoordinator,
        widget_tree::WidgetHandle,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::actions::{
        ActionClaim, ActionDefinition, ActionExposure, ActionFacts, ActionId, ActionKey, ActionOutcome, ActionRequest, ActionSubject, ActionTarget,
    },
    widgets::{button::Button, flex::Flex, label::Label},
};

const COMMAND: ActionKey<()> = ActionKey::unit(ActionId(7991));
const DEFINITIONS: &[ActionDefinition] = &[COMMAND.definition("window-test.command", "Command", "Owner-qualified command", "Tests")];

#[derive(Default)]
struct State {
    entered:         u32,
    left:            u32,
    dropped:         u32,
    leave_command:   Option<Box<dyn Screen>>,
    updated:         u32,
    executed:        u32,
    window:          Option<WindowViewHandle>,
    label:           Option<WidgetHandle<Label>>,
    button:          Option<WidgetHandle<Button>>,
    request:         Option<(WindowOptions, Box<dyn Screen>)>,
    accepted:        Option<WindowViewHandle>,
    refusal:         Option<WindowOpenErrorKind>,
    returned:        Option<(WindowOptions, Box<dyn Screen>)>,
    operation:       Option<ContextOperation>,
    defer:           bool,
    continuation:    Option<crate::runtime::actions::ActionContinuation>,
    answer:          Option<crate::runtime::actions::ActionContinuation>,
    accepted_answer: Option<bool>,
    completed:       u32,
    startup_failure: bool,
    startup_pending: bool,
    startup_signals: u32,
    rebuild:         bool,
}

enum ContextOperation {
    Invalidate,
    ModalRebuild,
    Push(Box<dyn Screen>),
    Pop,
    Replace(Box<dyn Screen>),
    ReplaceThenModal(Box<dyn Screen>, Box<dyn Screen>),
    #[cfg(target_os = "macos")]
    OpenModal(Box<dyn Screen>),
}

struct Owner {
    name:  &'static str,
    state: Rc<RefCell<State>>,
}
impl Drop for Owner {
    fn drop(&mut self) {
        self.state.borrow_mut().dropped += 1;
    }
}
impl Owner {
    fn new(name: &'static str) -> (Self, Rc<RefCell<State>>) {
        let state = Rc::new(RefCell::new(State::default()));
        (Self { name, state: state.clone() }, state)
    }
}
impl Screen for Owner {
    fn startup_ready(&self) -> Result<bool, String> {
        if self.state.borrow().startup_failure {
            Err("owner startup refused".into())
        } else {
            Ok(!self.state.borrow().startup_pending)
        }
    }
    fn handle_signal(&mut self, signal: &crate::core::signal_bus::SignalEnvelope, _: &mut ScreenContext<'_>) -> bool {
        let mut state = self.state.borrow_mut();
        if state.startup_pending && signal.payload == crate::core::signal_bus::SignalPayload::SettingsChanged {
            state.startup_pending = false;
            state.startup_signals += 1;
            true
        } else {
            false
        }
    }
    fn on_enter(&mut self, cx: &mut ScreenContext<'_>) {
        let mut state = self.state.borrow_mut();
        state.entered += 1;
        state.window = cx.window();
    }
    fn on_leave(&mut self, cx: &mut ScreenContext<'_>) {
        let command = {
            let mut state = self.state.borrow_mut();
            state.left += 1;
            state.leave_command.take()
        };
        if let Some(command) = command {
            cx.nav_open_modal(command);
        }
    }
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let (label, button) = cx
            .mount(flex(Flex::column(), (widget(Label::new(self.name)).capture(), widget(Button::with_text("Command")).capture())))
            .unwrap();
        let node = cx.tree.resolve_widget(&button).unwrap();
        cx.bind_action_button(node, ActionExposure::new(COMMAND.request(()), ActionTarget::contextual()))
            .unwrap();
        let mut state = self.state.borrow_mut();
        state.label = Some(label);
        state.button = Some(button);
    }
    fn update(&mut self, _: &mut WidgetTree) {
        self.state.borrow_mut().updated += 1;
    }
    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        if let Some(operation) = self.state.borrow_mut().operation.take() {
            match operation {
                ContextOperation::Invalidate => cx.invalidate(),
                ContextOperation::ModalRebuild => cx.request_modal_rebuild(),
                ContextOperation::Push(screen) => cx.nav_push_screen(screen),
                ContextOperation::Pop => cx.nav_pop_screen(),
                ContextOperation::Replace(screen) => cx.nav_replace_screen(screen),
                ContextOperation::ReplaceThenModal(screen, modal) => {
                    cx.nav_replace_screen(screen);
                    cx.nav_open_modal(modal);
                }
                #[cfg(target_os = "macos")]
                ContextOperation::OpenModal(modal) => cx.nav_open_modal(modal),
            }
        }
        let answer = self.state.borrow_mut().answer.take();
        if let Some(answer) = answer {
            self.state.borrow_mut().accepted_answer = Some(cx.settle_action_confirmation(answer, true));
        }
        let request = self.state.borrow_mut().request.take();
        if let Some((options, screen)) = request {
            match cx.open_boxed_window(options, screen) {
                Ok(handle) => self.state.borrow_mut().accepted = Some(handle),
                Err(error) => {
                    self.state.borrow_mut().refusal = Some(error.kind());
                    self.state.borrow_mut().returned = Some(error.into_parts());
                }
            }
        }
    }
    fn action_definitions(&self) -> &[ActionDefinition] {
        DEFINITIONS
    }
    fn evaluate_action(&self, request: &ActionRequest, subject: Option<&ActionSubject>) -> ActionClaim {
        if COMMAND.arguments(request).is_none() {
            return ActionClaim::Absent;
        }
        let actual = ActionSubject::new(self.name);
        if subject.is_some_and(|subject| subject != &actual) {
            return ActionClaim::Rejected(crate::runtime::actions::ActionRefusal::ObsoleteLifetime);
        }
        ActionClaim::present(actual, ActionFacts::enabled())
    }
    fn execute_action(&mut self, cx: &mut ScreenContext<'_>, _: &ActionRequest, subject: &ActionSubject) -> ActionOutcome {
        assert_eq!(subject, &ActionSubject::new(self.name));
        if self.state.borrow().defer {
            let token = cx.defer_current_action().expect("actual admitted command can defer");
            self.state.borrow_mut().continuation = Some(token);
            return ActionOutcome::Deferred(token);
        }
        self.state.borrow_mut().executed += 1;
        ActionOutcome::Handled
    }
    fn evaluate_action_confirmation(&self, request: &ActionRequest, subject: &ActionSubject) -> ActionClaim {
        self.evaluate_action(request, Some(subject))
    }
    fn complete_action(&mut self, _: &mut ScreenContext<'_>, _: &ActionRequest, _: &ActionSubject) -> ActionOutcome {
        self.state.borrow_mut().completed += 1;
        ActionOutcome::Handled
    }
    fn mark_rebuild(&mut self) {
        self.state.borrow_mut().rebuild = true;
    }
    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.state.borrow_mut().rebuild)
    }
}

#[test]
fn hal425e_common_publication_reaches_both_actual_target_caches() {
    let mut owners = Owners::new();
    owners.queue("B");
    let (handle, b_host, mut view) = owners.attach();
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).expect("actual offscreen backend");
    let a_surface = owners.compositor.create_surface(0, RectF::new(0.0, 0.0, 300.0, 180.0), SceneKey::BASE);
    let b_surface = owners.compositor.create_surface(0, RectF::new(0.0, 0.0, 420.0, 230.0), SceneKey::BASE);
    renderer.register_headless_render_target(a_surface, (300, 180), 1.0).unwrap();
    renderer.register_headless_render_target(b_surface, (840, 460), 2.0).unwrap();
    let mut published = owners.root.context.theme.clone();
    let mut a_cache = RetainedSceneCache::default();
    let mut a_router = EventRouter::new();
    let mut a_recycled = None;
    let mut b_recycled = None;
    let mut layer = TransitionLayer::new();
    let mut transitions = ActiveLayoutTransitions::default();
    let mut fusion = InputFusion::new();
    let mut bindings = CustomRenderPresentationBindings::default();
    let icons = crate::core::icons::builtin_registry();
    let mut frame = |owners: &mut Owners, theme: &Theme| {
        frame_begin_layout_tracking();
        let mut targets = [
            WindowFrameTarget {
                allocation:               WindowAllocation {
                    window:      WindowId::PRIMARY,
                    host:        owners.tree.concrete_mount(owners.tree.widget_id_for_node(owners.primary).unwrap()).unwrap(),
                    root:        owners.primary,
                    constraints: Constraints::tight(Size::new(300.0, 180.0)),
                    scale:       1.0,
                    target:      Some(renderer.custom_render_target_snapshot(a_surface).unwrap()),
                },
                cache:                    &mut a_cache,
                router:                   &mut a_router,
                pending_focus_reveal:     None,
                pending_tab_strip_reveal: None,
                strip_input_root:         None,
                content_ready:            true,
                requires_output:          false,
            },
            WindowFrameTarget {
                allocation:               WindowAllocation {
                    window:      handle.window_id(),
                    host:        owners.tree.concrete_mount(owners.tree.widget_id_for_node(b_host).unwrap()).unwrap(),
                    root:        b_host,
                    constraints: Constraints::tight(Size::new(420.0, 230.0)),
                    scale:       2.0,
                    target:      Some(renderer.custom_render_target_snapshot(b_surface).unwrap()),
                },
                cache:                    &mut view.cache,
                router:                   &mut view.router,
                pending_focus_reveal:     None,
                pending_tab_strip_reveal: None,
                strip_input_root:         None,
                content_ready:            true,
                requires_output:          false,
            },
        ];
        let prepared = prepare_window_frames(
            &mut owners.tree,
            owners.topology,
            &mut targets,
            theme,
            &mut renderer,
            1,
            0.016,
            &mut layer,
            &mut transitions,
            &mut owners.domains,
            &mut fusion,
            &mut owners.root.context.signals,
            &mut bindings,
            None,
        );
        assert!(LAYOUT_TREE_CALLS_THIS_FRAME.with(|count| count.get()) <= 1);
        drop(targets);
        renderer.drain_pending_image_registrations();
        let mut prepared = prepared.into_iter();
        renderer.text_engine_mut().set_scale(1.0);
        let a = finish_canonical_scene(
            prepared.next().unwrap(),
            &mut owners.tree,
            theme,
            &mut renderer,
            &icons,
            &layer,
            &mut Vec::new(),
            TooltipSceneInput::Explicit(None),
            &mut a_recycled,
            &mut a_cache,
            None,
        );
        renderer.text_engine_mut().set_scale(2.0);
        let b = finish_canonical_scene(
            prepared.next().unwrap(),
            &mut owners.tree,
            theme,
            &mut renderer,
            &icons,
            &layer,
            &mut Vec::new(),
            TooltipSceneInput::Explicit(None),
            &mut b_recycled,
            &mut view.cache,
            None,
        );
        (a, b)
    };
    frame(&mut owners, &published);
    frame(&mut owners, &published);
    let label_a = owners.a.borrow().label.clone().unwrap();
    let a_node = owners.tree.resolve_widget(&label_a).unwrap();
    let a_mount = owners.tree.concrete_mount(owners.tree.widget_id_for_node(a_node).unwrap()).unwrap();
    let mut next = published.clone();
    next.colors.typography.primary = crate::core::paint::Color::from_hex(0x173F92);
    owners.root.context.set_theme(next.clone());
    assert!(owners.root.context.publish_pending_theme(&mut published, &mut owners.tree, owners.topology));
    assert_eq!(published, next);
    let (a, b) = frame(&mut owners, &published);
    fn contains(nodes: &[SceneNode], text: &str, color: crate::core::scene::Color) -> bool {
        nodes.iter().any(|node| match node {
            SceneNode::Text(value) => value.text == text && value.color == color,
            SceneNode::Clip(value) => contains(&value.children, text, color),
            SceneNode::Layer(value) => contains(&value.children, text, color),
            SceneNode::RetainedFragment(value) => contains(&value.children, text, color),
            _ => false,
        })
    }
    let color = published.colors.typography.primary.into();
    assert!(contains(&a.scene.unwrap().root, "A", color));
    assert!(contains(&b.scene.unwrap().root, "B", color));
    assert_eq!(owners.tree.concrete_mount(owners.tree.widget_id_for_node(a_node).unwrap()).unwrap(), a_mount);
    owners.root.context.set_theme(published.clone());
    assert!(!owners.root.context.publish_pending_theme(&mut published, &mut owners.tree, owners.topology));
    let (a, b) = frame(&mut owners, &published);
    assert!(a.scene.is_none() && b.scene.is_none(), "equal selection preserves both actual caches");
}

/// Engine-owner fixture: actual topology, mounts, lifecycle, domains and
/// projection registry. It does not create or claim an OS window/presentation.
struct Owners {
    root:        AppRoot,
    tree:        WidgetTree,
    topology:    NodeId,
    primary:     NodeId,
    domains:     InteractionDomains,
    coordinator: NavigationApplicationCoordinator,
    registry:    NavigationRootRegistry,
    bindings:    FrameProjectionBindingRegistry,
    compositor:  Compositor,
    a:           Rc<RefCell<State>>,
}
impl Owners {
    fn new() -> Self {
        Self::with_context(AppContext::new(Theme::light()))
    }
    fn with_context(context: AppContext) -> Self {
        Self::with_context_and_chrome(context, WindowChrome::Native, WindowGeometry::Native)
    }
    fn with_context_and_chrome(mut context: AppContext, chrome: WindowChrome, geometry: WindowGeometry) -> Self {
        let mut tree = WidgetTree::new();
        let topology = tree.create_root(Box::new(WindowTopologyRoot::new()), None, 0);
        let primary = tree.add_child(topology, Box::new(ScreenHost::new()), None, 0);
        tree.observe_host_allocation(primary, Constraints::tight(Size::new(300.0, 180.0)), 1.0);
        context.window_views.bind_native_primary();
        let mut root = AppRoot::new(context, primary);
        root.mount_window_chrome(&mut tree, &chrome, geometry, InteractionDomainId::PRIMARY).unwrap();
        let (screen, a) = Owner::new("A");
        root.push_screen(Box::new(screen));
        root.rebuild_active_view(&mut tree);
        root.index_screen_actions();
        let mut domains = InteractionDomains::new();
        root.attach_geometry_domain(domains.primary_state_mut());
        let overlay = OverlayDomainCoordinator::new().unwrap();
        overlay.register_domain(&domains, InteractionDomainId::PRIMARY).unwrap();
        let coordinator = NavigationApplicationCoordinator::new(overlay.clone());
        coordinator
            .navigation_domains()
            .register_domain(&domains, InteractionDomainId::PRIMARY)
            .unwrap();
        let bindings = FrameProjectionBindingRegistry::new(&overlay);
        Self {
            root,
            tree,
            topology,
            primary,
            domains,
            coordinator,
            bindings,
            registry: NavigationRootRegistry::new(),
            compositor: Compositor::new(RectF::new(0.0, 0.0, 300.0, 180.0)),
            a,
        }
    }
    fn queue(&mut self, name: &'static str) -> (WindowViewHandle, Rc<RefCell<State>>) {
        let (screen, state) = Owner::new(name);
        self.a.borrow_mut().request = Some((WindowOptions::new(name, 420, 230), Box::new(screen)));
        self.root.flush_pending_actions_all(&mut self.tree);
        (self.a.borrow().accepted.clone().unwrap(), state)
    }
    fn attach(&mut self) -> (WindowViewHandle, NodeId, NativeWindowView) {
        let request = self.root.context.window_views.opens.pop_front().unwrap();
        assert!(self.root.window_origin_is_live(&request.origin));
        let window = request.handle.window_id();
        let domain = self.domains.register_window(window);
        let life = self.root.context.window_views.lifecycle.clone();
        assert!(life.borrow_mut().register_window(window));
        assert!(life.borrow_mut().register_domain(domain));
        let host = self.tree.add_child(self.topology, Box::new(ScreenHost::new()), None, 0);
        self.tree.observe_host_allocation(host, Constraints::tight(Size::new(420.0, 230.0)), 2.0);
        self.root.add_window_composition(window, domain, host, &self.tree);
        self.coordinator.overlay_domains().register_domain(&self.domains, domain).unwrap();
        self.coordinator.navigation_domains().register_domain(&self.domains, domain).unwrap();
        let guard = self.coordinator.overlay_domains().begin_domain_transition(domain).unwrap();
        self.bindings
            .install_or_replace(
                FrameProjectionAuthorityAccess::new(&self.domains, self.coordinator.overlay_domains(), &crate::core::focus_authority::FocusResolver::new()),
                self.root.projection_window_access(window, &self.compositor, &mut self.tree).unwrap(),
                ScreenHostProjectionKey::new(window, host),
                FrameProjectionBinding::new(domain, Vec::new()),
                &guard,
            )
            .unwrap();
        drop(guard);
        assert!(life.borrow_mut().activate_window(window));
        assert!(life.borrow_mut().activate_domain(domain));
        self.root
            .with_window_composition(window, &mut self.tree, |root, tree| {
                root.mount_window_chrome(tree, &request.options.chrome, request.options.geometry, domain).unwrap();
                root.push_screen(request.screen);
                root.rebuild_active_view(tree);
                root.index_screen_actions();
                root.attach_geometry_domain(self.domains.state_mut(domain).unwrap());
            })
            .unwrap();
        let mut view = NativeWindowView::new(&self.root.context.theme);
        view.acquired_domain = Some(domain);
        view.acquired_host = Some(host);
        view.acquired_overlay_domain = true;
        view.acquired_navigation_domain = true;
        (request.handle, host, view)
    }
}

#[test]
fn document_tabs_native_frame_uses_current_app_window_modal_and_valid_focus() {
    use crate::{
        core::{
            composition::{document_tabs, mount},
            event::{KeyCode, KeyState, PhysicalKeyCode},
            layout::{Axis, FlexParams},
        },
        model::tab_bar::tab_bar_sink,
        widgets::{TabBar, TabEntries, TabEntry, TabId, scroll_area::ScrollArea},
    };
    for axis in [Axis::Horizontal, Axis::Vertical] {
        for scenario in ["own", "window-gain-before-blur", "ordinary-modal", "stale-strip-valid-focus"] {
            let mut owners = Owners::new();
            owners.queue("B");
            let (handle, b_host, mut view) = owners.attach();
            let window = handle.window_id();
            let mut bar = TabBar::new(tab_bar_sink()).with_axis(axis);
            bar.set_entries(TabEntries::try_new((1..=6).map(|id| TabEntry::new(TabId(id), format!("Repeated long caption {id}"))).collect()).unwrap());
            bar.set_active_tab(Some(TabId(1)));
            let base = owners.root.base_screen_node.unwrap();
            let mut strip = mount(
                &mut owners.tree,
                base,
                document_tabs(bar, (1..=6).map(|id| (TabId(id), Button::with_text("×"))).collect())
                    .unwrap()
                    .with_flex(FlexParams::fixed(64.0)),
            )
            .unwrap();
            let close = strip.close_handle(TabId(1)).unwrap();
            let close_node = owners.tree.resolve_widget(&close).unwrap();
            let viewport = owners.tree.parent(owners.tree.parent(close_node).unwrap()).unwrap();
            let selector = owners.tree.parent(close_node).unwrap();
            let owner = owners.tree.widget_id_for_node(selector).unwrap();
            let bar_handle = owners.tree.widget_handle::<TabBar>(selector).unwrap();
            let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).expect("actual Metal owner");
            let a_surface = owners.compositor.create_surface(0, RectF::new(0.0, 0.0, 300.0, 180.0), SceneKey::BASE);
            let b_surface = owners.compositor.create_surface(0, RectF::new(0.0, 0.0, 420.0, 230.0), SceneKey::BASE);
            renderer.register_headless_render_target(a_surface, (300, 180), 1.0).unwrap();
            renderer.register_headless_render_target(b_surface, (840, 460), 2.0).unwrap();
            let mut cache = RetainedSceneCache::default();
            let mut router = EventRouter::new();
            let mut layer = TransitionLayer::new();
            let mut transitions = ActiveLayoutTransitions::default();
            let mut fusion = InputFusion::new();
            let mut bindings = CustomRenderPresentationBindings::default();
            let theme = Theme::light();
            let mut frame_index = 0;
            macro_rules! frame {
                () => {{
                    frame_index += 1;
                    frame_begin_layout_tracking();
                    owners.tree.begin_layout_transition_frame();
                    layer.advance(frame_index as f64 * 0.016);
                    let focus = router.take_pending_focus_reveal();
                    let request = router.take_pending_tab_strip_reveal();
                    let input_root = tab_strip_input_root(&owners.root, &owners.tree);
                    let b_input = owners
                        .root
                        .with_window_composition(window, &mut owners.tree, |root, tree| tab_strip_input_root(root, tree))
                        .flatten();
                    let mut targets = [
                        WindowFrameTarget {
                            allocation:               WindowAllocation {
                                window:      WindowId::PRIMARY,
                                host:        owners
                                    .tree
                                    .concrete_mount(owners.tree.widget_id_for_node(owners.primary).unwrap())
                                    .unwrap(),
                                root:        owners.primary,
                                constraints: Constraints::tight(Size::new(300.0, 180.0)),
                                scale:       1.0,
                                target:      Some(renderer.custom_render_target_snapshot(a_surface).unwrap()),
                            },
                            cache:                    &mut cache,
                            router:                   &mut router,
                            pending_focus_reveal:     focus,
                            pending_tab_strip_reveal: request,
                            strip_input_root:         input_root,
                            content_ready:            true,
                            requires_output:          false,
                        },
                        WindowFrameTarget {
                            allocation:               WindowAllocation {
                                window,
                                host: owners.tree.concrete_mount(owners.tree.widget_id_for_node(b_host).unwrap()).unwrap(),
                                root: b_host,
                                constraints: Constraints::tight(Size::new(420.0, 230.0)),
                                scale: 2.0,
                                target: Some(renderer.custom_render_target_snapshot(b_surface).unwrap()),
                            },
                            cache:                    &mut view.cache,
                            router:                   &mut view.router,
                            pending_focus_reveal:     None,
                            pending_tab_strip_reveal: None,
                            strip_input_root:         b_input,
                            content_ready:            true,
                            requires_output:          false,
                        },
                    ];
                    let prepared = prepare_window_frames(
                        &mut owners.tree,
                        owners.topology,
                        &mut targets,
                        &theme,
                        &mut renderer,
                        frame_index,
                        0.016,
                        &mut layer,
                        &mut transitions,
                        &mut owners.domains,
                        &mut fusion,
                        &mut owners.root.context.signals,
                        &mut bindings,
                        None,
                    );
                    assert!(targets.iter().all(|target| target.pending_tab_strip_reveal.is_none()));
                    assert_eq!(prepared.len(), 2, "both native allocations still participate");
                    drop(targets);
                    for (index, continuation) in prepared.into_iter().enumerate() {
                        let _ = finish_canonical_scene(
                            continuation,
                            &mut owners.tree,
                            &theme,
                            &mut renderer,
                            &crate::core::icons::builtin_registry(),
                            &layer,
                            &mut Vec::new(),
                            TooltipSceneInput::Explicit(None),
                            &mut None,
                            if index == 0 { &mut cache } else { &mut view.cache },
                            None,
                        );
                    }
                }};
            }
            frame!();
            router.request_focus_for_widget(&mut owners.tree, owner, owners.domains.primary_state_mut());
            frame!();
            if scenario == "stale-strip-valid-focus" {
                let close_owner = owners.tree.widget_id_for_node(close_node).unwrap();
                router.request_focus_for_widget(&mut owners.tree, close_owner, owners.domains.primary_state_mut());
                frame!();
                router.request_focus_for_widget(&mut owners.tree, owner, owners.domains.primary_state_mut());
            }
            let (key_code, physical_key) = if axis == Axis::Horizontal {
                (KeyCode::Right, PhysicalKeyCode::ArrowRight)
            } else {
                (KeyCode::Down, PhysicalKeyCode::ArrowDown)
            };
            for _ in 0..5 {
                for state in [KeyState::Down, KeyState::Up] {
                    super::app_root_overlay_input_tests::dispatch_physical_raw(
                        &mut owners.root,
                        &mut owners.tree,
                        &mut router,
                        owners.domains.primary_state_mut(),
                        &mut fusion,
                        renderer.text_engine_mut(),
                        RawInputEvent::Key {
                            window_id: WindowId::PRIMARY,
                            time: Instant::now(),
                            key_code,
                            physical_key,
                            reservation: None,
                            state,
                            repeat: false,
                            modifiers: Default::default(),
                        },
                    );
                }
            }
            assert_eq!(router.pending_tab_strip_reveal().unwrap().tab, TabId(6));
            match scenario {
                "window-gain-before-blur" => {
                    owners.domains.handle_focus_changed(window, true);
                    assert_eq!(owners.domains.primary_state().focus_manager.focused(), Some(owner));
                }
                "ordinary-modal" => {
                    let (modal, _) = Owner::new("ordinary modal");
                    owners.root.open_modal(Box::new(modal));
                    owners.root.rebuild_active_view(&mut owners.tree);
                    assert!(!owners.tree.node(owners.root.active_input_root_node()).unwrap().widget.is_focus_scope());
                }
                "stale-strip-valid-focus" => {
                    let entries = TabEntries::try_new(
                        (1..=6)
                            .map(|id| {
                                let mut entry = TabEntry::new(TabId(id), format!("Repeated long caption {id}"));
                                entry.enabled = id != 6;
                                entry
                            })
                            .collect(),
                    )
                    .unwrap();
                    strip
                        .project(&mut owners.tree, entries, &(1..=6).map(TabId).collect::<Vec<_>>(), Vec::new())
                        .unwrap();
                }
                _ => {}
            }
            frame!();
            let area = owners.tree.node(viewport).unwrap().widget.as_any().downcast_ref::<ScrollArea>().unwrap();
            let offset = (area.target_scroll_x(), area.target_scroll_y());
            if matches!(scenario, "own" | "stale-strip-valid-focus") {
                assert!(if axis == Axis::Horizontal { offset.0 > 0.0 } else { offset.1 > 0.0 }, "native {scenario}: valid request reveals");
            } else {
                assert_eq!(offset, (0.0, 0.0), "native {scenario}: allocation membership cannot authorize reveal");
                assert_eq!(owners.domains.primary_state().focus_manager.focused(), Some(owner));
            }
            assert_eq!(owners.tree.resolve_widget(&close), Ok(close_node));
            assert_eq!(owners.tree.resolve_widget(&bar_handle), Ok(selector));
            assert!(router.pending_tab_strip_reveal().is_none());
            frame!();
            let area = owners.tree.node(viewport).unwrap().widget.as_any().downcast_ref::<ScrollArea>().unwrap();
            assert_eq!((area.target_scroll_x(), area.target_scroll_y()), offset, "consumed native request is not replayed");
        }
    }
}

#[test]
fn window_attachment_tests_native_context_boxed_queue_preserves_origin_and_no_early_lifecycle() {
    let mut owners = Owners::new();
    let a_handle = owners.a.borrow().label.clone().unwrap();
    let (b, state) = owners.queue("B");
    assert_eq!(b.status(), WindowViewStatus::Queued);
    assert_eq!(state.borrow().entered, 0);
    assert!(state.borrow().label.is_none());
    assert_eq!(owners.a.borrow().window.as_ref().unwrap().window_id(), WindowId::PRIMARY);
    let (_, host, _) = owners.attach();
    assert_eq!(state.borrow().window.as_ref().unwrap(), &b);
    assert_eq!(state.borrow().entered, 1);
    assert_ne!(host, owners.primary);
    assert!(owners.tree.resolve_widget(&a_handle).is_ok());
    assert_eq!(owners.root.context.window_views.lifecycle.borrow().alive_windows().count(), 2);
    assert_eq!(owners.tree.root, Some(owners.topology));
}

#[test]
fn window_attachment_tests_immediate_refusal_is_non_debug_owned_and_nonmutating() {
    let mut owners = Owners::new();
    let before = owners.root.context.next_runtime_window_id;
    let (screen, state) = Owner::new("refused");
    owners.a.borrow_mut().request = Some((WindowOptions::new("invalid", 0, 230), Box::new(screen)));
    owners.root.flush_pending_actions_all(&mut owners.tree);
    assert_eq!(owners.a.borrow().refusal, Some(WindowOpenErrorKind::InvalidSize));
    assert!(owners.a.borrow().returned.is_some());
    assert_eq!(state.borrow().entered, 0);
    assert_eq!(owners.root.context.next_runtime_window_id, before);
    assert!(owners.root.context.window_views.opens.is_empty());
    owners.root.context.next_runtime_window_id = u64::MAX;
    let (screen, _) = Owner::new("exhausted");
    owners.a.borrow_mut().request = Some((WindowOptions::new("exhausted", 100, 100), Box::new(screen)));
    owners.root.flush_pending_actions_all(&mut owners.tree);
    assert_eq!(owners.a.borrow().refusal, Some(WindowOpenErrorKind::IdentityExhausted));
    assert!(owners.root.context.window_views.opens.is_empty());
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let mut cx = ScreenContext::new(&mut owners.root.context, &mut screens, &mut modals, None);
    let (screen, _) = Owner::new("unbound");
    assert_eq!(cx.open_window(WindowOptions::new("unbound", 100, 100), screen).unwrap_err().kind(), WindowOpenErrorKind::UnboundContext);
}

#[test]
fn window_attachment_tests_parent_entry_retirement_is_not_retargeted_and_handle_drop_does_not_cancel() {
    let mut owners = Owners::new();
    let (handle, state) = owners.queue("B");
    let id = handle.window_id();
    drop(handle);
    assert_eq!(owners.root.context.window_views.opens.front().unwrap().handle.window_id(), id);
    assert_eq!(state.borrow().entered, 0);
    let (replacement, _) = Owner::new("replacement");
    owners.root.replace_screen(Box::new(replacement));
    let request = owners.root.context.window_views.opens.front().unwrap();
    assert!(!owners.root.window_origin_is_live(&request.origin));
    assert_eq!(state.borrow().entered, 0);
    assert!(take_window_open_request(&mut owners.root).is_none());
    assert_eq!(state.borrow().dropped, 1, "actual queued Screen payload retires before physical admission");
    assert!(matches!(
        owners.root.context.window_views.handle(id).unwrap().status(),
        WindowViewStatus::Failed(WindowViewFailure {
            kind: WindowViewFailureKind::ParentRetired,
            ..
        })
    ));
}

#[test]
fn window_attachment_tests_selected_composition_actions_and_modals_do_not_steal_another_owner() {
    let mut owners = Owners::new();
    let (_, b_state) = owners.queue("B");
    let (handle, b_host, mut view) = owners.attach();
    let window = handle.window_id();
    let a_root = owners.root.base_screen_node.unwrap();
    let a_label = owners.a.borrow().label.clone().unwrap();
    let mut text = FontManagerTextEngine::new_with_system_ui();
    owners.domains.set_active_window(Some(window));
    let outcome = owners
        .root
        .with_window_composition(window, &mut owners.tree, |root, tree| {
            root.invoke_action_in_domain(
                tree,
                &mut view.router,
                &mut owners.domains,
                &mut text,
                ActionExposure::new(COMMAND.request(()), ActionTarget::contextual()),
            )
        })
        .unwrap();
    assert_eq!(outcome, ActionOutcome::Handled);
    assert_eq!((owners.a.borrow().executed, b_state.borrow().executed), (0, 1));
    let (modal, modal_state) = Owner::new("B modal");
    owners.root.with_window_composition(window, &mut owners.tree, |root, tree| {
        root.open_modal(Box::new(modal));
        root.rebuild_active_view(tree);
        assert_eq!(root.modals.len(), 1);
    });
    assert!(owners.root.modals.is_empty());
    assert!(owners.tree.has_modal_composition_for(b_host));
    assert!(!owners.tree.has_modal_composition_for(owners.primary));
    assert_eq!(owners.root.base_screen_node, Some(a_root));
    assert!(owners.tree.resolve_widget(&a_label).is_ok());
    assert_eq!(modal_state.borrow().entered, 1);
}

#[test]
fn window_attachment_tests_zero_root_retirement_is_ordered_resumable_and_suppresses_queued_signal() {
    for pending_before_closing in [false, true] {
        let mut owners = Owners::new();
        let (_, state) = owners.queue("B");
        let (handle, host, mut view) = owners.attach();
        let window = handle.window_id();
        let domain = view.acquired_domain.unwrap();
        let old = state.borrow().label.clone().unwrap();
        let a = owners.a.borrow().label.clone().unwrap();
        if pending_before_closing {
            // A lawful Alive close can still be queued when another existing
            // retirement trigger starts Closing before command settlement.
            let mut screens = ScreenStack::new();
            let mut modals = ModalStack::new();
            let mut cx = ScreenContext::new(&mut owners.root.context, &mut screens, &mut modals, None);
            cx.request_window_close(&handle).unwrap();
            assert!(cx.app.window_views.closes.contains(&window));
        }
        owners
            .root
            .context
            .signal_bus
            .enqueue(crate::core::signal_bus::SignalEnvelope::system_to_window(window, crate::core::signal_bus::SignalPayload::SettingsChanged));
        begin_window_retirement(&mut owners.root.context, window, &mut view, None);
        let mut delivered = Vec::new();
        deliver_signals(&mut owners.root.context.signal_bus, &owners.root.context.window_views.lifecycle.borrow(), |signal| delivered.push(signal));
        assert!(delivered.is_empty(), "actual bus delivery rechecks Closing after an Alive enqueue");
        let overlay = owners.coordinator.overlay_domains().clone();
        let guard = overlay.begin_domain_transition(domain).unwrap();
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let mut layer = TransitionLayer::new();
        assert!(
            retire_attachment_owners(
                &mut owners.root,
                &mut owners.tree,
                window,
                &mut view,
                &mut owners.domains,
                &mut text,
                &mut owners.compositor,
                &owners.coordinator,
                &mut owners.registry,
                &owners.bindings,
                &mut layer
            )
            .is_err()
        );
        assert_eq!(state.borrow().left, 0);
        assert!(owners.tree.node(host).is_some());
        let tokens = owners.root.context.window_views.closes.clone();
        let revision = owners.root.context.window_views.revision;
        let mut screens = ScreenStack::new();
        let mut modals = ModalStack::new();
        let mut cx = ScreenContext::new(&mut owners.root.context, &mut screens, &mut modals, None);
        cx.request_window_close(&handle).unwrap();
        cx.request_window_close(&handle).unwrap();
        drop(cx);
        assert_eq!(owners.root.context.window_views.closes, tokens);
        if !pending_before_closing {
            assert!(owners.root.context.window_views.closes.is_empty());
        }
        assert_eq!(owners.root.context.window_views.revision, revision, "Closing repeats neither enqueue nor wake receipt progress");
        drop(guard);
        retire_attachment_owners(
            &mut owners.root,
            &mut owners.tree,
            window,
            &mut view,
            &mut owners.domains,
            &mut text,
            &mut owners.compositor,
            &owners.coordinator,
            &mut owners.registry,
            &owners.bindings,
            &mut layer,
        )
        .unwrap();
        assert_eq!(view.closing.as_ref().unwrap().stage, WindowRetirementStage::Physical);
        assert!(owners.root.context.window_views.closes.is_empty(), "actual retirement must also purge a token admitted while Alive");
        assert_eq!(state.borrow().left, 1);
        assert!(owners.tree.resolve_widget(&old).is_err());
        assert!(owners.tree.resolve_widget(&a).is_ok());
        assert!(owners.domains.state(domain).is_none());
        assert_eq!(owners.registry.root_count(), 0);
        retire_attachment_owners(
            &mut owners.root,
            &mut owners.tree,
            window,
            &mut view,
            &mut owners.domains,
            &mut text,
            &mut owners.compositor,
            &owners.coordinator,
            &mut owners.registry,
            &owners.bindings,
            &mut layer,
        )
        .unwrap();
        assert_eq!(state.borrow().left, 1, "completed owner stages never replay");
        assert!(owners.root.context.window_views.closes.is_empty());
    }
}

#[derive(Default)]
struct FrameCounts {
    update:  u32,
    layout:  u32,
    paint:   u32,
    intents: usize,
    paused:  bool,
}
struct TimedOwner {
    id:     crate::utils::id::WidgetInternalId,
    counts: Rc<RefCell<FrameCounts>>,
}
impl crate::core::widget::WidgetDowncast for TimedOwner {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
impl crate::core::widget::Widget for TimedOwner {
    fn id(&self) -> crate::utils::id::WidgetInternalId {
        self.id
    }
    fn needs_update(&self) -> bool {
        !self.counts.borrow().paused
    }
    fn as_authority_owner(&mut self) -> Option<&mut dyn crate::core::authority::AuthorityOwner> {
        Some(self)
    }
    fn update(&mut self, _: f32, _: &mut crate::core::widget::UpdateContext) {
        self.counts.borrow_mut().update += 1;
    }
    fn layout(&mut self, _: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> crate::core::layout::LayoutResult {
        self.counts.borrow_mut().layout += 1;
        crate::core::layout::LayoutResult::fit(constraints.constrain(Size::new(100.0, 40.0)))
    }
    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {
        self.counts.borrow_mut().paint += 1;
    }
}

struct FrameIntent;
impl crate::core::authority::Intent for FrameIntent {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
impl crate::core::authority::AuthorityOwner for TimedOwner {
    fn process_intents(&mut self, intents: Vec<Box<dyn crate::core::authority::Intent>>) {
        self.counts.borrow_mut().intents += intents.len();
    }
}

#[derive(Default)]
struct ScrollFrameActivity {
    updates:     u32,
    layouts:     u32,
    syncs:       u32,
    projections: u32,
    anchors:     u32,
    requested:   Option<f32>,
    intents:     usize,
}
struct ScrollFrameOwner {
    id:       crate::utils::id::WidgetInternalId,
    activity: Rc<RefCell<ScrollFrameActivity>>,
}
impl crate::core::widget::WidgetDowncast for ScrollFrameOwner {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
impl crate::core::input_projection::InputProjectionProvider for ScrollFrameOwner {
    fn logical_item_count(&self) -> usize {
        self.activity.borrow_mut().projections += 1;
        1
    }
    fn logical_item_bounds(&self, index: usize) -> Option<RectF> {
        (index == 0).then_some(RectF::new(0.0, 0.0, 100.0, 600.0))
    }
    fn logical_item_id(&self, index: usize) -> Option<crate::core::input_projection::LogicalItemId> {
        (index == 0).then_some(crate::core::input_projection::LogicalItemId(1))
    }
    fn realized_widget_for_item(&self, _: usize) -> Option<TreeWidgetId> {
        None
    }
    fn realized_range(&self) -> std::ops::Range<usize> {
        0..0
    }
    fn content_width(&self) -> f32 {
        100.0
    }
}
impl crate::core::widget::Widget for ScrollFrameOwner {
    fn id(&self) -> crate::utils::id::WidgetInternalId {
        self.id
    }
    fn needs_update(&self) -> bool {
        true
    }
    fn as_authority_owner(&mut self) -> Option<&mut dyn crate::core::authority::AuthorityOwner> {
        Some(self)
    }
    fn update(&mut self, _: f32, _: &mut crate::core::widget::UpdateContext) {
        self.activity.borrow_mut().updates += 1;
    }
    fn layout(&mut self, _: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> crate::core::layout::LayoutResult {
        self.activity.borrow_mut().layouts += 1;
        crate::core::layout::LayoutResult::fit(constraints.constrain(Size::new(100.0, 600.0)))
    }
    fn sync_scroll(&mut self, _: f32) -> bool {
        self.activity.borrow_mut().syncs += 1;
        false
    }
    fn take_requested_scroll_y(&mut self) -> Option<f32> {
        let mut activity = self.activity.borrow_mut();
        activity.anchors += 1;
        activity.requested.take()
    }
    fn as_input_projection_provider(&self) -> Option<&dyn crate::core::input_projection::InputProjectionProvider> {
        Some(self)
    }
    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}
}
impl crate::core::authority::AuthorityOwner for ScrollFrameOwner {
    fn process_intents(&mut self, intents: Vec<Box<dyn crate::core::authority::Intent>>) {
        self.activity.borrow_mut().intents += intents.len();
    }
}

#[test]
fn window_attachment_tests_common_frame_has_independent_allocations_hits_and_quiet_scene_reuse() {
    let mut owners = Owners::new();
    let (_, b_state) = owners.queue("B");
    let (handle, b_host, mut view) = owners.attach();
    let window = handle.window_id();
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).expect("actual Metal owner");
    let a_surface = owners.compositor.create_surface(0, RectF::new(0.0, 0.0, 300.0, 180.0), SceneKey::BASE);
    let b_surface = owners.compositor.create_surface(0, RectF::new(0.0, 0.0, 420.0, 230.0), SceneKey::BASE);
    renderer.register_headless_render_target(a_surface, (300, 180), 1.0).unwrap();
    renderer.register_headless_render_target(b_surface, (840, 460), 2.0).unwrap();
    view.acquired_target = true;
    assert!(!view.startup_complete);
    assert!(retained_redraw_is_live(&owners.root, &owners.tree, &owners.domains, window, &view), "hidden startup retains its live attachment");
    assert!(!retained_redraw_is_live(&owners.root, &owners.tree, &owners.domains, WindowId::PRIMARY, &view));
    let a_counts = Rc::new(RefCell::new(FrameCounts::default()));
    let b_counts = Rc::new(RefCell::new(FrameCounts::default()));
    let mut add = |host, counts| {
        owners.tree.add_child(
            host,
            Box::new(TimedOwner {
                id: crate::utils::id::WidgetInternalId::new(),
                counts,
            }),
            None,
            10,
        )
    };
    let a_probe = add(owners.primary, a_counts.clone());
    let b_probe = add(b_host, b_counts.clone());
    let a_owner = owners.tree.widget_id_for_node(a_probe).unwrap();
    let b_owner = owners.tree.widget_id_for_node(b_probe).unwrap();
    let commits = Rc::new(RefCell::new(Vec::new()));
    let received = commits.clone();
    let mut choice = crate::widgets::combo_box::ComboBox::simple(vec!["Survey".into(), "Detailed".into()]);
    choice.set_text_input_enabled(false);
    choice
        .set_display_selection(Some(crate::model::selection_resolver::OptionId::from_raw(0)), "Survey".into())
        .unwrap();
    choice.set_on_committed(move |value| received.borrow_mut().push(value.clone()));
    let content = owners.tree.children(b_host)[0];
    let combo = owners.tree.add_child(content, Box::new(choice), None, 2);
    let combo_owner = owners.tree.widget_id_for_node(combo).unwrap();
    let scroll = owners.tree.add_child(content, Box::new(ScrollArea::new_unwired()), None, 3);
    let activity = Rc::new(RefCell::new(ScrollFrameActivity::default()));
    let scroll_content = owners.tree.add_child(
        scroll,
        Box::new(ScrollFrameOwner {
            id:       crate::utils::id::WidgetInternalId::new(),
            activity: activity.clone(),
        }),
        None,
        0,
    );
    owners
        .tree
        .node_mut(scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .wire_content(scroll_content);
    owners.tree.set_flex(scroll, crate::core::layout::FlexParams::flexible(1.0));
    let smooth_scroll = owners.tree.add_child(content, Box::new(ScrollArea::new_unwired()), None, 4);
    let smooth_content = owners.tree.add_child(
        smooth_scroll,
        Box::new(ScrollFrameOwner {
            id:       crate::utils::id::WidgetInternalId::new(),
            activity: Rc::new(RefCell::new(ScrollFrameActivity::default())),
        }),
        None,
        0,
    );
    owners
        .tree
        .node_mut(smooth_scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .wire_content(smooth_content);
    owners.tree.set_flex(smooth_scroll, crate::core::layout::FlexParams::flexible(1.0));
    let mut a_cache = RetainedSceneCache::default();
    let mut a_router = EventRouter::new();
    let mut a_recycled = None;
    let mut b_recycled = None;
    let mut bindings = CustomRenderPresentationBindings::default();
    let mut layer = TransitionLayer::new();
    let mut transitions = ActiveLayoutTransitions::default();
    let mut fusion = InputFusion::new();
    let icons = crate::core::icons::builtin_registry();
    let theme = Theme::light();
    let a_handle = owners.a.borrow().label.clone().unwrap();
    let mut seconds = 0.0;
    let mut previous_width = 420.0;
    let mut frame = |owners: &mut Owners, width: f32, b_available: bool, b_requires_output: bool, events: Vec<FusedInputEvent>| {
        seconds += 0.016;
        layer.advance(seconds);
        owners.tree.begin_layout_transition_frame();
        if width != previous_width {
            renderer.resize_render_target(b_surface, ((width * 2.0) as u32, 460)).unwrap();
            owners.compositor.set_surface_bounds(b_surface, RectF::new(0.0, 0.0, width, 230.0));
            previous_width = width;
        }
        for event in events {
            view.router.route_input_event(
                &mut owners.tree,
                event,
                Some(b_host),
                renderer.text_engine_mut(),
                Some(layer.animation_context()),
                owners.domains.resolve_window_mut(window).unwrap(),
                &mut owners.root.context.registry.binding_registry,
            );
        }
        frame_begin_layout_tracking();
        let b_content_ready = owners
            .root
            .with_window_composition(window, &mut owners.tree, |root, _| root.startup_ready())
            .unwrap()
            .unwrap();
        let mut targets = [
            WindowFrameTarget {
                allocation:               WindowAllocation {
                    window:      WindowId::PRIMARY,
                    host:        owners.tree.concrete_mount(owners.tree.widget_id_for_node(owners.primary).unwrap()).unwrap(),
                    root:        owners.primary,
                    constraints: Constraints::tight(Size::new(300.0, 180.0)),
                    scale:       1.0,
                    target:      Some(renderer.custom_render_target_snapshot(a_surface).unwrap()),
                },
                cache:                    &mut a_cache,
                router:                   &mut a_router,
                pending_focus_reveal:     None,
                pending_tab_strip_reveal: None,
                strip_input_root:         None,
                content_ready:            true,
                requires_output:          false,
            },
            WindowFrameTarget {
                allocation:               WindowAllocation {
                    window,
                    host: owners.tree.concrete_mount(owners.tree.widget_id_for_node(b_host).unwrap()).unwrap(),
                    root: b_host,
                    constraints: Constraints::tight(Size::new(width, 230.0)),
                    scale: 2.0,
                    target: b_available.then(|| renderer.custom_render_target_snapshot(b_surface).unwrap()),
                },
                cache:                    &mut view.cache,
                router:                   &mut view.router,
                pending_focus_reveal:     None,
                pending_tab_strip_reveal: None,
                strip_input_root:         None,
                content_ready:            b_content_ready,
                requires_output:          b_requires_output,
            },
        ];
        let prepared = prepare_window_frames(
            &mut owners.tree,
            owners.topology,
            &mut targets,
            &theme,
            &mut renderer,
            1,
            0.016,
            &mut layer,
            &mut transitions,
            &mut owners.domains,
            &mut fusion,
            &mut owners.root.context.signals,
            &mut bindings,
            None,
        );
        assert!(LAYOUT_TREE_CALLS_THIS_FRAME.with(|count| count.get()) <= 1);
        drop(targets);
        let mut prepared = prepared.into_iter();
        let a = finish_canonical_scene(
            prepared.next().unwrap(),
            &mut owners.tree,
            &theme,
            &mut renderer,
            &icons,
            &layer,
            &mut Vec::new(),
            TooltipSceneInput::Explicit(None),
            &mut a_recycled,
            &mut a_cache,
            None,
        );
        let b = finish_canonical_scene(
            prepared.next().unwrap(),
            &mut owners.tree,
            &theme,
            &mut renderer,
            &icons,
            &layer,
            &mut Vec::new(),
            TooltipSceneInput::Explicit(None),
            &mut b_recycled,
            &mut view.cache,
            None,
        );
        (a, b)
    };
    b_state.borrow_mut().startup_pending = true;
    let mut redraw = NativeRedrawAdmission::default();
    redraw.new_events();
    assert!(redraw.can_enter(true), "the retained native origin admits the common frame");
    redraw.consume();
    let (a, b) = frame(&mut owners, 420.0, true, false, Vec::new());
    assert!(a.scene.is_some() && b.scene.is_none());
    assert_eq!((a_counts.borrow().update, b_counts.borrow().update), (1, 1));
    assert!(!redraw.can_enter(true), "redundant primary/secondary redraws do not repeat common phases");
    owners
        .root
        .context
        .signal_bus
        .enqueue(crate::core::signal_bus::SignalEnvelope::system_to_window(window, crate::core::signal_bus::SignalPayload::SettingsChanged));
    let mut delivered = Vec::new();
    deliver_signals(&mut owners.root.context.signal_bus, &owners.root.context.window_views.lifecycle.borrow(), |signal| delivered.push(signal));
    assert_eq!(delivered.len(), 1);
    for signal in delivered {
        assert!(
            owners
                .root
                .with_window_composition(window, &mut owners.tree, |root, tree| { root.deliver_signal_modal_first(&signal, tree) })
                .unwrap()
        );
    }
    assert_eq!(b_state.borrow().startup_signals, 1);
    assert!(!b_state.borrow().startup_pending);
    owners.tree.mark_paint_dirty(a_probe);
    redraw.request_work();
    assert!(redraw.can_enter(true), "the newly delivered signal is later work in the same batch");
    redraw.consume();
    let (a, b) = frame(&mut owners, 420.0, true, false, Vec::new());
    assert!(a.scene.is_some() && b.scene.is_some());
    assert_eq!((a_counts.borrow().update, b_counts.borrow().update), (2, 2));
    assert_eq!(owners.tree.get_rect(owners.primary).unwrap(), RectF::new(0.0, 0.0, 300.0, 180.0));
    assert_eq!(owners.tree.get_rect(b_host).unwrap(), RectF::new(0.0, 0.0, 420.0, 230.0));
    for (host, owner) in [(owners.primary, a_owner), (b_host, b_owner)] {
        assert_eq!(owners.tree.hit_test_for_routing_in_root(20.0, 20.0, Some(host)).unwrap().0.widget_id, owner);
    }
    owners.tree.rebuild_hit_test_grid(RectF::zero());
    for (host, owner) in [(owners.primary, a_owner), (b_host, b_owner)] {
        assert_eq!(owners.tree.hit_test_for_routing_in_root(20.0, 20.0, Some(host)).unwrap().0.widget_id, owner);
    }
    let a_paint = a_counts.borrow().paint;
    let a_layout = a_counts.borrow().layout;
    let (a, b) = frame(&mut owners, 340.0, true, false, Vec::new());
    assert!(!a.visual_changed && a.scene.is_none(), "B resize must reuse A's actual prior publication");
    assert!(b.visual_changed && b.scene.is_some());
    assert_eq!(a_counts.borrow().paint, a_paint);
    assert_eq!(a_counts.borrow().layout, a_layout);
    assert_eq!((a_counts.borrow().update, b_counts.borrow().update), (3, 3));
    assert_eq!(owners.tree.geometry_scale_for(a_probe), Some(1.0));
    assert_eq!(owners.tree.geometry_scale_for(b_probe), Some(2.0));
    let (a, b) = frame(&mut owners, 340.0, true, true, Vec::new());
    assert!(a.scene.is_none() && !a.visual_changed);
    assert!(b.scene.is_some(), "an acquired scene without physical output must remain retryable for B only");
    assert_eq!(a_counts.borrow().paint, a_paint);
    owners.tree.mark_paint_dirty(a_probe);
    let (a, b) = frame(&mut owners, 340.0, false, false, Vec::new());
    assert!(a.scene.is_some(), "unavailable B target cannot suppress ready A");
    assert!(b.scene.is_none() && !b.needs_next_frame);
    assert!(owners.tree.resolve_widget(&a_handle).is_ok());
    let press = |point| {
        vec![
            FusedInputEvent::PointerDown {
                window_id:   window,
                time:        Instant::now(),
                pos:         point,
                device:      crate::core::event::PointerDevice::Mouse,
                button:      crate::core::event::PointerButton::Primary,
                click_count: 1,
            },
            FusedInputEvent::PointerUp {
                window_id: window,
                time:      Instant::now(),
                pos:       point,
                device:    crate::core::event::PointerDevice::Mouse,
                button:    crate::core::event::PointerButton::Primary,
            },
        ]
    };
    // The full-allocation probe deliberately owned regular hits above the
    // content earlier. Retire that actual owner before interacting with the
    // real control; popup rows then use their own published overlay route.
    owners.tree.remove_node(b_probe);
    frame(&mut owners, 340.0, true, false, Vec::new());
    let trigger = owners.tree.get_absolute_paint_rect(combo).unwrap().center();
    frame(&mut owners, 340.0, true, false, press(trigger));
    let popup = owners
        .tree
        .combo_popup_input_geometry(combo_owner)
        .expect("B's genuine painted popup qualifies against B, not the nonspatial root");
    assert_eq!(popup.visible_rows, 2);
    let control = owners.tree.get_absolute_paint_rect(combo).unwrap();
    let detailed = Point::new(
        control.x - popup.scroll_offset.0 + popup.rows.x + popup.rows.width / 2.0,
        control.y - popup.scroll_offset.1 + popup.rows.y + popup.rows.height * 0.75,
    );
    // The full row geometry is published at opening, while the actual hit
    // perimeter follows the ordinary timed reveal. Advance that requested work.
    for _ in 0..30 {
        if owners
            .tree
            .hit_test_for_routing_in_root(detailed.x, detailed.y, Some(b_host))
            .is_some_and(|(hit, origin)| hit.widget_id == combo_owner && origin == crate::core::event::PointerRouteOrigin::Overlay)
        {
            break;
        }
        assert!(owners.tree.node(combo).unwrap().widget.needs_animation(), "the incomplete popup must own its timed continuation");
        frame(&mut owners, 340.0, true, false, Vec::new());
    }
    let hit = owners.tree.hit_test_for_routing_in_root(detailed.x, detailed.y, Some(b_host));
    assert!(
        hit.as_ref()
            .is_some_and(|(hit, origin)| hit.widget_id == combo_owner && *origin == crate::core::event::PointerRouteOrigin::Overlay),
        "actual row must route to B's popup: control={control:?}, popup={popup:?}, point={detailed:?}, hit={hit:?}"
    );
    frame(&mut owners, 340.0, true, false, press(detailed));
    assert_eq!(
        *commits.borrow(),
        [crate::model::selection_resolver::CommittedValue::ExistingOption(
            crate::model::selection_resolver::OptionId::from_raw(1)
        )]
    );
    let a_paint = a_counts.borrow().paint;
    let foreign = owners.tree.add_child(b_host, Box::new(Label::new("B structural change")), None, 1);
    let (a, _) = frame(&mut owners, 340.0, true, false, Vec::new());
    assert!(a.scene.is_none() && !a.visual_changed);
    assert_eq!(a_counts.borrow().paint, a_paint, "a foreign structure revision preserves A fragments");
    owners.tree.remove_node(foreign);
    let (a, _) = frame(&mut owners, 340.0, true, false, Vec::new());
    assert!(a.scene.is_none() && !a.visual_changed);
    assert_eq!(a_counts.borrow().paint, a_paint);
    drop(frame);

    // Two actual scroll mechanisms are pending before Closing: an accepted
    // smooth target in one ScrollArea and a routed touch flick in the other.
    owners
        .tree
        .node_mut(smooth_scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .scroll_to_y(120.0);
    let scroll_rect = owners.tree.get_absolute_paint_rect(scroll).unwrap();
    let origin = Point::new(scroll_rect.x + 20.0, scroll_rect.y + scroll_rect.height - 8.0);
    let start = Instant::now();
    let domain = view.acquired_domain.unwrap();
    for (phase, y, elapsed) in [
        (crate::core::event::TouchPhase::Started, origin.y, 0),
        (crate::core::event::TouchPhase::Moved, origin.y - 30.0, 20),
        (crate::core::event::TouchPhase::Ended, origin.y - 40.0, 25),
    ] {
        let state = owners.domains.state_mut(domain).unwrap();
        let mut events = Vec::new();
        fusion.process_raw_with_gesture_sessions(
            RawInputEvent::Touch {
                window_id: window,
                time: start + std::time::Duration::from_millis(elapsed),
                contact_id: 501,
                phase,
                pos: Point::new(origin.x, y),
            },
            domain,
            &mut state.gesture_registry,
            &owners.tree,
            None,
            &mut events,
        );
        fusion.flush_with_gesture_sessions(&mut events);
        for event in events {
            view.router.route_session_input_event(
                &mut owners.tree,
                event,
                Some(b_host),
                renderer.text_engine_mut(),
                None,
                state,
                &mut owners.root.context.registry.binding_registry,
            );
        }
    }
    assert_eq!(owners.domains.state(domain).unwrap().kinetic_scroll_mount().unwrap().owner(), owners.tree.widget_id_for_node(scroll).unwrap());
    let kinetic_frame = FrameTime {
        now:         start + std::time::Duration::from_millis(55),
        dt:          std::time::Duration::from_millis(16),
        frame_index: 2,
        reason:      FrameReason::Animation,
    };
    {
        let _update = UpdateAuthorityGuard::enter();
        let roots = admitted_window_roots(&owners.root, &owners.tree);
        assert!(owners.tree.advance_kinetic_scroll_in_roots(&kinetic_frame, Some(&roots)), "Alive kinetic owner really advances");
    }
    let scroll_y = |tree: &WidgetTree, node| tree.node(node).unwrap().widget.as_any().downcast_ref::<ScrollArea>().unwrap().visual_scroll_y();
    let kinetic_before = scroll_y(&owners.tree, scroll);
    let smooth_before = scroll_y(&owners.tree, smooth_scroll);
    assert!(kinetic_before > 40.0);
    assert!(owners.tree.any_scroll_needs_animation());
    a_counts.borrow_mut().paused = true;
    owners.tree.intent_buffers_mut().buffer_for(a_owner).push(Box::new(FrameIntent));
    let b_intent_owner = owners.tree.widget_id_for_node(scroll_content).unwrap();
    owners.tree.intent_buffers_mut().buffer_for(b_intent_owner).push(Box::new(FrameIntent));

    // Keep the real Closing host linked through a busy authority guard, then
    // advance only A. No ordinary frame helper may consume or write B's state.
    let domain = view.acquired_domain.unwrap();
    begin_window_retirement(&mut owners.root.context, window, &mut view, None);
    let overlay = owners.coordinator.overlay_domains().clone();
    let guard = overlay.begin_domain_transition(domain).unwrap();
    assert!(
        retire_attachment_owners(
            &mut owners.root,
            &mut owners.tree,
            window,
            &mut view,
            &mut owners.domains,
            renderer.text_engine_mut(),
            &mut owners.compositor,
            &owners.coordinator,
            &mut owners.registry,
            &owners.bindings,
            &mut layer
        )
        .is_err()
    );
    assert!(owners.tree.get_input_projection(scroll_content).is_some());
    let counts = {
        let a = activity.borrow();
        (a.updates, a.layouts, a.syncs, a.projections, a.anchors)
    };
    let roots = admitted_window_roots(&owners.root, &owners.tree);
    assert_eq!(roots, [owners.primary]);
    assert!(owners.tree.any_widget_needs_update(), "the retained B owner still has real demand");
    assert!(!owners.tree.any_widget_needs_update_in_roots(Some(&roots)));
    assert!(!owners.tree.any_scroll_needs_animation_in_roots(Some(&roots)));
    {
        let _update = UpdateAuthorityGuard::enter();
        owners.tree.update_scroll_animations_in_roots(0.1, Some(&roots));
        assert!(!owners.tree.advance_kinetic_scroll_in_roots(
            &FrameTime {
                now: start + std::time::Duration::from_millis(155),
                ..kinetic_frame
            },
            Some(&roots)
        ));
    }
    run_deferred_mutation_phase_in_roots(&mut owners.tree, Some(&roots));
    assert_eq!(a_counts.borrow().intents, 1);
    assert_eq!(activity.borrow().intents, 0);
    assert!(owners.tree.intent_buffers_mut().all_empty());
    assert_eq!(scroll_y(&owners.tree, scroll), kinetic_before);
    assert_eq!(scroll_y(&owners.tree, smooth_scroll), smooth_before);
    let absolute = owners.tree.get_absolute_paint_rect(scroll_content).unwrap();
    let absolute_xy = owners.tree.get_absolute_xy(scroll_content).unwrap();
    let b_owner = owners.tree.widget_id_for_node(scroll_content).unwrap();
    activity.borrow_mut().requested = Some(120.0);
    {
        let _layout = LayoutAuthorityGuard::enter();
        let relative = owners.tree.get_rect(scroll_content).unwrap();
        owners.tree.set_rect(scroll_content, relative.translate(13.0, 0.0));
    }
    owners.tree.mark_layout_dirty(scroll_content);
    owners.tree.begin_layout_transition_frame();
    frame_begin_layout_tracking();
    layer.advance(seconds + 0.016);
    renderer.resize_render_target(a_surface, (380, 180)).unwrap();
    owners.compositor.set_surface_bounds(a_surface, RectF::new(0.0, 0.0, 380.0, 180.0));
    let mut targets = [WindowFrameTarget {
        allocation:               WindowAllocation {
            window:      WindowId::PRIMARY,
            host:        owners.tree.concrete_mount(owners.tree.widget_id_for_node(owners.primary).unwrap()).unwrap(),
            root:        owners.primary,
            constraints: Constraints::tight(Size::new(380.0, 180.0)),
            scale:       1.0,
            target:      Some(renderer.custom_render_target_snapshot(a_surface).unwrap()),
        },
        cache:                    &mut a_cache,
        router:                   &mut a_router,
        pending_focus_reveal:     None,
        pending_tab_strip_reveal: None,
        strip_input_root:         None,
        content_ready:            true,
        requires_output:          false,
    }];
    let continuation = prepare_window_frames(
        &mut owners.tree,
        owners.topology,
        &mut targets,
        &theme,
        &mut renderer,
        2,
        0.016,
        &mut layer,
        &mut transitions,
        &mut owners.domains,
        &mut fusion,
        &mut owners.root.context.signals,
        &mut bindings,
        None,
    )
    .pop()
    .unwrap();
    drop(targets);
    let a = finish_canonical_scene(
        continuation,
        &mut owners.tree,
        &theme,
        &mut renderer,
        &icons,
        &layer,
        &mut Vec::new(),
        TooltipSceneInput::Explicit(None),
        &mut a_recycled,
        &mut a_cache,
        None,
    );
    assert!(a.scene.is_some());
    assert_eq!(LAYOUT_TREE_CALLS_THIS_FRAME.with(|count| count.get()), 1);
    assert_eq!(owners.tree.get_absolute_paint_rect(owners.primary).unwrap().width, 380.0);
    let a_owner = owners.tree.widget_id_for_node(owners.primary).unwrap();
    assert_eq!(owners.tree.layout_transition_store().get_current(a_owner).unwrap().width, 380.0);
    assert_eq!(owners.tree.layout_transition_store().get_current(b_owner), None, "no fresh Closing transition record");
    assert_eq!(owners.tree.get_absolute_paint_rect(scroll_content), Some(absolute));
    assert_eq!(owners.tree.get_absolute_xy(scroll_content), Some(absolute_xy));
    let current = activity.borrow();
    assert_eq!((current.updates, current.layouts, current.syncs, current.projections, current.anchors), counts);
    assert_eq!(current.requested, Some(120.0));
    drop(current);
    assert_eq!(b_state.borrow().left, 0);
    drop(guard);
    retire_attachment_owners(
        &mut owners.root,
        &mut owners.tree,
        window,
        &mut view,
        &mut owners.domains,
        renderer.text_engine_mut(),
        &mut owners.compositor,
        &owners.coordinator,
        &mut owners.registry,
        &owners.bindings,
        &mut layer,
    )
    .unwrap();
    assert_eq!(b_state.borrow().left, 1);
    assert!(owners.tree.node(b_host).is_none());
    assert!(owners.tree.resolve_widget(&a_handle).is_ok());
}

#[test]
fn window_attachment_tests_runtime_and_close_admission_preserve_original_capabilities() {
    let mut owners = Owners::new();
    let (b, _) = owners.queue("B");
    let primary = owners.root.context.window_views.handle(WindowId::PRIMARY).unwrap();
    let mut foreign = Owners::new();
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let mut cx = ScreenContext::new(&mut foreign.root.context, &mut screens, &mut modals, None);
    assert_eq!(cx.request_window_close(&b), Err(WindowAccessError::WrongApp));
    let mut cx = ScreenContext::new(&mut owners.root.context, &mut screens, &mut modals, None);
    assert_eq!(cx.request_window_close(&primary), Err(WindowAccessError::PrimaryWindow));
    cx.request_window_close(&b).unwrap();
    cx.request_window_close(&b).unwrap();
    assert_eq!(cx.app.window_views.closes.len(), 1, "same actual queued destination coalesces");
    drop(cx);
    assert!(take_window_open_request(&mut owners.root).is_none());
    assert_eq!(b.status(), WindowViewStatus::Closed);
    let mut cx = ScreenContext::new(&mut owners.root.context, &mut screens, &mut modals, None);
    assert_eq!(cx.request_window_close(&b), Err(WindowAccessError::Retired));
    let revision = cx.app.window_views.revision;
    cx.app.publish_window_status(b.window_id(), WindowViewStatus::Closed);
    assert_eq!(cx.app.window_views.revision, revision, "unchanged receipt has no work/wake revision");
    let mut unsupported = AppContext::new(Theme::light());
    let mut cx = ScreenContext::new(&mut unsupported, &mut screens, &mut modals, None);
    let (screen, state) = Owner::new("unsupported");
    let options = WindowOptions::new("unsupported", 60, 70);
    let error = cx.open_window(options.clone(), screen).unwrap_err();
    assert_eq!(error.kind(), WindowOpenErrorKind::UnsupportedRuntime);
    let (returned, _) = error.into_parts();
    assert_eq!(returned, options);
    assert_eq!(state.borrow().entered, 0);
    assert!(cx.app.window_views.opens.is_empty());
}

#[test]
fn window_attachment_tests_unavailable_output_does_not_release_unsettled_input_geometry() {
    let mut owners = Owners::new();
    let (_, b) = owners.queue("B geometry");
    let (handle, host, mut view) = owners.attach();
    let window = handle.window_id();
    let content = owners.tree.children(host)[0];
    let field = owners
        .tree
        .add_child(content, Box::new(crate::widgets::text_field::TextField::new().with_text("retained")), None, 2);
    let field_owner = owners.tree.widget_id_for_node(field).unwrap();
    let button = owners.tree.resolve_widget(b.borrow().button.as_ref().unwrap()).unwrap();
    owners.tree.request_widget_enabled(button, false).unwrap();
    owners.tree.deferred_focus = Some(field);
    view.geometry_pending = true;
    view.deferred_input.push_back(DeferredAppInput::Raw(RawInputEvent::PointerMoved {
        window_id: window,
        time:      Instant::now(),
        device:    crate::core::event::PointerDevice::Mouse,
        position:  Point::new(20.0, 20.0),
        delta:     (0.0, 0.0),
    }));
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
    let surface = owners.compositor.create_surface(0, RectF::new(0.0, 0.0, 300.0, 180.0), SceneKey::BASE);
    renderer.register_headless_render_target(surface, (300, 180), 1.0).unwrap();
    let allocation = WindowAllocation {
        window,
        host: owners.tree.concrete_mount(owners.tree.widget_id_for_node(host).unwrap()).unwrap(),
        root: host,
        constraints: Constraints::tight(Size::new(420.0, 230.0)),
        scale: 2.0,
        target: None,
    };
    let theme = Theme::light();
    let mut a_cache = RetainedSceneCache::default();
    let mut a_router = EventRouter::new();
    let mut layer = TransitionLayer::new();
    let mut transitions = ActiveLayoutTransitions::default();
    let mut fusion = InputFusion::new();
    let mut bindings = CustomRenderPresentationBindings::default();
    let mut tick = 0;
    let mut prepare = |owners: &mut Owners, renderer: &mut WgpuRenderer, view: &mut NativeWindowView, fusion: &mut InputFusion| {
        tick += 1;
        layer.advance(tick as f64 * 0.016);
        owners.tree.begin_layout_transition_frame();
        frame_begin_layout_tracking();
        let mut targets = [
            WindowFrameTarget {
                allocation:               WindowAllocation {
                    window:      WindowId::PRIMARY,
                    host:        owners.tree.concrete_mount(owners.tree.widget_id_for_node(owners.primary).unwrap()).unwrap(),
                    root:        owners.primary,
                    constraints: Constraints::tight(Size::new(300.0, 180.0)),
                    scale:       1.0,
                    target:      Some(renderer.custom_render_target_snapshot(surface).unwrap()),
                },
                cache:                    &mut a_cache,
                router:                   &mut a_router,
                pending_focus_reveal:     None,
                pending_tab_strip_reveal: None,
                strip_input_root:         None,
                content_ready:            true,
                requires_output:          false,
            },
            WindowFrameTarget {
                allocation:               allocation.clone(),
                cache:                    &mut view.cache,
                router:                   &mut view.router,
                pending_focus_reveal:     None,
                pending_tab_strip_reveal: None,
                strip_input_root:         None,
                content_ready:            true,
                requires_output:          false,
            },
        ];
        prepare_window_frames(
            &mut owners.tree,
            owners.topology,
            &mut targets,
            &theme,
            renderer,
            tick,
            0.016,
            &mut layer,
            &mut transitions,
            &mut owners.domains,
            fusion,
            &mut owners.root.context.signals,
            &mut bindings,
            None,
        )
        .pop()
        .unwrap()
    };
    let SceneBuildContinuation::Deferred(unavailable) = prepare(&mut owners, &mut renderer, &mut view, &mut fusion) else {
        panic!("B has no target");
    };
    assert!(!unavailable.needs_next_frame, "unavailable output must not spin");
    let label = b.borrow().label.clone().unwrap();
    owners
        .tree
        .update_widget(&label, |label, effects| {
            label.set_text("B projected value needs new geometry");
            effects.invalidate_layout();
        })
        .unwrap();
    assert!(owners.tree.node(host).unwrap().dirty_layout);
    assert!(owners.tree.has_pending_widget_availability_in_root(host));
    assert!(!attachment_geometry_ready(&owners.tree, &allocation));
    assert!(!settle_retained_window_geometry(&mut view, &mut owners.tree, &mut owners.domains, &mut renderer, &allocation));
    assert!(view.geometry_pending);
    assert_eq!(view.deferred_input.len(), 1);
    assert_eq!(owners.tree.deferred_focus, Some(field));
    assert_eq!(owners.domains.resolve_window_mut(window).unwrap().focus_manager.focused(), None);

    // The genuine existing role cutoff runs, then the common Layout publishes
    // the completed basis. The target deliberately stays unavailable.
    with_attachment_text_scale(&mut renderer, allocation.scale, |renderer| {
        crate::core::widget_availability::apply_pending_widget_availability_in_root(
            &mut owners.tree,
            &mut view.router,
            &mut fusion,
            owners.domains.resolve_window_mut(window).unwrap(),
            renderer.text_engine_mut(),
            host,
            false,
        );
    });
    let SceneBuildContinuation::Deferred(unavailable) = prepare(&mut owners, &mut renderer, &mut view, &mut fusion) else {
        panic!("target remains unavailable");
    };
    assert!(!unavailable.needs_next_frame);
    assert!(attachment_geometry_ready(&owners.tree, &allocation));
    assert!(settle_retained_window_geometry(&mut view, &mut owners.tree, &mut owners.domains, &mut renderer, &allocation));
    assert!(!view.geometry_pending);
    assert_eq!(owners.tree.deferred_focus, None);
    assert_eq!(owners.domains.resolve_window_mut(window).unwrap().focus_manager.focused(), Some(field_owner));
    assert_eq!(renderer.text_engine_mut().scale(), 1.0, "focus callback restores Primary shaping basis");
    let mut events = Vec::new();
    fuse_deferred_raw_prefix(&mut view.deferred_input, &mut events, &mut fusion, &owners.tree, &mut owners.domains, allocation.scale);
    fusion.flush_with_gesture_sessions(&mut events);
    assert!(view.deferred_input.is_empty());
    assert!(events.iter().any(|event| event.event().window_id() == window));
}

struct CaptureOwner {
    id:      crate::utils::id::WidgetInternalId,
    name:    &'static str,
    domain:  InteractionDomainId,
    overlay: OverlayDomainCoordinator,
    log:     Rc<RefCell<Vec<(&'static str, &'static str, bool)>>>,
    scales:  Rc<RefCell<Vec<(&'static str, Option<f32>)>>>,
}
impl CaptureOwner {
    fn note(&self, event: &'static str) {
        // Callback acquisition succeeding also proves the projection token was
        // released before invoking a real Widget lifecycle owner.
        let guard = self.overlay.begin_domain_transition(self.domain).unwrap();
        let active = self.overlay.active_binding_guarded(&guard).unwrap().is_some();
        self.log.borrow_mut().push((self.name, event, active));
    }
}
impl crate::core::widget::WidgetDowncast for CaptureOwner {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
impl crate::core::widget::Widget for CaptureOwner {
    fn id(&self) -> crate::utils::id::WidgetInternalId {
        self.id
    }
    fn focusable(&self) -> bool {
        true
    }
    fn capture_eligible(&self) -> bool {
        true
    }
    fn layout(&mut self, _: &mut LayoutContext, c: Constraints, _: &[NodeId]) -> crate::core::layout::LayoutResult {
        crate::core::layout::LayoutResult::fit(c.constrain(Size::new(80.0, 30.0)))
    }
    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}
    fn on_capture_enter(&mut self, _: &mut crate::core::widget::EventContext) {
        self.note("capture-enter");
    }
    fn on_capture_leave(&mut self, cx: &mut crate::core::widget::EventContext) {
        self.scales
            .borrow_mut()
            .push(("capture-leave", cx.try_text_engine().and_then(|text| text.current_shaping_scale().ok())));
        self.note("capture-leave");
    }
    fn on_blur(&mut self, cx: &mut crate::core::widget::EventContext) {
        self.scales
            .borrow_mut()
            .push(("blur", cx.try_text_engine().and_then(|text| text.current_shaping_scale().ok())));
        self.note("blur");
    }
    fn on_unmount(&mut self) {
        self.note("unmount");
    }
}

#[test]
fn window_attachment_tests_capture_cancellation_precedes_local_overlay_restore_and_unmount() {
    use crate::core::{
        focus_authority::{FocusDomainAddition, FocusDomainId, FocusResolver, FocusTargetRegistration},
        overlay_domain_coordinator::{
            OverlayActivationAdmission, OverlayFrameDescriptor, OverlayFrameId, OverlayOwnerId, OverlayOwnerLifecyclePort, OverlayStackDescriptor,
            OverlayStackId,
        },
    };
    let mut owners = Owners::new();
    owners.queue("B");
    let (handle, host, mut view) = owners.attach();
    let window = handle.window_id();
    let domain = view.acquired_domain.unwrap();
    let overlay = owners.coordinator.overlay_domains().clone();
    let log = Rc::new(RefCell::new(Vec::new()));
    let scales = Rc::new(RefCell::new(Vec::new()));
    let mut insert = |name| {
        owners.tree.add_child(
            host,
            Box::new(CaptureOwner {
                id: crate::utils::id::WidgetInternalId::new(),
                name,
                domain,
                overlay: overlay.clone(),
                log: log.clone(),
                scales: scales.clone(),
            }),
            None,
            0,
        )
    };
    let base = insert("base");
    let editor = insert("overlay editor");
    let base_id = owners.tree.widget_id_for_node(base).unwrap();
    let editor_id = owners.tree.widget_id_for_node(editor).unwrap();
    let base_focus = FocusDomainId(601);
    let editor_focus = FocusDomainId(602);
    let guard = overlay.begin_domain_transition(domain).unwrap();
    let manager = &mut owners.domains.state_mut(domain).unwrap().focus_manager;
    let prepared = FocusResolver::new()
        .prepare_focus_domain_graph_mutation(
            guard.focus_capability(),
            manager,
            &[FocusDomainAddition::new(base_focus, None), FocusDomainAddition::new(editor_focus, None)],
            &[],
            vec![],
            None,
        )
        .unwrap();
    FocusResolver::new().commit_focus_domain_graph_mutation(guard.focus_capability(), prepared);
    let prepared = FocusResolver::new()
        .prepare_focus_target_mutation(
            guard.focus_capability(),
            manager,
            &[
                FocusTargetRegistration::new(base_focus, base_id, None, true),
                FocusTargetRegistration::new(editor_focus, editor_id, None, true),
            ],
            &[],
        )
        .unwrap();
    FocusResolver::new().commit_focus_target_mutation(guard.focus_capability(), prepared);
    let prepared = FocusResolver::new()
        .prepare_focus_domain_activation(guard.focus_capability(), manager, base_focus)
        .unwrap();
    FocusResolver::new().commit_focus_domain_activation(guard.focus_capability(), prepared);
    drop(guard);
    view.router
        .request_focus_for_widget(&mut owners.tree, base_id, owners.domains.state_mut(domain).unwrap());
    let owner = OverlayOwnerId(603);
    let stack = OverlayStackId(604);
    let port = OverlayOwnerLifecyclePort::new(
        owner,
        domain,
        vec![OverlayStackDescriptor::new(
            stack,
            vec![OverlayFrameDescriptor::new(OverlayFrameId(605), editor_focus, SurfaceId::test_id(606))],
        )],
    )
    .unwrap();
    overlay.register_owner(port, OverlayActivationAdmission::DomainLocal).unwrap();
    overlay.activate_owner(&mut owners.domains, owner, stack, None).unwrap();
    view.router
        .request_focus_for_widget(&mut owners.tree, editor_id, owners.domains.state_mut(domain).unwrap());
    view.router
        .enter_capture_for_widget(&mut owners.tree, editor_id, editor, owners.domains.state_mut(domain).unwrap());
    assert_eq!(owners.domains.state(domain).unwrap().keyboard_mode, KeyboardAuthorityMode::Capture);
    log.borrow_mut().clear();
    scales.borrow_mut().clear();
    begin_window_retirement(&mut owners.root.context, window, &mut view, None);
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
    renderer.text_engine_mut().set_scale(1.0);
    let mut layer = TransitionLayer::new();
    let scale = owners.tree.geometry_scale_for(host).unwrap();
    assert_eq!(scale, 2.0);
    let busy = overlay.begin_domain_transition(domain).unwrap();
    assert!(
        with_attachment_text_scale(&mut renderer, scale, |renderer| retire_attachment_owners(
            &mut owners.root,
            &mut owners.tree,
            window,
            &mut view,
            &mut owners.domains,
            renderer.text_engine_mut(),
            &mut owners.compositor,
            &owners.coordinator,
            &mut owners.registry,
            &owners.bindings,
            &mut layer,
        ))
        .is_err()
    );
    assert_eq!(renderer.text_engine_mut().scale(), 1.0, "refused retirement restores the incoming basis");
    assert!(scales.borrow().is_empty());
    drop(busy);
    with_attachment_text_scale(&mut renderer, scale, |renderer| {
        retire_attachment_owners(
            &mut owners.root,
            &mut owners.tree,
            window,
            &mut view,
            &mut owners.domains,
            renderer.text_engine_mut(),
            &mut owners.compositor,
            &owners.coordinator,
            &mut owners.registry,
            &owners.bindings,
            &mut layer,
        )
    })
    .unwrap();
    assert_eq!(renderer.text_engine_mut().scale(), 1.0);
    assert_eq!(*scales.borrow(), [("capture-leave", Some(2.0)), ("blur", Some(2.0))]);
    let log = log.borrow();
    assert_eq!(&log[..2], &[("overlay editor", "capture-leave", true), ("overlay editor", "blur", true)]);
    assert_eq!(log.iter().filter(|(_, event, _)| *event == "capture-leave").count(), 1);
    assert!(!log.iter().any(|(name, event, _)| *name == "base" && matches!(*event, "capture-enter" | "blur")));
    assert!(log.iter().filter(|(_, event, _)| *event == "unmount").all(|(_, _, active)| !active));
    assert_eq!(log.iter().filter(|(_, event, _)| *event == "unmount").count(), 2);
    assert!(owners.domains.state(domain).is_none());
}

#[test]
fn window_attachment_tests_popped_context_commands_and_retired_continuation_remain_local() {
    let mut owners = Owners::new();
    let (_, b) = owners.queue("B");
    let (handle, host, mut view) = owners.attach();
    let window = handle.window_id();
    let domain = view.acquired_domain.unwrap();
    let mut text = FontManagerTextEngine::new_with_system_ui();
    let a = owners.a.borrow().label.clone().unwrap();
    let old_b = b.borrow().label.clone().unwrap();
    b.borrow_mut().operation = Some(ContextOperation::ModalRebuild);
    owners.root.with_window_composition(window, &mut owners.tree, |root, tree| {
        root.flush_pending_actions_all(tree);
        root.process_nav_queue_with_actions(tree, &mut view.router, owners.domains.state_mut(domain).unwrap(), &mut text);
        root.rebuild_active_view(tree);
    });
    assert!(owners.tree.resolve_widget(&old_b).is_ok(), "no-modal rebuild remains no-op");
    b.borrow_mut().operation = Some(ContextOperation::Invalidate);
    owners.root.with_window_composition(window, &mut owners.tree, |root, tree| {
        root.flush_pending_actions_all(tree);
        root.process_nav_queue_with_actions(tree, &mut view.router, owners.domains.state_mut(domain).unwrap(), &mut text);
        root.rebuild_active_view(tree);
    });
    assert!(owners.tree.resolve_widget(&old_b).is_err());
    assert!(owners.tree.resolve_widget(&a).is_ok());
    let (pushed, pushed_state) = Owner::new("pushed");
    b.borrow_mut().operation = Some(ContextOperation::Push(Box::new(pushed)));
    owners.root.with_window_composition(window, &mut owners.tree, |root, tree| {
        root.flush_pending_actions_all(tree);
        root.process_nav_queue_with_actions(tree, &mut view.router, owners.domains.state_mut(domain).unwrap(), &mut text);
        root.rebuild_active_view(tree);
    });
    assert_eq!(pushed_state.borrow().entered, 1);
    pushed_state.borrow_mut().operation = Some(ContextOperation::Pop);
    owners.root.with_window_composition(window, &mut owners.tree, |root, tree| {
        root.flush_pending_actions_all(tree);
        root.process_nav_queue_with_actions(tree, &mut view.router, owners.domains.state_mut(domain).unwrap(), &mut text);
        root.rebuild_active_view(tree);
    });
    assert_eq!(pushed_state.borrow().left, 1);
    let (replaced, state) = Owner::new("B");
    let (stale_modal, stale) = Owner::new("obsolete modal");
    b.borrow_mut().operation = Some(ContextOperation::ReplaceThenModal(Box::new(replaced), Box::new(stale_modal)));
    owners.root.with_window_composition(window, &mut owners.tree, |root, tree| {
        root.flush_pending_actions_all(tree);
        root.process_nav_queue_with_actions(tree, &mut view.router, owners.domains.state_mut(domain).unwrap(), &mut text);
        root.rebuild_active_view(tree);
        root.index_screen_actions();
    });
    assert_eq!(state.borrow().entered, 1);
    assert_eq!(stale.borrow().entered, 0);
    assert_eq!(stale.borrow().dropped, 1, "the second request is revalidated after its predecessor retires the origin");
    state.borrow_mut().defer = true;
    owners.domains.set_active_window(Some(window));
    let outcome = owners
        .root
        .with_window_composition(window, &mut owners.tree, |root, tree| {
            root.invoke_action_in_domain(
                tree,
                &mut view.router,
                &mut owners.domains,
                &mut text,
                ActionExposure::new(COMMAND.request(()), ActionTarget::contextual()),
            )
        })
        .unwrap();
    let ActionOutcome::Deferred(token) = outcome else {
        panic!("real operation must defer");
    };
    let (queued, queued_state) = Owner::new("queued before Closing");
    state.borrow_mut().operation = Some(ContextOperation::Push(Box::new(queued)));
    let (leave, leave_state) = Owner::new("queued during leave");
    state.borrow_mut().leave_command = Some(Box::new(leave));
    owners
        .root
        .with_window_composition(window, &mut owners.tree, |root, tree| root.flush_pending_actions_all(tree));
    begin_window_retirement(&mut owners.root.context, window, &mut view, None);
    let mut layer = TransitionLayer::new();
    retire_attachment_owners(
        &mut owners.root,
        &mut owners.tree,
        window,
        &mut view,
        &mut owners.domains,
        &mut text,
        &mut owners.compositor,
        &owners.coordinator,
        &mut owners.registry,
        &owners.bindings,
        &mut layer,
    )
    .unwrap();
    assert!(owners.tree.node(host).is_none());
    assert!(owners.root.context.window_views.commands.is_empty());
    assert_eq!(queued_state.borrow().dropped, 1);
    assert_eq!(queued_state.borrow().entered, 0);
    assert_eq!(leave_state.borrow().dropped, 1, "Closing on_leave refuses and drops its owned request immediately");
    assert_eq!(leave_state.borrow().entered, 0);
    assert_eq!(state.borrow().completed, 0);
    // This fixture acquired no OS/target resources: its physical subset is empty.
    let life = owners.root.context.window_views.lifecycle.clone();
    life.borrow_mut().finalize_domain_teardown(domain);
    life.borrow_mut().finalize_window_teardown(window);
    let (_, fresh) = owners.queue("B");
    let (new_handle, _, mut new_view) = owners.attach();
    assert_ne!(handle, new_handle);
    fresh.borrow_mut().answer = Some(token);
    owners
        .root
        .with_window_composition(new_handle.window_id(), &mut owners.tree, |root, tree| root.flush_pending_actions_all(tree));
    assert_eq!(fresh.borrow().accepted_answer, Some(false), "old continuation refuses before the identical subject's reducer");
    assert_eq!(fresh.borrow().completed, 0);
    assert!(owners.tree.resolve_widget(&a).is_ok());
    owners.domains.set_active_window(Some(new_handle.window_id()));
    let outcome = owners
        .root
        .with_window_composition(new_handle.window_id(), &mut owners.tree, |root, tree| {
            root.invoke_action_in_domain(
                tree,
                &mut new_view.router,
                &mut owners.domains,
                &mut text,
                ActionExposure::new(COMMAND.request(()), ActionTarget::contextual()),
            )
        })
        .unwrap();
    assert_eq!(outcome, ActionOutcome::Handled);
    assert_eq!(fresh.borrow().executed, 1);
}

struct TransferProducer {
    id:          crate::utils::id::WidgetInternalId,
    link:        Option<crate::three_d::FlatViewport3DLinkId>,
    pending:     Option<(crate::three_d::RenderSnapshot, crate::three_d::ModelState, crate::three_d::ViewDescriptor3)>,
    correlation: u64,
    visits:      Rc<RefCell<Vec<f32>>>,
}
impl crate::core::widget::WidgetDowncast for TransferProducer {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
impl crate::core::widget::Widget for TransferProducer {
    fn id(&self) -> crate::utils::id::WidgetInternalId {
        self.id
    }
    fn hit_testable(&self) -> bool {
        false
    }
    fn needs_update(&self) -> bool {
        self.pending.is_some()
    }
    fn update(&mut self, dt: f32, cx: &mut crate::core::widget::UpdateContext) {
        if let Some((snapshot, model, view)) = self.pending.take() {
            self.visits.borrow_mut().push(dt);
            assert_eq!(
                cx.publish_flat_viewport3d_request(
                    self.link.as_ref().unwrap(),
                    self.correlation,
                    crate::three_d::Viewport3DViewRevision::new(2),
                    view,
                    snapshot,
                    model,
                    crate::three_d::SampleCount3D::ONE
                ),
                Ok(crate::three_d::FlatViewport3DPublicationStatus::AcceptedForCutoff)
            );
        }
    }
    fn layout(&mut self, _: &mut LayoutContext, c: Constraints, _: &[NodeId]) -> crate::core::layout::LayoutResult {
        crate::core::layout::LayoutResult::fit(c.constrain(Size::new(10.0, 10.0)))
    }
    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}
}

#[test]
fn window_attachment_tests_two_timed_producers_share_one_actual_g1_cutoff_and_target_preparation() {
    use crate::three_d::{FlatViewport3DTransferOutcome, FlatViewport3DTransferStage, SampleCount3D, Viewport3D, Viewport3DViewRevision};
    let context = AppContext::new_with_flat_viewport3d_transfer_capacity(Theme::light(), std::num::NonZeroUsize::new(2).unwrap()).unwrap();
    let mut owners = Owners::with_context(context);
    owners.queue("B");
    let (handle, b_host, mut b_view) = owners.attach();
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
    let (context, snapshot, model, view) = crate::tests::retained_window_transfer_inputs(&renderer);
    let mut links = Vec::new();
    let mut viewports = Vec::new();
    let mut visits = Vec::new();
    let mut surfaces = Vec::new();
    for (index, host) in [owners.primary, b_host].into_iter().enumerate() {
        let visit = Rc::new(RefCell::new(Vec::new()));
        let source = owners.tree.add_child(
            host,
            Box::new(TransferProducer {
                id:          crate::utils::id::WidgetInternalId::new(),
                link:        None,
                pending:     Some((snapshot.clone(), model.clone(), view)),
                correlation: 100 + index as u64,
                visits:      visit.clone(),
            }),
            None,
            0,
        );
        let target = owners.tree.add_child(
            host,
            Box::new(Viewport3D::new(context.clone(), Viewport3DViewRevision::new(1), view, snapshot.clone(), model.clone(), SampleCount3D::ONE).unwrap()),
            None,
            0,
        );
        let source_id = owners.tree.widget_id_for_node(source).unwrap();
        let target_id = owners.tree.widget_id_for_node(target).unwrap();
        let link = owners.root.context.admit_flat_viewport3d_link(&mut owners.tree, source_id, target_id).unwrap();
        owners
            .tree
            .node_mut(source)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<TransferProducer>()
            .unwrap()
            .link = Some(link.clone());
        links.push(link);
        viewports.push(target);
        visits.push(visit);
        let surface = owners.compositor.create_surface(0, RectF::new(0.0, 0.0, 96.0, 72.0), SceneKey::BASE);
        renderer
            .register_headless_render_target(surface, (96 << index, 72 << index), (1 << index) as f32)
            .unwrap();
        surfaces.push(surface);
    }
    let mut a_cache = RetainedSceneCache::default();
    let mut a_router = EventRouter::new();
    let mut targets = [
        WindowFrameTarget {
            allocation:               WindowAllocation {
                window:      WindowId::PRIMARY,
                host:        owners.tree.concrete_mount(owners.tree.widget_id_for_node(owners.primary).unwrap()).unwrap(),
                root:        owners.primary,
                constraints: Constraints::tight(Size::new(96.0, 72.0)),
                scale:       1.0,
                target:      Some(renderer.custom_render_target_snapshot(surfaces[0]).unwrap()),
            },
            cache:                    &mut a_cache,
            router:                   &mut a_router,
            pending_focus_reveal:     None,
            pending_tab_strip_reveal: None,
            strip_input_root:         None,
            content_ready:            true,
            requires_output:          false,
        },
        WindowFrameTarget {
            allocation:               WindowAllocation {
                window:      handle.window_id(),
                host:        owners.tree.concrete_mount(owners.tree.widget_id_for_node(b_host).unwrap()).unwrap(),
                root:        b_host,
                constraints: Constraints::tight(Size::new(96.0, 72.0)),
                scale:       2.0,
                target:      Some(renderer.custom_render_target_snapshot(surfaces[1]).unwrap()),
            },
            cache:                    &mut b_view.cache,
            router:                   &mut b_view.router,
            pending_focus_reveal:     None,
            pending_tab_strip_reveal: None,
            strip_input_root:         None,
            content_ready:            true,
            requires_output:          false,
        },
    ];
    let attempt = crate::core::frame_realization::AppFrameAttempts::new().next();
    let mut layer = TransitionLayer::new();
    let mut transitions = ActiveLayoutTransitions::new();
    let mut fusion = InputFusion::new();
    let mut bindings = CustomRenderPresentationBindings::default();
    frame_begin_layout_tracking();
    let _prepared = prepare_window_frames(
        &mut owners.tree,
        owners.topology,
        &mut targets,
        &Theme::light(),
        &mut renderer,
        1,
        0.016,
        &mut layer,
        &mut transitions,
        &mut owners.domains,
        &mut fusion,
        &mut owners.root.context.signals,
        &mut bindings,
        owners.root.context.flat_viewport3d_transfers.as_deref_mut().map(|owner| (owner, Some(attempt))),
    );
    assert_eq!(LAYOUT_TREE_CALLS_THIS_FRAME.with(|count| count.get()), 1);
    for index in 0..2 {
        assert_eq!(*visits[index].borrow(), [0.016]);
        let result = owners.root.context.flat_viewport3d_link_result(&links[index]).unwrap().unwrap();
        assert_eq!(result.cutoff_frame, Some(attempt));
        assert_eq!(result.stage, FlatViewport3DTransferStage::Settled(FlatViewport3DTransferOutcome::Transferred));
        let viewport = owners
            .tree
            .node(viewports[index])
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<Viewport3D>()
            .unwrap();
        assert_eq!(viewport.current_prepared_target().unwrap().surface_id(), surfaces[index]);
        assert_eq!(viewport.status_for(surfaces[index]).unwrap().committed().unwrap().view_revision(), Viewport3DViewRevision::new(2));
        assert!(viewport.status_for(surfaces[1 - index]).is_none(), "membership is checked before target preparation");
    }
}

#[test]
fn window_attachment_tests_startup_and_partial_target_failure_retire_only_the_acquired_subset() {
    let mut owners = Owners::new();
    let (_, state) = owners.queue("startup failure");
    state.borrow_mut().startup_failure = true;
    let (handle, _, mut view) = owners.attach();
    let window = handle.window_id();
    let failure = owners
        .root
        .with_window_composition(window, &mut owners.tree, |root, _| root.startup_ready())
        .unwrap()
        .unwrap_err();
    begin_window_retirement(
        &mut owners.root.context,
        window,
        &mut view,
        Some(WindowViewFailure {
            kind:    WindowViewFailureKind::ContentStartup,
            message: failure,
        }),
    );
    let mut text = FontManagerTextEngine::new_with_system_ui();
    let mut layer = TransitionLayer::new();
    retire_attachment_owners(
        &mut owners.root,
        &mut owners.tree,
        window,
        &mut view,
        &mut owners.domains,
        &mut text,
        &mut owners.compositor,
        &owners.coordinator,
        &mut owners.registry,
        &owners.bindings,
        &mut layer,
    )
    .unwrap();
    assert_eq!(state.borrow().left, 1);
    assert!(matches!(
        handle.status(),
        WindowViewStatus::Closing {
            failure: Some(WindowViewFailure {
                kind: WindowViewFailureKind::ContentStartup,
                ..
            }),
        }
    ));
    assert!(owners.tree.resolve_widget(owners.a.borrow().label.as_ref().unwrap()).is_ok());

    let (queued, never_entered) = owners.queue("partial");
    let request = owners.root.context.window_views.opens.pop_front().unwrap();
    drop(request);
    let window = queued.window_id();
    let domain = owners.domains.register_window(window);
    let life = owners.root.context.window_views.lifecycle.clone();
    assert!(life.borrow_mut().register_window(window));
    assert!(life.borrow_mut().register_domain(domain));
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
    let surface = owners.compositor.create_surface(1, RectF::new(0.0, 0.0, 100.0, 100.0), SceneKey::BASE);
    renderer.register_headless_render_target(surface, (100, 100), 1.0).unwrap();
    let refusal = renderer.register_headless_render_target(surface, (100, 100), 1.0).unwrap_err();
    let mut partial = NativeWindowView::new(&Theme::light());
    partial.acquired_domain = Some(domain);
    partial.acquired_target = true;
    begin_window_retirement(
        &mut owners.root.context,
        window,
        &mut partial,
        Some(WindowViewFailure {
            kind:    WindowViewFailureKind::RenderTargetCreation,
            message: format!("{refusal:?}"),
        }),
    );
    retire_attachment_owners(
        &mut owners.root,
        &mut owners.tree,
        window,
        &mut partial,
        &mut owners.domains,
        &mut text,
        &mut owners.compositor,
        &owners.coordinator,
        &mut owners.registry,
        &owners.bindings,
        &mut layer,
    )
    .unwrap();
    assert_eq!(never_entered.borrow().entered, 0);
    assert_eq!(never_entered.borrow().left, 0);
    assert!(owners.domains.state(domain).is_none());
    assert!(renderer.target_has_active_extent(surface), "authority teardown does not prematurely lose an acquired physical target");
    renderer.unregister_render_target(surface).unwrap();
    assert!(owners.compositor.destroy_surface(surface));
    life.borrow_mut().finalize_domain_teardown(domain);
    life.borrow_mut().finalize_window_teardown(window);
    let failure = partial.closing.unwrap().failure.unwrap();
    owners.root.context.publish_window_status(window, WindowViewStatus::Failed(failure));
    assert!(matches!(
        queued.status(),
        WindowViewStatus::Failed(WindowViewFailure {
            kind: WindowViewFailureKind::RenderTargetCreation,
            ..
        })
    ));
}

#[test]
fn window_attachment_tests_registered_navigation_sources_retire_after_full_live_host_projection_clear() {
    use crate::{
        core::{
            focus_authority::{FocusDomainAddition, FocusDomainId, FocusResolver},
            frame_projection_binding_registry::NavigationProjectionSource,
            navigation_domain_router::NavigationRootFocusBindingPortId,
            navigation_orchestrator::NavigationRootId,
            overlay_domain_coordinator::{OverlayOwnerId, OverlayOwnerLifecyclePort},
        },
        model::navigation_host::{NavigationHost, NavigationNodeId},
    };
    let mut owners = Owners::new();
    owners.queue("B");
    let (handle, host, mut view) = owners.attach();
    let window = handle.window_id();
    let domain = view.acquired_domain.unwrap();
    let keys = SharedSceneKeyAllocator::new(50_000);
    let mut surfaces = Vec::new();
    for (index, domain) in [InteractionDomainId::PRIMARY, domain].into_iter().enumerate() {
        let id = 901 + index as u32;
        owners
            .coordinator
            .prepare_root_admission(
                &mut owners.domains,
                &mut owners.registry,
                &mut owners.compositor,
                domain,
                NavigationRootId(id),
                NavigationHost::new(NavigationNodeId(id)),
                RectF::new(0.0, 0.0, 300.0, 180.0),
                Box::new(keys.clone()),
                OverlayOwnerLifecyclePort::new(OverlayOwnerId(u64::from(id)), domain, vec![]).unwrap(),
                NavigationRootFocusBindingPortId(u64::from(id)),
                &[FocusDomainAddition::new(FocusDomainId(u64::from(id)), None)],
                FocusDomainId(u64::from(id)),
            )
            .unwrap()
            .commit();
        let root = owners.registry.root(NavigationRootId(id)).unwrap();
        surfaces.push(root.surface_for_node(root.current_node()).unwrap());
    }
    let overlay = owners.coordinator.overlay_domains().clone();
    let guard = overlay.begin_domain_transition(domain).unwrap();
    owners
        .bindings
        .install_or_replace(
            FrameProjectionAuthorityAccess::new(&owners.domains, &overlay, &FocusResolver::new())
                .with_registered_roots(&owners.registry, owners.coordinator.navigation_domains()),
            owners.root.projection_window_access(window, &owners.compositor, &mut owners.tree).unwrap(),
            ScreenHostProjectionKey::new(window, host),
            FrameProjectionBinding::new(domain, vec![NavigationProjectionSource::registered_root(NavigationRootId(902))]),
            &guard,
        )
        .unwrap();
    drop(guard);
    begin_window_retirement(&mut owners.root.context, window, &mut view, None);
    let mut text = FontManagerTextEngine::new_with_system_ui();
    let mut layer = TransitionLayer::new();
    retire_attachment_owners(
        &mut owners.root,
        &mut owners.tree,
        window,
        &mut view,
        &mut owners.domains,
        &mut text,
        &mut owners.compositor,
        &owners.coordinator,
        &mut owners.registry,
        &owners.bindings,
        &mut layer,
    )
    .unwrap();
    assert!(owners.bindings.guard_identity(ScreenHostProjectionKey::new(window, host)).is_none());
    assert!(owners.registry.root(NavigationRootId(902)).is_none());
    assert!(owners.registry.root(NavigationRootId(901)).is_some());
    let live: Vec<_> = owners.compositor.snapshot_multi().iter().map(|surface| surface.id).collect();
    assert!(live.contains(&surfaces[0]));
    assert!(!live.contains(&surfaces[1]));
    assert!(!owners.compositor.destroy_surface(surfaces[1]), "the domain transaction already owns this destruction");
    assert!(owners.tree.resolve_widget(owners.a.borrow().label.as_ref().unwrap()).is_ok());
}
