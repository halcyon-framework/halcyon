use crate::{
    core::{
        event::{Event, EventPhase, KeyboardAuthorityMode, Modifiers, PointerButton, PointerEvent, PointerEventKind, PointerId, PointerType},
        layout::Constraints,
        widget::{EventContext, LayoutContext, Widget},
        widget_tree::WidgetTree,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    utils::id::TreeWidgetId,
    widgets::checkbox::Checkbox,
};

fn pointer_event(kind: PointerEventKind) -> Event {
    Event::Pointer(PointerEvent {
        id: PointerId::MOUSE,
        global_pos: (10.0, 10.0),
        local_pos: (10.0, 10.0),
        kind,
        button: Some(PointerButton::Primary),
        modifiers: Modifiers::default(),
        pointer_type: PointerType::Mouse,
    })
}

fn layout_checkbox(checkbox: &mut Checkbox, tree: &mut WidgetTree) {
    let theme = crate::core::theme::Theme::dark();
    let mut text_engine = FontManagerTextEngine::new();
    let mut cx = LayoutContext::new(tree, &mut text_engine, &theme);
    checkbox.layout(
        &mut cx,
        Constraints {
            min_width:  0.0,
            max_width:  100.0,
            min_height: 0.0,
            max_height: 32.0,
        },
        &[],
    );
}

fn event_context(tree: &mut WidgetTree) -> EventContext<'_> {
    EventContext::new(TreeWidgetId::from_raw(1), tree as *mut WidgetTree, 0, std::ptr::null_mut(), None, None, false, false, KeyboardAuthorityMode::Navigation)
}

#[test]
fn checkbox_mounted_primary_down_commits_once_before_release_and_cancel() {
    use crate::{
        core::{
            app::{AppContext, ModalStack, RetainedSceneTestHarness, ScreenContext, ScreenStack},
            event::{CancellationReason, FusedInputEvent, InteractionDomains, PointerDevice, WindowId},
            event_router::EventRouter,
            icon::IconRegistry,
            math::{Point, Size},
            theme::Theme,
        },
        model::form_binder::FormBinder,
        runtime::binding_registry::BindingRegistry,
        widgets::{flex::Flex, label::Label},
    };
    use std::{cell::RefCell, rc::Rc, time::Instant};

    let changes = Rc::new(RefCell::new(Vec::new()));
    let observed = changes.clone();
    let mut binder = FormBinder::new();
    let mut control = Checkbox::new()
        .with_label("Press target")
        .on_toggle_changed(move |value| observed.borrow_mut().push(value));
    control.set_binding("checked", binder.writer());
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let node = tree.add_child(root, Box::new(control), None, 0);
    let peer = tree.add_child(root, Box::new(Label::new("Peer")), None, 0);
    let owner = tree.node(node).unwrap().id;
    let peer_id = tree.node(peer).unwrap().id;
    let theme = Theme::dark();
    let mut text = FontManagerTextEngine::new();
    let mut retained = RetainedSceneTestHarness::new();
    let mut domains = InteractionDomains::new();
    let mut router = EventRouter::new();
    let mut bindings = BindingRegistry::new();
    retained.frame(&mut tree, root, Constraints::tight(Size::new(240.0, 100.0)), &theme, &mut text, &IconRegistry::new(&[]));
    let bounds = tree.get_absolute_paint_rect(node).unwrap();
    let inside = Point::new(bounds.x + 2.0, bounds.y + bounds.height * 0.5);
    let outside = Point::new(bounds.right() + 10.0, inside.y);
    let mut app = AppContext::new(theme);
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let screen = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
    let take = |binder: &mut FormBinder| {
        let mut result = None;
        binder.bind(&screen, |values| result = values.bool("checked").take());
        result
    };
    macro_rules! pointer {
        ($down:expr, $position:expr, $count:expr) => {{
            let event = if $down {
                FusedInputEvent::PointerDown {
                    window_id:   WindowId::PRIMARY,
                    time:        Instant::now(),
                    pos:         $position,
                    device:      PointerDevice::Mouse,
                    button:      PointerButton::Primary,
                    click_count: $count,
                }
            } else {
                FusedInputEvent::PointerUp {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    pos:       $position,
                    device:    PointerDevice::Mouse,
                    button:    PointerButton::Primary,
                }
            };
            router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
        }};
    }
    let value = |tree: &WidgetTree| {
        let checkbox = tree.node(node).unwrap().widget.as_any().downcast_ref::<Checkbox>().unwrap();
        (checkbox.is_checked(), checkbox.state().active, checkbox.check_visual_progress_for_test())
    };
    for (count, checked) in [(1, true), (2, false), (3, true)] {
        let progress = if checked { 1.0 } else { 0.0 };
        pointer!(true, inside, count);
        assert_eq!(value(&tree), (checked, true, progress), "commit and visual must precede Up");
        assert_eq!(changes.borrow().len(), count as usize);
        assert_eq!(take(&mut binder), Some(checked));
        assert_eq!(domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), Some(owner));
        pointer!(true, inside, count);
        assert_eq!(changes.borrow().len(), count as usize, "repeated Down is not another physical press");
        assert_eq!(take(&mut binder), None);
        pointer!(false, if count == 2 { outside } else { inside }, count);
        assert_eq!(value(&tree), (checked, false, progress));
        assert_eq!(changes.borrow().len(), count as usize, "release must not write");
        assert_eq!(take(&mut binder), None);
        assert!(!domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE));
    }
    pointer!(true, inside, 1);
    assert_eq!(value(&tree), (false, true, 0.0));
    assert_eq!(take(&mut binder), Some(false));
    router.cancel_pointer_session_with_tree(&mut tree, PointerId::MOUSE, CancellationReason::SystemCancel, domains.primary_state_mut());
    assert_eq!(value(&tree), (false, false, 0.0));
    assert!(!domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE));
    pointer!(false, inside, 1);
    assert_eq!(changes.borrow().len(), 4);
    assert_eq!(take(&mut binder), None);
    pointer!(true, inside, 1);
    assert_eq!(value(&tree), (true, true, 1.0), "cancelled press must not suppress the next one");
    assert_eq!(take(&mut binder), Some(true));
    router.request_focus_for_widget(&mut tree, peer_id, domains.primary_state_mut());
    assert_eq!(value(&tree), (true, false, 1.0));
    pointer!(false, outside, 1);
    assert_eq!(*changes.borrow(), [true, false, true, false, true]);
    assert_eq!(take(&mut binder), None);
    assert_eq!(tree.node(peer).unwrap().id, peer_id);
    assert_eq!(tree.get_absolute_paint_rect(node), Some(bounds));
}

#[test]
fn checkbox_widget_pen_commit_survives_cancel_and_raw_touch_is_inert() {
    use std::{cell::RefCell, rc::Rc};
    let changes = Rc::new(RefCell::new(Vec::new()));
    let observed = changes.clone();
    let mut checkbox = Checkbox::new().on_toggle_changed(move |value| observed.borrow_mut().push(value));
    let mut tree = WidgetTree::new();
    layout_checkbox(&mut checkbox, &mut tree);
    let Event::Pointer(mut pointer) = pointer_event(PointerEventKind::Down) else {
        unreachable!()
    };
    let mut cx = event_context(&mut tree);
    pointer.pointer_type = PointerType::Touch;
    assert!(!Widget::handle_event(&mut checkbox, &mut cx, &Event::Pointer(pointer.clone()), EventPhase::Target));
    assert!(changes.borrow().is_empty());
    pointer.id = PointerId(27);
    pointer.pointer_type = PointerType::Pen;
    pointer.button = Some(PointerButton::Secondary);
    assert!(!Widget::handle_event(&mut checkbox, &mut cx, &Event::Pointer(pointer.clone()), EventPhase::Target));
    pointer.button = Some(PointerButton::Primary);
    assert!(Widget::handle_event(&mut checkbox, &mut cx, &Event::Pointer(pointer.clone()), EventPhase::Target));
    assert!(checkbox.is_checked() && checkbox.state().active);
    assert_eq!(checkbox.check_visual_progress_for_test(), 1.0);
    assert_eq!(*changes.borrow(), [true]);
    assert!(Widget::handle_event(&mut checkbox, &mut cx, &Event::Pointer(pointer.clone()), EventPhase::Target));
    Widget::on_pointer_capture_cancel(&mut checkbox, &mut cx, pointer.id, crate::core::event::CancellationReason::SystemCancel);
    assert!(checkbox.is_checked() && !checkbox.state().active);
    assert_eq!(*changes.borrow(), [true]);
    pointer.kind = PointerEventKind::Up;
    assert!(!Widget::handle_event(&mut checkbox, &mut cx, &Event::Pointer(pointer.clone()), EventPhase::Target));
    pointer.kind = PointerEventKind::DoubleClick;
    assert!(Widget::handle_event(&mut checkbox, &mut cx, &Event::Pointer(pointer.clone()), EventPhase::Target));
    assert!(!checkbox.is_checked() && checkbox.state().active, "the next non-MOUSE Pen press must be admitted");
    pointer.kind = PointerEventKind::Up;
    pointer.local_pos = (-1.0, -1.0);
    assert!(Widget::handle_event(&mut checkbox, &mut cx, &Event::Pointer(pointer), EventPhase::Target));
    assert!(!checkbox.is_checked() && !checkbox.state().active);
    assert_eq!(*changes.borrow(), [true, false]);
}

#[test]
fn checkbox_pointer_down_commits_checked_target() {
    let mut checkbox = Checkbox::new();
    let mut tree = WidgetTree::new();
    layout_checkbox(&mut checkbox, &mut tree);

    let mut cx = event_context(&mut tree);
    assert!(Widget::handle_event(&mut checkbox, &mut cx, &pointer_event(PointerEventKind::Down), EventPhase::Target,));

    assert!(checkbox.is_checked());
    assert_eq!(checkbox.check_visual_progress_for_test(), 1.0);
}

#[test]
fn checkbox_pointer_down_commits_unchecked_target() {
    let mut checkbox = Checkbox::checked(true);
    let mut tree = WidgetTree::new();
    layout_checkbox(&mut checkbox, &mut tree);

    let mut cx = event_context(&mut tree);
    assert!(Widget::handle_event(&mut checkbox, &mut cx, &pointer_event(PointerEventKind::Down), EventPhase::Target,));

    assert!(!checkbox.is_checked());
    assert_eq!(checkbox.check_visual_progress_for_test(), 0.0);
}

#[test]
fn checkbox_pointer_up_preserves_committed_visual() {
    let mut checkbox = Checkbox::new();
    let mut tree = WidgetTree::new();
    layout_checkbox(&mut checkbox, &mut tree);

    {
        let mut cx = event_context(&mut tree);
        assert!(Widget::handle_event(&mut checkbox, &mut cx, &pointer_event(PointerEventKind::Down), EventPhase::Target,));
    }

    let mut cx = event_context(&mut tree);
    assert!(Widget::handle_event(&mut checkbox, &mut cx, &pointer_event(PointerEventKind::Up), EventPhase::Target,));

    assert!(checkbox.is_checked());
    assert_eq!(checkbox.check_visual_progress_for_test(), 1.0);
}

#[test]
fn checkbox_hover_visual_stays_pinned_during_active_press() {
    let mut checkbox = Checkbox::new();
    let mut tree = WidgetTree::new();
    layout_checkbox(&mut checkbox, &mut tree);

    {
        let mut cx = event_context(&mut tree);
        Widget::on_hover_enter(&mut checkbox, &mut cx);
    }
    assert_eq!(checkbox.hover_visual_progress_for_test(), 1.0);

    {
        let mut cx = event_context(&mut tree);
        assert!(Widget::handle_event(&mut checkbox, &mut cx, &pointer_event(PointerEventKind::Down), EventPhase::Target,));
    }

    let mut cx = event_context(&mut tree);
    Widget::on_hover_leave(&mut checkbox, &mut cx);

    assert!(checkbox.is_checked());
    assert_eq!(checkbox.hover_visual_progress_for_test(), 1.0);
    assert_eq!(checkbox.check_visual_progress_for_test(), 1.0);
}

#[test]
fn checkbox_pointer_up_outside_preserves_committed_value() {
    let mut checkbox = Checkbox::new();
    let mut tree = WidgetTree::new();
    layout_checkbox(&mut checkbox, &mut tree);

    {
        let mut cx = event_context(&mut tree);
        assert!(Widget::handle_event(&mut checkbox, &mut cx, &pointer_event(PointerEventKind::Down), EventPhase::Target,));
    }
    assert_eq!(checkbox.check_visual_progress_for_test(), 1.0);

    let mut up_outside = pointer_event(PointerEventKind::Up);
    if let Event::Pointer(pointer) = &mut up_outside {
        pointer.local_pos = (40.0, 10.0);
    }

    let mut cx = event_context(&mut tree);
    assert!(Widget::handle_event(&mut checkbox, &mut cx, &up_outside, EventPhase::Target,));

    assert!(checkbox.is_checked());
    assert!(!checkbox.state().active);
    assert_eq!(checkbox.check_visual_progress_for_test(), 1.0);
}
