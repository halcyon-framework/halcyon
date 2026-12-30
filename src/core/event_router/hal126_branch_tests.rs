use super::*;
use crate::{
    core::{
        app::{EngineTicker, compute_absolute_paint_rects, compute_absolute_positions, layout_tree},
        event::{KeyboardAuthorityMode, PhysicalKeyCode, WindowId},
        layout::{Constraints, LayoutResult},
        math::{Point, Size},
        rect_authority::LayoutAuthorityGuard,
        theme::Theme,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::{actions::ActionId, binding_registry::BindingRegistry},
    utils::id::WidgetInternalId,
    widgets::{flex::Flex, text_field::TextField},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Instant,
};

struct Branch {
    id:      WidgetInternalId,
    visible: Rc<Cell<bool>>,
}

impl WidgetDowncast for Branch {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Branch {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn focus_branch_visible(&self) -> bool {
        self.visible.get()
    }
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        let mut y = 0.0;
        for &child in children {
            let size = cx.layout_child(child, Constraints::new(0.0, constraints.max_width, 0.0, 40.0));
            cx.set_child_rect(child, RectF::new(0.0, y, size.width, size.height));
            y += size.height;
        }
        LayoutResult::fit(constraints.constrain(Size::new(constraints.max_width, y)))
    }
    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}
}

struct Probe {
    id:     WidgetInternalId,
    events: Rc<RefCell<Vec<&'static str>>>,
}

impl WidgetDowncast for Probe {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Probe {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn focusable(&self) -> bool {
        true
    }
    fn capture_eligible(&self) -> bool {
        true
    }
    fn layout(&mut self, _: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(constraints.constrain(Size::new(100.0, 26.0)))
    }
    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}
    fn on_focus(&mut self, _: &mut EventContext) {
        self.events.borrow_mut().push("focus");
    }
    fn on_blur(&mut self, _: &mut EventContext) {
        self.events.borrow_mut().push("blur");
    }
    fn on_capture_enter(&mut self, _: &mut EventContext) {
        self.events.borrow_mut().push("capture");
    }
    fn on_capture_leave(&mut self, cx: &mut EventContext) {
        assert!(cx.text_engine().measure("retirement", 13.0).0 > 0.0);
        self.events.borrow_mut().push("leave");
    }
    fn handle_event(&mut self, _: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if matches!(event, Event::Key(_)) && phase == EventPhase::Target {
            self.events.borrow_mut().push("key");
        }
        false
    }
}

struct Fixture {
    tree:        WidgetTree,
    root:        NodeId,
    inner:       NodeId,
    hidden:      NodeId,
    peer:        NodeId,
    visible:     Rc<Cell<bool>>,
    events:      Rc<RefCell<Vec<&'static str>>>,
    peer_events: Rc<RefCell<Vec<&'static str>>>,
    state:       InteractionDomainState,
    router:      EventRouter,
    text:        FontManagerTextEngine,
}

impl Fixture {
    fn new() -> Self {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let visible = Rc::new(Cell::new(false));
        let branch = tree.add_child(
            root,
            Box::new(Branch {
                id:      WidgetInternalId::new(),
                visible: visible.clone(),
            }),
            None,
            0,
        );
        let inner = tree.add_child(branch, Box::new(Flex::column()), None, 0);
        let events = Rc::new(RefCell::new(Vec::new()));
        let hidden = tree.add_child(
            inner,
            Box::new(Probe {
                id:     WidgetInternalId::new(),
                events: events.clone(),
            }),
            None,
            0,
        );
        let peer_events = Rc::new(RefCell::new(Vec::new()));
        let peer = tree.add_child(
            root,
            Box::new(Probe {
                id:     WidgetInternalId::new(),
                events: peer_events.clone(),
            }),
            None,
            0,
        );
        {
            // Deliberately nonempty hidden geometry and an offscreen eligible
            // sibling distinguish structural admission from viewport entry.
            let _layout = LayoutAuthorityGuard::enter();
            tree.set_rect(root, RectF::new(0.0, 0.0, 640.0, 480.0));
            for node in [branch, inner, hidden] {
                tree.set_rect(node, RectF::new(0.0, 0.0, 100.0, 26.0));
            }
            tree.set_rect(peer, RectF::new(0.0, 5000.0, 100.0, 26.0));
            compute_absolute_positions(&mut tree, root, Point::zero());
            compute_absolute_paint_rects(&mut tree, root, Point::zero());
            tree.compute_viewports(root);
        }
        Self {
            tree,
            root,
            inner,
            hidden,
            peer,
            visible,
            events,
            peer_events,
            state: InteractionDomainState::new(),
            router: EventRouter::new(),
            text: FontManagerTextEngine::new(),
        }
    }
    fn owner(&self, node: NodeId) -> TreeWidgetId {
        self.tree.node(node).unwrap().id
    }
    fn capture(&mut self) {
        self.visible.set(true);
        let owner = self.owner(self.hidden);
        self.router
            .request_focus_with_text_engine(&mut self.tree, owner, &mut self.state, Some(&mut self.text));
        assert!(
            self.router
                .handle_engine_action(&mut self.tree, ActionId::ENTER_WIDGET, Some(self.root), &mut self.state, &mut self.text, None)
        );
        assert_eq!(self.state.keyboard_mode, KeyboardAuthorityMode::Capture);
        self.events.borrow_mut().clear();
    }
}

#[test]
fn hal126_branch_prunes_hidden_ancestry_in_order_viewport_direction_and_requests() {
    let mut f = Fixture::new();
    let hidden = f.owner(f.hidden);
    let peer = f.owner(f.peer);
    let viewport = RectF::new(0.0, 0.0, 640.0, 480.0);
    f.state.focus_manager.rebuild_focus_chain(&f.tree, f.root);
    assert_eq!(f.state.focus_manager.focus_chain(), &[peer]);
    assert_eq!(f.state.focus_manager.tab_next(), Some(peer));
    assert_eq!(f.state.focus_manager.tab_prev(), Some(peer));
    assert_eq!(f.state.focus_manager.first_visible_focusable(&f.tree, f.inner, viewport, false), None);
    assert_eq!(f.state.focus_manager.first_visible_focusable(&f.tree, f.inner, viewport, true), None);
    assert!(!f.state.focus_manager.is_widget_visible_in_viewport(&f.tree, hidden, f.inner, viewport));
    assert_eq!(first_focusable_in_subtree(&f.tree, f.inner, true), None);
    assert_eq!(first_focusable_in_subtree(&f.tree, f.inner, false), None);
    let mut rects = Vec::new();
    collect_focusable_descendants_with_rect(&f.tree, f.inner, &mut rects);
    assert!(rects.is_empty());
    f.state.focus_manager.push_scope(f.inner);
    f.state.focus_manager.rebuild_focus_chain(&f.tree, f.root);
    assert!(f.state.focus_manager.focus_chain().is_empty(), "a scope root cannot escape a hidden ancestor");
    f.state.focus_manager.pop_scope();
    f.router.request_focus_with_text_engine(&mut f.tree, peer, &mut f.state, Some(&mut f.text));
    f.router.request_focus_with_text_engine(&mut f.tree, hidden, &mut f.state, Some(&mut f.text));
    assert_eq!(f.state.focus_manager.focused(), Some(peer));
    assert!(f.events.borrow().is_empty());
    assert_eq!(&*f.peer_events.borrow(), &["focus"]);
    f.router.clear_focus_with_text_engine(&mut f.tree, &mut f.state, Some(&mut f.text));
    f.state.focus_manager.remember_focus(hidden);
    f.router.try_restore_focus(&mut f.tree, &mut f.state);
    assert_eq!(f.state.focus_manager.focused(), None);
    assert!(!f.state.focus_manager.has_remembered_focus());
    assert!(!f.router.navigate_directional(&mut f.tree, f.inner, Direction::Down, &mut f.state));
    assert!(f.events.borrow().is_empty());
}

#[test]
fn hal126_branch_frame_retires_capture_then_blur_once_without_resurrection() {
    let mut f = Fixture::new();
    f.capture();
    let owner = f.owner(f.hidden);
    f.visible.set(false);
    f.state.focus_manager.rebuild_focus_chain(&f.tree, f.root);
    assert_eq!(f.state.focus_manager.focused(), Some(owner), "chain construction leaves lifecycle retirement to the router");
    f.router
        .ensure_focus_within_active_scope_with_text_engine(&mut f.tree, &mut f.state, Some(&mut f.text));
    assert_eq!(&*f.events.borrow(), &["leave", "blur"]);
    assert_eq!(f.state.keyboard_mode, KeyboardAuthorityMode::Navigation);
    assert_eq!(f.state.focus_manager.focused(), None);
    assert!(f.peer_events.borrow().is_empty());
    f.router
        .ensure_focus_within_active_scope_with_text_engine(&mut f.tree, &mut f.state, Some(&mut f.text));
    f.visible.set(true);
    f.state.focus_manager.rebuild_focus_chain(&f.tree, f.root);
    assert!(f.state.focus_manager.focus_chain().contains(&owner));
    assert_eq!(f.state.focus_manager.focused(), None);
    assert_eq!(&*f.events.borrow(), &["leave", "blur"]);
    assert_eq!(f.owner(f.hidden), owner);
}

#[test]
fn hal126_branch_routed_key_retires_before_hidden_delivery() {
    let mut f = Fixture::new();
    f.capture();
    f.visible.set(false);
    f.router.route_input_event(
        &mut f.tree,
        FusedInputEvent::KeyDown {
            window_id:    WindowId::PRIMARY,
            time:         Instant::now(),
            key_code:     KeyCode::Right,
            physical_key: PhysicalKeyCode::Unknown,
            reservation:  None,
            modifiers:    Modifiers::default(),
            repeat:       false,
        },
        Some(f.inner),
        &mut f.text,
        None,
        &mut f.state,
        &mut BindingRegistry::new(),
    );
    assert_eq!(&*f.events.borrow(), &["leave", "blur"]);
    assert_eq!(f.state.focus_manager.focused(), None);
    assert!(f.peer_events.borrow().is_empty());
}

#[test]
fn hal126_branch_actual_text_field_keeps_its_partial_document_and_mount() {
    let mut f = Fixture::new();
    let field = f
        .tree
        .add_child(f.inner, Box::new(TextField::new().with_text("4e").with_text_align(crate::core::paragraph::TextAlign::Right)), None, 0);
    let owner = f.owner(field);
    let handle = f.tree.widget_handle::<TextField>(field).unwrap();
    let causes = Rc::new(RefCell::new(Vec::new()));
    let sink = causes.clone();
    f.tree
        .update_widget(&handle, |field, _| field.set_on_cancel_with_cause(move |cause| sink.borrow_mut().push(cause)))
        .unwrap();
    f.visible.set(true);
    let mut ticker = EngineTicker::new(web_time::Instant::now());
    ticker.begin_frame();
    {
        let _layout = LayoutAuthorityGuard::enter();
        layout_tree(&mut f.tree, f.root, Constraints::tight(Size::new(640.0, 480.0)), &Theme::dark(), &mut f.text, None);
    }
    f.router.request_focus_with_text_engine(&mut f.tree, owner, &mut f.state, Some(&mut f.text));
    assert!(
        f.router
            .handle_engine_action(&mut f.tree, ActionId::ENTER_WIDGET, Some(f.root), &mut f.state, &mut f.text, None)
    );
    let before = f
        .tree
        .read_widget(&handle, |field| (field.text().to_owned(), field.selection().anchor, field.selection().head))
        .unwrap();
    f.visible.set(false);
    f.router
        .ensure_focus_within_active_scope_with_text_engine(&mut f.tree, &mut f.state, Some(&mut f.text));
    assert_eq!(f.state.focus_manager.focused(), None);
    assert_eq!(*causes.borrow(), [crate::widgets::text_field::TextFieldCancelCause::CaptureLeave]);
    f.visible.set(true);
    f.state.focus_manager.rebuild_focus_chain(&f.tree, f.root);
    assert!(f.state.focus_manager.focus_chain().contains(&owner));
    assert_eq!(f.tree.widget_id_for_node(field), Some(owner));
    assert_eq!(
        f.tree
            .read_widget(&handle, |field| (field.text().to_owned(), field.selection().anchor, field.selection().head))
            .unwrap(),
        before
    );
    assert_eq!(f.state.keyboard_mode, KeyboardAuthorityMode::Navigation);
}
