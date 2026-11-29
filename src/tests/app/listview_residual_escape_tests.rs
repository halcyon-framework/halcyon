use super::*;
use crate::core::event::{PhysicalKeyCode, UiInteractionPolicy};
use crate::widgets::list_view::ListView;
use crate::widgets::tabular_view::column::{Column, ColumnId};
use crate::widgets::tabular_view::data_adapter::{
    CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, UniverseMode, ValueState,
};
use crate::widgets::tabular_view::TabularIntentPolicy;
use crate::widgets::tabular_view::row::RowId;

struct Rows([RowId; 1]);
impl DataSource for Rows {
    fn row_ids(&self) -> &[RowId] { &self.0 }
    fn extent(&self) -> Extent { Extent::Exact(1) }
    fn mode(&self) -> UniverseMode { UniverseMode::Snapshot }
    fn read_cell(&self, _: RowId, _: ColumnId) -> ValueState<CellValue> {
        ValueState::Ready(CellValue::String("Task".into()))
    }
    fn capabilities(&self, _: RowId, _: ColumnId) -> CellCapabilities {
        CellCapabilities::default()
    }
    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> { Vec::new() }
}

struct RowScreen {
    host: ScreenHost,
    nodes: Rc<Cell<Option<[NodeId; 2]>>>,
    changes: Rc<RefCell<Vec<Option<RowId>>>>,
    residual: Rc<Cell<usize>>,
}
impl Screen for RowScreen {
    fn take_rebuild_flag(&mut self) -> bool { false }

    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        use crate::widgets::{combo_box::ComboBox, flex::Flex, scroll_area::ScrollArea};
        let column = cx.mount_child(Box::new(Flex::column().with_spacing(8.0)));
        let mut list = ListView::new(Rows([RowId::from_raw(11)]));
        list.add_column_raw("Task", Column::with_id(ColumnId::from_raw(1), 240.0));
        list.set_intent_policy(TabularIntentPolicy::single());
        let output = self.changes.clone();
        list.set_focused_row_callback(move |row| output.borrow_mut().push(row));
        let scroll = list.take_body_scroll_area();
        let body = list.create_body_widget();
        let list = cx.tree.add_child(column, Box::new(list), None, 0);
        cx.tree.set_flex(list, crate::core::layout::FlexParams::fixed(100.0));
        let scroll = cx.tree.add_child(list, Box::new(scroll), None, 0);
        let body = cx.tree.add_child(scroll, Box::new(body), None, 0);
        cx.tree.node_mut(scroll).unwrap().widget.as_any_mut()
            .downcast_mut::<ScrollArea>().unwrap().wire_content(body);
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
    let mut f = BrowserInputOrderFixture::new();
    f.router.handle_engine_action(&mut f.tree, crate::runtime::actions::ActionId::RELEASE_CAPTURE,
        Some(f.root), f.domains.primary_state_mut(), &mut f.text, None);
    f.domains = InteractionDomains::with_ui_interaction_policy(policy);
    let nodes = Rc::new(Cell::new(None));
    let changes = Rc::new(RefCell::new(Vec::new()));
    let residual = Rc::new(Cell::new(0));
    f.app.push_screen(Box::new(RowScreen {
        host: ScreenHost::new(), nodes: nodes.clone(), changes: changes.clone(), residual: residual.clone(),
    }));
    f.app.rebuild_active_view(&mut f.tree);
    f.ticker.begin_frame();
    {
        let _layout = LayoutAuthorityGuard::enter();
        layout_tree(&mut f.tree, f.root, Constraints::tight(Size::new(320.0, 160.0)),
            &Theme::default(), &mut f.text, None);
    }
    (f, nodes.get().unwrap(), changes, residual)
}

fn row(f: &BrowserInputOrderFixture, node: NodeId) -> Option<RowId> {
    f.tree.node(node).unwrap().widget.as_any().downcast_ref::<ListView<Rows>>().unwrap().focused_row()
}

fn click_row(f: &mut BrowserInputOrderFixture, node: NodeId) {
    let rect = f.tree.get_absolute_paint_rect(node).unwrap();
    let point = Point::new(rect.x + 40.0, rect.y + 36.0);
    for event in [
        FusedInputEvent::PointerDown { window_id: WindowId::PRIMARY, time: Instant::now(),
            pos: point, device: PointerDevice::Mouse, button: PointerButton::Primary, click_count: 1 },
        FusedInputEvent::PointerUp { window_id: WindowId::PRIMARY, time: Instant::now(),
            pos: point, device: PointerDevice::Mouse, button: PointerButton::Primary },
    ] {
        f.router.route_input_event(&mut f.tree, event, Some(f.app.active_input_root_node()),
            &mut f.text, None, f.domains.primary_state_mut(), &mut f.app.context.registry.binding_registry);
    }
    assert_eq!(row(f, node), Some(RowId::from_raw(11)));
}

fn escape(f: &mut BrowserInputOrderFixture, modifiers: Modifiers, repeat: bool) {
    dispatch_physical_raw(&mut f.app, &mut f.tree, &mut f.router, f.domains.primary_state_mut(),
        &mut f.fusion, &mut f.text,
        physical_raw_key(KeyCode::Escape, PhysicalKeyCode::Escape, modifiers, repeat, None));
}

#[test]
fn hal328_residual_list_escape_uses_original_app_intake_and_callback_once() {
    let (mut f, nodes, changes, residual) = fixture(UiInteractionPolicy::NavigationAndCapture);
    click_row(&mut f, nodes[0]);
    let focused = f.domains.primary_state().focus_manager.focused();
    let mut retained = RetainedSceneTestHarness::new();
    retained.frame_with_appearance(
        &mut f.tree, f.root, Constraints::tight(Size::new(320.0, 160.0)),
        &Theme::default(), &mut f.text, &crate::core::icons::builtin_registry(),
        &f.domains, WindowId::PRIMARY,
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
    assert_eq!(residual.get(), 1, "no row state retains the Screen/App residual path");
    click_row(&mut f, nodes[0]);
    assert_eq!(changes.borrow().last(), Some(&Some(RowId::from_raw(11))));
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
    f.domains.primary_state_mut().pointer_capture_manager
        .request_capture(PointerId::MOUSE, owner).unwrap();
    escape(&mut f, Modifiers::default(), false);
    assert!(f.domains.primary_state().pointer_capture_manager.active_pointers().is_empty());
    assert_eq!(row(&f, nodes[0]), Some(RowId::from_raw(11)));
    // A genuine captured editor keeps first priority and remains the focus owner.
    let combo = f.tree.widget_id_for_node(nodes[1]).unwrap();
    f.router.request_focus_for_widget(&mut f.tree, combo, f.domains.primary_state_mut());
    f.router.handle_engine_action(&mut f.tree, crate::runtime::actions::ActionId::ENTER_WIDGET,
        Some(f.root), f.domains.primary_state_mut(), &mut f.text, None);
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
    let foreign = f.tree.add_child(f.root, Box::new(crate::widgets::button::Button::with_text("Other root")), None, 0);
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
    escape(&mut f, Modifiers { shift: true, ..Modifiers::default() }, false);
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
