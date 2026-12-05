use super::*;
use crate::{
    core::event::{PhysicalKeyCode, UiInteractionPolicy},
    widgets::{
        list_view::ListView,
        tabular_view::{
            TabularIntentPolicy,
            column::{Column, ColumnId},
            data_adapter::{CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, OrderAccess, OrderRevision, UniverseMode, ValueState},
            row::RowId,
        },
    },
};

type OrderUpdate = Rc<RefCell<Option<Vec<RowId>>>>;

struct Rows {
    ids:         Vec<RowId>,
    revision:    OrderRevision,
    replacement: OrderUpdate,
    windowed:    bool,
}
impl DataSource for Rows {
    fn row_ids(&self) -> &[RowId] {
        &self.ids
    }
    fn extent(&self) -> Extent {
        Extent::Exact(self.ids.len())
    }
    fn order_revision(&self) -> OrderRevision {
        self.revision
    }
    fn order_access(&self) -> OrderAccess {
        if self.windowed { OrderAccess::Windowed } else { OrderAccess::LegacySnapshot }
    }
    fn mode(&self) -> UniverseMode {
        if self.windowed { UniverseMode::Live } else { UniverseMode::Snapshot }
    }
    fn read_cell(&self, _: RowId, _: ColumnId) -> ValueState<CellValue> {
        ValueState::Ready(CellValue::String("Task".into()))
    }
    fn capabilities(&self, _: RowId, _: ColumnId) -> CellCapabilities {
        CellCapabilities::default()
    }
    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        if let Some(ids) = self.replacement.borrow_mut().take() {
            self.ids = ids;
            self.revision.0 += 1;
            return vec![DataInvalidationEvent::BaseOrderReplaced];
        }
        Vec::new()
    }
}

struct RowScreen {
    host:     ScreenHost,
    rows:     Option<Rows>,
    nodes:    Rc<Cell<Option<[NodeId; 2]>>>,
    changes:  Rc<RefCell<Vec<Option<RowId>>>>,
    residual: Rc<Cell<usize>>,
}
impl Screen for RowScreen {
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }

    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        use crate::widgets::{combo_box::ComboBox, flex::Flex, scroll_area::ScrollArea};
        let column = cx.mount_child(Box::new(Flex::column().with_spacing(8.0)));
        let rows = self.rows.take().expect("mount the supplied row provider once");
        let policy = if rows.windowed { TabularIntentPolicy::multi() } else { TabularIntentPolicy::single() };
        let mut list = ListView::new(rows);
        list.add_column_raw("Task", Column::with_id(ColumnId::from_raw(1), 240.0));
        list.set_intent_policy(policy);
        let output = self.changes.clone();
        list.set_focused_row_callback(move |row| output.borrow_mut().push(row));
        let scroll = list.take_body_scroll_area();
        let body = list.create_body_widget();
        let list = cx.tree.add_child(column, Box::new(list), None, 0);
        cx.tree.set_flex(list, crate::core::layout::FlexParams::fixed(100.0));
        let scroll = cx.tree.add_child(list, Box::new(scroll), None, 0);
        let body = cx.tree.add_child(scroll, Box::new(body), None, 0);
        cx.tree
            .node_mut(scroll)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(body);
        let combo = cx.tree.add_child(column, Box::new(ComboBox::simple(vec!["Normal".into()])), None, 0);
        self.nodes.set(Some([list, combo]));
        &mut self.host
    }
    fn handle_input(&mut self, event: &FusedInputEvent, _: &mut ScreenContext<'_>) -> bool {
        if matches!(event, FusedInputEvent::KeyDown { key_code: KeyCode::Escape, .. }) {
            self.residual.set(self.residual.get() + 1);
        }
        false
    }
}

fn fixture(policy: UiInteractionPolicy) -> (BrowserInputOrderFixture, [NodeId; 2], Rc<RefCell<Vec<Option<RowId>>>>, Rc<Cell<usize>>) {
    let (f, nodes, changes, residual, _) = fixture_with_order(policy, vec![RowId::from_raw(11)], false);
    (f, nodes, changes, residual)
}

fn fixture_with_order(
    policy: UiInteractionPolicy,
    ids: Vec<RowId>,
    windowed: bool,
) -> (BrowserInputOrderFixture, [NodeId; 2], Rc<RefCell<Vec<Option<RowId>>>>, Rc<Cell<usize>>, OrderUpdate) {
    let mut f = BrowserInputOrderFixture::new();
    f.router.handle_engine_action(
        &mut f.tree,
        crate::runtime::actions::ActionId::RELEASE_CAPTURE,
        Some(f.root),
        f.domains.primary_state_mut(),
        &mut f.text,
        None,
    );
    f.domains = InteractionDomains::with_ui_interaction_policy(policy);
    let nodes = Rc::new(Cell::new(None));
    let changes = Rc::new(RefCell::new(Vec::new()));
    let residual = Rc::new(Cell::new(0));
    let replacement = Rc::new(RefCell::new(None));
    f.app.push_screen(Box::new(RowScreen {
        host:     ScreenHost::new(),
        rows:     Some(Rows {
            ids,
            revision: OrderRevision(1),
            replacement: replacement.clone(),
            windowed,
        }),
        nodes:    nodes.clone(),
        changes:  changes.clone(),
        residual: residual.clone(),
    }));
    f.app.rebuild_active_view(&mut f.tree);
    f.ticker.begin_frame();
    {
        let _layout = LayoutAuthorityGuard::enter();
        layout_tree(&mut f.tree, f.root, Constraints::tight(Size::new(320.0, 160.0)), &Theme::default(), &mut f.text, None);
    }
    (f, nodes.get().unwrap(), changes, residual, replacement)
}

fn row(f: &BrowserInputOrderFixture, node: NodeId) -> Option<RowId> {
    f.tree
        .node(node)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<ListView<Rows>>()
        .unwrap()
        .focused_row()
}

fn click_row(f: &mut BrowserInputOrderFixture, node: NodeId) {
    let rect = f.tree.get_absolute_paint_rect(node).unwrap();
    let point = Point::new(rect.x + 40.0, rect.y + 36.0);
    for event in [
        FusedInputEvent::PointerDown {
            window_id:   WindowId::PRIMARY,
            time:        Instant::now(),
            pos:         point,
            device:      PointerDevice::Mouse,
            button:      PointerButton::Primary,
            click_count: 1,
        },
        FusedInputEvent::PointerUp {
            window_id: WindowId::PRIMARY,
            time:      Instant::now(),
            pos:       point,
            device:    PointerDevice::Mouse,
            button:    PointerButton::Primary,
        },
    ] {
        f.router.route_input_event(
            &mut f.tree,
            event,
            Some(f.app.active_input_root_node()),
            &mut f.text,
            None,
            f.domains.primary_state_mut(),
            &mut f.app.context.registry.binding_registry,
        );
    }
    assert_eq!(row(f, node), Some(RowId::from_raw(11)));
}

fn escape(f: &mut BrowserInputOrderFixture, modifiers: Modifiers, repeat: bool) {
    row_key(f, KeyCode::Escape, PhysicalKeyCode::Escape, modifiers, repeat);
}

fn row_key(f: &mut BrowserInputOrderFixture, key: KeyCode, physical: PhysicalKeyCode, modifiers: Modifiers, repeat: bool) {
    for state in [crate::core::event::KeyState::Down, crate::core::event::KeyState::Up] {
        let mut raw = physical_raw_key(key, physical, modifiers, repeat, None);
        if let RawInputEvent::Key { state: key_state, .. } = &mut raw {
            *key_state = state;
        }
        dispatch_physical_raw(&mut f.app, &mut f.tree, &mut f.router, f.domains.primary_state_mut(), &mut f.fusion, &mut f.text, raw);
    }
}

#[test]
fn hal328_residual_list_escape_resumes_relative_navigation_in_current_order() {
    let mut ids: Vec<_> = (11..83).map(RowId::from_raw).collect();
    let (mut f, [list, _], changes, _, replacement) = fixture_with_order(UiInteractionPolicy::NavigationAndCapture, ids.clone(), true);
    let core = f
        .tree
        .node(list)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<ListView<Rows>>()
        .unwrap()
        .test_core_weak()
        .upgrade()
        .unwrap();
    let scroll = f.tree.children(list)[0];
    let body = f.tree.children(scroll)[0];
    let owner = f.tree.widget_id_for_node(list).unwrap();
    let target_scroll = |f: &BrowserInputOrderFixture| {
        f.tree
            .node(scroll)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<crate::widgets::scroll_area::ScrollArea>()
            .unwrap()
            .target_scroll_y()
    };
    let page = core.borrow().page_size();
    let plain = Modifiers::default();
    let shift = Modifiers {
        shift: true,
        ..Default::default()
    };
    let control = Modifiers {
        ctrl: true,
        ..Default::default()
    };
    let page_down = |f: &mut BrowserInputOrderFixture| {
        row_key(f, KeyCode::PageDown, PhysicalKeyCode::PageDown, plain, false);
    };
    click_row(&mut f, list);
    page_down(&mut f);
    page_down(&mut f);
    row_key(&mut f, KeyCode::Character('j'), PhysicalKeyCode::KeyJ, shift, false);
    row_key(&mut f, KeyCode::Down, PhysicalKeyCode::ArrowDown, shift, false);
    let previous = ids[2 * page + 2];
    assert_eq!(row(&f, list), Some(previous));
    assert_eq!(core.borrow().selection.selection_count(), 3);
    post_layout_resolve_scroll_anchors(&mut f.tree);
    let scrolled = target_scroll(&f);
    assert!(scrolled > 0.0);
    let mut retained = RetainedSceneTestHarness::new();
    let frame = |retained: &mut RetainedSceneTestHarness, f: &mut BrowserInputOrderFixture| {
        retained.frame_with_appearance(
            &mut f.tree,
            f.root,
            Constraints::tight(Size::new(320.0, 160.0)),
            &Theme::default(),
            &mut f.text,
            &crate::core::icons::builtin_registry(),
            &f.domains,
            WindowId::PRIMARY,
        )
    };
    frame(&mut retained, &mut f);
    let before = changes.borrow().len();
    escape(&mut f, plain, false);
    assert_eq!(row(&f, list), None);
    assert_eq!(core.borrow().selection.selection_count(), 0);
    assert_eq!(core.borrow().selection.anchor_key, None);
    assert_eq!(core.borrow().selection.range_anchor_key(), None);
    assert!(!core.borrow().selection.is_range_session_active());
    assert!(core.borrow_mut().take_requested_scroll_y().is_none());
    assert!(f.tree.node(body).unwrap().dirty_paint);
    assert!(!f.tree.node(body).unwrap().dirty_layout);
    frame(&mut retained, &mut f);
    assert_eq!(target_scroll(&f), scrolled);
    escape(&mut f, plain, false);
    assert_eq!(&changes.borrow()[before..], &[None]);
    assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(owner));

    // Re-project while the row is inert. Its former ordinal now identifies a
    // different row. The next Shift+k must also start a fresh range.
    ids.rotate_right(5);
    *replacement.borrow_mut() = Some(ids.clone());
    f.tree
        .node_mut(list)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ListView<Rows>>()
        .unwrap()
        .refresh_visible_cells();
    let origin = ids.iter().position(|&id| id == previous).unwrap();
    assert_eq!(row(&f, list), None);
    row_key(&mut f, KeyCode::Character('k'), PhysicalKeyCode::KeyK, shift, false);
    assert_eq!(row(&f, list), Some(ids[origin - 1]));
    assert_eq!(core.borrow().selection.selection_count(), 1);
    assert_eq!(core.borrow().selection.anchor_key, Some(ids[origin - 1]));
    row_key(&mut f, KeyCode::Down, PhysicalKeyCode::ArrowDown, shift, false);
    assert_eq!(row(&f, list), Some(previous));
    assert_eq!(core.borrow().selection.selection_count(), 2);

    escape(&mut f, plain, false);
    row_key(&mut f, KeyCode::PageUp, PhysicalKeyCode::PageUp, control, false);
    assert_eq!(row(&f, list), Some(ids[origin - page]));
    assert_eq!(core.borrow().selection.selection_count(), 0);
    escape(&mut f, plain, false);
    page_down(&mut f);
    assert_eq!(row(&f, list), Some(previous));
    assert_eq!(core.borrow().selection.selection_count(), 1);

    escape(&mut f, plain, false);
    row_key(&mut f, KeyCode::End, PhysicalKeyCode::End, plain, false);
    assert_eq!(row(&f, list), ids.last().copied());
    escape(&mut f, plain, false);
    row_key(&mut f, KeyCode::Home, PhysicalKeyCode::Home, plain, false);
    assert_eq!(row(&f, list), ids.first().copied());
}

#[test]
fn hal328_residual_list_escape_retires_continuation_on_blur_clear_and_removal() {
    use crate::widgets::tabular_view::intents::{FocusIntent, TabularIntent};

    let ids: Vec<_> = (11..83).map(RowId::from_raw).collect();
    let (mut f, [list, peer], _, _, replacement) = fixture_with_order(UiInteractionPolicy::NavigationAndCapture, ids.clone(), true);
    let core = f
        .tree
        .node(list)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<ListView<Rows>>()
        .unwrap()
        .test_core_weak()
        .upgrade()
        .unwrap();
    let plain = Modifiers::default();
    let down = |f: &mut BrowserInputOrderFixture| row_key(f, KeyCode::Down, PhysicalKeyCode::ArrowDown, plain, false);
    let up = |f: &mut BrowserInputOrderFixture| row_key(f, KeyCode::Up, PhysicalKeyCode::ArrowUp, plain, false);
    let page = core.borrow().page_size();
    let focus_page = |f: &mut BrowserInputOrderFixture| {
        row_key(f, KeyCode::PageDown, PhysicalKeyCode::PageDown, plain, false);
        assert_eq!(row(f, list), Some(ids[page]));
    };
    let list_owner = f.tree.widget_id_for_node(list).unwrap();
    let peer_owner = f.tree.widget_id_for_node(peer).unwrap();

    f.router.request_focus_for_widget(&mut f.tree, list_owner, f.domains.primary_state_mut());
    focus_page(&mut f); // Cold PageDown retains its previous fallback.
    escape(&mut f, plain, false);
    f.router.request_focus_for_widget(&mut f.tree, peer_owner, f.domains.primary_state_mut());
    f.router.request_focus_for_widget(&mut f.tree, list_owner, f.domains.primary_state_mut());
    up(&mut f);
    assert_eq!(row(&f, list), ids.last().copied());

    core.borrow_mut().dispatch_intent(&TabularIntent::Focus(FocusIntent::RequestClearFocus));
    focus_page(&mut f);
    escape(&mut f, plain, false);
    core.borrow_mut().dispatch_intent(&TabularIntent::Focus(FocusIntent::RequestClearFocus));
    down(&mut f);
    assert_eq!(row(&f, list), ids.first().copied());

    focus_page(&mut f);
    escape(&mut f, plain, false);
    let mut filtered = ids.clone();
    filtered.remove(page);
    for order in [filtered, ids.clone()] {
        *replacement.borrow_mut() = Some(order);
        f.tree
            .node_mut(list)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ListView<Rows>>()
            .unwrap()
            .refresh_visible_cells();
        assert_eq!(row(&f, list), None);
    }
    down(&mut f);
    assert_eq!(row(&f, list), ids.first().copied(), "a removed and restored row cannot revive the old origin");
}

#[test]
fn hal328_residual_list_escape_uses_original_app_intake_and_callback_once() {
    let (mut f, nodes, changes, residual) = fixture(UiInteractionPolicy::NavigationAndCapture);
    click_row(&mut f, nodes[0]);
    let focused = f.domains.primary_state().focus_manager.focused();
    let mut retained = RetainedSceneTestHarness::new();
    retained.frame_with_appearance(
        &mut f.tree,
        f.root,
        Constraints::tight(Size::new(320.0, 160.0)),
        &Theme::default(),
        &mut f.text,
        &crate::core::icons::builtin_registry(),
        &f.domains,
        WindowId::PRIMARY,
    );
    let scroll = f.tree.children(nodes[0])[0];
    let body = f.tree.children(scroll)[0];
    assert!(!f.tree.node(nodes[0]).unwrap().dirty_paint);
    assert!(!f.tree.node(body).unwrap().dirty_paint);
    escape(&mut f, Modifiers::default(), false);
    assert_eq!(row(&f, nodes[0]), None);
    assert_eq!(*changes.borrow(), [Some(RowId::from_raw(11)), None]);
    assert_eq!(f.domains.primary_state().focus_manager.focused(), focused);
    assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
    assert!(!f.tree.node(nodes[0]).unwrap().dirty_paint, "no host repaint for row-only dismissal");
    assert!(f.tree.node(body).unwrap().dirty_paint);
    assert!(!f.tree.node(body).unwrap().dirty_layout);
    assert_eq!(residual.get(), 0);
    escape(&mut f, Modifiers::default(), false);
    assert_eq!(changes.borrow().len(), 2);
    assert_eq!(residual.get(), 0, "after row dismissal, the next Escape dismisses its navigation cue");
    assert!(f.domains.primary_state().focus_manager.navigation_cue_dismissed(&f.tree));
    escape(&mut f, Modifiers::default(), false);
    assert_eq!(residual.get(), 1, "an already dismissed cue retains the Screen/App residual path");
    click_row(&mut f, nodes[0]);
    assert_eq!(changes.borrow().last(), Some(&Some(RowId::from_raw(11))));
}

struct EditorScreen {
    host:     ScreenHost,
    nodes:    Rc<Cell<Option<[NodeId; 2]>>>,
    residual: Rc<Cell<usize>>,
}
impl Screen for EditorScreen {
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        use crate::widgets::{flex::Flex, text_area::TextArea, text_field::TextField};
        let column = cx.mount_child(Box::new(Flex::column().with_spacing(8.0)));
        self.nodes.set(Some([
            cx.tree.add_child(column, Box::new(TextField::new().with_text("Draft value")), None, 0),
            cx.tree
                .add_child(column, Box::new(TextArea::new().with_text("Draft notes").with_fixed_height(64.0)), None, 0),
        ]));
        &mut self.host
    }
    fn handle_input(&mut self, event: &FusedInputEvent, _: &mut ScreenContext<'_>) -> bool {
        if matches!(event, FusedInputEvent::KeyDown { key_code: KeyCode::Escape, .. }) {
            self.residual.set(self.residual.get() + 1);
        }
        false
    }
}

#[test]
fn hal328_residual_editor_escape_preserves_focus_occurrence_and_restores_only_on_admitted_input() {
    use crate::{
        core::{
            appearance::FrameworkAppearanceSnapshot,
            event::{KeyState, RawButtonState},
        },
        widgets::{text_area::TextArea, text_field::TextField},
    };
    for theme in [Theme::light(), Theme::dark()] {
        let mut f = BrowserInputOrderFixture::new();
        f.router.clear_focus(&mut f.tree, f.domains.primary_state_mut());
        f.domains = InteractionDomains::new();
        f.app.context.set_theme(theme.clone());
        let nodes = Rc::new(Cell::new(None));
        let residual = Rc::new(Cell::new(0));
        f.app.push_screen(Box::new(EditorScreen {
            host:     ScreenHost::new(),
            nodes:    nodes.clone(),
            residual: residual.clone(),
        }));
        f.app.rebuild_active_view(&mut f.tree);
        f.ticker.begin_frame();
        {
            let _layout = LayoutAuthorityGuard::enter();
            layout_tree(&mut f.tree, f.root, Constraints::tight(Size::new(320.0, 160.0)), &theme, &mut f.text, None);
        }
        let nodes = nodes.get().unwrap();
        let facts = |f: &BrowserInputOrderFixture, owner| {
            FrameworkAppearanceSnapshot::capture(&f.domains, WindowId::PRIMARY, &f.tree)
                .unwrap()
                .for_owner(owner)
        };
        let value = |f: &BrowserInputOrderFixture, node| {
            let widget = &f.tree.node(node).unwrap().widget;
            if let Some(field) = widget.as_any().downcast_ref::<TextField>() {
                (field.text().to_owned(), (field.selection().anchor, field.selection().head))
            } else {
                let area = widget.as_any().downcast_ref::<TextArea>().unwrap();
                (area.text().to_owned(), area.selection_range_for_test())
            }
        };
        for node in nodes {
            let owner = f.tree.widget_id_for_node(node).unwrap();
            let mount = f.tree.concrete_mount(owner).unwrap();
            let rect = f.tree.get_absolute_paint_rect(node).unwrap();
            for state in [RawButtonState::Pressed, RawButtonState::Released] {
                dispatch_physical_raw(
                    &mut f.app,
                    &mut f.tree,
                    &mut f.router,
                    f.domains.primary_state_mut(),
                    &mut f.fusion,
                    &mut f.text,
                    RawInputEvent::PointerButton {
                        window_id: WindowId::PRIMARY,
                        time: Instant::now(),
                        device: PointerDevice::Mouse,
                        button: PointerButton::Primary,
                        state,
                        position: rect.center(),
                    },
                );
            }
            assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
            let before = value(&f, node);
            let memory = f.domains.primary_state().focus_manager.last_user_focused();
            let epoch = f.domains.primary_state().focus_manager.browser_focus_epoch();
            escape(&mut f, Modifiers::default(), false);
            assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
            assert!(facts(&f, owner).focus_cue_visible(), "first Escape releases Capture only");
            // Preserve the independent keyboard-origin fact while suppressing general cue visibility.
            f.router.note_keyboard_focus_cue(Some(mount.clone()), f.domains.primary_state_mut());
            escape(
                &mut f,
                Modifiers {
                    shift: true,
                    ..Default::default()
                },
                false,
            );
            escape(&mut f, Modifiers::default(), true);
            assert!(facts(&f, owner).focus_cue_visible());
            let prior_residual = residual.get();
            escape(&mut f, Modifiers::default(), false);
            assert!(!facts(&f, owner).focus_cue_visible());
            assert!(f.domains.primary_state().focus_manager.keyboard_focus_cue(&f.tree));
            assert_eq!(residual.get(), prior_residual);
            assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(owner));
            assert_eq!(f.domains.primary_state().focus_manager.last_user_focused(), memory);
            assert_eq!(f.domains.primary_state().focus_manager.browser_focus_epoch(), epoch);
            assert_eq!(f.tree.concrete_mount(owner), Some(mount.clone()));
            assert_eq!(value(&f, node), before);
            escape(&mut f, Modifiers::default(), false);
            assert_eq!(residual.get(), prior_residual + 1, "no-op suppression reaches Screen once");
            // Hover, theme replacement and a key release cannot invent a new focus occurrence.
            dispatch_physical_raw(
                &mut f.app,
                &mut f.tree,
                &mut f.router,
                f.domains.primary_state_mut(),
                &mut f.fusion,
                &mut f.text,
                RawInputEvent::PointerMoved {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    device:    PointerDevice::Mouse,
                    position:  rect.center(),
                    delta:     (0.0, 0.0),
                },
            );
            f.app.context.set_theme(theme.clone());
            assert!(!facts(&f, owner).focus_cue_visible());
            // Accepted explicit focus of the same mount restores presentation without blur/focus.
            f.router.request_focus_for_widget(&mut f.tree, owner, f.domains.primary_state_mut());
            assert!(facts(&f, owner).focus_cue_visible());
            assert_eq!(f.domains.primary_state().focus_manager.browser_focus_epoch(), epoch);
            escape(&mut f, Modifiers::default(), false);
            for state in [KeyState::Down, KeyState::Up] {
                let mut raw = physical_raw_key(KeyCode::Enter, PhysicalKeyCode::Enter, Modifiers::default(), false, None);
                if let RawInputEvent::Key { state: key_state, .. } = &mut raw {
                    *key_state = state;
                }
                dispatch_physical_raw(&mut f.app, &mut f.tree, &mut f.router, f.domains.primary_state_mut(), &mut f.fusion, &mut f.text, raw);
            }
            assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
            assert!(facts(&f, owner).focus_cue_visible());
            assert!(!f.domains.primary_state().focus_manager.navigation_cue_dismissed(&f.tree));
            escape(&mut f, Modifiers::default(), false);
            escape(&mut f, Modifiers::default(), false);
            // A qualified pointer focus assignment of that same owner also restores it.
            for state in [RawButtonState::Pressed, RawButtonState::Released] {
                dispatch_physical_raw(
                    &mut f.app,
                    &mut f.tree,
                    &mut f.router,
                    f.domains.primary_state_mut(),
                    &mut f.fusion,
                    &mut f.text,
                    RawInputEvent::PointerButton {
                        window_id: WindowId::PRIMARY,
                        time: Instant::now(),
                        device: PointerDevice::Mouse,
                        button: PointerButton::Primary,
                        state,
                        position: rect.center(),
                    },
                );
            }
            assert!(facts(&f, owner).focus_cue_visible());
            assert_eq!(f.tree.get_absolute_paint_rect(node).unwrap(), rect);
            assert_eq!(f.tree.concrete_mount(owner), Some(mount));
            escape(&mut f, Modifiers::default(), false);
            escape(&mut f, Modifiers::default(), false);
            for shift in [false, true] {
                for state in [KeyState::Down, KeyState::Up] {
                    let mut raw = physical_raw_key(KeyCode::Tab, PhysicalKeyCode::Tab, Modifiers { shift, ..Default::default() }, false, None);
                    if let RawInputEvent::Key { state: key_state, .. } = &mut raw {
                        *key_state = state;
                    }
                    dispatch_physical_raw(&mut f.app, &mut f.tree, &mut f.router, f.domains.primary_state_mut(), &mut f.fusion, &mut f.text, raw);
                }
            }
            assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(owner));
            assert!(facts(&f, owner).focus_cue_visible(), "accepted navigation starts an eligible occurrence");
            assert!(f.domains.primary_state().focus_manager.keyboard_focus_cue(&f.tree));
        }
    }
}

#[test]
fn hal328_residual_list_escape_preserves_structural_and_exact_focus_precedence() {
    let (mut f, nodes, changes, _) = fixture(UiInteractionPolicy::NavigationAndCapture);
    click_row(&mut f, nodes[0]);
    // Scope unwind consumes the original Escape without a row operation.
    f.domains.primary_state_mut().focus_manager.push_scope(nodes[0]);
    escape(&mut f, Modifiers::default(), false);
    assert_eq!(row(&f, nodes[0]), Some(RowId::from_raw(11)));
    assert!(f.domains.primary_state().focus_manager.active_scope().is_none());
    let owner = f.tree.widget_id_for_node(nodes[0]).unwrap();
    f.domains
        .primary_state_mut()
        .pointer_capture_manager
        .request_capture(PointerId::MOUSE, owner)
        .unwrap();
    escape(&mut f, Modifiers::default(), false);
    assert!(f.domains.primary_state().pointer_capture_manager.active_pointers().is_empty());
    assert_eq!(row(&f, nodes[0]), Some(RowId::from_raw(11)));
    // A genuine captured editor keeps first priority and remains the focus owner.
    let combo = f.tree.widget_id_for_node(nodes[1]).unwrap();
    f.router.request_focus_for_widget(&mut f.tree, combo, f.domains.primary_state_mut());
    f.router
        .handle_engine_action(&mut f.tree, crate::runtime::actions::ActionId::ENTER_WIDGET, Some(f.root), f.domains.primary_state_mut(), &mut f.text, None);
    assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
    escape(&mut f, Modifiers::default(), false);
    assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
    assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(combo));
    assert_eq!(row(&f, nodes[0]), Some(RowId::from_raw(11)));
    escape(&mut f, Modifiers::default(), false);
    assert_eq!(row(&f, nodes[0]), Some(RowId::from_raw(11)), "no ancestor search from editor");
    assert_eq!(*changes.borrow(), [Some(RowId::from_raw(11))]);
}

#[test]
fn hal328_residual_list_escape_refuses_foreign_input_root_focus() {
    let (mut f, nodes, changes, _) = fixture(UiInteractionPolicy::NavigationAndCapture);
    click_row(&mut f, nodes[0]);
    let foreign = f
        .tree
        .add_child(f.root, Box::new(crate::widgets::button::Button::with_text("Other root")), None, 0);
    let foreign_owner = f.tree.widget_id_for_node(foreign).unwrap();
    f.router.request_focus_for_widget(&mut f.tree, foreign_owner, f.domains.primary_state_mut());
    assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(foreign_owner));
    escape(&mut f, Modifiers::default(), false);
    assert_eq!(row(&f, nodes[0]), Some(RowId::from_raw(11)));
    assert_eq!(changes.borrow().len(), 1);
}

#[test]
fn hal328_residual_list_escape_does_not_dismiss_rows_beneath_modal() {
    let (mut f, nodes, changes, _) = fixture(UiInteractionPolicy::NavigationAndCapture);
    click_row(&mut f, nodes[0]);
    f.app.open_modal(Box::new(MountedModalScreen::new()));
    f.app.rebuild_active_view(&mut f.tree);
    escape(&mut f, Modifiers::default(), false);
    assert_eq!(row(&f, nodes[0]), Some(RowId::from_raw(11)));
    assert_eq!(changes.borrow().len(), 1);
}

#[test]
fn hal328_residual_list_escape_refuses_modified_repeat_pointerdriven_and_stale_focus() {
    let (mut f, nodes, changes, _) = fixture(UiInteractionPolicy::NavigationAndCapture);
    click_row(&mut f, nodes[0]);
    escape(
        &mut f,
        Modifiers {
            shift: true,
            ..Modifiers::default()
        },
        false,
    );
    escape(&mut f, Modifiers::default(), true);
    assert_eq!(row(&f, nodes[0]), Some(RowId::from_raw(11)));
    assert_eq!(changes.borrow().len(), 1);
    // A removed concrete mount cannot be dispatched through remembered focus.
    f.tree.remove_node(nodes[0]);
    escape(&mut f, Modifiers::default(), false);
    assert_eq!(changes.borrow().len(), 1);
    let (mut f, nodes, changes, _) = fixture(UiInteractionPolicy::PointerDriven);
    click_row(&mut f, nodes[0]);
    escape(&mut f, Modifiers::default(), false);
    assert_eq!(row(&f, nodes[0]), Some(RowId::from_raw(11)));
    assert_eq!(changes.borrow().len(), 1);
}
