use super::*;
#[path = "hal421_choice_tests.rs"]
mod hal421_choice_tests;
pub(crate) use hal421_choice_tests::hal421_render_witness;
#[path = "hal422_bar_tests.rs"]
mod bar_customization_tests;
use crate::{
    core::{
        app::anchored_popover::{self, PopoverCloseReason, PopoverHandle, PopoverOpenError, PopoverStatus},
        composition::{flex, open_popover, widget},
        layout::{Alignment, EdgeInsets, FlexParams},
        paint::Color,
        widget_tree::WidgetHandle,
    },
    model::{date_time::DateTimeSelection, date_value::DateValue},
    widgets::{button::Button, date_time_picker::DateTimePicker, flex::Flex, label::Label},
};
#[cfg(target_os = "macos")]
pub(crate) use bar_customization_tests::hal422_render_witness;
#[cfg(target_os = "macos")]
pub(crate) use bar_customization_tests::records_trigger_render_witness;

#[derive(Default)]
struct Observed {
    anchor:          Option<WidgetHandle<Button>>,
    peer:            Option<WidgetHandle<Button>>,
    handle:          Option<PopoverHandle>,
    controls:        Option<(WidgetHandle<Button>, WidgetHandle<Button>)>,
    error:           Option<PopoverOpenError>,
    base_deliveries: usize,
}
struct PopoverScreen {
    observed:   Rc<RefCell<Observed>>,
    open:       Rc<Cell<bool>>,
    close:      Rc<Cell<bool>>,
    calls:      Rc<Cell<usize>>,
    background: Rc<Cell<usize>>,
}
impl Screen for PopoverScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let open = self.open.clone();
        let background = self.background.clone();
        let (anchor, peer) = cx
            .mount(flex(
                Flex::column().with_align_items(Alignment::Stretch),
                (
                    widget(Button::with_text("Filters").on_click(move || open.set(true)))
                        .with_flex(FlexParams::fixed(32.0))
                        .capture(),
                    widget(Button::with_text("Backdrop action").on_click(move || background.set(background.get() + 1)))
                        .with_flex(FlexParams::fixed(40.0))
                        .capture(),
                ),
            ))
            .unwrap();
        let mut observed = self.observed.borrow_mut();
        observed.anchor = Some(anchor);
        observed.peer = Some(peer);
    }
    fn update(&mut self, tree: &mut WidgetTree) {
        if self.close.replace(false) {
            assert!(self.observed.borrow().handle.as_ref().unwrap().close(tree));
        }
        if self.open.replace(false) {
            let calls = self.calls.clone();
            let close = self.close.clone();
            let anchor = self.observed.borrow().anchor.clone().unwrap();
            let result = open_popover(
                tree,
                &anchor,
                flex(
                    Flex::column()
                        .with_spacing(4.0)
                        .with_padding(EdgeInsets::all(8.0))
                        .with_background(Color::WHITE),
                    (
                        widget(Button::with_text("Inside").on_click(move || calls.set(calls.get() + 1)))
                            .with_flex(FlexParams::fixed(24.0))
                            .capture(),
                        widget(Button::with_text("Cancel").on_click(move || close.set(true)))
                            .with_flex(FlexParams::fixed(24.0))
                            .capture(),
                    ),
                ),
            );
            let mut observed = self.observed.borrow_mut();
            match result {
                Ok((handle, controls)) => {
                    observed.handle = Some(handle);
                    observed.controls = Some(controls);
                }
                Err(error) => observed.error = Some(error),
            }
        }
    }
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
    fn handle_input(&mut self, _: &FusedInputEvent, _: &mut ScreenContext<'_>) -> bool {
        self.observed.borrow_mut().base_deliveries += 1;
        false
    }
}

struct Scenario {
    f:          NativeFixture,
    observed:   Rc<RefCell<Observed>>,
    open:       Rc<Cell<bool>>,
    close:      Rc<Cell<bool>>,
    calls:      Rc<Cell<usize>>,
    background: Rc<Cell<usize>>,
    frames:     RetainedSceneTestHarness,
    scale:      f32,
    time:       Instant,
}
struct NativeFixture {
    app:      AppRoot,
    tree:     WidgetTree,
    root:     NodeId,
    topology: NodeId,
    router:   EventRouter,
    domains:  InteractionDomains,
    fusion:   InputFusion,
    text:     FontManagerTextEngine,
    ticker:   EngineTicker,
}
impl Scenario {
    fn new() -> Self {
        let mut tree = WidgetTree::new();
        let topology = tree.create_root(Box::new(crate::core::app::window_views::WindowTopologyRoot::new()), None, 0);
        let root = tree.add_child(topology, Box::new(ScreenHost::new()), None, 0);
        let mut f = NativeFixture {
            app: AppRoot::new(AppContext::new(Theme::default()), root),
            tree,
            root,
            topology,
            router: EventRouter::new(),
            domains: InteractionDomains::new(),
            fusion: InputFusion::new(),
            text: FontManagerTextEngine::new_with_system_ui(),
            ticker: EngineTicker::new(Instant::now()),
        };
        anchored_popover::register_native_primary(&mut f.tree, f.root);
        let observed = Rc::new(RefCell::new(Observed::default()));
        let open = Rc::new(Cell::new(false));
        let close = Rc::new(Cell::new(false));
        let calls = Rc::new(Cell::new(0));
        let background = Rc::new(Cell::new(0));
        f.app.push_screen(Box::new(PopoverScreen {
            observed:   observed.clone(),
            open:       open.clone(),
            close:      close.clone(),
            calls:      calls.clone(),
            background: background.clone(),
        }));
        let mut s = Self {
            f,
            observed,
            open,
            close,
            calls,
            background,
            frames: RetainedSceneTestHarness::new(),
            scale: 1.0,
            time: Instant::now(),
        };
        s.settle(320.0, 160.0);
        s
    }
    fn settle(&mut self, w: f32, h: f32) -> RetainedSceneTestFrame {
        for _ in 0..4 {
            let frame = self.frame_once(w, h);
            if !frame.needs_next_frame {
                return frame;
            }
        }
        panic!("ordinary deferred Popover publication did not settle");
    }
    fn frame_once(&mut self, w: f32, h: f32) -> RetainedSceneTestFrame {
        let scale = self.scale;
        let f = &mut self.f;
        let theme = f.app.context.theme.clone();
        f.tree
            .process_composite_choice_work(&mut f.router, f.domains.primary_state_mut(), &mut f.text, 0);
        f.app
            .reconcile_anchored_popover(&mut f.tree, &mut f.router, f.domains.primary_state_mut(), &mut f.text);
        f.app.rebuild_active_view(&mut f.tree);
        f.app
            .reconcile_anchored_popover(&mut f.tree, &mut f.router, f.domains.primary_state_mut(), &mut f.text);
        f.ticker.begin_frame();
        f.text.set_scale(scale);
        f.tree.observe_host_allocation(f.root, Constraints::tight(Size::new(w, h)), scale);
        let appearance = FrameworkAppearanceSnapshot::capture_for_root(&f.domains, WindowId::PRIMARY, &f.tree, f.root);
        publish_framework_appearance(&mut f.tree, &mut self.frames.cache, appearance.as_ref());
        {
            let _update = UpdateAuthorityGuard::enter();
            pre_layout_update_widgets_with_geometry(
                &mut f.tree,
                f.root,
                0.0,
                &mut self.frames.transition_layer,
                &theme,
                appearance.as_ref(),
                None,
                Some(&self.frames.active_layout_transitions),
                scale,
            );
        }
        {
            let _layout = LayoutAuthorityGuard::enter();
            let allocation = crate::core::app::window_views::WindowAllocation {
                window: WindowId::PRIMARY,
                host: f.tree.concrete_mount(f.tree.node(f.root).unwrap().id).unwrap(),
                root: f.root,
                constraints: Constraints::tight(Size::new(w, h)),
                scale,
                target: None,
            };
            crate::core::app::window_views::layout_window_allocations(&mut f.tree, f.topology, &[allocation], |tree, allocation| {
                let mut cx = crate::core::widget::LayoutContext::new(tree, &mut f.text, &theme);
                let size = cx.layout_child(allocation.root, allocation.constraints);
                cx.set_child_rect(allocation.root, RectF::new(0.0, 0.0, size.width, size.height));
            });
            post_layout_resolve_scroll_anchors(&mut f.tree);
            post_layout_sync_scroll_to_lists(&mut f.tree);
            anchored_popover::settle_geometry(&mut f.tree, f.root, scale);
        }
        f.app.publish_modal_composition(&mut f.tree);
        if anchored_popover::pending_publication(&f.tree, f.root) {
            return RetainedSceneTestFrame {
                scene_built:      false,
                visual_changed:   false,
                needs_next_frame: true,
                cache_entries:    self.frames.cache.entries.len(),
                scene_root:       Vec::new(),
                tooltip_triggers: Vec::new(),
                plot_evidence:    Vec::new(),
            };
        }
        let focused = appearance.as_ref().and_then(FrameworkAppearanceSnapshot::active_focused_owner);
        let mode = appearance
            .as_ref()
            .map_or(KeyboardAuthorityMode::Navigation, FrameworkAppearanceSnapshot::keyboard_mode);
        let prepared = finish_scene_preparation(
            &mut f.tree,
            f.root,
            &theme,
            self.frames.transition_layer.timeline(),
            &mut f.text,
            self.frames.frame_time_ms,
            scale,
            None,
            &mut self.frames.custom_render_presentation_bindings,
            &mut self.frames.cache,
            appearance,
            focused,
            mode,
            None,
            Default::default(),
            false,
        );
        let mut tooltip_triggers = Vec::new();
        let outcome = match prepared {
            SceneBuildContinuation::Deferred(outcome) => outcome,
            SceneBuildContinuation::Paint(paint) => resume_scene_paint(
                paint,
                &mut f.tree,
                &theme,
                &mut f.text,
                &crate::core::icons::builtin_registry(),
                &self.frames.transition_layer,
                &mut tooltip_triggers,
                TooltipSceneInput::Explicit(None),
                &mut self.frames.recycled_scene,
                &mut self.frames.cache,
            ),
        };
        let scene_built = outcome.scene.is_some();
        let scene_root = outcome.scene.as_ref().map(|scene| scene.root.clone()).unwrap_or_else(|| {
            self.frames
                .cache
                .entries
                .get(&f.tree.node(f.root).unwrap().id)
                .map(|entry| entry.composed.to_vec())
                .unwrap_or_default()
        });
        if let Some(scene) = outcome.scene {
            self.frames.recycled_scene = Some(scene.into_recycled_storage());
        }
        RetainedSceneTestFrame {
            scene_built,
            visual_changed: outcome.visual_changed,
            needs_next_frame: outcome.needs_next_frame,
            cache_entries: self.frames.cache.entries.len(),
            scene_root,
            tooltip_triggers,
            plot_evidence: outcome.plot_evidence,
        }
    }
    fn open(&mut self) -> PopoverHandle {
        self.open.set(true);
        self.settle(320.0, 160.0);
        assert!(self.observed.borrow().error.is_none(), "{:?}", self.observed.borrow().error);
        let handle = self.observed.borrow().handle.clone().unwrap();
        assert_eq!(
            handle.status(),
            PopoverStatus::Open,
            "mounted geometry: {:?}",
            self.f
                .tree
                .children(self.f.root)
                .into_iter()
                .map(|id| (
                    id,
                    self.f.tree.get_rect(id),
                    self.f.tree.get_cached_size(id),
                    self.f
                        .tree
                        .children(id)
                        .into_iter()
                        .map(|child| (child, self.f.tree.get_rect(child), self.f.tree.get_cached_size(child)))
                        .collect::<Vec<_>>()
                ))
                .collect::<Vec<_>>()
        );
        handle
    }
    fn raw(&mut self, mut raw: RawInputEvent) -> Vec<crate::core::event::SessionQualifiedInput> {
        self.time += std::time::Duration::from_millis(20);
        match &mut raw {
            RawInputEvent::PointerButton { time, .. }
            | RawInputEvent::PointerMoved { time, .. }
            | RawInputEvent::PointerWheel { time, .. }
            | RawInputEvent::Key { time, .. }
            | RawInputEvent::TextInput { time, .. }
            | RawInputEvent::Touch { time, .. }
            | RawInputEvent::FocusChanged { time, .. } => *time = self.time,
            _ => {}
        }
        let f = &mut self.f;
        let mut events = Vec::new();
        f.fusion.process_raw_with_gesture_sessions(
            raw,
            crate::core::event::InteractionDomainId::PRIMARY,
            &mut f.domains.primary_state_mut().gesture_registry,
            &f.tree,
            None,
            &mut events,
        );
        f.fusion.flush_with_gesture_sessions(&mut events);
        for input in &events {
            if dispatch_session_input_to_app_root(&mut f.app, &mut f.tree, &mut f.router, f.domains.primary_state_mut(), input, &mut f.text) {
                continue;
            }
            let root = f.app.active_input_root_node();
            if dispatch_engine_action(
                input.event(),
                &mut f.app.context.registry.binding_registry,
                &mut f.router,
                &mut f.tree,
                root,
                f.domains.primary_state_mut(),
                &mut f.text,
                None,
            ) {
                continue;
            }
            f.router.route_session_input_event(
                &mut f.tree,
                input.clone(),
                Some(root),
                &mut f.text,
                None,
                f.domains.primary_state_mut(),
                &mut f.app.context.registry.binding_registry,
            );
        }
        events
    }
    fn pointer(&mut self, point: Point, down: bool) {
        self.raw(RawInputEvent::PointerButton {
            window_id: WindowId::PRIMARY,
            time:      Instant::now(),
            device:    PointerDevice::Mouse,
            button:    PointerButton::Primary,
            state:     if down {
                crate::core::event::RawButtonState::Pressed
            } else {
                crate::core::event::RawButtonState::Released
            },
            position:  point,
        });
    }
    fn click(&mut self, point: Point) {
        self.time += std::time::Duration::from_secs(1);
        self.pointer(point, true);
        self.pointer(point, false);
    }
    fn key(&mut self, key: KeyCode) {
        self.raw(physical_raw_key(key, crate::core::event::PhysicalKeyCode::Unknown, Modifiers::default(), false, None));
        let mut up = physical_raw_key(key, crate::core::event::PhysicalKeyCode::Unknown, Modifiers::default(), false, None);
        if let RawInputEvent::Key { state, .. } = &mut up {
            *state = crate::core::event::KeyState::Up;
        }
        self.raw(up);
    }
    fn center<W: Widget>(&self, handle: &WidgetHandle<W>) -> Point {
        let id = self.f.tree.resolve_widget(handle).unwrap();
        let g = self.f.tree.own_presentation_geometry(id, 1.0).unwrap();
        let r = g.rect.translate(-g.cumulative_scroll.0, -g.cumulative_scroll.1);
        Point::new(r.x + r.width * 0.5, r.y + r.height * 0.5)
    }
}

#[test]
fn anchored_popover_public_scope_output_lifetime_and_exact_restore() {
    let mut s = Scenario::new();
    let anchor = s.observed.borrow().anchor.clone().unwrap();
    let peer = s.observed.borrow().peer.clone().unwrap();
    assert!(matches!(open_popover(&mut s.f.tree, &anchor, widget(Label::new("no owner"))), Err(PopoverOpenError::WrongOwnerScope)));
    let anchor_id = s.f.tree.resolve_widget(&anchor).unwrap();
    let owner = s.f.tree.node(anchor_id).unwrap().id;
    s.f.router.request_focus_for_widget(&mut s.f.tree, owner, s.f.domains.primary_state_mut());
    let before = s.f.tree.node_count();
    let first = s.open();
    let inside = s.observed.borrow().controls.as_ref().unwrap().0.clone();
    let body = s.f.tree.resolve_widget(&inside).unwrap();
    assert!(anchored_popover::contains(&s.f.tree, body));
    assert!(!first.close(&mut s.f.tree), "an arbitrary tree borrow is not the base update owner");
    assert_eq!(s.f.app.modals.len(), 0);
    assert_eq!(s.f.app.overlay_root.len(), 0);
    s.close.set(true);
    s.settle(320.0, 160.0);
    assert_eq!(first.status(), PopoverStatus::Closed(PopoverCloseReason::Requested));
    assert_eq!(s.f.tree.resolve_widget(&inside), Err(crate::core::widget_tree::WidgetAccessError::RetiredMount));
    assert_eq!(s.f.tree.node_count(), before);
    assert_eq!(s.f.domains.primary_state().focus_manager.focused(), Some(owner));
    assert!(s.f.tree.resolve_widget(&peer).is_ok());
    let second = s.open();
    assert!(!first.close(&mut s.f.tree));
    assert_eq!(second.status(), PopoverStatus::Open);
    let base = s.f.app.base_screen_node.unwrap();
    anchored_popover::update_base(&s.f.app, &mut s.f.tree, base, |tree| {
        assert!(!first.close(tree), "even the current owner cannot use an old occurrence to close its successor");
        let _phase = LayoutAuthorityGuard::enter();
        assert!(!second.close(tree));
    });
    drop(s);
    assert_eq!(second.status(), PopoverStatus::Closed(PopoverCloseReason::HostUnavailable));
}

#[test]
fn anchored_popover_insufficient_placement_retires_without_remounting_peers() {
    let mut s = Scenario::new();
    let h = s.open();
    let peer = s.observed.borrow().peer.clone().unwrap();
    s.settle(320.0, 50.0);
    assert_eq!(h.status(), PopoverStatus::Closed(PopoverCloseReason::PlacementUnavailable));
    s.settle(320.0, 160.0);
    assert!(s.f.tree.resolve_widget(&peer).is_ok());
}

#[test]
fn anchored_popover_first_focus_precedes_stock_update_and_visible_publication() {
    let mut s = Scenario::new();
    let anchor = s.observed.borrow().anchor.clone().unwrap();
    let point = s.center(&anchor);
    s.click(point);
    let first = s.frame_once(320.0, 160.0);
    let h = s.observed.borrow().handle.clone().unwrap();
    let child = s.observed.borrow().controls.as_ref().unwrap().0.clone();
    assert_eq!(h.status(), PopoverStatus::Pending);
    assert!(!first.scene_built && first.needs_next_frame);
    assert!(!anchored_popover::admitted(&s.f.tree));
    let old_child = s.f.tree.resolve_widget(&child).unwrap();
    let token = s.f.tree.concrete_mount(s.f.tree.node(old_child).unwrap().id).unwrap();
    let next = s.frame_once(320.0, 160.0);
    assert!(next.scene_built && !next.needs_next_frame);
    assert_eq!(h.status(), PopoverStatus::Open);
    assert_eq!(s.f.tree.concrete_mount(token.owner()).as_ref(), Some(&token));
    assert_eq!(s.f.domains.primary_state().focus_manager.focused(), Some(token.owner()));
    assert_eq!(s.f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
    assert!(caption(&next.scene_root, "Inside").is_some(), "stock Button paint consumes the matching ordinary Update publication");
}

#[test]
fn anchored_popover_real_button_pointer_keyboard_and_consumed_physical_sequence() {
    let mut s = Scenario::new();
    let anchor = s.observed.borrow().anchor.clone().unwrap();
    let p = s.center(&anchor);
    s.click(p);
    s.settle(320.0, 160.0);
    let h = s.observed.borrow().handle.clone().unwrap();
    assert_eq!(h.status(), PopoverStatus::Open);
    let inside = s.observed.borrow().controls.as_ref().unwrap().0.clone();
    let target = s.f.tree.resolve_widget(&inside).unwrap();
    let p = s.center(&inside);
    assert_eq!(s.f.tree.hit_test_for_routing_in_root(p.x, p.y, Some(s.f.root)).unwrap().0.widget_id, s.f.tree.node(target).unwrap().id);
    let base = s.f.app.base_screen_node.unwrap();
    let before_relayout = s.f.tree.get_absolute_paint_rect(target).unwrap();
    for _ in 0..crate::core::hit_test::HIT_TEST_ACCEL_THRESHOLD {
        s.f.tree.add_child(base, Box::new(Label::new("retained grid population")), None, 0);
    }
    s.settle(320.0, 160.0);
    s.f.tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, 320.0, 160.0));
    assert!(s.f.tree.has_current_hit_test_grid());
    assert_eq!(s.f.tree.get_absolute_paint_rect(target), Some(before_relayout), "ordinary base mutation must reapply the same final body origin");
    assert_eq!(s.f.tree.hit_test_for_routing_in_root(p.x, p.y, Some(s.f.root)).unwrap().0.widget_id, s.f.tree.node(target).unwrap().id);
    s.click(p);
    assert_eq!(s.calls.get(), 1);
    s.key(KeyCode::Enter);
    assert_eq!(s.calls.get(), 2, "ordinary focused Button keyboard activation");
    assert_eq!(s.background.get(), 0);
    let deliveries = s.observed.borrow().base_deliveries;
    let outside = Point::new(280.0, 50.0);
    s.raw(RawInputEvent::PointerWheel {
        window_id: WindowId::PRIMARY,
        time:      Instant::now(),
        device:    PointerDevice::Mouse,
        delta:     crate::core::event::WheelDelta::Pixels(0.0, -32.0),
        position:  outside,
    });
    assert_eq!(s.observed.borrow().base_deliveries, deliveries, "outside wheel never reaches lower Screen");
    s.pointer(outside, true);
    assert_eq!(h.status(), PopoverStatus::Closed(PopoverCloseReason::OutsidePress));
    s.settle(320.0, 160.0);
    let moved = Point::new(outside.x + 12.0, outside.y);
    s.raw(RawInputEvent::PointerMoved {
        window_id: WindowId::PRIMARY,
        time:      Instant::now(),
        device:    PointerDevice::Mouse,
        position:  moved,
        delta:     (12.0, 0.0),
    });
    let release = s.raw(RawInputEvent::PointerButton {
        window_id: WindowId::PRIMARY,
        time:      Instant::now(),
        device:    PointerDevice::Mouse,
        button:    PointerButton::Primary,
        state:     crate::core::event::RawButtonState::Released,
        position:  moved,
    });
    assert!(
        matches!(release.as_slice(), [end, up] if matches!(end.event(), FusedInputEvent::DragEnd { cancelled: false, .. }) && matches!(up.event(), FusedInputEvent::PointerUp { .. }))
    );
    assert!(Rc::ptr_eq(release[0].press.as_ref().unwrap(), release[1].press.as_ref().unwrap()));
    assert_eq!(s.background.get(), 0);
    assert_eq!(s.observed.borrow().base_deliveries, deliveries);
    s.click(outside);
    assert_eq!(s.background.get(), 1, "a distinct fresh physical sequence works after retirement");
}

#[test]
fn anchored_popover_pending_and_refused_body_never_own_base_input() {
    let mut s = Scenario::new();
    let peer = s.observed.borrow().peer.clone().unwrap();
    let point = s.center(&peer);
    s.pointer(point, true);
    let press = s.f.domains.primary_state().gesture_registry.physical_press(PointerId::MOUSE).unwrap();
    assert!(s.f.domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE));
    s.open.set(true);
    s.f.app.rebuild_active_view(&mut s.f.tree);
    let h = s.observed.borrow().handle.clone().unwrap();
    assert_eq!(h.status(), PopoverStatus::Pending);
    s.pointer(point, false);
    assert_eq!(s.background.get(), 1, "an unadmitted body cannot drop the ordinary captured terminal");
    assert_eq!(press.state.get(), crate::core::event::PhysicalPressState::Completed);
    assert!(!s.f.domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE));
    s.click(point);
    assert_eq!(s.background.get(), 2, "Pending has no policy over a new ordinary click");
    s.frame_once(320.0, 50.0);
    assert_eq!(h.status(), PopoverStatus::Closed(PopoverCloseReason::PlacementUnavailable));
    s.settle(320.0, 160.0);
    let point = s.center(&peer);
    s.click(point);
    assert_eq!(s.background.get(), 3, "placement refusal creates no dismissal authority");
}

#[test]
fn anchored_popover_old_consumed_terminal_cannot_cancel_a_new_press() {
    let mut s = Scenario::new();
    s.open();
    let point = Point::new(280.0, 50.0);
    s.pointer(point, true);
    s.settle(320.0, 160.0);
    let f = &mut s.f;
    let mut late = Vec::new();
    f.fusion.process_raw_with_gesture_sessions(
        RawInputEvent::PointerButton {
            window_id: WindowId::PRIMARY,
            time:      s.time,
            device:    PointerDevice::Mouse,
            button:    PointerButton::Primary,
            state:     crate::core::event::RawButtonState::Released,
            position:  point,
        },
        crate::core::event::InteractionDomainId::PRIMARY,
        &mut f.domains.primary_state_mut().gesture_registry,
        &f.tree,
        None,
        &mut late,
    );
    assert_eq!(late.len(), 1);
    let old = late[0].press.clone().unwrap();
    assert_eq!(old.state.get(), crate::core::event::PhysicalPressState::Reserved, "consumed Down never installed an ordinary session");
    s.time += std::time::Duration::from_secs(1);
    s.pointer(point, true);
    let live = s.f.domains.primary_state().gesture_registry.physical_press(PointerId::MOUSE).unwrap();
    assert!(!Rc::ptr_eq(&old, &live));
    let f = &mut s.f;
    assert!(dispatch_session_input_to_app_root(&mut f.app, &mut f.tree, &mut f.router, f.domains.primary_state_mut(), &late[0], &mut f.text));
    assert!(
        f.domains
            .primary_state()
            .gesture_registry
            .physical_press(PointerId::MOUSE)
            .is_some_and(|p| Rc::ptr_eq(&p, &live))
    );
    assert!(f.domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE));
    s.pointer(point, false);
    assert_eq!(s.background.get(), 1);

    s.open();
    let down = s.raw(RawInputEvent::PointerButton {
        window_id: WindowId::PRIMARY,
        time:      Instant::now(),
        device:    PointerDevice::Mouse,
        button:    PointerButton::Primary,
        state:     crate::core::event::RawButtonState::Pressed,
        position:  point,
    });
    s.raw(RawInputEvent::FocusChanged {
        window_id: WindowId::PRIMARY,
        time:      Instant::now(),
        focused:   false,
    });
    let f = &mut s.f;
    assert!(
        !anchored_popover::consume_sequence_tail(&mut f.tree, &mut f.router, f.domains.primary_state_mut(), &down[0]),
        "ordinary deactivation retires an unregistered consumed press too"
    );
}

#[test]
fn anchored_popover_focus_left_and_obsolete_restore_never_choose_a_peer() {
    let mut s = Scenario::new();
    let h = s.open();
    let peer = s.observed.borrow().peer.clone().unwrap();
    let peer_node = s.f.tree.resolve_widget(&peer).unwrap();
    let peer_id = s.f.tree.node(peer_node).unwrap().id;
    s.f.router
        .request_focus_with_text_engine(&mut s.f.tree, peer_id, s.f.domains.primary_state_mut(), Some(&mut s.f.text));
    s.settle(320.0, 160.0);
    assert_eq!(h.status(), PopoverStatus::Closed(PopoverCloseReason::FocusLeft));
    assert_eq!(s.f.domains.primary_state().focus_manager.focused(), Some(peer_id));
    let anchor = s.observed.borrow().anchor.clone().unwrap();
    let id = s.f.tree.resolve_widget(&anchor).unwrap();
    let owner = s.f.tree.node(id).unwrap().id;
    s.f.router
        .request_focus_with_text_engine(&mut s.f.tree, owner, s.f.domains.primary_state_mut(), Some(&mut s.f.text));
    let h = s.open();
    s.f.tree.remove_node(id);
    assert_eq!(h.status(), PopoverStatus::Closed(PopoverCloseReason::AnchorUnavailable));
    s.settle(320.0, 160.0);
    assert_eq!(s.f.domains.primary_state().focus_manager.focused(), None, "no nearest/index restore when the recorded mount is gone");
    assert!(s.f.tree.resolve_widget(&peer).is_ok());
}

#[test]
fn anchored_popover_owner_refusals_do_not_install_and_unit_output_is_supported() {
    use crate::core::composition::MountError;
    let mut s = Scenario::new();
    let anchor = s.observed.borrow().anchor.clone().unwrap();
    let mut foreign = WidgetTree::new();
    let root = foreign.create_root(Box::new(Button::with_text("foreign")), None, 0);
    let foreign = foreign.widget_handle::<Button>(root).unwrap();
    let base = s.f.app.base_screen_node.unwrap();
    let before = s.f.tree.node_count();
    anchored_popover::update_base(&s.f.app, &mut s.f.tree, base, |tree| {
        assert!(matches!(
            open_popover(tree, &foreign, widget(Button::with_text("never"))),
            Err(PopoverOpenError::Access(crate::core::widget_tree::WidgetAccessError::WrongTree))
        ));
        {
            let _guard = LayoutAuthorityGuard::enter();
            assert!(matches!(open_popover(tree, &anchor, widget(Button::with_text("never"))), Err(PopoverOpenError::Mount(MountError::WrongPhase))));
        }
        {
            let _guard = crate::core::rect_authority::PaintAuthorityGuard::enter();
            assert!(matches!(open_popover(tree, &anchor, widget(Button::with_text("never"))), Err(PopoverOpenError::Mount(MountError::WrongPhase))));
        }
    });
    assert_eq!(s.f.tree.node_count(), before);
    let h = s.open();
    anchored_popover::update_base(&s.f.app, &mut s.f.tree, base, |tree| {
        assert!(matches!(open_popover(tree, &anchor, widget(Button::with_text("never"))), Err(PopoverOpenError::AlreadyOpen)))
    });
    assert_eq!(s.f.tree.node_count(), before + 4);
    s.close.set(true);
    s.settle(320.0, 160.0);
    assert_eq!(h.status(), PopoverStatus::Closed(PopoverCloseReason::Requested));
    let mut handle = None;
    anchored_popover::update_base(&s.f.app, &mut s.f.tree, base, |tree| {
        let (h, ()): (_, ()) = open_popover(tree, &anchor, widget(Button::with_text("Independent uncaptured body"))).unwrap();
        handle = Some(h);
    });
    s.settle(320.0, 160.0);
    assert_eq!(handle.as_ref().unwrap().status(), PopoverStatus::Open);
}

fn date_value(day: u8) -> DateTimeSelection {
    DateTimeSelection::Date(DateValue::new(2026, 11, day).unwrap())
}
#[derive(Default)]
struct DateObserved {
    trigger: Option<WidgetHandle<Button>>,
    handle:  Option<PopoverHandle>,
    fields:  Option<(WidgetHandle<DateTimePicker>, WidgetHandle<DateTimePicker>)>,
    apply:   Option<WidgetHandle<Button>>,
    cancel:  Option<WidgetHandle<Button>>,
}
struct DateScreen {
    observed: Rc<RefCell<DateObserved>>,
    command:  Rc<Cell<Option<u8>>>,
    draft:    Rc<Cell<(DateTimeSelection, DateTimeSelection)>>,
    applied:  Rc<Cell<(DateTimeSelection, DateTimeSelection)>>,
}
impl Screen for DateScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let command = self.command.clone();
        let trigger = cx
            .mount(flex(
                Flex::column().with_align_items(Alignment::Stretch),
                (
                    widget(Button::with_text("Date filters").on_click(move || command.set(Some(0))))
                        .with_flex(FlexParams::fixed(32.0))
                        .capture(),
                    widget(Label::new("Unchanged list backdrop")),
                ),
            ))
            .unwrap()
            .0;
        self.observed.borrow_mut().trigger = Some(trigger);
    }
    fn update(&mut self, tree: &mut WidgetTree) {
        let Some(command) = self.command.take() else { return };
        if command == 0 {
            self.draft.set(self.applied.get());
            let first = self.draft.clone();
            let second = self.draft.clone();
            let apply = self.command.clone();
            let cancel = self.command.clone();
            let trigger = self.observed.borrow().trigger.clone().unwrap();
            let (handle, ((a, b), apply, cancel)) = open_popover(
                tree,
                &trigger,
                flex(
                    Flex::column()
                        .with_padding(EdgeInsets::all(8.0))
                        .with_spacing(6.0)
                        .with_background(Color::WHITE),
                    (
                        flex(
                            Flex::row().with_spacing(12.0),
                            (
                                widget(
                                    DateTimePicker::new(self.draft.get().0)
                                        .unwrap()
                                        .with_width(240.0)
                                        .on_commit(move |v| first.set((v, first.get().1))),
                                )
                                .capture(),
                                widget(
                                    DateTimePicker::new(self.draft.get().1)
                                        .unwrap()
                                        .with_width(240.0)
                                        .on_commit(move |v| second.set((second.get().0, v))),
                                )
                                .capture(),
                            ),
                        ),
                        widget(Button::with_text("Apply filters").on_click(move || apply.set(Some(1)))).capture(),
                        widget(Button::with_text("Cancel filters").on_click(move || cancel.set(Some(2)))).capture(),
                    ),
                ),
            )
            .unwrap();
            let mut observed = self.observed.borrow_mut();
            observed.handle = Some(handle);
            observed.fields = Some((a, b));
            observed.apply = Some(apply);
            observed.cancel = Some(cancel);
        } else {
            if command == 1 {
                self.applied.set(self.draft.get());
            }
            assert!(self.observed.borrow().handle.as_ref().unwrap().close(tree));
        }
    }
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}
struct Dates {
    s:        Scenario,
    observed: Rc<RefCell<DateObserved>>,
    draft:    Rc<Cell<(DateTimeSelection, DateTimeSelection)>>,
    applied:  Rc<Cell<(DateTimeSelection, DateTimeSelection)>>,
}
impl Dates {
    fn new(policy: crate::core::event::UiInteractionPolicy) -> Self {
        let mut s = Scenario::new();
        s.f.domains = InteractionDomains::with_ui_interaction_policy(policy);
        let observed = Rc::new(RefCell::new(DateObserved::default()));
        let draft = Rc::new(Cell::new((date_value(29), date_value(30))));
        let applied = draft.clone();
        // The application owns separate draft and applied cells, not the controls.
        let draft = Rc::new(Cell::new(applied.get()));
        s.f.app.push_screen(Box::new(DateScreen {
            observed: observed.clone(),
            command:  Rc::new(Cell::new(None)),
            draft:    draft.clone(),
            applied:  applied.clone(),
        }));
        let mut d = Self { s, observed, draft, applied };
        d.frame();
        d
    }
    fn frame(&mut self) -> RetainedSceneTestFrame {
        for _ in 0..6 {
            let frame = self.s.settle(640.0, 480.0);
            if !self.s.f.tree.has_pending_composite_choice_work() {
                return frame;
            }
        }
        panic!("ordinary stock popup work did not settle");
    }
    fn open(&mut self) -> PopoverHandle {
        let trigger = self.observed.borrow().trigger.clone().unwrap();
        let point = self.s.center(&trigger);
        self.s.click(point);
        self.frame();
        let h = self.observed.borrow().handle.clone().unwrap();
        assert_eq!(h.status(), PopoverStatus::Open);
        h
    }
    fn trigger(&mut self, field: &WidgetHandle<DateTimePicker>) -> RetainedSceneTestFrame {
        let node = self.s.f.tree.resolve_widget(field).unwrap();
        let r = self.s.f.tree.get_absolute_paint_rect(node).unwrap();
        let point = Point::new(r.right() - 8.0, r.y + r.height * 0.5);
        self.s.click(point);
        self.frame()
    }
}
fn caption(nodes: &[SceneNode], text: &str) -> Option<Point> {
    nodes.iter().find_map(|node| match node {
        SceneNode::Text(run) if run.text == text => Some(Point::new(run.position.x + 6.0, run.position.y + 6.0)),
        SceneNode::RetainedFragment(n) => caption(&n.children, text),
        SceneNode::Clip(n) => caption(&n.children, text),
        SceneNode::Scroll(n) => caption(&n.children, text),
        SceneNode::Layer(n) => caption(&n.children, text),
        _ => None,
    })
}

#[test]
fn anchored_popover_two_real_date_fields_child_escape_selection_and_application_draft() {
    for policy in [
        crate::core::event::UiInteractionPolicy::NavigationAndCapture,
        crate::core::event::UiInteractionPolicy::PointerDriven,
    ] {
        let mut d = Dates::new(policy);
        let h = d.open();
        let (a, b) = d.observed.borrow().fields.clone().unwrap();
        let frame = d.trigger(&a);
        let node = d.s.f.tree.resolve_widget(&a).unwrap();
        assert!(d.s.f.tree.read_widget(&a, DateTimePicker::window_popup_open).unwrap());
        let trigger = d.observed.borrow().trigger.clone().unwrap();
        let trigger_node = d.s.f.tree.resolve_widget(&trigger).unwrap();
        let old_owner = d.s.f.tree.node(node).unwrap().id;
        let stale_point = caption(&frame.scene_root, "30").unwrap();
        d.s.f.tree.mark_layout_dirty(trigger_node);
        assert!(!anchored_popover::admitted(&d.s.f.tree));
        assert!(
            d.s.f
                .tree
                .hit_test_for_routing_in_root(stale_point.x, stale_point.y, Some(d.s.f.root))
                .is_none_or(|(hit, _)| hit.widget_id != old_owner),
            "a stale stock export cannot target the unqualified body"
        );
        let frame = d.frame();
        let day = caption(&frame.scene_root, "30").expect("real stock day output");
        let body = d.s.f.tree.parent(d.s.f.tree.parent(d.s.f.tree.parent(node).unwrap()).unwrap()).unwrap();
        let rect = d.s.f.tree.get_absolute_paint_rect(body).unwrap();
        assert!(!rect.contains(day), "this stock selection extends outside the ordinary body");
        d.s.click(day);
        let frame = d.frame();
        assert_ne!(d.s.f.tree.read_widget(&a, DateTimePicker::working).unwrap(), date_value(29));
        let apply = caption(&frame.scene_root, "Apply").expect("stock Apply action");
        d.s.click(apply);
        d.frame();
        assert_eq!(d.draft.get().0, date_value(30));
        assert_eq!(d.applied.get().0, date_value(29));
        assert_eq!(h.status(), PopoverStatus::Open);
        d.trigger(&a);
        d.s.key(KeyCode::Escape);
        d.frame();
        assert!(!d.s.f.tree.read_widget(&a, DateTimePicker::window_popup_open).unwrap());
        assert_eq!(h.status(), PopoverStatus::Open, "first Escape belongs to the actual stock child");
        d.trigger(&a);
        assert!(d.s.f.tree.read_widget(&a, DateTimePicker::window_popup_open).unwrap());
        d.trigger(&b);
        assert!(!d.s.f.tree.read_widget(&a, DateTimePicker::window_popup_open).unwrap());
        assert!(d.s.f.tree.read_widget(&b, DateTimePicker::window_popup_open).unwrap(), "same original body press closes first and opens second");
        assert!(d.s.f.domains.primary_state().gesture_registry.active_pointers().is_empty(), "the original release leaves no orphan pointer session");
        d.s.key(KeyCode::Escape);
        d.frame();
        assert_eq!(h.status(), PopoverStatus::Open);
        let apply = d.observed.borrow().apply.clone().unwrap();
        let point = d.s.center(&apply);
        d.s.click(point);
        d.frame();
        assert_eq!(d.applied.get().0, date_value(30));
        assert_eq!(h.status(), PopoverStatus::Closed(PopoverCloseReason::Requested));
        let h = d.open();
        let (a, _) = d.observed.borrow().fields.clone().unwrap();
        d.trigger(&a);
        d.s.key(KeyCode::Escape);
        d.frame();
        d.s.key(KeyCode::Escape);
        d.frame();
        assert_eq!(h.status(), PopoverStatus::Closed(PopoverCloseReason::Escape));
        assert_eq!(d.applied.get().0, date_value(30));
    }
}

struct RefusedCapture {
    id:     WidgetInternalId,
    actual: Label,
}
impl WidgetDowncast for RefusedCapture {
    fn as_any(&self) -> &dyn std::any::Any {
        &self.actual
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        &mut self.actual
    }
}
impl Widget for RefusedCapture {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn layout(&mut self, _: &mut crate::core::widget::LayoutContext, _: Constraints, _: &[NodeId]) -> crate::core::layout::LayoutResult {
        crate::core::layout::LayoutResult::fit(Size::new(30.0, 20.0))
    }
    fn paint(&self, _: &mut crate::core::widget::PaintContext, _: RectF, _: &[NodeId]) {}
}
struct PopoverModal;
impl Screen for PopoverModal {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        cx.mount(widget(Button::with_text("Actual modal"))).unwrap();
    }
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}
#[test]
fn anchored_popover_mount_failure_availability_and_modal_isolation() {
    let mut s = Scenario::new();
    let anchor = s.observed.borrow().anchor.clone().unwrap();
    let peer = s.observed.borrow().peer.clone().unwrap();
    let base = s.f.app.base_screen_node.unwrap();
    let before = s.f.tree.node_count();
    anchored_popover::update_base(&s.f.app, &mut s.f.tree, base, |tree| {
        let result = open_popover(
            tree,
            &anchor,
            flex(
                Flex::column(),
                (
                    widget(Button::with_text("partial")),
                    widget(RefusedCapture {
                        id:     WidgetInternalId::new(),
                        actual: Label::new("actual downcast target"),
                    })
                    .capture(),
                ),
            ),
        );
        assert!(matches!(
            result,
            Err(PopoverOpenError::Mount(crate::core::composition::MountError::Access(crate::core::widget_tree::WidgetAccessError::TypeMismatch { .. })))
        ));
    });
    assert_eq!(s.f.tree.node_count(), before);
    assert!(s.f.tree.resolve_widget(&peer).is_ok());
    let h = s.open();
    let old = s.observed.borrow().controls.as_ref().unwrap().0.clone();
    s.f.tree.request_widget_enabled_handle(&anchor, false).unwrap();
    crate::core::widget_availability::apply_pending_widget_availability(
        &mut s.f.tree,
        &mut s.f.router,
        &mut s.f.fusion,
        s.f.domains.primary_state_mut(),
        &mut s.f.app.context.registry.binding_registry,
        &mut s.f.text,
    );
    s.settle(320.0, 160.0);
    assert_eq!(h.status(), PopoverStatus::Closed(PopoverCloseReason::AnchorUnavailable));
    assert!(s.f.tree.resolve_widget(&old).is_err());
    assert_eq!(s.f.domains.primary_state().focus_manager.focused(), None);
    s.f.tree.request_widget_enabled_handle(&anchor, true).unwrap();
    crate::core::widget_availability::apply_pending_widget_availability(
        &mut s.f.tree,
        &mut s.f.router,
        &mut s.f.fusion,
        s.f.domains.primary_state_mut(),
        &mut s.f.app.context.registry.binding_registry,
        &mut s.f.text,
    );
    s.settle(320.0, 160.0);
    let h = s.open();
    s.f.app.open_modal(Box::new(PopoverModal));
    s.settle(320.0, 160.0);
    assert_eq!(h.status(), PopoverStatus::Closed(PopoverCloseReason::HostUnavailable));
    assert_eq!(s.f.app.modals.len(), 1);
    assert_eq!(s.f.app.overlay_root.len(), 1);
    assert!(s.f.tree.resolve_widget(&peer).is_ok());
    anchored_popover::update_base(&s.f.app, &mut s.f.tree, base, |tree| {
        assert!(matches!(open_popover(tree, &anchor, widget(Button::with_text("not in modal"))), Err(PopoverOpenError::ModalActive)))
    });
}

#[test]
fn anchored_popover_capture_touch_and_unsettled_sequences_preserve_real_routing() {
    use crate::core::event::{KeyboardAuthorityMode, TouchPhase};
    let mut s = Scenario::new();
    let h = s.open();
    let inside = s.observed.borrow().controls.as_ref().unwrap().0.clone();
    let point = s.center(&inside);
    s.pointer(point, true);
    assert!(s.f.domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE));
    s.raw(RawInputEvent::PointerMoved {
        window_id: WindowId::PRIMARY,
        time:      Instant::now(),
        device:    PointerDevice::Mouse,
        position:  Point::new(280.0, 50.0),
        delta:     (200.0, 0.0),
    });
    s.pointer(Point::new(280.0, 50.0), false);
    assert_eq!(h.status(), PopoverStatus::Open);
    assert_eq!(s.calls.get(), 0);
    assert_eq!(s.background.get(), 0);
    let deliveries = s.observed.borrow().base_deliveries;
    for (phase, pos) in [
        (TouchPhase::Started, Point::new(280.0, 50.0)),
        (TouchPhase::Moved, Point::new(282.0, 52.0)),
        (TouchPhase::Cancelled, Point::new(282.0, 52.0)),
    ] {
        s.raw(RawInputEvent::Touch {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            contact_id: 415,
            phase,
            pos,
        });
        if phase == TouchPhase::Started {
            assert_eq!(h.status(), PopoverStatus::Closed(PopoverCloseReason::OutsidePress));
            s.settle(320.0, 160.0);
        }
    }
    assert_eq!(s.observed.borrow().base_deliveries, deliveries);
    assert_eq!(s.background.get(), 0);
    assert_eq!(s.f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
    let h = s.open();
    let anchor = s.observed.borrow().anchor.clone().unwrap();
    let node = s.f.tree.resolve_widget(&anchor).unwrap();
    s.f.tree.mark_layout_dirty(node);
    s.pointer(Point::new(280.0, 50.0), true);
    assert!(s.f.domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE));
    s.settle(320.0, 160.0);
    s.pointer(Point::new(280.0, 50.0), false);
    assert_eq!(h.status(), PopoverStatus::Closed(PopoverCloseReason::FocusLeft));
    assert_eq!(s.background.get(), 1, "unadmitted body geometry cannot consume a new ordinary base gesture");
}

#[test]
fn anchored_popover_stale_anchor_secondary_scope_and_interpolation_are_refused() {
    let mut s = Scenario::new();
    let anchor = s.observed.borrow().anchor.clone().unwrap();
    let base = s.f.app.base_screen_node.unwrap();
    let before = s.f.tree.node_count();
    s.f.app.composition_window = WindowId(2);
    anchored_popover::update_base(&s.f.app, &mut s.f.tree, base, |tree| {
        assert!(matches!(open_popover(tree, &anchor, widget(Button::with_text("secondary"))), Err(PopoverOpenError::WrongOwnerScope)))
    });
    s.f.app.composition_window = WindowId::PRIMARY;
    assert_eq!(s.f.tree.node_count(), before);
    let h = s.open();
    let node = s.f.tree.resolve_widget(&anchor).unwrap();
    let owner = s.f.tree.node(node).unwrap().id;
    let rect = s.f.tree.get_absolute_paint_rect(node).unwrap();
    anchored_popover::qualify_interpolation(&mut s.f.tree, &std::collections::HashMap::from([(owner, rect.translate(10.0, 0.0))]));
    assert_eq!(h.status(), PopoverStatus::Closed(PopoverCloseReason::PlacementUnavailable));
    s.settle(320.0, 160.0);
    s.f.tree.remove_node(node);
    let replacement = crate::core::composition::mount(&mut s.f.tree, base, widget(Button::with_text("Recycled slot occupant")).capture()).unwrap();
    assert_eq!(s.f.tree.resolve_widget(&replacement).unwrap(), node);
    anchored_popover::update_base(&s.f.app, &mut s.f.tree, base, |tree| {
        assert!(matches!(
            open_popover(tree, &anchor, widget(Button::with_text("obsolete"))),
            Err(PopoverOpenError::Access(crate::core::widget_tree::WidgetAccessError::RetiredMount))
        ))
    });
    assert!(s.f.tree.resolve_widget(&replacement).is_ok());
}

#[derive(Default)]
struct ScrollObserved {
    anchor:  Option<WidgetHandle<Button>>,
    content: Option<WidgetHandle<Flex>>,
    handle:  Option<PopoverHandle>,
    body:    Option<WidgetHandle<Button>>,
}
struct ScrollScreen {
    observed: Rc<RefCell<ScrollObserved>>,
    open:     Rc<Cell<bool>>,
}
impl Screen for ScrollScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        use crate::core::composition::scroll_area;
        let open = self.open.clone();
        let ((content, (_, anchor, _)), ()) = cx
            .mount(flex(
                Flex::column().with_align_items(Alignment::Stretch),
                (
                    scroll_area(
                        flex(
                            Flex::row(),
                            (
                                widget(Label::new("Prefix")).with_flex(FlexParams::fixed(80.0)),
                                widget(Button::with_text("Scrolled Filters").on_click(move || open.set(true)))
                                    .with_flex(FlexParams::fixed(120.0))
                                    .capture(),
                                widget(Label::new("Long retained toolbar tail")).with_flex(FlexParams::fixed(800.0)),
                            ),
                        )
                        .capture(),
                    )
                    .with_horizontal_scrollbar(true)
                    .with_flex(FlexParams::fixed(50.0)),
                    widget(Label::new("Unchanged backdrop")),
                ),
            ))
            .unwrap();
        let mut o = self.observed.borrow_mut();
        o.anchor = Some(anchor);
        o.content = Some(content);
    }
    fn update(&mut self, tree: &mut WidgetTree) {
        if self.open.replace(false) {
            let anchor = self.observed.borrow().anchor.clone().unwrap();
            let (h, body) = open_popover(tree, &anchor, widget(Button::with_text("Same retained body")).capture()).unwrap();
            let mut o = self.observed.borrow_mut();
            o.handle = Some(h);
            o.body = Some(body);
        }
    }
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}
#[test]
fn anchored_popover_scroll_resize_density_and_full_clip_use_actual_host_geometry() {
    use crate::widgets::scroll_area::ScrollArea;
    for scale in [1.0, 2.0] {
        let mut s = Scenario::new();
        s.scale = scale;
        let o = Rc::new(RefCell::new(ScrollObserved::default()));
        let open = Rc::new(Cell::new(false));
        s.f.app.push_screen(Box::new(ScrollScreen {
            observed: o.clone(),
            open:     open.clone(),
        }));
        s.settle(360.0, 240.0);
        let anchor = o.borrow().anchor.clone().unwrap();
        let content = o.borrow().content.clone().unwrap();
        let content = s.f.tree.resolve_widget(&content).unwrap();
        let scroll = s.f.tree.parent(content).unwrap();
        let scroll = s.f.tree.widget_handle::<ScrollArea>(scroll).unwrap();
        open.set(true);
        s.settle(360.0, 240.0);
        let h = o.borrow().handle.clone().unwrap();
        assert_eq!(h.status(), PopoverStatus::Open);
        let body = o.borrow().body.clone().unwrap();
        let body_node = s.f.tree.resolve_widget(&body).unwrap();
        let body_mount = s.f.tree.concrete_mount(s.f.tree.node(body_node).unwrap().id).unwrap();
        for (x, w) in [(50.0, 360.0), (150.0, 300.0)] {
            s.f.tree
                .update_widget(&scroll, |area, effects| {
                    area.scroll_to(x, 0.0);
                    effects.invalidate_layout();
                })
                .unwrap();
            s.settle(w, 240.0);
            assert_eq!(h.status(), PopoverStatus::Open);
            assert!(anchored_popover::admitted(&s.f.tree));
            let anchor_node = s.f.tree.resolve_widget(&anchor).unwrap();
            let g = s.f.tree.own_presentation_geometry(anchor_node, scale).unwrap();
            let visible = g.rect.translate(-g.cumulative_scroll.0, -g.cumulative_scroll.1).intersection(&g.clip).unwrap();
            let boundary = s.f.tree.parent(body_node).unwrap();
            let r = s.f.tree.get_absolute_paint_rect(boundary).unwrap();
            assert!((r.y - visible.bottom()).abs() < 0.01);
            assert!(r.x >= 0.0 && r.right() <= w);
            let point = s.center(&body);
            assert_eq!(s.f.tree.hit_test_for_routing_in_root(point.x, point.y, Some(s.f.root)).unwrap().0.widget_id, body_mount.owner());
            assert_eq!(s.f.tree.concrete_mount(body_mount.owner()).as_ref(), Some(&body_mount));
        }
        let quiet = s.settle(300.0, 240.0);
        assert!(!quiet.scene_built, "unchanged settled allocation has no new scene");
        s.f.tree
            .update_widget(&scroll, |area, effects| {
                area.scroll_to(300.0, 0.0);
                effects.invalidate_layout();
            })
            .unwrap();
        s.settle(300.0, 240.0);
        assert_eq!(h.status(), PopoverStatus::Closed(PopoverCloseReason::AnchorUnavailable));
        s.settle(300.0, 240.0);
        assert!(s.f.tree.resolve_widget(&body).is_err());
        assert!(s.f.tree.resolve_widget(&anchor).is_ok());
    }
}

/// Shared test observation over the actual native allocation and retained paint
/// owners. The GPU test supplies its ordinary mixed-pipeline widgets.
pub(crate) struct PopoverGpuWitness {
    _tree:         WidgetTree,
    pub base:      RetainedSceneTestFrame,
    pub denied:    RetainedSceneTestFrame,
    pub withdrawn: RetainedSceneTestFrame,
    pub body:      RetainedSceneTestFrame,
    pub popup:     RetainedSceneTestFrame,
    pub fresh:     RetainedSceneTestFrame,
    pub body_rect: RectF,
}
pub(crate) fn gpu_witness(scale: f32, base_overlay: Box<dyn Widget>, body_overlay: Box<dyn Widget>) -> PopoverGpuWitness {
    let mut d = Dates::new(crate::core::event::UiInteractionPolicy::NavigationAndCapture);
    d.s.scale = scale;
    let base_root = d.s.f.app.base_screen_node.unwrap();
    d.s.f.tree.add_child(base_root, base_overlay, None, 0);
    d.s.f.app.context.push_toast("Independent window foreground", 5000, None);
    let base = d.frame();
    let trigger = d.observed.borrow().trigger.clone().unwrap();
    let toast = d.s.f.tree.node(d.s.f.app.toast_widget_node.unwrap()).unwrap().id;
    assert_eq!(d.s.f.tree.modal_band(toast), None);
    let mut refused = None;
    anchored_popover::update_base(&d.s.f.app, &mut d.s.f.tree, base_root, |tree| {
        refused = Some(
            open_popover(tree, &trigger, flex(Flex::column(), (widget(Label::new("No vertical fit")).with_flex(FlexParams::fixed(480.0)),)))
                .unwrap()
                .0,
        );
    });
    d.s.f.app.publish_modal_composition(&mut d.s.f.tree);
    assert_eq!(refused.as_ref().unwrap().status(), PopoverStatus::Pending);
    assert_eq!(d.s.f.tree.modal_band(toast), None, "parked membership grants no foreground prefix");
    let denied = d.frame();
    assert_eq!(refused.unwrap().status(), PopoverStatus::Closed(PopoverCloseReason::PlacementUnavailable));
    assert_eq!(d.s.f.tree.modal_band(toast), None, "a refused body cannot reorder unrelated output");
    d.frame();
    anchored_popover::update_base(&d.s.f.app, &mut d.s.f.tree, base_root, |tree| {
        let (pending, ()) = open_popover(tree, &trigger, widget(Label::new("Withdraw before admission"))).unwrap();
        assert_eq!(pending.status(), PopoverStatus::Pending);
        assert!(pending.close(tree));
    });
    let withdrawn = d.frame();
    assert_eq!(d.s.f.tree.modal_band(toast), None);
    let h = d.open();
    assert_eq!(h.status(), PopoverStatus::Open);
    let picker = d.observed.borrow().fields.as_ref().unwrap().0.clone();
    let picker_node = d.s.f.tree.resolve_widget(&picker).unwrap();
    let supplied = d.s.f.tree.parent(d.s.f.tree.parent(picker_node).unwrap()).unwrap();
    d.s.f.tree.add_child(supplied, body_overlay, None, 0);
    let body = d.frame();
    let boundary = d.s.f.tree.parent(supplied).unwrap();
    let body_rect = d.s.f.tree.get_absolute_paint_rect(boundary).unwrap();
    let popup = d.trigger(&picker);
    assert!(d.s.f.tree.read_widget(&picker, DateTimePicker::window_popup_open).unwrap());
    assert_eq!(h.status(), PopoverStatus::Open);
    d.s.frames = RetainedSceneTestHarness::new_at_scale(scale);
    let fresh = d.frame();
    assert!(fresh.scene_built);
    PopoverGpuWitness {
        _tree: d.s.f.tree,
        base,
        denied,
        withdrawn,
        body,
        popup,
        fresh,
        body_rect,
    }
}
