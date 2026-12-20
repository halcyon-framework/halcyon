use super::*;
use crate::core::{
    composition::{mount, widget},
    scene::SceneNode,
    widget_tree::WidgetHandle,
};

#[path = "../../../examples/availability_support/discrete_activation.rs"]
mod discrete_activation;
use discrete_activation::{ActivationCounter, CounterObservation};

fn counter(f: &mut Fixture, value: u64) -> WidgetHandle<ActivationCounter> {
    mount(&mut f.tree, f.root, widget(ActivationCounter::new(value, true)).capture()).expect("ordinary external counter mount")
}

fn observation(f: &Fixture, handle: &WidgetHandle<ActivationCounter>) -> CounterObservation {
    f.tree.read_widget(handle, ActivationCounter::observation).unwrap()
}

fn button_at(f: &mut Fixture, position: Point, button: PointerButton, state: RawButtonState) {
    f.input_time += Duration::from_secs(1);
    f.raw(RawInputEvent::PointerButton {
        window_id: WindowId::PRIMARY,
        time: f.input_time,
        device: PointerDevice::Mouse,
        button,
        state,
        position,
    });
    f.drain();
}

fn move_to(f: &mut Fixture, from: Point, to: Point) {
    f.input_time += Duration::from_millis(16);
    f.raw(RawInputEvent::PointerMoved {
        window_id: WindowId::PRIMARY,
        time:      f.input_time,
        device:    PointerDevice::Mouse,
        position:  to,
        delta:     (to.x - from.x, to.y - from.y),
    });
    f.fusion.flush_with_gesture_sessions(&mut f.deferred);
    f.drain();
}

fn assert_surface(f: &Fixture, handle: &WidgetHandle<ActivationCounter>) {
    let node = f.tree.resolve_widget(handle).unwrap();
    let expected = f.tree.read_widget(handle, ActivationCounter::surface_color).unwrap();
    let fragment = f.retained.local_fragment(f.owner(node)).unwrap();
    let mut found = false;
    visit(&fragment, &mut |node| {
        if let SceneNode::Rect(rect) = node {
            found |= rect.z_index == 0 && rect.color == expected.into();
        }
    });
    assert!(found, "actual retained surface must consume the common activation facts");
}

#[test]
fn hal425b_public_discrete_pointer_lifetime_and_availability() {
    let mut f = Fixture::new(UiInteractionPolicy::NavigationAndCapture, false);
    let first = counter(&mut f, 0);
    let second = counter(&mut f, 10);
    let first_node = f.tree.resolve_widget(&first).unwrap();
    let second_node = f.tree.resolve_widget(&second).unwrap();
    let first_owner = f.owner(first_node);
    let second_owner = f.owner(second_node);
    f.frame();
    f.frame();
    let first_rect = f.tree.get_absolute_paint_rect(first_node).unwrap();
    let first_pos = first_rect.center();
    let outside = f.tree.get_absolute_paint_rect(second_node).unwrap().center();
    let second_mount = f.tree.concrete_mount(second_owner).unwrap();
    let layout_epochs = [f.tree.node(first_node).unwrap().layout_epoch, f.tree.node(second_node).unwrap().layout_epoch];
    assert_surface(&f, &first);
    assert_eq!(f.tree.hit_test(first_pos.x, first_pos.y).unwrap().widget_id, first_owner);

    button_at(&mut f, first_pos, PointerButton::Primary, RawButtonState::Pressed);
    assert_eq!(observation(&f, &first).pointer, Some(PointerId::MOUSE));
    assert!(observation(&f, &first).pointer_eligible);
    assert_eq!(observation(&f, &first).count, 0);
    assert_eq!(f.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), Some(first_owner));
    f.frame();
    assert_surface(&f, &first);
    move_to(&mut f, first_pos, outside);
    assert_eq!(observation(&f, &first).pointer, Some(PointerId::MOUSE));
    assert!(!observation(&f, &first).pointer_eligible);
    f.frame();
    assert_surface(&f, &first);
    move_to(&mut f, outside, first_pos);
    // A repeated physical Down delivered to the owned target cannot rearm
    // the already disarmed lifetime.
    button_at(&mut f, first_pos, PointerButton::Primary, RawButtonState::Pressed);
    assert!(!observation(&f, &first).pointer_eligible);
    assert_eq!(observation(&f, &first).pointer, Some(PointerId::MOUSE));
    button_at(&mut f, first_pos, PointerButton::Primary, RawButtonState::Released);
    assert_eq!(observation(&f, &first).count, 0);
    assert!(observation(&f, &first).pointer.is_none());
    button_at(&mut f, first_pos, PointerButton::Primary, RawButtonState::Released);
    button_at(&mut f, first_pos, PointerButton::Secondary, RawButtonState::Released);
    assert_eq!(observation(&f, &first).count, 0);

    button_at(&mut f, first_pos, PointerButton::Primary, RawButtonState::Pressed);
    button_at(&mut f, first_pos, PointerButton::Primary, RawButtonState::Released);
    assert_eq!(observation(&f, &first).count, 1);
    f.frame();
    assert_surface(&f, &first);

    // Active availability cancellation uses the actual old captured owner and
    // parks the original Up across the deferred cut.
    button_at(&mut f, first_pos, PointerButton::Primary, RawButtonState::Pressed);
    f.frame();
    let peer = f.retained.local_fragment(f.owner(f.peer)).unwrap();
    let root = f.retained.local_fragment(f.owner(f.root)).unwrap();
    f.tree.request_widget_enabled_handle(&first, false).unwrap();
    assert!(observation(&f, &first).enabled);
    button_at(&mut f, first_pos, PointerButton::Primary, RawButtonState::Released);
    assert!(!f.deferred.is_empty());
    let original = f.deferred.clone();
    assert_eq!(f.settle(), [first_owner]);
    let retired = observation(&f, &first);
    assert!(!retired.enabled && retired.pointer.is_none() && !retired.pointer_eligible);
    assert_eq!(retired.last_retired_enabled, Some(true));
    assert_eq!(retired.count, 1);
    assert!(f.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE).is_none());
    assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(second_owner));
    f.frame();
    assert_surface(&f, &first);
    assert!(Arc::ptr_eq(&peer, &f.retained.local_fragment(f.owner(f.peer)).unwrap()));
    assert!(Arc::ptr_eq(&root, &f.retained.local_fragment(f.owner(f.root)).unwrap()));
    assert_eq!([f.tree.node(first_node).unwrap().layout_epoch, f.tree.node(second_node).unwrap().layout_epoch], layout_epochs);
    assert_eq!(f.tree.concrete_mount(second_owner).unwrap(), second_mount);
    assert_eq!(observation(&f, &second).count, 10);
    assert_eq!(f.deferred.len(), original.len());
    for (parked, original) in f.deferred.iter().zip(&original) {
        assert!(std::ptr::eq(parked.event(), original.event()));
    }

    f.tree.request_widget_enabled_handle(&first, true).unwrap();
    assert_eq!(f.settle(), [first_owner]);
    f.drain();
    assert_eq!(observation(&f, &first).count, 1, "late release after re-enable is inert");
    button_at(&mut f, first_pos, PointerButton::Primary, RawButtonState::Pressed);
    button_at(&mut f, first_pos, PointerButton::Primary, RawButtonState::Released);
    assert_eq!(observation(&f, &first).count, 2);

    // Exit-disarmed, still-owned presses are also retired at disable without
    // rearming the old lifetime or disturbing the other counter.
    button_at(&mut f, first_pos, PointerButton::Primary, RawButtonState::Pressed);
    move_to(&mut f, first_pos, outside);
    assert_eq!(observation(&f, &first).pointer, Some(PointerId::MOUSE));
    assert!(!observation(&f, &first).pointer_eligible);
    f.tree.request_widget_enabled_handle(&first, false).unwrap();
    assert_eq!(f.settle(), [first_owner]);
    assert!(observation(&f, &first).pointer.is_none());
    f.tree.request_widget_enabled_handle(&first, true).unwrap();
    assert_eq!(f.settle(), [first_owner]);
    button_at(&mut f, first_pos, PointerButton::Primary, RawButtonState::Released);
    assert_eq!(observation(&f, &first).count, 2);
    assert_eq!(observation(&f, &second).count, 10);
}

#[test]
fn hal425b_public_counter_foreign_phases_do_not_activate() {
    let mut f = Fixture::new(UiInteractionPolicy::NavigationAndCapture, false);
    let parent = counter(&mut f, 0);
    let parent_node = f.tree.resolve_widget(&parent).unwrap();
    let calls = Rc::new(Cell::new(0));
    let sink = calls.clone();
    let child = mount(&mut f.tree, parent_node, widget(Button::with_text("Child").on_click(move || sink.set(sink.get() + 1))).capture()).unwrap();
    let child_node = f.tree.resolve_widget(&child).unwrap();
    let child_owner = f.owner(child_node);
    f.frame();
    let position = f.tree.get_absolute_paint_rect(child_node).unwrap().center();
    assert_eq!(f.tree.hit_test(position.x, position.y).unwrap().widget_id, child_owner);
    button_at(&mut f, position, PointerButton::Primary, RawButtonState::Pressed);
    assert_eq!(f.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), Some(child_owner));
    assert!(observation(&f, &parent).pointer.is_none());
    button_at(&mut f, position, PointerButton::Primary, RawButtonState::Released);
    assert_eq!(calls.get(), 1);

    // A disabled child declines Target; the enclosing external control also
    // declines the actual Bubble route.
    f.tree.request_widget_enabled_handle(&child, false).unwrap();
    assert_eq!(f.settle(), [child_owner]);
    button_at(&mut f, position, PointerButton::Primary, RawButtonState::Pressed);
    assert!(f.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE).is_none());
    assert!(observation(&f, &parent).pointer.is_none());
    button_at(&mut f, position, PointerButton::Primary, RawButtonState::Released);
    assert_eq!(calls.get(), 1);
    assert_eq!(observation(&f, &parent).count, 0);
}
