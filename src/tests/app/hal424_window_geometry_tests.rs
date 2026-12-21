use super::*;
use crate::{
    core::{
        composition::{WindowRegion, WindowRegionOperation, mount, window_move_region, window_resize_region},
        event::{
            Event, EventPhase, GestureKind, KeyCode, KeyState, Modifiers, PhysicalKeyCode, PointerButton, PointerDevice, PointerEventKind, PointerId,
            RawButtonState,
            native_geometry::{
                DesktopBasis, NativeGeometryObservation, NativeGeometryRequest, NativeGeometrySettlement, NativePointerPhase, NativePointerSample,
            },
        },
        layout::{Alignment, EdgeInsets, FlexParams, LayoutResult},
        widget::{EventContext, PaintContext, Widget, WidgetDowncast},
    },
    utils::id::WidgetInternalId,
    widgets::fixed_spacer::FixedSpacer,
};
use std::cell::Cell;

#[path = "../../../examples/window_geometry.rs"]
#[allow(dead_code)]
mod actual_example;

#[derive(Default)]
struct ChromeControls {
    parent:          Option<WidgetHandle<Flex>>,
    regions:         Vec<WidgetHandle<WindowRegion>>,
    close:           Option<WidgetHandle<Button>>,
    ordinary:        Option<WidgetHandle<Button>>,
    mounts:          usize,
    ordinary_clicks: Rc<Cell<usize>>,
}

fn fixture_chrome(controls: Rc<RefCell<ChromeControls>>) -> WindowChrome {
    use WindowResizeDirection::*;
    WindowChrome::custom(move |cx| {
        controls.borrow_mut().mounts += 1;
        let edge = |direction| window_resize_region(direction, widget(FixedSpacer::new(40.0, 40.0))).with_flex(FlexParams::fixed(40.0));
        let ordinary_clicks = controls.borrow().ordinary_clicks.clone();
        let (parent, (((left, _), (right, _), (top, _), (bottom, _), (tl, _), (tr, _), (bl, _), (br, _)), ((moving, _), close, (_, ordinary)))) = cx.mount(
            WindowChromeSlot::Top,
            flex(
                Flex::column().with_align_items(Alignment::Stretch),
                (
                    flex(
                        Flex::row().with_spacing(2.0).with_align_items(Alignment::Stretch),
                        (edge(Left), edge(Right), edge(Top), edge(Bottom), edge(TopLeft), edge(TopRight), edge(BottomLeft), edge(BottomRight)),
                    )
                    .with_flex(FlexParams::fixed(40.0)),
                    flex(
                        Flex::row().with_spacing(2.0).with_align_items(Alignment::Stretch),
                        (
                            window_move_region(widget(FixedSpacer::new(40.0, 40.0))).with_flex(FlexParams::fixed(40.0)),
                            widget(Button::with_text("Close")).with_flex(FlexParams::fixed(68.0)).capture(),
                            window_move_region(
                                widget(Button::with_text("Ordinary").on_click(move || ordinary_clicks.set(ordinary_clicks.get() + 1))).capture(),
                            )
                            .with_flex(FlexParams::fixed(82.0)),
                        ),
                    )
                    .with_flex(FlexParams::fixed(40.0)),
                ),
            )
            .capture(),
        )?;
        cx.bind_command(&close, WindowCommand::Close)?;
        let mut controls = controls.borrow_mut();
        controls.parent = Some(parent);
        controls.regions = vec![left, right, top, bottom, tl, tr, bl, br, moving];
        controls.close = Some(close);
        controls.ordinary = Some(ordinary);
        Ok(())
    })
}

fn allocation(owners: &Owners, window: WindowId, root: NodeId, width: f32, height: f32, scale: f32) -> WindowAllocation {
    WindowAllocation {
        window,
        host: owners.tree.concrete_mount(owners.tree.widget_id_for_node(root).unwrap()).unwrap(),
        root,
        constraints: Constraints::tight(Size::new(width, height)),
        scale,
        target: None,
    }
}

fn layout(owners: &mut Owners, allocations: &[WindowAllocation], text: &mut FontManagerTextEngine) {
    frame_begin_layout_tracking();
    owners.tree.begin_layout_transition_frame();
    for allocation in allocations {
        owners.tree.observe_host_allocation(allocation.root, allocation.constraints, allocation.scale);
    }
    {
        let _authority = LayoutAuthorityGuard::enter();
        let theme = owners.root.context.theme.clone();
        layout_window_allocations(&mut owners.tree, owners.topology, allocations, |tree, a| {
            text.set_scale(a.scale);
            let mut cx = LayoutContext::new(tree, text, &theme);
            let size = cx.layout_child(a.root, a.constraints);
            cx.set_child_rect(a.root, RectF::new(0.0, 0.0, size.width, size.height));
        });
    }
    owners.root.publish_modal_composition(&mut owners.tree);
    for allocation in allocations.iter().filter(|allocation| allocation.window != WindowId::PRIMARY) {
        owners
            .root
            .with_window_composition(allocation.window, &mut owners.tree, |root, tree| root.publish_modal_composition(tree))
            .unwrap();
    }
}

fn center<W: crate::core::widget::Widget>(owners: &Owners, handle: &WidgetHandle<W>) -> Point {
    owners
        .tree
        .get_absolute_paint_rect(owners.tree.resolve_widget(handle).unwrap())
        .unwrap()
        .center()
}

fn native_observation(window_number: i64) -> NativeGeometryObservation {
    NativeGeometryObservation {
        basis: DesktopBasis {
            display:        1,
            main_display:   1,
            main_height:    1200.0,
            display_bounds: [0.0, 0.0, 1800.0, 1200.0],
            scale:          2.0,
        },
        outer: [100.0, 120.0, 400.0, 300.0],
        minimum: [240.0, 180.0],
        maximum: [500.0, 400.0],
        window_number,
        ordinary: true,
    }
}

struct Routed {
    router:      EventRouter,
    fusion:      InputFusion,
    text:        FontManagerTextEngine,
    time:        Instant,
    sequence:    u32,
    timeline:    TransitionLayer,
    transitions: ActiveLayoutTransitions,
    tooltip:     crate::model::tooltip::TooltipManager,
    pointer:     Point,
    browser:     AppBrowserEditor,
}

impl Routed {
    fn new() -> Self {
        Self {
            router:      EventRouter::new(),
            fusion:      InputFusion::new(),
            text:        FontManagerTextEngine::new_with_system_ui(),
            time:        Instant::now(),
            sequence:    0,
            timeline:    TransitionLayer::new(),
            transitions: ActiveLayoutTransitions::new(),
            tooltip:     crate::model::tooltip::TooltipManager::new(Default::default()),
            pointer:     Point::zero(),
            browser:     AppBrowserEditor::default(),
        }
    }

    fn fuse_only(&mut self, owners: &mut Owners, window: WindowId, raw: RawInputEvent, native: Option<NativePointerSample>) -> Vec<SessionQualifiedInput> {
        let mut fused = Vec::new();
        self.fuse_into(owners, window, raw, native, &mut fused);
        self.fusion.flush_with_gesture_sessions(&mut fused);
        fused
    }

    fn fuse_into(
        &mut self,
        owners: &mut Owners,
        window: WindowId,
        raw: RawInputEvent,
        native: Option<NativePointerSample>,
        fused: &mut Vec<SessionQualifiedInput>,
    ) {
        let domain = owners.domains.domain_for_window(window).unwrap();
        owners.domains.set_active_window(Some(window));
        let state = owners.domains.state_mut(domain).unwrap();
        self.fusion
            .process_raw_with_native_geometry(raw, domain, &mut state.gesture_registry, &owners.tree, None, native, fused);
    }

    fn coalesced_moves(
        &mut self,
        owners: &mut Owners,
        window: WindowId,
        moves: impl IntoIterator<Item = (Point, Option<NativePointerSample>)>,
    ) -> Vec<SessionQualifiedInput> {
        let mut fused = Vec::new();
        for (position, native) in moves {
            self.sequence += 1;
            let raw = RawInputEvent::PointerMoved {
                window_id: window,
                time: self.time + std::time::Duration::from_millis(u64::from(self.sequence) * 250),
                device: PointerDevice::Mouse,
                position,
                delta: (1.0, 0.0),
            };
            self.fuse_into(owners, window, raw, native, &mut fused);
        }
        self.fusion.flush_with_gesture_sessions(&mut fused);
        fused
    }

    fn input(&mut self, owners: &mut Owners, window: WindowId, root_node: NodeId, raw: RawInputEvent, native: Option<NativePointerSample>) {
        let fused = self.fuse_only(owners, window, raw, native);
        self.deliver(owners, window, root_node, fused);
    }

    fn deliver(&mut self, owners: &mut Owners, window: WindowId, root_node: NodeId, fused: Vec<SessionQualifiedInput>) {
        let domain = owners.domains.domain_for_window(window).unwrap();
        let active = owners.domains.active_window();
        let state = owners.domains.state_mut(domain).unwrap();
        let route = |app: &mut AppRoot, tree: &mut WidgetTree| {
            assert_eq!(app.active_root_node(), root_node);
            app.observe_action_window(active);
            app.refresh_geometry_admission(tree, &mut self.router, state, active);
            app.observe_action_route(tree, state);
            for input in fused {
                self.router.route_session_input_event(
                    tree,
                    input,
                    Some(app.active_input_root_node()),
                    &mut self.text,
                    None,
                    state,
                    &mut app.context.registry.binding_registry,
                );
            }
            app.flush_pending_actions_with_composite_editors(tree, &mut self.router, state, &mut self.text);
        };
        if window == WindowId::PRIMARY {
            route(&mut owners.root, &mut owners.tree);
        } else {
            owners.root.with_window_composition(window, &mut owners.tree, route).unwrap();
        }
    }

    fn deliver_app(&mut self, owners: &mut Owners, mut fused: Vec<SessionQualifiedInput>) -> Vec<SessionQualifiedInput> {
        AppInputDelivery {
            app_root:                                                              &mut owners.root,
            widget_tree:                                                           &mut owners.tree,
            event_router:                                                          &mut self.router,
            interaction_domains:                                                   &mut owners.domains,
            input_fusion:                                                          &mut self.fusion,
            text_engine:                                                           &mut self.text,
            transition_layer:                                                      &mut self.timeline,
            active_layout_transitions:                                             &self.transitions,
            tooltip_manager:                                                       &mut self.tooltip,
            last_pointer_pos:                                                      &mut self.pointer,
            window:                                                                None,
            viewport:                                                              RectF::new(0.0, 0.0, 620.0, 300.0),
            browser:                                                               &mut self.browser,
            #[cfg(all(target_os = "macos", debug_assertions))]
            engine_conformance:                                                    None,
        }
        .drain_ready(&mut fused, &mut false);

        fused
    }

    fn sample(
        &mut self,
        owners: &mut Owners,
        window: WindowId,
        root: NodeId,
        source: &Rc<()>,
        phase: NativePointerPhase,
        local: Point,
        desktop: [f64; 2],
        observation: NativeGeometryObservation,
    ) {
        self.sequence += 1;
        let time = self.time + std::time::Duration::from_millis(u64::from(self.sequence) * 250);
        let native = NativePointerSample::fixture(window, source.clone(), phase, f64::from(self.sequence), desktop, observation);
        let raw = match phase {
            NativePointerPhase::Down | NativePointerPhase::Up => RawInputEvent::PointerButton {
                window_id: window,
                time,
                device: PointerDevice::Mouse,
                position: local,
                button: PointerButton::Primary,
                state: if phase == NativePointerPhase::Down { RawButtonState::Pressed } else { RawButtonState::Released },
            },
            NativePointerPhase::Drag => RawInputEvent::PointerMoved {
                window_id: window,
                time,
                device: PointerDevice::Mouse,
                position: local,
                delta: (10.0, 8.0),
            },
        };
        self.input(owners, window, root, raw, Some(native));
    }

    fn pointer(&mut self, owners: &mut Owners, window: WindowId, root: NodeId, point: Point, state: RawButtonState) {
        self.sequence += 1;
        self.input(
            owners,
            window,
            root,
            RawInputEvent::PointerButton {
                window_id: window,
                time: self.time + std::time::Duration::from_millis(u64::from(self.sequence) * 250),
                device: PointerDevice::Mouse,
                position: point,
                button: PointerButton::Primary,
                state,
            },
            None,
        );
    }

    fn primary_key(&mut self, owners: &mut Owners, state: KeyState) {
        self.sequence += 1;
        owners.domains.set_active_window(Some(WindowId::PRIMARY));
        owners.root.observe_action_window(Some(WindowId::PRIMARY));
        owners.root.observe_action_route(&owners.tree, owners.domains.primary_state());
        crate::core::app::app_root_overlay_input_tests::dispatch_physical_raw(
            &mut owners.root,
            &mut owners.tree,
            &mut self.router,
            owners.domains.primary_state_mut(),
            &mut self.fusion,
            &mut self.text,
            RawInputEvent::Key {
                window_id: WindowId::PRIMARY,
                time: self.time + std::time::Duration::from_millis(u64::from(self.sequence) * 250),
                key_code: KeyCode::Enter,
                physical_key: PhysicalKeyCode::Enter,
                reservation: None,
                state,
                repeat: false,
                modifiers: Modifiers::default(),
            },
        );
        owners
            .root
            .flush_pending_actions_with_composite_editors(&mut owners.tree, &mut self.router, owners.domains.primary_state_mut(), &mut self.text);
    }
}

fn take(owners: &mut Owners, window: WindowId) -> Option<NativeGeometryRequest> {
    owners
        .domains
        .resolve_window_mut(window)
        .unwrap()
        .native_geometry
        .as_mut()
        .unwrap()
        .take_request(&owners.tree)
}

struct CompetingDrag {
    id:      WidgetInternalId,
    commits: Rc<Cell<usize>>,
}

impl WidgetDowncast for CompetingDrag {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for CompetingDrag {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        let [child] = children else {
            panic!("competing gesture fixture requires its mounted child")
        };
        let measured = cx.layout_child(*child, constraints);
        let size = constraints.constrain(Size::new(measured.width, measured.height));
        cx.set_child_rect(*child, RectF::new(0.0, 0.0, size.width, size.height));
        LayoutResult::fit(size)
    }

    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}

    fn gesture_surface(&self) -> &'static [GestureKind] {
        &[GestureKind::Drag]
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if let Event::Pointer(pointer) = event {
            if phase == EventPhase::Capture && pointer.kind == PointerEventKind::DragStart {
                cx.request_gesture_commit();
            }
            if phase == EventPhase::Target && pointer.kind == PointerEventKind::Up {
                cx.release_pointer();
            }
        }
        false
    }

    fn on_gesture_commit(&mut self, _: &mut EventContext, kind: GestureKind) {
        assert_eq!(kind, GestureKind::Drag);
        self.commits.set(self.commits.get() + 1);
    }
}

#[test]
fn hal424_ordinary_gesture_winner_retires_direct_resize_candidate() {
    let parent = Rc::new(RefCell::new(None));
    let commits = Rc::new(Cell::new(0));
    let chrome = WindowChrome::custom({
        let parent = parent.clone();
        let commits = commits.clone();
        move |cx| {
            let handle = cx.mount(
                WindowChromeSlot::Top,
                widget(CompetingDrag {
                    id:      WidgetInternalId::new(),
                    commits: commits.clone(),
                })
                .capture(),
            )?;
            *parent.borrow_mut() = Some(handle);
            Ok(())
        }
    });
    let mut owners = Owners::with_context_and_chrome(AppContext::new(Theme::light()), chrome, WindowGeometry::Managed);
    let window = WindowId::PRIMARY;
    let primary = owners.primary;
    let parent_node = owners.tree.resolve_widget(parent.borrow().as_ref().unwrap()).unwrap();
    let ordinary_owner = owners.tree.widget_id_for_node(parent_node).unwrap();
    let (region, _) = mount(&mut owners.tree, parent_node, window_resize_region(WindowResizeDirection::Right, widget(FixedSpacer::new(40.0, 40.0)))).unwrap();
    let mut routed = Routed::new();
    let a = allocation(&owners, window, primary, 620.0, 300.0, 1.0);
    layout(&mut owners, &[a], &mut routed.text);
    let point = center(&owners, &region);
    let source = Rc::new(());
    let initial = native_observation(17);
    routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Down, point, [200.0, 200.0], initial);
    let state = owners.domains.primary_state();
    assert!(state.native_geometry.as_ref().unwrap().tentative_id().is_some());
    assert_eq!(state.gesture_registry.candidates(PointerId::MOUSE).len(), 2);

    // The existing Mouse primary Drag outranks the retained Resize. Both
    // request commit through the same actual routed DragStart.
    routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Drag, Point::new(point.x + 15.0, point.y), [260.0, 200.0], initial);
    let state = owners.domains.primary_state();
    assert_eq!(commits.get(), 1);
    assert_eq!(state.pointer_capture_manager.current_capture(PointerId::MOUSE), Some(ordinary_owner));
    assert!(state.native_geometry.as_ref().unwrap().tentative_id().is_none());
    assert!(!state.native_geometry.as_ref().unwrap().committed(PointerId::MOUSE));
    assert!(take(&mut owners, window).is_none());

    routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Up, Point::new(point.x + 15.0, point.y), [260.0, 200.0], initial);
    assert_eq!(commits.get(), 1);
    assert!(take(&mut owners, window).is_none());
    assert!(!owners.domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE));
}

#[test]
fn hal424_removed_tentative_region_preserves_original_peer_candidate() {
    let parent = Rc::new(RefCell::new(None));
    let commits = Rc::new(Cell::new(0));
    let chrome = WindowChrome::custom({
        let parent = parent.clone();
        let commits = commits.clone();
        move |cx| {
            let handle = cx.mount(
                WindowChromeSlot::Top,
                widget(CompetingDrag {
                    id:      WidgetInternalId::new(),
                    commits: commits.clone(),
                })
                .capture(),
            )?;
            *parent.borrow_mut() = Some(handle);
            Ok(())
        }
    });
    let mut owners = Owners::with_context_and_chrome(AppContext::new(Theme::light()), chrome, WindowGeometry::Managed);
    let window = WindowId::PRIMARY;
    let primary = owners.primary;
    let parent_node = owners.tree.resolve_widget(parent.borrow().as_ref().unwrap()).unwrap();
    let ordinary_owner = owners.tree.widget_id_for_node(parent_node).unwrap();
    let (region, _) = mount(&mut owners.tree, parent_node, window_resize_region(WindowResizeDirection::Right, widget(FixedSpacer::new(40.0, 40.0)))).unwrap();
    let mut routed = Routed::new();
    let a = allocation(&owners, window, primary, 620.0, 300.0, 1.0);
    layout(&mut owners, &[a.clone()], &mut routed.text);
    let point = center(&owners, &region);
    let source = Rc::new(());
    let initial = native_observation(17);
    routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Down, point, [200.0, 200.0], initial);
    let state = owners.domains.primary_state();
    let press = state.gesture_registry.physical_press(PointerId::MOUSE).unwrap();
    let peer = state
        .gesture_registry
        .candidates(PointerId::MOUSE)
        .iter()
        .find(|candidate| candidate.widget_id == ordinary_owner)
        .unwrap()
        .candidate_id;
    assert_eq!(state.gesture_registry.candidates(PointerId::MOUSE).len(), 2);
    assert!(state.native_geometry.as_ref().unwrap().tentative_id().is_some());

    let region_node = owners.tree.resolve_widget(&region).unwrap();
    let removed_owner = owners.tree.widget_id_for_node(region_node).unwrap();
    owners.tree.remove_node(region_node);
    let removed = owners.tree.drain_pending_removals();
    assert!(removed.contains(&removed_owner));
    routed.router.on_widgets_destroyed(&removed, owners.domains.primary_state_mut());
    let state = owners.domains.primary_state();
    assert_eq!(press.state.get(), crate::core::event::PhysicalPressState::Routed);
    assert_eq!(state.gesture_registry.session_id(PointerId::MOUSE), Some(press.session));
    assert_eq!(state.gesture_registry.candidates(PointerId::MOUSE).len(), 1);
    assert_eq!(state.gesture_registry.candidates(PointerId::MOUSE)[0].candidate_id, peer);
    assert!(state.native_geometry.as_ref().unwrap().tentative_id().is_none());

    let (replacement, _) =
        mount(&mut owners.tree, parent_node, window_resize_region(WindowResizeDirection::Right, widget(FixedSpacer::new(40.0, 40.0)))).unwrap();
    layout(&mut owners, &[a], &mut routed.text);
    assert_eq!(center(&owners, &replacement), point);
    // The below-threshold hit now reaches the replacement, but only the
    // original peer contender may remain eligible for this physical Down.
    routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Drag, Point::new(point.x + 1.0, point.y), [201.0, 200.0], initial);
    let state = owners.domains.primary_state();
    assert!(state.native_geometry.as_ref().unwrap().tentative_id().is_none());
    assert_eq!(state.gesture_registry.candidates(PointerId::MOUSE).len(), 1);
    assert_eq!(state.gesture_registry.candidates(PointerId::MOUSE)[0].candidate_id, peer);
    routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Drag, Point::new(point.x + 15.0, point.y), [260.0, 200.0], initial);
    let state = owners.domains.primary_state();
    assert_eq!(commits.get(), 1);
    assert_eq!(state.pointer_capture_manager.current_capture(PointerId::MOUSE), Some(ordinary_owner));
    assert_eq!(state.gesture_registry.candidates(PointerId::MOUSE)[0].candidate_id, peer);
    assert!(take(&mut owners, window).is_none());
    routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Up, Point::new(point.x + 15.0, point.y), [260.0, 200.0], initial);
    assert_eq!(commits.get(), 1);
    assert!(!owners.domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE));
}

#[test]
fn hal424_coalesced_provenance_discontinuity_retires_tentative_and_cancels_committed() {
    #[derive(Clone, Copy, Debug)]
    enum Break {
        Missing,
        ForeignPress,
        Basis,
        Reversed,
        OldFirst,
        TentativeOuter,
    }
    let controls = Rc::new(RefCell::new(ChromeControls::default()));
    let mut owners = Owners::with_context_and_chrome(AppContext::new(Theme::light()), fixture_chrome(controls.clone()), WindowGeometry::Managed);
    let primary = owners.primary;
    let window = WindowId::PRIMARY;
    let mut routed = Routed::new();
    let a = allocation(&owners, window, primary, 620.0, 300.0, 1.0);
    layout(&mut owners, &[a], &mut routed.text);
    let region = controls.borrow().regions[8].clone();
    let point = center(&owners, &region);
    let initial = native_observation(17);

    for committed in [false, true] {
        for invalid in [
            Break::Missing,
            Break::ForeignPress,
            Break::Basis,
            Break::Reversed,
            Break::OldFirst,
            Break::TentativeOuter,
        ] {
            if committed && matches!(invalid, Break::TentativeOuter) {
                continue;
            }
            let source = Rc::new(());
            routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Down, point, [200.0, 200.0], initial);
            let observed = if committed {
                routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Drag, Point::new(point.x + 15.0, point.y), [260.0, 200.0], initial);
                let applied = take(&mut owners, window).unwrap();
                let changed = NativeGeometryObservation {
                    outer: applied.desired,
                    ..initial
                };
                assert!(
                    owners
                        .domains
                        .primary_state_mut()
                        .native_geometry
                        .as_mut()
                        .unwrap()
                        .settle(applied, NativeGeometrySettlement::Observed(changed))
                );
                // This routed update leaves an unsent intent. Loss in the
                // following motion batch must force teardown before it issues.
                routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Drag, Point::new(point.x + 18.0, point.y), [270.0, 200.0], changed);
                changed
            } else {
                routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Drag, Point::new(point.x + 0.5, point.y), [200.5, 200.0], initial);
                initial
            };
            let previous_time = f64::from(routed.sequence);
            let first_time = if matches!(invalid, Break::OldFirst) { previous_time - 0.5 } else { previous_time + 1.0 };
            let first = NativePointerSample::fixture(window, source.clone(), NativePointerPhase::Drag, first_time, [280.0, 200.0], observed);
            let intermediate = match invalid {
                Break::Missing => None,
                Break::ForeignPress => {
                    Some(NativePointerSample::fixture(window, Rc::new(()), NativePointerPhase::Drag, previous_time + 2.0, [281.0, 200.0], observed))
                }
                Break::Basis => Some(NativePointerSample::fixture(
                    window,
                    source.clone(),
                    NativePointerPhase::Drag,
                    previous_time + 2.0,
                    [281.0, 200.0],
                    NativeGeometryObservation {
                        basis: DesktopBasis { display: 2, ..observed.basis },
                        ..observed
                    },
                )),
                Break::Reversed => {
                    Some(NativePointerSample::fixture(window, source.clone(), NativePointerPhase::Drag, previous_time + 0.5, [281.0, 200.0], observed))
                }
                Break::OldFirst => {
                    Some(NativePointerSample::fixture(window, source.clone(), NativePointerPhase::Drag, previous_time + 2.0, [281.0, 200.0], observed))
                }
                Break::TentativeOuter => Some(NativePointerSample::fixture(
                    window,
                    source.clone(),
                    NativePointerPhase::Drag,
                    previous_time + 2.0,
                    [281.0, 200.0],
                    NativeGeometryObservation {
                        outer: [observed.outer[0] + 8.0, observed.outer[1], observed.outer[2], observed.outer[3]],
                        ..observed
                    },
                )),
            };
            let last = NativePointerSample::fixture(window, source.clone(), NativePointerPhase::Drag, previous_time + 3.0, [282.0, 200.0], observed);
            let offset = if committed { 20.0 } else { 1.0 };
            let final_point = Point::new(point.x + offset + 2.0, point.y);
            let fused = routed.coalesced_moves(
                &mut owners,
                window,
                [
                    (Point::new(point.x + offset, point.y), Some(first)),
                    (Point::new(point.x + offset + 1.0, point.y), intermediate),
                    (final_point, Some(last)),
                ],
            );
            assert_eq!(fused.len(), 1, "ordinary coalescing changed for {invalid:?}");
            if committed {
                assert!(matches!(fused[0].event(), FusedInputEvent::DragUpdate { current, delta, .. } if *current == final_point && *delta == (3.0, 0.0)));
            } else {
                assert!(matches!(fused[0].event(), FusedInputEvent::PointerMove { pos, delta, .. } if *pos == final_point && *delta == (3.0, 0.0)));
            }
            let owner = owners.domains.primary_state().native_geometry.as_ref().unwrap();
            assert_eq!(owner.committed(PointerId::MOUSE), committed);
            assert_eq!(owner.tentative_id().is_some(), !committed, "ingress prematurely retired {invalid:?}");
            routed.deliver(&mut owners, window, primary, fused);
            let state = owners.domains.primary_state();
            assert!(state.native_geometry.as_ref().unwrap().tentative_id().is_none(), "tentative continuation survived {invalid:?}");
            assert!(!state.native_geometry.as_ref().unwrap().committed(PointerId::MOUSE));
            assert!(!state.pointer_capture_manager.is_captured(PointerId::MOUSE));
            assert!(take(&mut owners, window).is_none(), "unsent geometry survived {invalid:?}");

            routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Drag, Point::new(point.x + 30.0, point.y), [300.0, 200.0], observed);
            assert!(take(&mut owners, window).is_none(), "valid later sample rehabilitated {invalid:?}");
            assert!(!owners.domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE));
            routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Up, Point::new(point.x + 30.0, point.y), [300.0, 200.0], observed);
            assert!(take(&mut owners, window).is_none());
        }
    }
}

#[test]
fn hal424_valid_coalesced_provenance_preserves_exact_down_and_up_duplicates() {
    let controls = Rc::new(RefCell::new(ChromeControls::default()));
    let mut owners = Owners::with_context_and_chrome(AppContext::new(Theme::light()), fixture_chrome(controls.clone()), WindowGeometry::Managed);
    let primary = owners.primary;
    let window = WindowId::PRIMARY;
    let mut routed = Routed::new();
    let a = allocation(&owners, window, primary, 620.0, 300.0, 1.0);
    layout(&mut owners, &[a], &mut routed.text);
    let point = center(&owners, &controls.borrow().regions[8]);
    let initial = native_observation(17);
    let source = Rc::new(());
    let sample = |phase, time, desktop, geometry| NativePointerSample::fixture(window, source.clone(), phase, time, desktop, geometry);
    routed.sequence += 1;
    let down = sample(NativePointerPhase::Down, f64::from(routed.sequence), [200.0, 200.0], initial);
    let raw = RawInputEvent::PointerButton {
        window_id: window,
        time:      routed.time + std::time::Duration::from_millis(u64::from(routed.sequence) * 250),
        device:    PointerDevice::Mouse,
        position:  point,
        button:    PointerButton::Primary,
        state:     RawButtonState::Pressed,
    };
    routed.input(&mut owners, window, primary, raw, Some(down.clone()));
    let drag = sample(NativePointerPhase::Drag, f64::from(routed.sequence + 2), [201.0, 200.0], initial);
    let fused = routed.coalesced_moves(&mut owners, window, [(point, Some(down)), (Point::new(point.x + 1.0, point.y), Some(drag))]);
    assert_eq!(fused.len(), 1);
    routed.deliver(&mut owners, window, primary, fused);
    assert!(owners.domains.primary_state().native_geometry.as_ref().unwrap().tentative_id().is_some());

    routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Drag, Point::new(point.x + 15.0, point.y), [260.0, 200.0], initial);
    let applied = take(&mut owners, window).unwrap();
    assert_eq!(applied.desired, [160.0, 120.0, 400.0, 300.0]);
    let changed = NativeGeometryObservation {
        outer: applied.desired,
        ..initial
    };
    assert!(
        owners
            .domains
            .primary_state_mut()
            .native_geometry
            .as_mut()
            .unwrap()
            .settle(applied, NativeGeometrySettlement::Observed(changed))
    );
    let drag = sample(NativePointerPhase::Drag, f64::from(routed.sequence + 1), [270.0, 200.0], changed);
    let last = sample(NativePointerPhase::Drag, f64::from(routed.sequence + 3), [280.0, 200.0], changed);
    let fused = routed.coalesced_moves(
        &mut owners,
        window,
        [
            (Point::new(point.x + 20.0, point.y), Some(drag.clone())),
            (Point::new(point.x + 20.0, point.y), Some(drag)),
            (Point::new(point.x + 22.0, point.y), Some(last)),
        ],
    );
    assert_eq!(fused.len(), 1);
    routed.deliver(&mut owners, window, primary, fused);
    let applied = take(&mut owners, window).unwrap();
    assert_eq!(applied.desired, [180.0, 120.0, 400.0, 300.0]);
    let changed = NativeGeometryObservation {
        outer: applied.desired,
        ..initial
    };
    assert!(
        owners
            .domains
            .primary_state_mut()
            .native_geometry
            .as_mut()
            .unwrap()
            .settle(applied, NativeGeometrySettlement::Observed(changed))
    );

    // A native MouseUp also emits CursorMoved. The two ordinary deliveries
    // must retain the identical terminal sample even at a coalescing cut.
    let up = sample(NativePointerPhase::Up, f64::from(routed.sequence + 1), [230.0, 200.0], changed);
    let final_point = Point::new(point.x + 8.0, point.y);
    let mut fused = Vec::new();
    routed.sequence += 1;
    let raw = RawInputEvent::PointerMoved {
        window_id: window,
        time:      routed.time + std::time::Duration::from_millis(u64::from(routed.sequence) * 250),
        device:    PointerDevice::Mouse,
        position:  final_point,
        delta:     (-14.0, 0.0),
    };
    routed.fuse_into(&mut owners, window, raw, Some(up.clone()), &mut fused);
    routed.sequence += 1;
    let raw = RawInputEvent::PointerButton {
        window_id: window,
        time:      routed.time + std::time::Duration::from_millis(u64::from(routed.sequence) * 250),
        device:    PointerDevice::Mouse,
        position:  final_point,
        button:    PointerButton::Primary,
        state:     RawButtonState::Released,
    };
    routed.fuse_into(&mut owners, window, raw, Some(up), &mut fused);
    routed.fusion.flush_with_gesture_sessions(&mut fused);
    assert_eq!(fused.len(), 3);
    assert!(matches!(fused[0].event(), FusedInputEvent::DragUpdate { .. }));
    assert!(matches!(fused[1].event(), FusedInputEvent::DragEnd { cancelled: false, .. }));
    assert!(matches!(fused[2].event(), FusedInputEvent::PointerUp { .. }));
    routed.deliver(&mut owners, window, primary, fused);
    let terminal = take(&mut owners, window).unwrap();
    assert!(terminal.terminal);
    assert_eq!(terminal.desired, [130.0, 120.0, 400.0, 300.0]);
    assert!(!owners.domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE));
}

#[test]
fn hal424_direct_eight_directions_movement_and_terminal_use_original_desktop_basis() {
    let controls = Rc::new(RefCell::new(ChromeControls::default()));
    let mut owners = Owners::with_context_and_chrome(AppContext::new(Theme::light()), fixture_chrome(controls.clone()), WindowGeometry::Managed);
    let primary = owners.primary;
    let window = WindowId::PRIMARY;
    let mut routed = Routed::new();
    let a = allocation(&owners, window, primary, 620.0, 300.0, 2.5);
    layout(&mut owners, &[a], &mut routed.text);
    let initial = native_observation(17);
    let expected = [
        [260.0, 120.0, 240.0, 300.0],
        [100.0, 120.0, 500.0, 300.0],
        [100.0, 240.0, 400.0, 180.0],
        [100.0, 120.0, 400.0, 400.0],
        [260.0, 240.0, 240.0, 180.0],
        [100.0, 240.0, 500.0, 180.0],
        [260.0, 120.0, 240.0, 400.0],
        [100.0, 120.0, 500.0, 400.0],
        [400.0, 320.0, 400.0, 300.0],
    ];
    for (index, handle) in controls.borrow().regions.iter().enumerate() {
        let local = center(&owners, handle);
        let source = Rc::new(());
        routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Down, local, [200.0, 200.0], initial);
        assert!(take(&mut owners, window).is_none());
        routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Drag, Point::new(local.x + 10.0, local.y + 8.0), [500.0, 400.0], initial);
        let owner = owners.tree.widget_id_for_node(owners.tree.resolve_widget(handle).unwrap()).unwrap();
        assert_eq!(owners.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), Some(owner));
        let request = take(&mut owners, window).expect("committed direct sample");
        assert_eq!(request.desired, expected[index]);
        assert!(!request.terminal);
        let changed = NativeGeometryObservation {
            outer: request.desired,
            ..initial
        };
        let state = owners.domains.primary_state_mut();
        assert!(
            state
                .native_geometry
                .as_mut()
                .unwrap()
                .settle(request, NativeGeometrySettlement::Observed(changed))
        );
        assert!(!routed.router.handle_escape(&mut owners.tree, state));
        assert!(state.pointer_capture_manager.is_captured(PointerId::MOUSE));
        routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Up, Point::new(local.x + 12.0, local.y + 10.0), [200.0, 200.0], changed);
        let final_request = take(&mut owners, window).expect("qualified final release retained");
        assert_eq!(final_request.desired, initial.outer);
        assert!(final_request.terminal);
        assert!(!owners.domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE));
        assert!(!owners.domains.primary_state().gesture_registry.has_session(PointerId::MOUSE));
        assert!(
            owners
                .domains
                .primary_state_mut()
                .native_geometry
                .as_mut()
                .unwrap()
                .settle(final_request, NativeGeometrySettlement::Observed(initial))
        );
    }
}

#[test]
fn hal424_direct_retirement_unresolved_effect_and_other_control_admission() {
    let controls = Rc::new(RefCell::new(ChromeControls::default()));
    let mut owners = Owners::with_context_and_chrome(AppContext::new(Theme::light()), fixture_chrome(controls.clone()), WindowGeometry::Managed);
    let primary = owners.primary;
    let window = WindowId::PRIMARY;
    let mut routed = Routed::new();
    let a = allocation(&owners, window, primary, 620.0, 300.0, 1.0);
    layout(&mut owners, &[a.clone()], &mut routed.text);
    let ordinary = controls.borrow().ordinary.clone().unwrap();
    let point = center(&owners, &ordinary);
    let source = Rc::new(());
    let initial = native_observation(17);
    routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Down, point, [200.0, 200.0], initial);
    routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Up, point, [200.0, 200.0], initial);
    assert_eq!(controls.borrow().ordinary_clicks.get(), 1);
    assert!(take(&mut owners, window).is_none(), "interactive content cannot confer region authority");

    // Same live mount, new ordinary layout: the original Down point cannot
    // be reassigned to the now-hit region.
    let displaced = controls.borrow().regions[1].clone();
    let node = owners.tree.resolve_widget(&displaced).unwrap();
    let parent = owners.tree.widget_handle::<Flex>(owners.tree.parent(node).unwrap()).unwrap();
    let old_point = center(&owners, &displaced);
    let source = Rc::new(());
    routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Down, old_point, [200.0, 200.0], initial);
    owners
        .tree
        .update_widget(&parent, |flex, effects| {
            flex.set_spacing(70.0);
            effects.invalidate_layout();
        })
        .unwrap();
    layout(&mut owners, &[a.clone()], &mut routed.text);
    assert!(owners.tree.resolve_widget(&displaced).is_ok());
    routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Drag, Point::new(old_point.x + 15.0, old_point.y), [280.0, 200.0], initial);
    assert!(take(&mut owners, window).is_none());
    assert!(!owners.domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE));
    routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Up, old_point, [280.0, 200.0], initial);
    owners
        .tree
        .update_widget(&parent, |flex, effects| {
            flex.set_spacing(2.0);
            effects.invalidate_layout();
        })
        .unwrap();
    layout(&mut owners, &[a.clone()], &mut routed.text);

    let old = controls.borrow().regions[0].clone();
    let old_node = owners.tree.resolve_widget(&old).unwrap();
    let parent = owners.tree.parent(old_node).unwrap();
    let local = center(&owners, &old);
    let retired_source = Rc::new(());
    routed.sample(&mut owners, window, primary, &retired_source, NativePointerPhase::Down, local, [200.0, 200.0], initial);
    owners.tree.remove_node(old_node);
    let _replacement = mount(
        &mut owners.tree,
        parent,
        window_resize_region(WindowResizeDirection::Left, widget(FixedSpacer::new(40.0, 40.0))).with_flex(FlexParams::fixed(40.0)),
    )
    .unwrap()
    .0;
    layout(&mut owners, &[a], &mut routed.text);
    routed.sample(&mut owners, window, primary, &retired_source, NativePointerPhase::Drag, Point::new(local.x + 20.0, local.y), [280.0, 200.0], initial);
    assert!(take(&mut owners, window).is_none());
    assert!(!owners.domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE));
    routed.sample(&mut owners, window, primary, &retired_source, NativePointerPhase::Up, local, [280.0, 200.0], initial);

    let handle = controls.borrow().regions[8].clone();
    let local = center(&owners, &handle);
    let loss = Rc::new(());
    routed.sample(&mut owners, window, primary, &loss, NativePointerPhase::Down, local, [200.0, 200.0], initial);
    routed.sample(&mut owners, window, primary, &loss, NativePointerPhase::Drag, Point::new(local.x + 15.0, local.y), [260.0, 200.0], initial);
    let applied = take(&mut owners, window).unwrap();
    let changed = NativeGeometryObservation {
        outer: applied.desired,
        ..initial
    };
    assert!(
        owners
            .domains
            .primary_state_mut()
            .native_geometry
            .as_mut()
            .unwrap()
            .settle(applied, NativeGeometrySettlement::Observed(changed))
    );
    routed.sample(&mut owners, window, primary, &loss, NativePointerPhase::Drag, Point::new(local.x + 20.0, local.y), [300.0, 200.0], changed);
    routed.router.cancel_pointer_session_with_tree(
        &mut owners.tree,
        PointerId::MOUSE,
        crate::core::event::CancellationReason::SystemCancel,
        owners.domains.primary_state_mut(),
    );
    assert!(take(&mut owners, window).is_none(), "forced loss discards only unsent intent");
    routed.sample(&mut owners, window, primary, &loss, NativePointerPhase::Up, local, [300.0, 200.0], changed);
    let first = Rc::new(());
    routed.sample(&mut owners, window, primary, &first, NativePointerPhase::Down, local, [200.0, 200.0], initial);
    routed.sample(&mut owners, window, primary, &first, NativePointerPhase::Drag, Point::new(local.x + 15.0, local.y), [260.0, 200.0], initial);
    let request = take(&mut owners, window).unwrap();
    let state = owners.domains.primary_state_mut();
    assert!(
        !state
            .native_geometry
            .as_mut()
            .unwrap()
            .settle(request, NativeGeometrySettlement::Unresolved(None))
    );
    routed
        .router
        .cancel_pointer_session_with_tree(&mut owners.tree, PointerId::MOUSE, crate::core::event::CancellationReason::SystemCancel, state);
    let next = Rc::new(());
    routed.sample(&mut owners, window, primary, &next, NativePointerPhase::Down, local, [200.0, 200.0], initial);
    routed.sample(&mut owners, window, primary, &next, NativePointerPhase::Drag, Point::new(local.x + 15.0, local.y), [280.0, 200.0], initial);
    assert!(take(&mut owners, window).is_none(), "a conflicting successor cannot overtake the unresolved native effect");
    routed.sample(&mut owners, window, primary, &next, NativePointerPhase::Up, local, [280.0, 200.0], initial);
    let point = center(&owners, &ordinary);
    routed.pointer(&mut owners, window, primary, point, RawButtonState::Pressed);
    routed.pointer(&mut owners, window, primary, point, RawButtonState::Released);
    assert_eq!(controls.borrow().ordinary_clicks.get(), 2, "ordinary input remains admitted");
}

#[test]
fn hal424_chrome_shared_binding_original_input_and_gate_retirement() {
    let controls = Rc::new(RefCell::new(ChromeControls::default()));
    let mut owners = Owners::with_context_and_chrome(AppContext::new(Theme::light()), fixture_chrome(controls.clone()), WindowGeometry::Managed);
    let primary = owners.primary;
    let mut routed = Routed::new();
    let allocation = allocation(&owners, WindowId::PRIMARY, primary, 620.0, 300.0, 1.0);
    layout(&mut owners, &[allocation], &mut routed.text);
    let close = controls.borrow().close.clone().unwrap();
    let ordinary = controls.borrow().ordinary.clone().unwrap();
    let close_node = owners.tree.resolve_widget(&close).unwrap();
    let close_owner = owners.tree.widget_id_for_node(close_node).unwrap();
    let close_mount = owners.tree.concrete_mount(close_owner).unwrap();
    let point = center(&owners, &close);
    let gate = |owners: &Owners| owners.tree.read_widget(&close, Button::action_gate_revision).unwrap().unwrap();
    let armed = |owners: &Owners| {
        owners
            .tree
            .read_widget(&close, |button| {
                let state = button.discrete_activation_state().unwrap();
                assert!(state.is_owner_bound() && !state.is_managed());
                assert!(state.action_projection().is_none());
                (state.pointer_eligible(), state.keyboard_armed())
            })
            .unwrap()
    };
    let enabled = |owners: &mut Owners, routed: &mut Routed, value| {
        owners.tree.request_widget_enabled_handle(&close, value).unwrap();
        let settled = crate::core::widget_availability::apply_pending_widget_availability_in_root(
            &mut owners.tree,
            &mut routed.router,
            &mut routed.fusion,
            owners.domains.primary_state_mut(),
            &mut routed.text,
            primary,
            true,
        );
        assert!(settled.rejected.is_empty());
        settled.changed
    };
    let take_command = |owners: &mut Owners| {
        owners
            .root
            .take_chrome_command(&owners.tree, owners.domains.primary_state(), Some(WindowId::PRIMARY))
    };

    // Both contextual terminals use the common original-arm payload, not a local effect.
    routed.pointer(&mut owners, WindowId::PRIMARY, primary, point, RawButtonState::Pressed);
    assert_eq!(armed(&owners), (true, false));
    assert_eq!(take_command(&mut owners), None);
    routed.pointer(&mut owners, WindowId::PRIMARY, primary, point, RawButtonState::Released);
    assert_eq!(take_command(&mut owners), Some(WindowCommand::Close));
    assert_eq!(take_command(&mut owners), None);
    routed
        .router
        .request_focus_for_widget(&mut owners.tree, close_owner, owners.domains.primary_state_mut());
    routed.primary_key(&mut owners, KeyState::Down);
    assert_eq!(armed(&owners), (false, true));
    assert_eq!(take_command(&mut owners), None);
    routed.primary_key(&mut owners, KeyState::Up);
    assert_eq!(take_command(&mut owners), Some(WindowCommand::Close));
    assert_eq!(take_command(&mut owners), None);

    // Actual semantic enrollment refuses a native binding, and neither private
    // native enrollment nor its old local lifetime can overwrite semantic mode.
    assert!(matches!(
        owners
            .root
            .context
            .bind_action_button_handle(&mut owners.tree, &close, ActionExposure::new(COMMAND.request(()), ActionTarget::contextual()),),
        Err(crate::core::app::semantic_actions::ActionBindingError::Refused(crate::runtime::actions::ActionRefusal::InvalidRequest))
    ));
    let second_native = owners.root.context.semantic_actions.activation();
    assert!(
        !owners
            .tree
            .update_widget(&close, |button, _| button.bind_window_command_activation(second_native))
            .unwrap()
    );
    assert!(
        !owners
            .tree
            .update_widget(&ordinary, |button, _| button.bind_window_command_activation(second_native))
            .unwrap()
    );
    let semantic = owners.a.borrow().button.clone().unwrap();
    let projection = owners
        .tree
        .read_widget(&semantic, |button| button.discrete_activation_state().unwrap().action_projection().cloned())
        .unwrap();
    assert!(projection.is_some());
    assert!(
        !owners
            .tree
            .update_widget(&semantic, |button, _| button.bind_window_command_activation(second_native))
            .unwrap()
    );
    assert_eq!(
        owners
            .tree
            .read_widget(&semantic, |button| button.discrete_activation_state().unwrap().action_projection().cloned())
            .unwrap(),
        projection
    );

    let revision = gate(&owners);
    assert!(enabled(&mut owners, &mut routed, true).is_empty());
    assert_eq!(gate(&owners), revision);
    routed.pointer(&mut owners, WindowId::PRIMARY, primary, point, RawButtonState::Pressed);
    routed.pointer(&mut owners, WindowId::PRIMARY, primary, point, RawButtonState::Released);
    assert_eq!(enabled(&mut owners, &mut routed, false), vec![close_owner]);
    assert_eq!(enabled(&mut owners, &mut routed, true), vec![close_owner]);
    assert_eq!(gate(&owners), revision + 2);
    assert_eq!(take_command(&mut owners), None, "restore cannot revive an already queued original command");

    routed.pointer(&mut owners, WindowId::PRIMARY, primary, point, RawButtonState::Pressed);
    assert_eq!(armed(&owners), (true, false));
    assert_eq!(enabled(&mut owners, &mut routed, false), vec![close_owner]);
    assert_eq!(armed(&owners), (false, false));
    assert!(!owners.domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE));
    assert_eq!(enabled(&mut owners, &mut routed, true), vec![close_owner]);
    routed.pointer(&mut owners, WindowId::PRIMARY, primary, point, RawButtonState::Released);
    assert_eq!(take_command(&mut owners), None);
    routed.pointer(&mut owners, WindowId::PRIMARY, primary, point, RawButtonState::Pressed);
    routed.pointer(&mut owners, WindowId::PRIMARY, primary, point, RawButtonState::Released);
    assert_eq!(take_command(&mut owners), Some(WindowCommand::Close));
    assert_eq!(take_command(&mut owners), None);

    routed
        .router
        .request_focus_for_widget(&mut owners.tree, close_owner, owners.domains.primary_state_mut());
    routed.primary_key(&mut owners, KeyState::Down);
    assert_eq!(armed(&owners), (false, true));
    assert_eq!(enabled(&mut owners, &mut routed, false), vec![close_owner]);
    assert_eq!(armed(&owners), (false, false));
    assert_eq!(enabled(&mut owners, &mut routed, true), vec![close_owner]);
    routed.primary_key(&mut owners, KeyState::Up);
    assert_eq!(take_command(&mut owners), None);
    routed
        .router
        .request_focus_for_widget(&mut owners.tree, close_owner, owners.domains.primary_state_mut());
    routed.primary_key(&mut owners, KeyState::Down);
    routed.primary_key(&mut owners, KeyState::Up);
    assert_eq!(take_command(&mut owners), Some(WindowCommand::Close));
    assert_eq!(take_command(&mut owners), None);
    assert_eq!(armed(&owners), (false, false));
    assert_eq!(owners.tree.concrete_mount(close_owner), Some(close_mount));
    assert_eq!(controls.borrow().ordinary_clicks.get(), 0);
    assert_eq!(owners.a.borrow().executed, 0, "native tokens never invoke the semantic provider");
    assert_eq!(controls.borrow().mounts, 1);
}

#[test]
fn hal424_chrome_commands_and_actual_retained_secondary_occurrence() {
    let a_controls = Rc::new(RefCell::new(ChromeControls::default()));
    let b_controls = Rc::new(RefCell::new(ChromeControls::default()));
    let chrome = fixture_chrome(a_controls.clone());
    assert_eq!(chrome, chrome.clone());
    assert_ne!(chrome, fixture_chrome(a_controls.clone()));
    let mut owners = Owners::with_context_and_chrome(AppContext::new(Theme::light()), chrome, WindowGeometry::Managed);
    let (screen, b_state) = Owner::new("secondary");
    owners.a.borrow_mut().request = Some((
        WindowOptions::new("B", 620, 300)
            .with_window_chrome(fixture_chrome(b_controls.clone()))
            .with_window_geometry(WindowGeometry::Managed),
        Box::new(screen),
    ));
    owners.root.flush_pending_actions_all(&mut owners.tree);
    let (handle, b_host, mut b_view) = owners.attach();
    let b_window = handle.window_id();
    let primary = owners.primary;
    let mut routed = Routed::new();
    let a = allocation(&owners, WindowId::PRIMARY, primary, 620.0, 300.0, 1.0);
    let b = allocation(&owners, b_window, b_host, 620.0, 300.0, 2.0);
    layout(&mut owners, &[a.clone(), b.clone()], &mut routed.text);
    let a_close = a_controls.borrow().close.clone().unwrap();
    let b_close = b_controls.borrow().close.clone().unwrap();
    let a_point = center(&owners, &a_close);
    routed.pointer(&mut owners, WindowId::PRIMARY, primary, a_point, RawButtonState::Pressed);
    routed.pointer(&mut owners, WindowId::PRIMARY, primary, a_point, RawButtonState::Released);
    assert_eq!(
        owners
            .root
            .take_chrome_command(&owners.tree, owners.domains.primary_state(), Some(WindowId::PRIMARY)),
        Some(WindowCommand::Close)
    );
    assert!(
        owners
            .root
            .take_chrome_command(&owners.tree, owners.domains.primary_state(), Some(WindowId::PRIMARY))
            .is_none()
    );
    // Admission is re-evaluated at the command owner after ordinary activation.
    routed.pointer(&mut owners, WindowId::PRIMARY, primary, a_point, RawButtonState::Pressed);
    routed.pointer(&mut owners, WindowId::PRIMARY, primary, a_point, RawButtonState::Released);
    let node = owners.tree.resolve_widget(&a_close).unwrap();
    owners.tree.request_widget_enabled(node, false).unwrap();
    crate::core::widget_availability::apply_pending_widget_availability_in_root(
        &mut owners.tree,
        &mut routed.router,
        &mut routed.fusion,
        owners.domains.primary_state_mut(),
        &mut routed.text,
        primary,
        true,
    );
    assert!(
        owners
            .root
            .take_chrome_command(&owners.tree, owners.domains.primary_state(), Some(WindowId::PRIMARY))
            .is_none()
    );
    owners.tree.request_widget_enabled(node, true).unwrap();
    crate::core::widget_availability::apply_pending_widget_availability_in_root(
        &mut owners.tree,
        &mut routed.router,
        &mut routed.fusion,
        owners.domains.primary_state_mut(),
        &mut routed.text,
        primary,
        true,
    );

    let point = center(&owners, &b_close);
    routed.pointer(&mut owners, b_window, b_host, point, RawButtonState::Pressed);
    routed.pointer(&mut owners, b_window, b_host, point, RawButtonState::Released);
    let b_domain = owners.domains.domain_for_window(b_window).unwrap();
    assert!(
        owners
            .root
            .take_chrome_command(&owners.tree, owners.domains.primary_state(), Some(WindowId::PRIMARY))
            .is_none()
    );
    owners
        .root
        .with_window_composition(b_window, &mut owners.tree, |root, tree| {
            assert_eq!(root.take_chrome_command(tree, owners.domains.state(b_domain).unwrap(), Some(b_window)), Some(WindowCommand::Close));
        })
        .unwrap();
    routed.pointer(&mut owners, b_window, b_host, point, RawButtonState::Pressed);
    routed.pointer(&mut owners, b_window, b_host, point, RawButtonState::Released);
    owners
        .root
        .with_window_composition(b_window, &mut owners.tree, |root, tree| {
            assert!(
                root.take_chrome_command(tree, owners.domains.primary_state(), Some(WindowId::PRIMARY))
                    .is_none()
            );
            assert!(
                root.take_chrome_command(tree, owners.domains.state(b_domain).unwrap(), Some(b_window))
                    .is_none()
            );
        })
        .unwrap();
    let old = b_state.borrow().label.clone().unwrap();
    b_state.borrow_mut().rebuild = true;
    owners
        .root
        .with_window_composition(b_window, &mut owners.tree, |root, tree| root.rebuild_active_view(tree))
        .unwrap();
    assert!(owners.tree.resolve_widget(&old).is_err());
    assert!(owners.tree.resolve_widget(&b_close).is_ok());
    assert_eq!(b_controls.borrow().mounts, 1);
    assert_eq!(a_controls.borrow().mounts, 1);
    layout(&mut owners, &[a.clone(), b.clone()], &mut routed.text);

    routed.pointer(&mut owners, WindowId::PRIMARY, primary, a_point, RawButtonState::Pressed);
    routed.pointer(&mut owners, WindowId::PRIMARY, primary, a_point, RawButtonState::Released);
    let (modal, _) = Owner::new("modal");
    owners.a.borrow_mut().operation = Some(ContextOperation::OpenModal(Box::new(modal)));
    owners
        .root
        .flush_pending_actions_with_composite_editors(&mut owners.tree, &mut routed.router, owners.domains.primary_state_mut(), &mut routed.text);
    owners
        .root
        .process_nav_queue_with_actions(&mut owners.tree, &mut routed.router, owners.domains.primary_state_mut(), &mut routed.text);
    owners.root.rebuild_active_view(&mut owners.tree);
    layout(&mut owners, &[a, b], &mut routed.text);
    assert!(owners.root.active_modal_input_root_node().is_some());
    let modal_rect = owners.tree.get_rect(owners.root.active_modal_input_root_node().unwrap()).unwrap();
    assert_eq!((modal_rect.width, modal_rect.height), (620.0, 300.0));
    assert!(
        owners
            .root
            .take_chrome_command(&owners.tree, owners.domains.primary_state(), Some(WindowId::PRIMARY))
            .is_none()
    );
    let point = center(&owners, &b_close);
    routed.pointer(&mut owners, b_window, b_host, point, RawButtonState::Pressed);
    routed.pointer(&mut owners, b_window, b_host, point, RawButtonState::Released);
    begin_window_retirement(&mut owners.root.context, b_window, &mut b_view, None);
    owners
        .root
        .with_window_composition(b_window, &mut owners.tree, |root, tree| {
            assert!(
                root.take_chrome_command(tree, owners.domains.state(b_domain).unwrap(), Some(b_window))
                    .is_none()
            );
        })
        .unwrap();
    assert!(owners.tree.resolve_widget(&a_close).is_ok(), "content navigation does not recreate persistent chrome");
    routed.pointer(&mut owners, WindowId::PRIMARY, primary, a_point, RawButtonState::Pressed);
    routed.pointer(&mut owners, WindowId::PRIMARY, primary, a_point, RawButtonState::Released);
    assert!(
        owners
            .root
            .take_chrome_command(&owners.tree, owners.domains.primary_state(), Some(WindowId::PRIMARY))
            .is_none()
    );
}

#[test]
fn hal424_independent_chrome_intake_preserves_the_actual_screen_command_fence() {
    use crate::model::local_commands::{LocalCommandEmitter, LocalCommandProjection, LocalCommands};

    struct FencedScreen {
        commands: LocalCommands<()>,
        emitter:  Rc<RefCell<Option<LocalCommandEmitter<()>>>>,
        label:    Rc<RefCell<Option<WidgetHandle<crate::widgets::label::Label>>>>,
        anchor:   Rc<RefCell<Option<WidgetHandle<Button>>>>,
        count:    Rc<Cell<usize>>,
        inputs:   Rc<Cell<usize>>,
    }
    impl Screen for FencedScreen {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            *self.emitter.borrow_mut() = Some(cx.bind_local_commands(&mut self.commands).unwrap());
            let (label, anchor) = cx
                .mount(flex(Flex::column(), (widget(crate::widgets::label::Label::new("0")).capture(), widget(Button::with_text("Screen control")).capture())))
                .unwrap();
            *self.label.borrow_mut() = Some(label);
            *self.anchor.borrow_mut() = Some(anchor);
        }
        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            let label = self.label.borrow().clone().unwrap();
            let count = &self.count;
            self.commands
                .settle(cx, |work, cx| {
                    if matches!(work, crate::model::local_commands::LocalCommandWork::Command(())) {
                        count.set(count.get() + 1);
                    }

                    match cx.tree.as_deref_mut().unwrap().set_label_text(&label, count.get().to_string()) {
                        Ok(_) => LocalCommandProjection::Complete,
                        Err(_) => LocalCommandProjection::Refused,
                    }
                })
                .unwrap();
        }
        fn handle_input(&mut self, _: &FusedInputEvent, _: &mut ScreenContext<'_>) -> bool {
            self.inputs.set(self.inputs.get() + 1);

            false
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }

    let controls = Rc::new(RefCell::new(ChromeControls::default()));
    let mut owners = Owners::with_context_and_chrome(AppContext::new(Theme::light()), fixture_chrome(controls.clone()), WindowGeometry::Managed);
    let emitter = Rc::new(RefCell::new(None));
    let label = Rc::new(RefCell::new(None));
    let anchor = Rc::new(RefCell::new(None));
    let count = Rc::new(Cell::new(0));
    let inputs = Rc::new(Cell::new(0));
    owners.root.replace_screen(Box::new(FencedScreen {
        commands: LocalCommands::new(),
        emitter:  emitter.clone(),
        label:    label.clone(),
        anchor:   anchor.clone(),
        count:    count.clone(),
        inputs:   inputs.clone(),
    }));
    owners.root.rebuild_active_view(&mut owners.tree);
    let primary = owners.primary;
    let mut routed = Routed::new();
    let a = allocation(&owners, WindowId::PRIMARY, primary, 620.0, 300.0, 1.0);
    layout(&mut owners, &[a.clone()], &mut routed.text);
    let close = controls.borrow().close.clone().unwrap();
    let close_point = center(&owners, &close);
    let region = controls.borrow().regions[1].clone();
    let region_point = center(&owners, &region);
    let source = Rc::new(());
    let observation = native_observation(17);
    let sample = |routed: &mut Routed, owners: &mut Owners, phase, point, desktop, observation| {
        routed.sequence += 1;
        let time = routed.time + std::time::Duration::from_millis(u64::from(routed.sequence) * 250);
        let raw = match phase {
            NativePointerPhase::Down | NativePointerPhase::Up => RawInputEvent::PointerButton {
                window_id: WindowId::PRIMARY,
                time,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                position: point,
                state: if phase == NativePointerPhase::Down { RawButtonState::Pressed } else { RawButtonState::Released },
            },
            NativePointerPhase::Drag => RawInputEvent::PointerMoved {
                window_id: WindowId::PRIMARY,
                time,
                device: PointerDevice::Mouse,
                position: point,
                delta: (10.0, 0.0),
            },
        };
        let native = NativePointerSample::fixture(WindowId::PRIMARY, source.clone(), phase, f64::from(routed.sequence), desktop, observation);
        let fused = routed.fuse_only(owners, WindowId::PRIMARY, raw, Some(native));

        routed.deliver_app(owners, fused)
    };
    let click = |routed: &mut Routed, owners: &mut Owners, point| {
        for state in [RawButtonState::Pressed, RawButtonState::Released] {
            routed.sequence += 1;
            let fused = routed.fuse_only(
                owners,
                WindowId::PRIMARY,
                RawInputEvent::PointerButton {
                    window_id: WindowId::PRIMARY,
                    time: routed.time + std::time::Duration::from_millis(u64::from(routed.sequence) * 250),
                    device: PointerDevice::Mouse,
                    button: PointerButton::Primary,
                    state,
                    position: point,
                },
                None,
            );
            assert!(routed.deliver_app(owners, fused).is_empty());
        }
    };

    {
        let _attempt = owners.root.context.local_commands.attempt();
        for _ in 0..65 {
            emitter.borrow().as_ref().unwrap().try_emit(()).unwrap();
        }

        assert!(sample(&mut routed, &mut owners, NativePointerPhase::Down, region_point, [200.0, 200.0], observation).is_empty());
        assert!(
            sample(&mut routed, &mut owners, NativePointerPhase::Drag, Point::new(region_point.x + 15.0, region_point.y), [220.0, 200.0], observation)
                .is_empty()
        );
        let request = take(&mut owners, WindowId::PRIMARY).unwrap();
        assert_eq!(request.desired, [100.0, 120.0, 420.0, 300.0]);
        let changed = NativeGeometryObservation {
            outer: request.desired,
            ..observation
        };
        assert!(
            owners
                .domains
                .primary_state_mut()
                .native_geometry
                .as_mut()
                .unwrap()
                .settle(request, NativeGeometrySettlement::Observed(changed))
        );
        assert!(sample(&mut routed, &mut owners, NativePointerPhase::Up, region_point, [200.0, 200.0], changed).is_empty());
        let terminal = take(&mut owners, WindowId::PRIMARY).unwrap();
        assert!(terminal.terminal);
        assert_eq!(terminal.desired, observation.outer);
        assert!(
            owners
                .domains
                .primary_state_mut()
                .native_geometry
                .as_mut()
                .unwrap()
                .settle(terminal, NativeGeometrySettlement::Observed(observation))
        );
        assert!(!owners.domains.primary_state().pointer_capture_manager.is_any_captured());
        assert_eq!(count.get(), 64);
        assert_eq!(inputs.get(), 0, "independent chrome never calls the fenced Screen");

        click(&mut routed, &mut owners, close_point);
        assert_eq!(
            owners
                .root
                .take_chrome_command(&owners.tree, owners.domains.primary_state(), Some(WindowId::PRIMARY)),
            Some(WindowCommand::Close)
        );
        for state in [KeyState::Down, KeyState::Up] {
            let fused = routed.fuse_only(
                &mut owners,
                WindowId::PRIMARY,
                RawInputEvent::Key {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    key_code: KeyCode::Enter,
                    physical_key: PhysicalKeyCode::Enter,
                    reservation: None,
                    state,
                    repeat: false,
                    modifiers: Modifiers::default(),
                },
                None,
            );
            assert!(routed.deliver_app(&mut owners, fused).is_empty());
        }
        assert_eq!(
            owners
                .root
                .take_chrome_command(&owners.tree, owners.domains.primary_state(), Some(WindowId::PRIMARY)),
            Some(WindowCommand::Close)
        );
        assert_eq!(inputs.get(), 0);
    }

    let retired_label = label.borrow().clone().unwrap();
    owners.tree.remove_node(owners.tree.resolve_widget(&retired_label).unwrap());
    {
        let _attempt = owners.root.context.local_commands.attempt();
        let fused = routed.fuse_only(
            &mut owners,
            WindowId::PRIMARY,
            RawInputEvent::Key {
                window_id:    WindowId::PRIMARY,
                time:         Instant::now(),
                key_code:     KeyCode::Character('a'),
                physical_key: PhysicalKeyCode::KeyA,
                reservation:  None,
                state:        KeyState::Down,
                repeat:       false,
                modifiers:    Modifiers::default(),
            },
            None,
        );
        assert!(routed.deliver_app(&mut owners, fused).is_empty());
        assert_eq!(count.get(), 65, "the already delivered command is not replayed after its actual Label refuses");
        assert_eq!(owners.root.local_command_input_fence(), local_commands::InputFence::ProjectionRefused);
        click(&mut routed, &mut owners, close_point);
        assert_eq!(
            owners
                .root
                .take_chrome_command(&owners.tree, owners.domains.primary_state(), Some(WindowId::PRIMARY)),
            Some(WindowCommand::Close)
        );
        assert_eq!(inputs.get(), 0);
    }

    let anchor = anchor.borrow().clone().unwrap();
    anchored_popover::register_native_primary(&mut owners.tree, primary);
    let base = owners.root.base_screen_node.unwrap();
    let mut opened = None;
    anchored_popover::update_base(&owners.root, &mut owners.tree, base, |tree| {
        opened = Some(crate::core::composition::open_popover(tree, &anchor, widget(Button::with_text("Popover control"))));
    });
    let (popover, _) = opened.unwrap().unwrap();
    layout(&mut owners, &[a.clone()], &mut routed.text);
    {
        let _layout = LayoutAuthorityGuard::enter();
        anchored_popover::settle_geometry(&mut owners.tree, primary, 1.0);
    }
    anchored_popover::settle_focus(&mut owners.tree, &mut routed.router, owners.domains.primary_state_mut(), &mut routed.text);
    assert_eq!(popover.status(), crate::core::composition::PopoverStatus::Open);
    click(&mut routed, &mut owners, close_point);
    assert!(
        owners
            .root
            .take_chrome_command(&owners.tree, owners.domains.primary_state(), Some(WindowId::PRIMARY))
            .is_none()
    );
    popover.close(&mut owners.tree);

    let (modal, _) = Owner::new("modal");
    owners.root.open_modal(Box::new(modal));
    owners.root.rebuild_active_view(&mut owners.tree);
    layout(&mut owners, &[a.clone()], &mut routed.text);
    click(&mut routed, &mut owners, close_point);
    assert!(
        owners
            .root
            .take_chrome_command(&owners.tree, owners.domains.primary_state(), Some(WindowId::PRIMARY))
            .is_none()
    );
    assert_eq!(inputs.get(), 0);

    // Repair only the refused readout at the ordinary between-batch owner cut.
    // The Screen/component root and its body control remain the same mounts.
    owners.root.close_modal();
    owners.root.rebuild_active_view(&mut owners.tree);
    let base = owners.root.base_screen_node.unwrap();
    *label.borrow_mut() = Some(mount(&mut owners.tree, base, widget(crate::widgets::label::Label::new("recovered")).capture()).unwrap());
    layout(&mut owners, &[a], &mut routed.text);
    let body_point = center(&owners, &anchor);
    routed.sequence += 1;
    let down = routed.fuse_only(
        &mut owners,
        WindowId::PRIMARY,
        RawInputEvent::PointerButton {
            window_id: WindowId::PRIMARY,
            time:      routed.time + std::time::Duration::from_millis(u64::from(routed.sequence) * 250),
            device:    PointerDevice::Mouse,
            button:    PointerButton::Primary,
            state:     RawButtonState::Pressed,
            position:  body_point,
        },
        None,
    );
    {
        let _attempt = owners.root.context.local_commands.attempt();
        assert!(routed.deliver_app(&mut owners, down).is_empty());
    }
    let body_owner = owners.tree.widget_id_for_node(owners.tree.resolve_widget(&anchor).unwrap()).unwrap();
    assert_eq!(owners.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), Some(body_owner));
    let before_fence = inputs.get();
    let mut preserved = Vec::new();
    {
        let _attempt = owners.root.context.local_commands.attempt();
        for _ in 0..65 {
            emitter.borrow().as_ref().unwrap().try_emit(()).unwrap();
        }

        routed.sequence += 1;
        let motion = routed.fuse_only(
            &mut owners,
            WindowId::PRIMARY,
            RawInputEvent::PointerMoved {
                window_id: WindowId::PRIMARY,
                time:      routed.time + std::time::Duration::from_millis(u64::from(routed.sequence) * 250),
                device:    PointerDevice::Mouse,
                position:  close_point,
                delta:     (close_point.x - body_point.x, close_point.y - body_point.y),
            },
            None,
        );
        preserved.extend(routed.deliver_app(&mut owners, motion));
        routed.sequence += 1;
        let up = routed.fuse_only(
            &mut owners,
            WindowId::PRIMARY,
            RawInputEvent::PointerButton {
                window_id: WindowId::PRIMARY,
                time:      routed.time + std::time::Duration::from_millis(u64::from(routed.sequence) * 250),
                device:    PointerDevice::Mouse,
                button:    PointerButton::Primary,
                state:     RawButtonState::Released,
                position:  close_point,
            },
            None,
        );
        preserved.extend(routed.deliver_app(&mut owners, up));
        assert!(!preserved.is_empty());
        assert_eq!(inputs.get(), before_fence, "a captured Screen press cannot cross the fence by moving over chrome");
        assert_eq!(owners.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), Some(body_owner));
        assert!(
            owners
                .root
                .take_chrome_command(&owners.tree, owners.domains.primary_state(), Some(WindowId::PRIMARY))
                .is_none()
        );
    }

    {
        let _attempt = owners.root.context.local_commands.attempt();
        assert!(routed.deliver_app(&mut owners, preserved).is_empty());
    }
    assert!(!owners.domains.primary_state().pointer_capture_manager.is_any_captured());
    assert_eq!(count.get(), 130);
    assert!(
        owners
            .root
            .take_chrome_command(&owners.tree, owners.domains.primary_state(), Some(WindowId::PRIMARY))
            .is_none()
    );
}

#[test]
fn hal424_original_example_chrome_allocates_equivalent_content_and_native_metrics_are_window_local() {
    let mut text = FontManagerTextEngine::new_with_system_ui();
    let mut a = Owners::new();
    let a_root = a.primary;
    let (aw, ah) = actual_example::Configuration::A.extent();
    let (_, observer) = AppConfig::new("allocation witness").with_frame_realization_observer();
    a.root
        .replace_screen(Box::new(actual_example::Workspace::new(actual_example::Configuration::A, WindowChrome::Native, observer.clone())));
    a.root.rebuild_active_view(&mut a.tree);
    let a_allocation = allocation(&a, WindowId::PRIMARY, a_root, aw as f32, ah as f32, 1.0);
    layout(&mut a, &[a_allocation], &mut text);
    let a_rect = a.tree.get_rect(a.root.base_screen_node.unwrap()).unwrap();
    let has_label = |tree: &WidgetTree, expected: &str| {
        tree.iter_nodes().any(|(_, stored)| {
            stored
                .widget
                .as_any()
                .downcast_ref::<crate::widgets::label::Label>()
                .is_some_and(|label| label.text == expected)
        })
    };
    assert!(has_label(&a.tree, "Retained workspace / Overview — A — Native frame / OS move & resize"));
    for config in [actual_example::Configuration::B, actual_example::Configuration::C] {
        let declaration = actual_example::chrome(config, false);
        let mut owners = Owners::with_context_and_chrome(AppContext::new(Theme::light()), declaration.clone(), config.geometry());
        let root = owners.primary;
        owners.queue("metrics peer");
        let (handle, peer, _) = owners.attach();
        let peer_window = handle.window_id();
        owners
            .root
            .replace_screen(Box::new(actual_example::Workspace::new(config, declaration.clone(), observer.clone())));
        owners.root.rebuild_active_view(&mut owners.tree);
        let (width, height) = config.extent();
        let observed = allocation(&owners, WindowId::PRIMARY, root, width as f32, height as f32, 1.0);
        let peer_old = allocation(&owners, peer_window, peer, 420.0, 230.0, 2.0);
        layout(&mut owners, &[observed.clone(), peer_old.clone()], &mut text);
        let (heading, caption) = match config {
            actual_example::Configuration::B => ("Retained workspace / Overview — B — Halcyon frame / OS move & resize", "Window geometry / B"),
            actual_example::Configuration::C => ("Retained workspace / Overview — C — Halcyon frame / Halcyon move & resize", "Window geometry / C"),
            actual_example::Configuration::A => unreachable!(),
        };
        assert!(has_label(&owners.tree, heading));
        assert!(has_label(&owners.tree, caption));
        let rect = owners.tree.get_rect(owners.root.base_screen_node.unwrap()).unwrap();
        assert_eq!((rect.width, rect.height), (a_rect.width, a_rect.height), "same measured content allocation");
        assert!(rect.x > 0.0 && rect.y > 0.0);
        assert!(attachment_geometry_ready(&owners.tree, &observed));
        if config == actual_example::Configuration::B {
            let region = owners
                .tree
                .iter_nodes()
                .find_map(|(node, stored)| {
                    stored
                        .widget
                        .as_any()
                        .downcast_ref::<WindowRegion>()
                        .filter(|region| region.operation() == WindowRegionOperation::Move)
                        .and_then(|_| owners.tree.widget_handle::<WindowRegion>(node).ok())
                })
                .unwrap();
            let point = center(&owners, &region);
            let source = Rc::new(());
            let mut routed = Routed::new();
            let observation = native_observation(17);
            routed.sample(&mut owners, WindowId::PRIMARY, root, &source, NativePointerPhase::Down, point, [200.0, 200.0], observation);
            routed.sample(
                &mut owners,
                WindowId::PRIMARY,
                root,
                &source,
                NativePointerPhase::Drag,
                Point::new(point.x + 15.0, point.y),
                [260.0, 200.0],
                observation,
            );
            assert!(take(&mut owners, WindowId::PRIMARY).is_none());
            assert!(!owners.domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE));
            routed.sample(&mut owners, WindowId::PRIMARY, root, &source, NativePointerPhase::Up, point, [260.0, 200.0], observation);
        }
        owners
            .root
            .context
            .window_views
            .observe_native_metrics(peer_window, winit::dpi::PhysicalSize::new(820, 460), 2.0);
        owners
            .root
            .context
            .window_views
            .observe_native_metrics(peer_window, winit::dpi::PhysicalSize::new(900, 460), 2.0);
        assert!(owners.root.context.window_views.take_native_metrics(WindowId::PRIMARY).is_none());
        let metrics = owners.root.context.window_views.take_native_metrics(peer_window).unwrap();
        assert_eq!(metrics.size, winit::dpi::PhysicalSize::new(900, 460));
        let peer_new = allocation(&owners, peer_window, peer, 450.0, 230.0, 2.0);
        assert!(!attachment_geometry_ready(&owners.tree, &peer_new));
        layout(&mut owners, &[observed.clone(), peer_new.clone()], &mut text);
        assert!(attachment_geometry_ready(&owners.tree, &observed));
        assert!(attachment_geometry_ready(&owners.tree, &peer_new));
        assert!(!attachment_geometry_ready(&owners.tree, &peer_old));
    }
}

#[test]
fn hal424_geometry_readiness_preserves_exact_active_terminal_and_deferred_input() {
    let controls = Rc::new(RefCell::new(ChromeControls::default()));
    let mut owners = Owners::with_context_and_chrome(AppContext::new(Theme::light()), fixture_chrome(controls.clone()), WindowGeometry::Managed);
    let primary = owners.primary;
    let window = WindowId::PRIMARY;
    let mut routed = Routed::new();
    let a = allocation(&owners, window, primary, 620.0, 300.0, 2.0);
    layout(&mut owners, &[a], &mut routed.text);
    let region = controls.borrow().regions[8].clone();
    let point = center(&owners, &region);
    let origin = native_observation(17);
    let source = Rc::new(());
    routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Down, point, [200.0, 200.0], origin);
    routed.sample(&mut owners, window, primary, &source, NativePointerPhase::Drag, Point::new(point.x + 10.0, point.y), [260.0, 200.0], origin);
    let request = take(&mut owners, window).unwrap();
    let applied = NativeGeometryObservation {
        outer: request.desired,
        ..origin
    };
    assert!(
        owners
            .domains
            .primary_state_mut()
            .native_geometry
            .as_mut()
            .unwrap()
            .settle(request, NativeGeometrySettlement::Observed(applied))
    );

    owners
        .root
        .context
        .window_views
        .observe_native_metrics(window, winit::dpi::PhysicalSize::new(1200, 640), 2.0);
    assert!(owners.root.context.window_views.has_native_metrics(window));
    let mut group = routed.fuse_only(
        &mut owners,
        window,
        RawInputEvent::TextInput {
            window_id: window,
            time:      routed.time + std::time::Duration::from_secs(2),
            text:      "pending".into(),
            modifiers: crate::core::event::Modifiers::default(),
        },
        None,
    );
    group.extend(routed.fuse_only(
        &mut owners,
        window,
        RawInputEvent::PointerButton {
            window_id: window,
            time:      routed.time + std::time::Duration::from_secs(3),
            device:    PointerDevice::Mouse,
            position:  point,
            button:    PointerButton::Primary,
            state:     RawButtonState::Released,
        },
        Some(NativePointerSample::fixture(window, source, NativePointerPhase::Up, 3.0, [280.0, 220.0], applied)),
    ));
    let mut deferred = Vec::new();
    let ready = take_native_geometry_ready_input(group, &mut deferred, Some(owners.domains.primary_state()));
    assert_eq!(deferred.len(), 1);
    assert!(matches!(deferred[0].event(), FusedInputEvent::TextInput { .. }));
    assert!(
        ready
            .iter()
            .any(|input| matches!(input.event(), FusedInputEvent::DragEnd { cancelled: false, .. }))
    );
    routed.deliver(&mut owners, window, primary, ready);
    let final_request = take(&mut owners, window).unwrap();
    assert!(final_request.terminal);
    assert_eq!(final_request.desired, [180.0, 140.0, 400.0, 300.0]);
    assert!(!owners.domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE));
}

#[test]
fn hal424_native_target_admission_revision_scale_and_unavailable_output() {
    let mut owners = Owners::new();
    owners.queue("target peer");
    let (handle, _, _) = owners.attach();
    let a_window = WindowId::PRIMARY;
    let b_window = handle.window_id();
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
    let a_surface = owners.compositor.create_surface(0, RectF::new(0.0, 0.0, 300.0, 180.0), SceneKey::BASE);
    let b_surface = owners.compositor.create_surface(0, RectF::new(0.0, 0.0, 420.0, 230.0), SceneKey::BASE);
    let a = NativeTargetMetrics {
        size:    winit::dpi::PhysicalSize::new(300, 180),
        density: 1.0,
    };
    let b = NativeTargetMetrics {
        size:    winit::dpi::PhysicalSize::new(840, 460),
        density: 2.0,
    };
    renderer.register_headless_render_target(a_surface, (300, 180), 1.0).unwrap();
    renderer.register_headless_render_target(b_surface, (840, 460), 2.0).unwrap();
    owners.root.context.window_views.seed_native_metrics(a_window, a);
    owners.root.context.window_views.seed_native_metrics(b_window, b);
    let a_basis = owners.root.context.window_views.native_frame_basis(a_window, a_surface, a, 1.0).unwrap();
    let b_basis = owners.root.context.window_views.native_frame_basis(b_window, b_surface, b, 2.0).unwrap();
    let a_snapshot = renderer.custom_render_target_snapshot(a_surface).unwrap();
    let b_snapshot = renderer.custom_render_target_snapshot(b_surface).unwrap();

    // Two actual observations after the cutoff, even a return to the same
    // dimensions, cannot reauthorize the older preparation revision.
    owners
        .root
        .context
        .window_views
        .observe_native_metrics(b_window, winit::dpi::PhysicalSize::new(900, 460), 2.0);
    owners.root.context.window_views.observe_native_metrics(b_window, b.size, b.density);
    assert!(!owners.root.context.window_views.native_frame_basis_current(b_basis));
    assert!(owners.root.context.window_views.native_frame_basis_current(a_basis));
    assert_eq!(owners.root.context.window_views.take_native_metrics(b_window), Some(b));
    assert_eq!(renderer.custom_render_target_snapshot(b_surface).unwrap(), b_snapshot, "observations do not mutate a prepared target");
    let next = NativeTargetMetrics {
        size:    winit::dpi::PhysicalSize::new(1000, 600),
        density: 2.0,
    };
    owners.root.context.window_views.observe_native_metrics(b_window, next.size, next.density);
    assert_eq!(owners.root.context.window_views.take_native_metrics(b_window), Some(next));
    let bounds = admit_native_target_metrics(&mut owners.root.context, &mut renderer, &mut owners.compositor, b_surface, next, 2.5, false, true).unwrap();
    assert_eq!(bounds, RectF::new(0.0, 0.0, 400.0, 240.0));
    assert!(native_renderer_basis_matches(&renderer, b_surface, next, 2.5));
    assert!(!native_renderer_basis_matches(&renderer, b_surface, b, 2.0));
    assert_eq!(renderer.custom_render_target_snapshot(a_surface).unwrap(), a_snapshot);
    let unavailable = NativeTargetMetrics {
        size:    winit::dpi::PhysicalSize::new(0, 0),
        density: 2.0,
    };
    owners
        .root
        .context
        .window_views
        .observe_native_metrics(b_window, unavailable.size, unavailable.density);
    owners.root.context.window_views.take_native_metrics(b_window);
    admit_native_target_metrics(&mut owners.root.context, &mut renderer, &mut owners.compositor, b_surface, unavailable, 2.5, false, true).unwrap();
    assert!(renderer.custom_render_target_snapshot(b_surface).is_err());
    assert!(native_renderer_basis_matches(&renderer, a_surface, a, 1.0));
}
