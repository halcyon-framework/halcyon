use super::*;
use crate::{
    core::{
        animation::Timeline,
        app::{RetainedSceneTestHarness, paint_tree},
        event::{FusedInputEvent, InteractionDomains, KeyCode, KeyboardAuthorityMode, Modifiers, PhysicalKeyCode, PointerButton, PointerDevice, WindowId},
        event_router::EventRouter,
        icons::builtin_registry,
        layout::{Alignment, Constraints, EdgeInsets, FlexParams},
        math::{Point, RectF, Size},
        ordered_selection::{OrderedIndex, OrderedSelectionAction, OrderedSelectionState, SelectionInteractionModel, SelectionMode, reduce_ordered_selection},
        paint::LAYER_CONTENT,
        theme::Theme,
        widget::{PaintContext, Widget},
        widget_tree::{NodeId, WidgetHandle, WidgetTree},
    },
    model::navigation_host::{
        GuardDecision, NavigationEntry, NavigationGuard, NavigationHost, NavigationIntent, NavigationNodeId, NavigationOutcome, NavigationState,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::binding_registry::BindingRegistry,
    widgets::{
        button::Button,
        flex::Flex,
        label::Label,
        scroll_area::ScrollArea,
        tabular_view::{
            ColumnId, RowId,
            data_adapter::{
                CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, OrderAccess, OrderRevision, OrderWindow, OrderWindowRequest,
                UniverseMode, ValueState,
            },
        },
    },
};
use std::{
    any::Any,
    cell::{Cell, RefCell},
    rc::Rc,
};

struct Control {
    count:          Cell<usize>,
    extent:         Cell<Extent>,
    revision:       Cell<u64>,
    failure:        Cell<u8>,
    locate_pending: Cell<bool>,
    requests:       RefCell<Vec<OrderWindowRequest>>,
    events:         RefCell<Vec<DataInvalidationEvent>>,
}

#[derive(Clone)]
struct Provider {
    start:   u64,
    control: Rc<Control>,
    legacy:  Option<Vec<RowId>>,
}

impl Provider {
    fn new(start: u64, count: usize) -> Self {
        Self {
            start,
            control: Rc::new(Control {
                count:          Cell::new(count),
                extent:         Cell::new(Extent::Exact(count)),
                revision:       Cell::new(1),
                failure:        Cell::new(0),
                locate_pending: Cell::new(false),
                requests:       RefCell::new(Vec::new()),
                events:         RefCell::new(Vec::new()),
            }),
            legacy: None,
        }
    }
}

impl DataSource for Provider {
    fn row_ids(&self) -> &[RowId] {
        self.legacy.as_deref().expect("a windowed Navigator must never request the full row universe")
    }

    fn order_access(&self) -> OrderAccess {
        if self.legacy.is_some() { OrderAccess::LegacySnapshot } else { OrderAccess::Windowed }
    }

    fn order_revision(&self) -> OrderRevision {
        OrderRevision(self.control.revision.get())
    }
    fn extent(&self) -> Extent {
        self.control.extent.get()
    }
    fn mode(&self) -> UniverseMode {
        UniverseMode::Live
    }

    fn order_window(&self, request: OrderWindowRequest) -> ValueState<OrderWindow> {
        assert!(request.length <= 256, "provider request must be bounded");
        self.control.requests.borrow_mut().push(request.clone());
        match self.control.failure.get() {
            1 => return ValueState::Pending,
            2 => return ValueState::Denied { reason: None },
            3 => return ValueState::Error { error: None },
            4 => return ValueState::Missing,
            _ => {}
        }
        let start = request.start.min(self.control.count.get());
        let end = start.saturating_add(request.length).min(self.control.count.get());
        let mut window = OrderWindow {
            revision: request.revision,
            start,
            row_ids: (start..end).map(|index| RowId::from_raw(self.start + index as u64)).collect(),
        };
        match self.control.failure.get() {
            5 => window.revision = OrderRevision(request.revision.0 + 1),
            6 => window.start += 1,
            7 => {
                window.row_ids.pop();
            }
            8 if window.row_ids.len() > 1 => window.row_ids[1] = window.row_ids[0],
            9 => self.control.revision.set(request.revision.0 + 1),
            _ => {}
        }
        ValueState::Ready(window)
    }

    fn locate_row(&self, revision: OrderRevision, row: RowId) -> ValueState<Option<usize>> {
        if self.control.locate_pending.get() {
            return ValueState::Pending;
        }
        if revision != self.order_revision() {
            return ValueState::Missing;
        }
        ValueState::Ready(
            row.raw()
                .checked_sub(self.start)
                .filter(|index| *index < self.control.count.get() as u64)
                .map(|index| index as usize),
        )
    }

    fn read_cell(&self, row: RowId, _: ColumnId) -> ValueState<CellValue> {
        ValueState::Ready(CellValue::String(format!("Item {}", row.raw())))
    }
    fn capabilities(&self, _: RowId, _: ColumnId) -> CellCapabilities {
        CellCapabilities::default()
    }
    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        std::mem::take(&mut self.control.events.borrow_mut())
    }
}

impl NavigatorDataSource for Provider {
    fn navigation_entry(&self, row: RowId) -> Option<NavigationEntry> {
        (row.raw() == self.start).then(|| entry(2))
    }
}

// This provider intentionally implements only the original finite slice contract.
struct Legacy(Vec<RowId>);

impl DataSource for Legacy {
    fn row_ids(&self) -> &[RowId] {
        &self.0
    }
    fn extent(&self) -> Extent {
        Extent::Exact(self.0.len())
    }
    fn mode(&self) -> UniverseMode {
        UniverseMode::Snapshot
    }
    fn read_cell(&self, _: RowId, _: ColumnId) -> ValueState<CellValue> {
        ValueState::Missing
    }
    fn capabilities(&self, _: RowId, _: ColumnId) -> CellCapabilities {
        CellCapabilities::default()
    }
    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        Vec::new()
    }
}

impl NavigatorDataSource for Legacy {}

struct Painter(Rc<RefCell<Vec<RowId>>>);

impl ItemPainter for Painter {
    fn paint_item(&self, cx: &mut PaintContext, rect: RectF, row: RowId, selected: bool, _: bool, _: bool, _: &dyn DataSource) {
        self.0.borrow_mut().push(row);
        let color = if selected { cx.theme.colors.accents.primary } else { cx.theme.colors.surfaces.level1 };
        cx.scene.push_rect(rect, color, LAYER_CONTENT, None);
    }
}

struct PositionedPainter {
    inner: Painter,
    rects: Rc<RefCell<Vec<(RowId, RectF)>>>,
}

impl ItemPainter for PositionedPainter {
    fn paint_item(&self, cx: &mut PaintContext, rect: RectF, row: RowId, selected: bool, hovered: bool, focused: bool, source: &dyn DataSource) {
        self.rects.borrow_mut().push((row, rect));
        self.inner.paint_item(cx, rect, row, selected, hovered, focused, source);
    }
}

fn entry(id: u32) -> NavigationEntry {
    NavigationEntry::new(NavigationNodeId(id))
        .with_parameter("scope", "cards")
        .with_restoration_key(format!("scope-{id}"))
}

struct Guard {
    deny: bool,
}
impl NavigationGuard for Guard {
    fn evaluate(&self, _: &NavigationIntent, evaluated: &NavigationIntent, _: &NavigationState, _: &NavigationState, _: Option<&dyn Any>) -> GuardDecision {
        if self.deny {
            GuardDecision::Deny
        } else if evaluated == &NavigationIntent::NavigateTo(entry(2)) {
            GuardDecision::ReplaceWith(NavigationIntent::NavigateTo(entry(3)))
        } else {
            GuardDecision::Allow
        }
    }
}

struct Fixture<S: NavigatorDataSource + 'static = Provider> {
    tree:     WidgetTree,
    root:     NodeId,
    body:     NodeId,
    scroll:   NodeId,
    nav:      WidgetHandle<Navigator<S>>,
    state:    Rc<RefCell<navigator::NavigatorState>>,
    painted:  Rc<RefCell<Vec<RowId>>>,
    text:     FontManagerTextEngine,
    frames:   RetainedSceneTestHarness,
    domains:  InteractionDomains,
    router:   EventRouter,
    bindings: BindingRegistry,
    theme:    Theme,
    size:     Size,
    chrome:   Option<(NodeId, NodeId)>,
}

impl<S: NavigatorDataSource + 'static> Fixture<S> {
    fn new(source: S, theme: Theme) -> Self {
        Self::mount(source, theme, Size::new(420.0, 250.0), false)
    }

    fn native_content(source: S, theme: Theme) -> Self {
        Self::mount(source, theme, Size::new(900.0, 700.0), true)
    }

    fn mount(source: S, theme: Theme, size: Size, native_chrome: bool) -> Self {
        let painted = Rc::new(RefCell::new(Vec::new()));
        let nav = Navigator::new(source, Rc::new(Painter(painted.clone())))
            .with_policy(NavigatorPolicy::file_browser())
            .with_config(NavigatorConfig::icon());
        let state = nav.state.clone();
        let body = nav.create_body();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
        let header = native_chrome.then(|| {
            let header = tree.add_child(
                root,
                Box::new(Flex::row().with_spacing(8.0).with_align_items(Alignment::Center).with_padding(EdgeInsets {
                    left:   12.0,
                    right:  12.0,
                    top:    0.0,
                    bottom: 0.0,
                })),
                None,
                0,
            );
            tree.set_flex(header, FlexParams::fixed(40.0));
            for caption in ["Back", "Forward", "Up"] {
                tree.add_child(header, Box::new(Button::with_text(caption).with_enabled(false)), None, 0);
            }
            let title = tree.add_child(header, Box::new(Label::new("All cards · 1,000,000 items")), None, 0);
            tree.set_flex(title, FlexParams::new(1.0, 1.0, 1.0));
            tree.add_child(header, Box::new(Button::with_text("Light / Dark")), None, 0);

            header
        });
        let nav_node = tree.add_child(root, Box::new(nav), None, 0);
        tree.set_flex(nav_node, FlexParams::new(1.0, 1.0, 1.0));
        let footer = native_chrome.then(|| {
            let footer = tree.add_child(
                root,
                Box::new(Label::new("Open collection · Enter or double-click. 1–6 change the view. Restricted collection demonstrates guard denial.")),
                None,
                0,
            );
            tree.set_flex(footer, FlexParams::fixed(28.0));

            footer
        });
        let nav = tree.widget_handle::<Navigator<S>>(nav_node).unwrap();
        let scroll = tree.add_child(nav_node, Box::new(ScrollArea::new_unwired().with_content_owned_vertical_translation()), None, 0);
        let body = tree.add_child(scroll, Box::new(body), None, 0);
        tree.node_mut(scroll)
            .unwrap()
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(body);
        let mut fixture = Self {
            tree,
            root,
            body,
            scroll,
            nav,
            state,
            painted,
            theme,
            size,
            chrome: header.zip(footer),
            text: FontManagerTextEngine::new(),
            frames: RetainedSceneTestHarness::new_at_scale(if native_chrome { 2.0 } else { 1.0 }),
            domains: InteractionDomains::new(),
            router: EventRouter::new(),
            bindings: BindingRegistry::new(),
        };
        fixture.frame();
        fixture
    }

    fn frame(&mut self) {
        self.frames.frame_with_appearance(
            &mut self.tree,
            self.root,
            Constraints::tight(self.size),
            &self.theme,
            &mut self.text,
            &builtin_registry(),
            &self.domains,
            WindowId::PRIMARY,
        );
    }

    fn settle_scroll(&mut self) {
        let _update = crate::core::rect_authority::UpdateAuthorityGuard::enter();
        for _ in 0..120 {
            self.tree.update_scroll_animations(1.0 / 60.0);
        }
        drop(_update);
        self.frame();
    }

    fn route(&mut self, input: FusedInputEvent) {
        self.router
            .route_input_event(&mut self.tree, input, Some(self.root), &mut self.text, None, self.domains.primary_state_mut(), &mut self.bindings);
    }

    fn click(&mut self, point: Point) {
        self.route(FusedInputEvent::PointerDown {
            window_id:   WindowId::PRIMARY,
            time:        web_time::Instant::now(),
            pos:         point,
            device:      PointerDevice::Mouse,
            button:      PointerButton::Primary,
            click_count: 1,
        });
        self.route(FusedInputEvent::PointerUp {
            window_id: WindowId::PRIMARY,
            time:      web_time::Instant::now(),
            pos:       point,
            device:    PointerDevice::Mouse,
            button:    PointerButton::Primary,
        });
    }

    fn shift_click(&mut self, point: Point) {
        self.route(FusedInputEvent::KeyDown {
            window_id:    WindowId::PRIMARY,
            time:         web_time::Instant::now(),
            key_code:     KeyCode::Shift,
            physical_key: PhysicalKeyCode::ShiftLeft,
            modifiers:    Modifiers {
                shift: true,
                ..Default::default()
            },
            reservation:  None,
            repeat:       false,
        });
        self.click(point);
        self.route(FusedInputEvent::KeyUp {
            window_id:    WindowId::PRIMARY,
            time:         web_time::Instant::now(),
            key_code:     KeyCode::Shift,
            physical_key: PhysicalKeyCode::ShiftLeft,
            modifiers:    Modifiers::default(),
            reservation:  None,
        });
    }

    fn key(&mut self, code: KeyCode, physical: PhysicalKeyCode) {
        self.route(FusedInputEvent::KeyDown {
            window_id:    WindowId::PRIMARY,
            time:         web_time::Instant::now(),
            key_code:     code,
            physical_key: physical,
            modifiers:    Modifiers::default(),
            reservation:  None,
            repeat:       false,
        });
        self.route(FusedInputEvent::KeyUp {
            window_id:    WindowId::PRIMARY,
            time:         web_time::Instant::now(),
            key_code:     code,
            physical_key: physical,
            modifiers:    Modifiers::default(),
            reservation:  None,
        });
    }

    fn bind(&mut self, host: &NavigationHost, source: NavigatorDataSourceHandle, sink: NavigatorNavigationSink) {
        self.tree
            .read_widget(&self.nav, |nav| {
                nav.replace_navigation_binding(NavigatorNavigation::new(NavigatorLocationProjection::new(host.control_projection(), source), sink))
            })
            .unwrap();
    }

    fn paint_without_update(&mut self) {
        self.painted.borrow_mut().clear();
        paint_tree(
            &self.tree,
            self.root,
            &self.theme,
            &mut self.text,
            &builtin_registry(),
            0,
            &Timeline::new(),
            &Default::default(),
            1.0,
            None,
            &mut Vec::new(),
            None,
            None,
            KeyboardAuthorityMode::Navigation,
        );
    }

    fn snapshot(&self) -> String {
        let state = self.state.borrow();
        format!("{:?}/{:?}/{:?}/{:?}/{:?}", state.selection, state.scroll_y, state.scroll_target, state.pending_scroll_to, state.last_click)
    }
}

#[test]
fn navigator_routed_enter_denial_and_final_guard_replacement() {
    for theme in [Theme::dark(), Theme::light()] {
        let source = Provider::new(1, 1_000_000);
        let handle: NavigatorDataSourceHandle = Rc::new(RefCell::new(source.clone()));
        let mut fixture = Fixture::new(source, theme);
        let mut host = NavigationHost::new(entry(1));
        host.set_guard(Box::new(Guard { deny: true }));
        let sink = navigator_navigation_sink();
        fixture.bind(&host, handle, sink.clone());
        fixture.frame();
        fixture.click(Point::new(20.0, 20.0));
        let before = fixture.snapshot();
        fixture.key(KeyCode::Enter, PhysicalKeyCode::Enter);
        let intents: Vec<_> = sink.borrow_mut().drain(..).collect();
        assert_eq!(intents, [NavigationIntent::NavigateTo(entry(2))]);
        assert_eq!(host.execute(intents[0].clone(), None, None).unwrap(), NavigationOutcome::Denied);
        assert_eq!(fixture.snapshot(), before);
        fixture.frame();
        assert!(fixture.painted.borrow().iter().all(|row| row.raw() < 1_000_000));

        host.set_guard(Box::new(Guard { deny: false }));
        fixture.key(KeyCode::Enter, PhysicalKeyCode::Enter);
        assert_eq!(sink.borrow().len(), 1);
        let intent = sink.borrow_mut().pop_front().unwrap();
        assert_eq!(host.execute(intent, None, None).unwrap(), NavigationOutcome::Committed { redirected: true });
        assert_eq!(host.current_entry(), entry(3));
        let new_source: NavigatorDataSourceHandle = Rc::new(RefCell::new(Provider::new(2_000_000, 30)));
        fixture
            .tree
            .read_widget(&fixture.nav, |nav| nav.set_navigation_projection(NavigatorLocationProjection::new(host.control_projection(), new_source)))
            .unwrap();
        fixture.paint_without_update();
        assert!(fixture.painted.borrow().is_empty(), "old rows are gated before Update");
        fixture.key(KeyCode::Enter, PhysicalKeyCode::Enter);
        assert!(sink.borrow().is_empty());
        fixture.frame();
        assert!(!fixture.painted.borrow().is_empty());
        assert!(fixture.painted.borrow().iter().all(|row| row.raw() >= 2_000_000));
        assert!(fixture.state.borrow().selection.is_selection_empty());
        assert!(fixture.state.borrow().selection.focus_key.is_none());
    }
}

#[test]
fn navigator_up_alt_only_declines_without_state_effects_and_plain_shift_keep_reducer() {
    use crate::core::{
        event::{Event, EventPhase},
        widget::EventContext,
    };

    for theme in [Theme::dark(), Theme::light()] {
        let mut fixture = Fixture::new(Provider::new(1, 50), theme);
        let host = NavigationHost::new(entry(1));
        host.execute(NavigationIntent::NavigateTo(entry(2)), None, None).unwrap();
        let sink = navigator_navigation_sink();
        let source = fixture.state.borrow().source.source.clone();
        fixture.bind(&host, source, sink.clone());
        fixture.frame();

        {
            let mut state = fixture.state.borrow_mut();
            state.policy.interaction_model = SelectionInteractionModel::Transactional;
            state.selection.set_interaction_model(SelectionInteractionModel::Transactional);
        }

        fixture.click(Point::new(20.0, 20.0));
        let mode = fixture.domains.primary_state().keyboard_mode;

        {
            let mut state = fixture.state.borrow_mut();
            assert!(state.selection.begin_transaction());
            assert!(state.select(RowId::from_raw(13), false, false));
            assert!(state.select(RowId::from_raw(16), false, true));
            state.pending_events.clear();
            state.paint_changed = false;
        }

        let before = fixture.snapshot();
        let focus = fixture.domains.primary_state().focus_manager.focused();
        let facts = {
            let state = fixture.state.borrow();
            format!(
                "{:?}/{:?}/{:?}/{:?}/{:?}/{:?}",
                state.focused, state.hovered, state.pending_events, state.paint_changed, state.layout_changed, state.body_layout_changed
            )
        };
        let scroll = fixture.tree.widget_handle::<ScrollArea>(fixture.scroll).unwrap();
        let scroll_before = fixture.tree.read_widget(&scroll, |area| format!("{:?}", area.scroll_container())).unwrap();
        let intents = sink.borrow().clone();
        for repeat in [false, true] {
            let down = || FusedInputEvent::KeyDown {
                window_id: WindowId::PRIMARY,
                time: web_time::Instant::now(),
                key_code: KeyCode::Up,
                physical_key: PhysicalKeyCode::ArrowUp,
                reservation: None,
                modifiers: Modifiers {
                    alt: true,
                    ..Default::default()
                },
                repeat,
            };

            let node = fixture.tree.resolve_widget(&fixture.nav).unwrap();
            let owner = fixture.tree.widget_id_for_node(node).unwrap();
            let mut context = EventContext::new(owner, &mut fixture.tree, fixture.router.frame_time_ms(), std::ptr::null_mut(), None, None, false, false, mode);

            // Observe the actual target return, then route a distinct fresh input sample.
            assert!(!fixture.tree.node_mut(node).unwrap().widget_mut().handle_event(
                &mut context,
                &Event::Key(down().key_event().unwrap()),
                EventPhase::Target
            ));

            fixture.route(down());

            assert_eq!(fixture.snapshot(), before);
            assert_eq!(fixture.domains.primary_state().focus_manager.focused(), focus);
            assert_eq!(fixture.domains.primary_state().keyboard_mode, mode);
            let state = fixture.state.borrow();
            assert_eq!(
                format!(
                    "{:?}/{:?}/{:?}/{:?}/{:?}/{:?}",
                    state.focused, state.hovered, state.pending_events, state.paint_changed, state.layout_changed, state.body_layout_changed
                ),
                facts
            );
            assert_eq!(*sink.borrow(), intents);
            assert_eq!(fixture.tree.read_widget(&scroll, |area| format!("{:?}", area.scroll_container())).unwrap(), scroll_before);
        }

        for shift in [false, true] {
            let (mut expected, row, oracle) = {
                let state = fixture.state.borrow();
                let current = state.source.locate(state.selection.focus_key.unwrap()).unwrap();
                let row = state.source.row_at(current - state.columns).unwrap();
                (state.selection.clone(), row, state.source.selection_oracle(&state.selection, row, shift).unwrap())
            };

            reduce_ordered_selection(
                &mut expected,
                if shift {
                    OrderedSelectionAction::ExtendTo { key: row }
                } else {
                    OrderedSelectionAction::Select { key: row }
                },
                &oracle,
            );

            fixture.route(FusedInputEvent::KeyDown {
                window_id:    WindowId::PRIMARY,
                time:         web_time::Instant::now(),
                key_code:     KeyCode::Up,
                physical_key: PhysicalKeyCode::ArrowUp,
                reservation:  None,
                modifiers:    Modifiers { shift, ..Default::default() },
                repeat:       false,
            });

            assert_eq!(format!("{:?}", fixture.state.borrow().selection), format!("{expected:?}"));
            assert_eq!(fixture.state.borrow().selection.focus_key, Some(row));
            assert_eq!(*sink.borrow(), intents);
        }
    }
}

fn fused_pointer_click_pair(point: Point) -> [FusedInputEvent; 4] {
    use crate::core::{
        event::{RawButtonState, RawInputEvent},
        input_fusion::InputFusion,
    };
    use std::time::Duration;

    let mut fusion = InputFusion::new();
    let start = web_time::Instant::now();
    let mut events = Vec::new();

    for (millis, state) in [
        (0, RawButtonState::Pressed),
        (20, RawButtonState::Released),
        (80, RawButtonState::Pressed),
        (100, RawButtonState::Released),
    ] {
        fusion.process_raw(
            RawInputEvent::PointerButton {
                window_id: WindowId::PRIMARY,
                time: start + Duration::from_millis(millis),
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                state,
                position: point,
            },
            &mut events,
        );
    }

    let counts = events
        .iter()
        .filter_map(|event| match event {
            FusedInputEvent::PointerDown { click_count, .. } => Some(*click_count),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(counts, [1, 2]);

    events.try_into().expect("two raw press/release pairs")
}

#[test]
fn navigator_recognized_double_click_uses_fusion_and_router_once() {
    for theme in [Theme::dark(), Theme::light()] {
        let source = Provider::new(100, 50);
        let handle: NavigatorDataSourceHandle = Rc::new(RefCell::new(source.clone()));
        let mut fixture = Fixture::new(source, theme);
        let host = NavigationHost::new(entry(1));
        let projection = host.control_projection();
        let sink = navigator_navigation_sink();
        fixture.bind(&host, handle.clone(), sink.clone());
        fixture.frame();

        let origin = fixture.tree.get_absolute_paint_rect(fixture.body).unwrap();
        let point = Point::new(origin.x + 20.0, origin.y + 20.0);
        let [first_down, first_up, second_down, second_up] = fused_pointer_click_pair(point);
        fixture.route(first_down);

        let (selection, offsets, revision) = {
            let mut state = fixture.state.borrow_mut();
            let (row, revision, instant) = state.last_click.expect("the first press retains its row/source witness");
            assert_eq!(row, RowId::from_raw(100));
            assert_eq!(revision, state.source.revision);

            // Delivery delay cannot overrule the fusion owner's recognized kind.
            state.last_click = Some((row, revision, instant - std::time::Duration::from_millis(500)));

            (format!("{:?}", state.selection), (state.scroll_y, state.scroll_target, state.pending_scroll_to), revision)
        };

        fixture.route(first_up);
        assert!(sink.borrow().is_empty());
        let first = fixture.tree.read_widget(&fixture.nav, |nav| nav.take_events()).unwrap();
        assert_eq!(first.iter().filter(|event| matches!(event, NavigatorEvent::ItemClicked(_))).count(), 1);
        assert!(!first.iter().any(|event| matches!(event, NavigatorEvent::ItemDoubleClicked(_))));

        fixture.route(second_down);

        assert_eq!(sink.borrow().iter().cloned().collect::<Vec<_>>(), [NavigationIntent::NavigateTo(entry(2))]);
        let observed = fixture.tree.read_widget(&fixture.nav, |nav| nav.take_events()).unwrap();
        assert_eq!(observed.len(), 1);
        assert!(matches!(observed[0], NavigatorEvent::ItemDoubleClicked(row) if row == RowId::from_raw(100)));
        {
            let state = fixture.state.borrow();
            assert_eq!(format!("{:?}", state.selection), selection);
            assert_eq!((state.scroll_y, state.scroll_target, state.pending_scroll_to), offsets);
            assert_eq!(state.source.revision, revision);
            assert!(Rc::ptr_eq(&state.source.source, &handle));
            assert!(state.source.current());
            assert!(state.last_click.is_none());
        }
        assert_eq!(host.control_projection(), projection, "the widget emits an intent without executing the host");

        fixture.route(second_up);

        assert_eq!(sink.borrow().iter().cloned().collect::<Vec<_>>(), [NavigationIntent::NavigateTo(entry(2))]);
        assert!(fixture.tree.read_widget(&fixture.nav, |nav| nav.take_events()).unwrap().is_empty());
    }
}

#[test]
fn navigator_recognized_double_click_pending_projection_is_atomic() {
    for theme in [Theme::dark(), Theme::light()] {
        let source = Provider::new(100, 50);
        let handle: NavigatorDataSourceHandle = Rc::new(RefCell::new(source.clone()));
        let mut fixture = Fixture::new(source, theme);
        let host = NavigationHost::new(entry(1));
        let sink = navigator_navigation_sink();
        fixture.bind(&host, handle.clone(), sink.clone());
        fixture.frame();

        let origin = fixture.tree.get_absolute_paint_rect(fixture.body).unwrap();
        let point = Point::new(origin.x + 20.0, origin.y + 20.0);
        let [first_down, first_up, second_down, second_up] = fused_pointer_click_pair(point);
        fixture.route(first_down);
        fixture.route(first_up);
        assert!(fixture.state.borrow().selection.is_selected(RowId::from_raw(100)));
        fixture.tree.read_widget(&fixture.nav, |nav| nav.take_events()).unwrap();

        host.execute(NavigationIntent::NavigateTo(entry(2)), None, None).unwrap();
        let pending: NavigatorDataSourceHandle = Rc::new(RefCell::new(Provider::new(200, 50)));
        fixture
            .tree
            .read_widget(&fixture.nav, |nav| nav.set_navigation_projection(NavigatorLocationProjection::new(host.control_projection(), pending)))
            .unwrap();
        assert!(!fixture.state.borrow().source.current());
        let before = fixture.snapshot();
        let focus = fixture.domains.primary_state().focus_manager.focused();

        fixture.route(second_down);
        fixture.route(second_up);

        assert_eq!(fixture.snapshot(), before);
        assert_eq!(fixture.domains.primary_state().focus_manager.focused(), focus);
        assert!(sink.borrow().is_empty());
        assert!(fixture.tree.read_widget(&fixture.nav, |nav| nav.take_events()).unwrap().is_empty());
        assert!(Rc::ptr_eq(&fixture.state.borrow().source.source, &handle));
        assert!(!fixture.state.borrow().source.current());
    }
}

#[test]
fn navigator_routed_double_click_emits_one_complete_intent() {
    let source = Provider::new(100, 50);
    let handle: NavigatorDataSourceHandle = Rc::new(RefCell::new(source.clone()));
    let mut fixture = Fixture::new(source, Theme::dark());
    let sink = navigator_navigation_sink();
    fixture.bind(&NavigationHost::new(entry(1)), handle, sink.clone());
    fixture.frame();
    fixture.click(Point::new(20.0, 20.0));
    fixture.click(Point::new(20.0, 20.0));
    assert_eq!(sink.borrow_mut().drain(..).collect::<Vec<_>>(), [NavigationIntent::NavigateTo(entry(2))]);
    let events = fixture.tree.read_widget(&fixture.nav, |nav| nav.take_events()).unwrap();
    assert_eq!(events.iter().filter(|event| matches!(event, NavigatorEvent::ItemDoubleClicked(_))).count(), 1);
}

#[test]
fn navigator_equal_binding_hydrates_and_clear_discards_pending_source_and_sink() {
    let provider = Provider::new(1, 500);
    let mut fixture = Fixture::new(provider, Theme::light());
    let handle = fixture.state.borrow().source.source.clone();
    assert!(fixture.state.borrow_mut().select(RowId::from_raw(4), false, false));
    let host = NavigationHost::new(entry(1));
    let first = navigator_navigation_sink();
    fixture.bind(&host, handle.clone(), first.clone());
    fixture.frame();
    assert!(fixture.state.borrow().selection.is_selection_empty(), "initial equal source still hydrates");
    {
        let mut state = fixture.state.borrow_mut();
        state.selection.set_interaction_model(SelectionInteractionModel::Transactional);
        state.selection.lock_interaction_model();
        assert!(state.select(RowId::from_raw(1), false, false));
        assert!(state.selection.begin_transaction());
        assert!(state.select(RowId::from_raw(10), false, true));
        state.hovered = Some(RowId::from_raw(10));
        state.scroll_target = Some(500.0);
    }
    first.borrow_mut().push_back(NavigationIntent::NavigateUp);
    let replacement = navigator_navigation_sink();
    fixture.bind(&host, handle.clone(), replacement.clone());
    assert!(first.borrow().is_empty());
    assert!(!fixture.state.borrow().source.open);
    fixture.frame();
    {
        let state = fixture.state.borrow();
        assert!(state.selection.is_selection_empty());
        assert!(state.selection.committed_selection().is_empty());
        assert!(!state.selection.is_transaction_active());
        assert!(!state.selection.is_range_session_active());
        assert!(state.selection.anchor_key.is_none() && state.selection.range_anchor_key.is_none());
        assert!(state.selection.is_interaction_model_locked());
        assert!(state.selection.focus_key.is_none() && state.hovered.is_none() && state.last_click.is_none());
        assert!(state.scroll_target.is_none());
    }

    fixture.state.borrow_mut().select(RowId::from_raw(8), false, false);
    host.execute(NavigationIntent::NavigateTo(entry(2)), None, None).unwrap();
    host.execute(NavigationIntent::NavigateUp, None, None).unwrap();
    fixture
        .tree
        .read_widget(&fixture.nav, |nav| nav.set_navigation_projection(NavigatorLocationProjection::new(host.control_projection(), handle.clone())))
        .unwrap();
    assert!(fixture.state.borrow().source.open, "same current/source only updates testimony");
    fixture.frame();
    assert!(fixture.state.borrow().selection.is_selected(RowId::from_raw(8)));
    let pending: NavigatorDataSourceHandle = Rc::new(RefCell::new(Provider::new(10_000, 50)));
    fixture
        .tree
        .read_widget(&fixture.nav, |nav| nav.set_navigation_projection(NavigatorLocationProjection::new(host.control_projection(), pending)))
        .unwrap();
    replacement.borrow_mut().push_back(NavigationIntent::NavigateTo(entry(9)));
    fixture.tree.read_widget(&fixture.nav, |nav| nav.clear_navigation_binding()).unwrap();
    assert!(replacement.borrow().is_empty());
    assert!(Rc::ptr_eq(&fixture.state.borrow().source.source, &handle));
    assert!(fixture.state.borrow().selection.is_selected(RowId::from_raw(8)));
    fixture.frame();
    assert!(fixture.painted.borrow().iter().all(|row| row.raw() < 10_000));
}

#[test]
fn navigator_million_rows_window_scroll_identity_and_all_modes() {
    let provider = Provider::new(1, 1_000_000);
    let control = provider.control.clone();
    let mut fixture = Fixture::new(provider, Theme::dark());
    fixture.click(Point::new(20.0, 20.0));
    for mode in NavigatorPolicy::file_browser().allowed_modes {
        fixture.tree.read_widget(&fixture.nav, |nav| nav.set_view_mode(mode)).unwrap();
        fixture.frame();
        assert!(fixture.state.borrow().selection.is_selected(RowId::from_raw(1)));
        assert!(fixture.state.borrow().source.window.as_ref().unwrap().row_ids.len() < 100);
        assert_eq!(fixture.tree.parent(fixture.body), Some(fixture.scroll));
    }
    let scroll = fixture.tree.widget_handle::<ScrollArea>(fixture.scroll).unwrap();
    fixture
        .tree
        .update_widget(&scroll, |scroll, effects| {
            scroll.scroll_to(0.0, 20_000.0);
            effects.invalidate_layout();
        })
        .unwrap();
    fixture.frame();
    assert!(fixture.state.borrow().selection.is_selected(RowId::from_raw(1)));
    assert!(fixture.state.borrow().source.window.as_ref().unwrap().start > 0);
    fixture
        .tree
        .update_widget(&scroll, |scroll, effects| {
            scroll.scroll_to(0.0, 0.0);
            effects.invalidate_layout();
        })
        .unwrap();
    fixture.frame();
    assert!(fixture.state.borrow().selection.is_selected(RowId::from_raw(1)));
    let rects = Rc::new(RefCell::new(Vec::new()));
    fixture.state.borrow_mut().painter = Rc::new(PositionedPainter {
        inner: Painter(fixture.painted.clone()),
        rects: rects.clone(),
    });
    fixture.key(KeyCode::End, PhysicalKeyCode::End);
    assert_eq!(fixture.state.borrow().selection.focus_key, Some(RowId::from_raw(1_000_000)));
    fixture.frame();
    rects.borrow_mut().clear();
    fixture.settle_scroll();
    assert!(fixture.state.borrow().source.window.as_ref().unwrap().start > 990_000);

    let offset = fixture.state.borrow().scroll_y;
    assert!(offset > f64::from(1_u32 << 24));
    assert_eq!(fixture.state.borrow().row_stride(), 66.0);
    assert_eq!(
        fixture
            .tree
            .read_widget(&scroll, |area| crate::core::widget::Widget::scroll_offset(area))
            .unwrap()
            .unwrap()
            .1,
        0.0
    );
    let origin = fixture.tree.get_absolute_paint_rect(fixture.body).unwrap();
    let placed = rects.borrow().clone();
    assert!(!placed.is_empty() && placed.len() < 100);
    for (row, rect) in placed {
        let expected_y = (row.raw() - 1) as f64 * 66.0 - offset;
        assert_eq!(f64::from(rect.y - origin.y), expected_y);
        assert!((rect.y - origin.y).abs() <= 250.0 + 66.0);
        let y = rect.y.max(origin.y) + 0.25;
        if y >= origin.y + 250.0 || y >= rect.bottom() {
            continue;
        }
        fixture.click(Point::new(rect.x + rect.width * 0.5, y));
        assert_eq!(fixture.state.borrow().selection.focus_key, Some(row));
        assert!(fixture.state.borrow().selection.is_selected(row));
        let gap_y = rect.bottom() + 0.25;
        if gap_y < origin.y + 250.0 {
            fixture.click(Point::new(rect.x + rect.width * 0.5, gap_y));
            assert!(fixture.state.borrow().selection.is_selection_empty());
            assert!(fixture.state.borrow().selection.focus_key.is_none());
            fixture.click(Point::new(rect.x + rect.width * 0.5, y));
            assert_eq!(fixture.state.borrow().selection.focus_key, Some(row));
        }
    }

    fixture.painted.borrow_mut().clear();
    fixture.key(KeyCode::Home, PhysicalKeyCode::Home);
    fixture.frame();
    fixture.settle_scroll();
    assert_eq!(fixture.state.borrow().source.window.as_ref().unwrap().start, 0);
    assert_eq!(fixture.state.borrow().selection.focus_key, Some(RowId::from_raw(1)));
    assert!(fixture.painted.borrow().contains(&RowId::from_raw(1)));
    assert!(control.requests.borrow().iter().all(|request| request.length <= 256));
    assert!(fixture.tree.iter_nodes().count() < 10);
    assert!(fixture.state.borrow().source.select_all_oracle().is_none());
}

#[test]
fn navigator_nonready_or_incoherent_range_accepts_no_partial_state() {
    for failure in 1..=9 {
        let provider = Provider::new(1, 50_000);
        let control = provider.control.clone();
        let fixture = Fixture::new(provider, Theme::light());
        assert!(fixture.state.borrow_mut().select(RowId::from_raw(1), false, false));
        control.failure.set(failure);
        let before = fixture.snapshot();
        assert!(!fixture.state.borrow_mut().select(RowId::from_raw(500), false, true), "failure {failure}");
        assert_eq!(fixture.snapshot(), before, "failure {failure}");
    }
}

#[test]
fn navigator_nonready_locate_blocks_movement_and_stale_rows_do_not_paint() {
    let provider = Provider::new(1, 1_000_000);
    let control = provider.control.clone();
    let mut fixture = Fixture::new(provider, Theme::dark());
    fixture.click(Point::new(20.0, 20.0));
    control.locate_pending.set(true);
    let before = fixture.snapshot();
    fixture.key(KeyCode::End, PhysicalKeyCode::End);
    assert_eq!(fixture.snapshot(), before);
    control.locate_pending.set(false);
    control.revision.set(2);
    fixture.paint_without_update();
    assert!(fixture.painted.borrow().is_empty());
    assert_eq!(fixture.snapshot(), before);
    fixture.frame();
    assert!(fixture.state.borrow().selection.is_selected(RowId::from_raw(1)));
    control.count.set(0);
    control.extent.set(Extent::Exact(0));
    control.revision.set(3);
    control.events.borrow_mut().push(DataInvalidationEvent::RowsRemoved {
        rows: vec![RowId::from_raw(1)],
    });
    fixture.frame();
    assert!(fixture.state.borrow().selection.is_selection_empty());
    assert!(fixture.state.borrow().selection.focus_key.is_none());
}

#[test]
fn navigator_order_filter_preserves_selection_until_confirmed_removal() {
    for theme in [Theme::dark(), Theme::light()] {
        let provider = Provider::new(1, 3);
        let control = provider.control.clone();
        let mut fixture = Fixture::new(provider.clone(), theme);
        let survivor = RowId::from_raw(1);
        let filtered = RowId::from_raw(3);
        {
            let mut state = fixture.state.borrow_mut();
            assert!(state.select(survivor, false, false));
            assert!(state.select(filtered, true, false));
        }
        let selection = format!("{:?}", fixture.state.borrow().selection);
        let source = fixture.state.borrow().source.source.clone();

        // Exclude the last identity from this order without declaring a row death.
        control.count.set(2);
        control.extent.set(Extent::Exact(2));
        control.revision.set(2);
        control.events.borrow_mut().push(DataInvalidationEvent::BaseOrderReplaced);
        assert!(matches!(provider.locate_row(OrderRevision(2), filtered), ValueState::Ready(None)));
        fixture.painted.borrow_mut().clear();
        fixture.frame();
        assert_eq!(format!("{:?}", fixture.state.borrow().selection), selection);
        assert!(Rc::ptr_eq(&fixture.state.borrow().source.source, &source));
        assert!(!fixture.painted.borrow().contains(&filtered));

        control.count.set(3);
        control.extent.set(Extent::Exact(3));
        control.revision.set(3);
        control.events.borrow_mut().push(DataInvalidationEvent::BaseOrderReplaced);
        fixture.painted.borrow_mut().clear();
        fixture.frame();
        assert_eq!(format!("{:?}", fixture.state.borrow().selection), selection);
        assert!(fixture.painted.borrow().contains(&filtered));

        control.count.set(2);
        control.extent.set(Extent::Exact(2));
        control.revision.set(4);
        control.events.borrow_mut().push(DataInvalidationEvent::RowsRemoved { rows: vec![filtered] });
        fixture.frame();
        let state = fixture.state.borrow();
        assert!(state.selection.is_selected(survivor));
        assert!(!state.selection.is_selected(filtered));
        assert_eq!(state.selection.selection_count(), 1);
        assert!(state.selection.focus_key.is_none());
        assert_eq!(state.selection.anchor_key, Some(survivor));
    }
}

#[test]
fn navigator_unknown_and_streaming_discover_without_an_end() {
    for extent in [Extent::Unknown, Extent::Streaming, Extent::LowerBound(1)] {
        let provider = Provider::new(1, 1_000_000);
        provider.control.extent.set(extent);
        let mut fixture = Fixture::new(provider, Theme::dark());
        fixture.click(Point::new(20.0, 20.0));
        let before = fixture.snapshot();
        fixture.key(KeyCode::End, PhysicalKeyCode::End);
        assert_eq!(fixture.snapshot(), before);
        let count = fixture.state.borrow().source.count();
        for _ in 0..3 {
            fixture.key(KeyCode::PageDown, PhysicalKeyCode::PageDown);
            fixture.frame();
        }
        assert!(fixture.state.borrow().source.count() > count);
        assert_eq!(fixture.state.borrow().source.extent, extent);
    }
}

#[test]
fn navigator_legacy_finite_oracle_and_bounded_range_reuse_the_reducer() {
    let provider = Legacy((1..=40).map(RowId::from_raw).collect());
    let fixture = Fixture::new(provider, Theme::light());
    let mut state = fixture.state.borrow_mut();
    assert!(state.select(RowId::from_raw(4), false, false));
    assert!(state.select(RowId::from_raw(9), false, true));
    assert_eq!(state.selection.selection_count(), 6);
    let oracle = state.source.select_all_oracle().unwrap();
    reduce_ordered_selection(&mut state.selection, OrderedSelectionAction::SelectAll, &oracle);
    assert_eq!(state.selection.selection_count(), 40);
}

#[test]
fn navigator_paint_projects_visible_facts_and_preserves_large_selection() {
    struct FactsPainter {
        state: std::rc::Weak<RefCell<navigator::NavigatorState>>,
        facts: Rc<RefCell<Vec<(RowId, bool, bool, bool)>>>,
    }
    impl ItemPainter for FactsPainter {
        fn paint_item(&self, _: &mut PaintContext, _: RectF, row: RowId, selected: bool, hovered: bool, focused: bool, _: &dyn DataSource) {
            let state = self.state.upgrade().unwrap();
            assert!(state.try_borrow_mut().is_ok(), "caller painting must run outside the shared state borrow");
            self.facts.borrow_mut().push((row, selected, hovered, focused));
        }
    }

    let provider = Legacy((1..=100_000).map(RowId::from_raw).collect());
    let mut fixture = Fixture::new(provider, Theme::dark());
    fixture.click(Point::new(20.0, 20.0));
    fixture.route(FusedInputEvent::TextInput {
        window_id: WindowId::PRIMARY,
        time:      web_time::Instant::now(),
        text:      "a".into(),
        modifiers: Modifiers {
            ctrl: true,
            ..Default::default()
        },
    });
    fixture.route(FusedInputEvent::PointerMove {
        window_id: WindowId::PRIMARY,
        time:      web_time::Instant::now(),
        pos:       Point::new(132.0, 20.0),
        delta:     (112.0, 0.0),
        device:    PointerDevice::Mouse,
        buttons:   Default::default(),
    });
    let facts = Rc::new(RefCell::new(Vec::new()));
    let expected_rows = {
        let mut state = fixture.state.borrow_mut();
        assert_eq!(state.selection.selection_count(), 100_000);
        state.painter = Rc::new(FactsPainter {
            state: Rc::downgrade(&fixture.state),
            facts: facts.clone(),
        });
        state.source.window.as_ref().unwrap().row_ids.clone()
    };
    assert!(expected_rows.len() < 100);

    fixture.frame();
    let actual = facts.borrow();
    assert_eq!(actual.iter().map(|(row, ..)| *row).collect::<Vec<_>>(), expected_rows);
    for (row, selected, hovered, focused) in actual.iter() {
        assert!(*selected);
        assert_eq!(*hovered, *row == RowId::from_raw(2));
        assert_eq!(*focused, *row == RowId::from_raw(1));
    }
    let state = fixture.state.borrow();
    assert_eq!(state.selection.selection_count(), 100_000);
    assert!(state.selection.is_selected(RowId::from_raw(100_000)));
}

#[test]
fn navigator_native_content_end_attributes_delivered_offset() {
    for (palette, theme) in [("Dark", Theme::dark()), ("Light", Theme::light())] {
        let mut fixture = Fixture::native_content(Provider::new(1, 1_000_000), theme);
        let host = NavigationHost::new(entry(1));
        let source = fixture.state.borrow().source.source.clone();
        fixture.bind(&host, source, navigator_navigation_sink());
        fixture.frame();
        fixture
            .tree
            .read_widget(&fixture.nav, |nav| nav.set_view_mode(NavigatorViewMode::Content))
            .unwrap();
        fixture.frame();
        fixture.click(Point::new(20.0, 60.0));

        let (header, footer) = fixture.chrome.unwrap();
        let header = fixture.tree.get_absolute_paint_rect(header).unwrap();
        let footer = fixture.tree.get_absolute_paint_rect(footer).unwrap();
        let viewport = fixture.tree.get_absolute_paint_rect(fixture.scroll).unwrap();
        assert_eq!((header.y, header.height, footer.y, footer.height), (0.0, 40.0, 672.0, 28.0));
        assert_eq!(viewport, RectF::new(0.0, 40.0, 900.0, 632.0));
        assert_eq!(fixture.tree.get_absolute_paint_rect(fixture.body).unwrap(), viewport);

        let rects = Rc::new(RefCell::new(Vec::new()));
        let content_height = {
            let mut state = fixture.state.borrow_mut();
            assert_eq!(state.columns, 1);
            assert_eq!(state.viewport_height, viewport.height);
            assert_eq!((state.item_height(), state.row_stride()), (64.0, 66.0));
            state.painter = Rc::new(PositionedPainter {
                inner: Painter(fixture.painted.clone()),
                rects: rects.clone(),
            });

            state.source.count() as f64 * state.row_stride() - f64::from(state.config.gap_y)
        };
        assert_eq!(content_height, 65_999_998.0);
        fixture.key(KeyCode::End, PhysicalKeyCode::End);
        let reveal = fixture.state.borrow().pending_scroll_to.unwrap();
        assert_eq!(reveal, 65_999_368.0);
        assert_eq!(f64::from(reveal as f32), reveal, "the reveal request narrows exactly");
        fixture.frame();
        assert!(fixture.state.borrow().pending_scroll_to.is_none());
        rects.borrow_mut().clear();
        fixture.settle_scroll();

        let scroll = fixture.tree.widget_handle::<ScrollArea>(fixture.scroll).unwrap();
        let (parent_content, parent, visual, maximum, slack, clip) = fixture
            .tree
            .read_widget(&scroll, |area| {
                (
                    area.content_extent_height(),
                    *area.scroll_container().unwrap(),
                    area.visual_scroll_y(),
                    area.test_max_scroll_y(),
                    area.test_tail_slack_y(),
                    area.clip_bounds().unwrap(),
                )
            })
            .unwrap();
        let target = parent.target_offset().1;
        let delivered = fixture.state.borrow().scroll_y;
        let last = rects.borrow().iter().find(|(row, _)| *row == RowId::from_raw(1_000_000)).unwrap().1;
        assert_eq!(parent.input_mode(), crate::core::scroll_container::ScrollInputMode::Normal);
        assert_eq!(parent.viewport_size.height, viewport.height);
        assert_eq!(clip.height, viewport.height);
        assert_eq!(parent_content, 66_000_000.0);
        assert_eq!(fixture.tree.get_content_size(fixture.body).unwrap().height, parent_content);
        assert_eq!(f64::from(parent_content) - content_height, 2.0);
        assert_eq!((parent.content_size.height, maximum), (parent_content, reveal as f32));
        assert_eq!((target, parent.visual_offset().1), (reveal as f32, visual));
        assert_eq!(slack, 0.0);
        assert_eq!(delivered, f64::from(visual));
        assert_eq!(last.height, 64.0);
        assert_eq!(f64::from(last.y - viewport.y), 999_999.0 * 66.0 - delivered);
        assert_eq!(f64::from(last.bottom() - viewport.y), content_height - delivered);

        let remaining = target - visual;
        let step = remaining * 0.25;
        let ulp = f32::from_bits(visual.to_bits() + 1) - visual;
        assert_eq!(remaining, 0.0);
        assert_eq!(delivered, reveal);
        assert!(!parent.needs_animation());
        assert_eq!(last.bottom(), 670.0);
        assert!(last.y >= viewport.y && last.bottom() <= viewport.bottom());
        assert!(last.x >= viewport.x && last.right() <= viewport.right());
        let _update = crate::core::rect_authority::UpdateAuthorityGuard::enter();
        fixture.tree.update_scroll_animations(1.0 / 60.0);
        drop(_update);
        fixture.frame();
        assert_eq!(fixture.state.borrow().scroll_y, delivered);
        fixture.click(Point::new(last.x + last.width * 0.5, last.bottom() - 0.25));
        assert_eq!(fixture.state.borrow().selection.focus_key, Some(RowId::from_raw(1_000_000)));
        assert!(fixture.state.borrow().selection.is_selected(RowId::from_raw(1_000_000)));

        println!(
            "NAVIGATOR_NATIVE_CONTENT_BOUNDARY palette={palette} dpr=2 header_height={} footer_height={} content_f64={content_height} content_f32={parent_content:.0} viewport={} reveal_f64={reveal} request_f32={:.0} parent_max={maximum:.0} parent_target={target:.0} parent_visual={visual:.0} delivered={delivered} parent_remaining={remaining} parent_step={step} f32_ulp={ulp} last_y={} last_height={} last_bottom={} clip_bottom={} clipped={}",
            header.height,
            footer.height,
            viewport.height,
            reveal as f32,
            last.y,
            last.height,
            last.bottom(),
            viewport.bottom(),
            (last.bottom() - viewport.bottom()).max(0.0)
        );
    }
}

#[test]
fn navigator_no_anchor_shift_range_after_source_install_and_import() {
    struct SampleOrder(u64, usize);
    impl OrderedIndex<RowId> for SampleOrder {
        fn len(&self) -> usize {
            self.1
        }
        fn key_at(&self, index: usize) -> RowId {
            assert!(index < self.len());
            RowId::from_raw(self.0 + index as u64)
        }
        fn index_of(&self, key: RowId) -> Option<usize> {
            key.raw()
                .checked_sub(self.0)
                .filter(|index| *index < self.len() as u64)
                .map(|index| index as usize)
        }
    }

    for theme in [Theme::dark(), Theme::light()] {
        for model in [SelectionInteractionModel::Immediate, SelectionInteractionModel::Transactional] {
            let mut fixture = Fixture::new(Provider::new(1, 30), theme.clone());
            let host = NavigationHost::new(entry(1));
            let initial = fixture.state.borrow().source.source.clone();
            fixture.bind(&host, initial, navigator_navigation_sink());
            fixture.frame();
            {
                let mut state = fixture.state.borrow_mut();
                state.policy.interaction_model = model;
                state.selection.set_interaction_model(model);
            }
            fixture.click(Point::new(20.0, 20.0));
            assert!(fixture.state.borrow().focused);

            assert_eq!(host.execute(NavigationIntent::NavigateTo(entry(3)), None, None).unwrap(), NavigationOutcome::Committed { redirected: false });
            let start = 2_000_000;
            let replacement = Provider::new(start, 1_000_000);
            let control = replacement.control.clone();
            let source: NavigatorDataSourceHandle = Rc::new(RefCell::new(replacement));
            fixture
                .tree
                .read_widget(&fixture.nav, |nav| nav.set_navigation_projection(NavigatorLocationProjection::new(host.control_projection(), source)))
                .unwrap();
            fixture.frame();
            let target = RowId::from_raw(start + 4);
            let mut expected = {
                let mut state = fixture.state.borrow_mut();
                assert!(state.focused, "the framework focus survives committed source installation");
                assert!(state.selection.focus_key.is_none() && state.selection.anchor_key.is_none());
                assert!(state.selection.is_selection_empty());

                if model == SelectionInteractionModel::Transactional {
                    assert!(state.selection.begin_transaction());
                }

                state.selection.clone()
            };
            // A tiny complete reference order covers every identity in these gestures.
            reduce_ordered_selection(&mut expected, OrderedSelectionAction::ExtendTo { key: target }, &SampleOrder(start, 10));
            expected.anchor_key = None;
            control.requests.borrow_mut().clear();
            fixture.shift_click(Point::new(132.0, 132.0));
            {
                let state = fixture.state.borrow();
                assert_eq!(format!("{:?}", state.selection), format!("{expected:?}"));
                assert_eq!(state.selection.focus_key, Some(target));
                assert_eq!(state.selection.range_anchor_key, Some(target));
                assert_eq!(state.selection.selection_count(), 1);
                assert!(state.selection.anchor_key.is_none());
            }
            let requests = control.requests.borrow();
            assert_eq!(requests.len(), 1);
            assert_eq!((requests[0].start, requests[0].length), (4, 1));
            drop(requests);

            // The same shape can be supplied by with_selection, with no row focus/anchor.
            let mut imported = OrderedSelectionState::new(SelectionMode::Multi);
            imported.set_interaction_model(model);
            imported.selected_keys.extend([RowId::from_raw(start + 7), RowId::from_raw(start + 2)]);

            if model == SelectionInteractionModel::Transactional {
                assert!(imported.begin_transaction());
                imported.selected_keys.insert(RowId::from_raw(start + 9));
            }

            imported.lock_interaction_model();
            {
                let mut state = fixture.state.borrow_mut();
                state.selection = imported.clone();
                state.last_click = None;
                state.pending_events.clear();
                state.paint_changed = false;
            }
            let unchanged = fixture.snapshot();
            control.failure.set(1);
            fixture.shift_click(Point::new(132.0, 132.0));
            assert_eq!(fixture.snapshot(), unchanged);
            assert!(fixture.state.borrow().pending_events.is_empty());
            assert!(!fixture.state.borrow().paint_changed);
            control.failure.set(0);

            reduce_ordered_selection(&mut imported, OrderedSelectionAction::ExtendTo { key: target }, &SampleOrder(start, 10));
            imported.anchor_key = None;
            control.requests.borrow_mut().clear();
            fixture.shift_click(Point::new(132.0, 132.0));
            let state = fixture.state.borrow();
            assert_eq!(format!("{:?}", state.selection), format!("{imported:?}"));
            assert_eq!(state.selection.range_anchor_key, Some(RowId::from_raw(start + 2)));
            assert!(state.selection.anchor_key.is_none());
            let requests = control.requests.borrow();
            assert_eq!(requests.len(), 1);
            assert_eq!((requests[0].start, requests[0].length), (2, 3));
            drop(requests);
            drop(state);

            // A filtered-out selected identity is absent from this order, not unavailable.
            let visible = RowId::from_raw(start + 2);
            let filtered = RowId::from_raw(start + 7);
            let mut filtered_import = OrderedSelectionState::new(SelectionMode::Multi);
            filtered_import.set_interaction_model(model);
            filtered_import.selected_keys.extend([filtered, visible]);
            if model == SelectionInteractionModel::Transactional {
                assert!(filtered_import.begin_transaction());
            }
            filtered_import.lock_interaction_model();
            {
                let mut state = fixture.state.borrow_mut();
                state.selection = filtered_import.clone();
                state.last_click = None;
                state.pending_events.clear();
                state.paint_changed = false;
            }
            let source = fixture.state.borrow().source.source.clone();
            control.count.set(6);
            control.extent.set(Extent::Exact(6));
            control.revision.set(control.revision.get() + 1);
            control.events.borrow_mut().push(DataInvalidationEvent::BaseOrderReplaced);
            fixture.frame();
            {
                let state = fixture.state.borrow();
                assert!(Rc::ptr_eq(&state.source.source, &source));
                assert_eq!(format!("{:?}", state.selection), format!("{filtered_import:?}"));
                assert!(state.selection.anchor_key.is_none() && state.selection.focus_key.is_none());
                assert!(matches!(source.borrow().locate_row(state.source.revision, filtered), ValueState::Ready(None)));
                assert!(matches!(source.borrow().locate_row(state.source.revision, visible), ValueState::Ready(Some(2))));
            }

            reduce_ordered_selection(&mut filtered_import, OrderedSelectionAction::ExtendTo { key: target }, &SampleOrder(start, 6));
            filtered_import.anchor_key = None;
            control.requests.borrow_mut().clear();
            fixture.shift_click(Point::new(132.0, 132.0));
            let state = fixture.state.borrow();
            assert_eq!(format!("{:?}", state.selection), format!("{filtered_import:?}"));
            assert_eq!(state.selection.range_anchor_key, Some(visible));
            assert_eq!(state.selection.focus_key, Some(target));
            assert!(state.selection.anchor_key.is_none());
            let requests = control.requests.borrow();
            assert_eq!(requests.len(), 1);
            assert_eq!((requests[0].start, requests[0].length), (2, 3));
        }
    }
}

#[test]
fn navigator_empty_space_and_escape_preserve_distinct_selection_state() {
    for theme in [Theme::dark(), Theme::light()] {
        let provider = Provider::new(1, 4);
        let control = provider.control.clone();
        let mut fixture = Fixture::new(provider, theme);
        {
            let mut state = fixture.state.borrow_mut();
            state.policy.interaction_model = SelectionInteractionModel::Transactional;
            state.selection.set_interaction_model(SelectionInteractionModel::Transactional);
        }
        fixture.click(Point::new(20.0, 20.0));
        let selected = {
            let mut state = fixture.state.borrow_mut();
            assert!(state.selection.begin_transaction());
            assert!(state.select(RowId::from_raw(2), false, false));
            assert!(state.select(RowId::from_raw(4), false, true));
            state.selection.lock_interaction_model();
            assert!(state.selection.is_range_session_active());
            assert!(state.selection.is_transaction_active());
            assert_eq!(state.selection.committed_selection().len(), 1);
            assert!(state.selection.committed_selection().contains(&RowId::from_raw(1)));
            state.pending_events.clear();
            state.paint_changed = false;
            state.selection.clone()
        };

        // Real empty space below the four items clears focus, but not range/transaction metadata.
        fixture.click(Point::new(20.0, 235.0));
        let mut pointer_expected = selected.clone();
        pointer_expected.selected_keys.clear();
        pointer_expected.focus_key = None;
        {
            let mut state = fixture.state.borrow_mut();
            assert_eq!(format!("{:?}", state.selection), format!("{pointer_expected:?}"));
            assert!(matches!(state.pending_events.as_slice(), [NavigatorEvent::SelectionChanged]));
            assert!(state.paint_changed);
            state.pending_events.clear();
            state.paint_changed = false;
        }

        let stationary = fixture.snapshot();
        for (key, physical) in [
            (KeyCode::Space, PhysicalKeyCode::Space),
            (KeyCode::Home, PhysicalKeyCode::Home),
            (KeyCode::Left, PhysicalKeyCode::ArrowLeft),
            (KeyCode::Up, PhysicalKeyCode::ArrowUp),
            (KeyCode::PageUp, PhysicalKeyCode::PageUp),
        ] {
            fixture.key(key, physical);
            assert_eq!(fixture.snapshot(), stationary);
            let state = fixture.state.borrow();
            assert!(state.pending_events.is_empty());
            assert!(!state.paint_changed);
        }

        {
            let mut state = fixture.state.borrow_mut();
            state.selection = selected.clone();
            state.pending_events.clear();
            state.paint_changed = false;
        }
        fixture.key(KeyCode::Escape, PhysicalKeyCode::Escape);
        let mut escape_expected = selected;
        escape_expected.selected_keys.clear();
        {
            let mut state = fixture.state.borrow_mut();
            assert_eq!(format!("{:?}", state.selection), format!("{escape_expected:?}"));
            assert_eq!(state.selection.focus_key, Some(RowId::from_raw(4)));
            assert!(matches!(state.pending_events.as_slice(), [NavigatorEvent::SelectionChanged]));
            assert!(state.paint_changed);
            state.pending_events.clear();
            state.paint_changed = false;
        }

        let escaped = fixture.snapshot();
        control.locate_pending.set(true);
        fixture.key(KeyCode::Space, PhysicalKeyCode::Space);
        assert_eq!(fixture.snapshot(), escaped);
        assert!(fixture.state.borrow().pending_events.is_empty());
        assert!(!fixture.state.borrow().paint_changed);
        control.locate_pending.set(false);
        fixture.key(KeyCode::Space, PhysicalKeyCode::Space);
        let state = fixture.state.borrow();
        assert_eq!(state.selection.selection_count(), 1);
        assert!(state.selection.is_selected(RowId::from_raw(4)));
        assert_eq!(state.selection.focus_key, Some(RowId::from_raw(4)));
    }
}

#[test]
fn navigator_pending_pointer_window_is_not_empty_space_selection() {
    let provider = Provider::new(1, 1000);
    let control = provider.control.clone();
    let mut fixture = Fixture::new(provider, Theme::dark());
    fixture.click(Point::new(20.0, 20.0));
    control.failure.set(1);
    control.events.borrow_mut().push(DataInvalidationEvent::BaseOrderReplaced);
    fixture.frame();
    assert!(fixture.state.borrow().source.window.is_none());
    let before = fixture.snapshot();
    fixture.click(Point::new(20.0, 20.0));
    assert_eq!(fixture.snapshot(), before);
}
