use super::*;
use crate::{
    core::{
        composition::{mount, widget},
        event::{QualifiedTouchMotion, TouchPhase, TouchPressIdentity},
        layout::LayoutResult,
        paint::TrackDisplayStyle,
        scene::SceneNode,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast, WidgetEnabledState},
        widget_tree::{WidgetAccessError, WidgetAvailabilityError, WidgetAvailabilityRequestError, WidgetHandle},
    },
    utils::id::WidgetInternalId,
    widgets::slider::Slider,
};

// The same production-public implementation is compiled in the independent
// components package and used by its ordinary App example.
#[path = "../../../examples/availability_support/availability_drag.rs"]
mod availability_drag;
use availability_drag::{AvailabilityDrag, DragObservation};

fn mount_drag(f: &mut Fixture, value: f32, enabled: bool) -> WidgetHandle<AvailabilityDrag> {
    mount(&mut f.tree, f.root, widget(AvailabilityDrag::new(value, enabled)).capture()).expect("ordinary drag mount")
}

fn observation(f: &Fixture, handle: &WidgetHandle<AvailabilityDrag>) -> DragObservation {
    f.tree.read_widget(handle, AvailabilityDrag::observation).unwrap()
}

fn center(f: &Fixture, node: NodeId) -> Point {
    f.tree.get_absolute_paint_rect(node).unwrap().center()
}

fn queue_button(f: &mut Fixture, position: Point, button: PointerButton, state: RawButtonState) {
    f.input_time += Duration::from_secs(1);
    f.raw(RawInputEvent::PointerButton {
        window_id: WindowId::PRIMARY,
        time: f.input_time,
        device: PointerDevice::Mouse,
        button,
        state,
        position,
    });
}

fn primary_at(f: &mut Fixture, position: Point, state: RawButtonState) {
    queue_button(f, position, PointerButton::Primary, state);
    f.drain();
}

fn queue_motion(f: &mut Fixture, from: Point, to: Point) {
    f.input_time += Duration::from_millis(16);
    f.raw(RawInputEvent::PointerMoved {
        window_id: WindowId::PRIMARY,
        time:      f.input_time,
        device:    PointerDevice::Mouse,
        position:  to,
        delta:     (to.x - from.x, to.y - from.y),
    });
    f.fusion.flush_with_gesture_sessions(&mut f.deferred);
}

fn motion(f: &mut Fixture, from: Point, to: Point) {
    queue_motion(f, from, to);
    f.drain();
}

fn shifted(point: Point, dx: f32) -> Point {
    Point::new(point.x + dx, point.y)
}

fn assert_original_tail(actual: &[crate::core::event::SessionQualifiedInput], expected: &[crate::core::event::SessionQualifiedInput]) {
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(expected) {
        assert!(std::ptr::eq(actual.event(), expected.event()), "original ordered envelope was replaced");
    }
}

fn assert_drag_paint(f: &Fixture, handle: &WidgetHandle<AvailabilityDrag>) {
    let node = f.tree.resolve_widget(handle).unwrap();
    let color = f.tree.read_widget(handle, AvailabilityDrag::surface_color).unwrap();
    let fragment = f.retained.local_fragment(f.owner(node)).unwrap();
    let mut found = false;
    visit(&fragment, &mut |node| {
        if let SceneNode::Rect(rect) = node {
            found |= rect.z_index == 0 && rect.color == color.into();
        }
    });
    assert!(found, "first retained paint must consume effective enabledness");
}

#[test]
fn hal425a_ordinary_drag_availability_cutoff_and_retained_peers() {
    for policy in [UiInteractionPolicy::NavigationAndCapture, UiInteractionPolicy::PointerDriven] {
        let mut f = Fixture::new(policy, false);
        let first = mount_drag(&mut f, 20.0, true);
        let second = mount_drag(&mut f, 60.0, false);
        let first_node = f.tree.resolve_widget(&first).unwrap();
        let second_node = f.tree.resolve_widget(&second).unwrap();
        let first_owner = f.owner(first_node);
        let second_owner = f.owner(second_node);
        f.frame();
        f.frame();
        assert!(observation(&f, &first).enabled);
        assert!(!observation(&f, &second).enabled);
        assert_drag_paint(&f, &first);
        assert_drag_paint(&f, &second);
        let initial_fragment = f.retained.local_fragment(first_owner).unwrap();
        f.tree.request_widget_enabled_handle(&first, true).unwrap();
        assert!(f.settle().is_empty());
        assert!(!f.frame().scene_built);
        assert!(Arc::ptr_eq(&initial_fragment, &f.retained.local_fragment(first_owner).unwrap()));
        assert_eq!(f.tree.request_widget_read_only(first_node, true), Err(WidgetAvailabilityError::ReadOnlyUnsupported));
        assert_eq!(f.tree.request_widget_enabled(f.peer, false), Err(WidgetAvailabilityError::UnsupportedWidget));
        assert!(!f.tree.has_pending_widget_availability());

        // A disabled original Down never enrolls, even if enabled before Up.
        let second_pos = center(&f, second_node);
        primary_at(&mut f, second_pos, RawButtonState::Pressed);
        assert!(!f.domains.primary_state().gesture_registry.has_candidate_for_widget(second_owner));
        assert!(!observation(&f, &second).tentative);
        f.tree.request_widget_enabled_handle(&second, true).unwrap();
        assert!(!observation(&f, &second).enabled, "request is not publication");
        assert_eq!(f.settle(), [second_owner]);
        let second_end = shifted(second_pos, 16.0);
        motion(&mut f, second_pos, second_end);
        assert!(!f.domains.primary_state().gesture_registry.has_candidate_for_widget(second_owner));
        assert!(f.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE).is_none());
        primary_at(&mut f, second_end, RawButtonState::Released);
        assert_eq!(observation(&f, &second).value, 60.0);
        assert_eq!(observation(&f, &second).completed, 0);

        let first_pos = center(&f, first_node);
        motion(&mut f, second_end, first_pos);
        assert!(observation(&f, &first).hovered);
        primary_at(&mut f, first_pos, RawButtonState::Pressed);
        assert!(observation(&f, &first).tentative);
        assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(first_owner));
        assert!(f.domains.primary_state().gesture_registry.has_candidate_for_widget(first_owner));
        let first_end = shifted(first_pos, 24.0);
        motion(&mut f, first_pos, first_end);
        assert_eq!(f.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), Some(first_owner));
        assert_eq!(observation(&f, &first).preview, Some(44.0));
        assert_eq!(observation(&f, &first).value, 20.0);
        f.frame();

        // One changed owner and the ordinary old/new focus projections. The
        // actual retained peer and layout allocations must stay intact.
        let peer = f.retained.local_fragment(f.owner(f.peer)).unwrap();
        let root = f.retained.local_fragment(f.owner(f.root)).unwrap();
        let rects = [f.tree.get_absolute_paint_rect(first_node), f.tree.get_absolute_paint_rect(second_node)];
        let epochs = [f.tree.node(first_node).unwrap().layout_epoch, f.tree.node(second_node).unwrap().layout_epoch];
        f.tree.request_widget_enabled_handle(&first, false).unwrap();
        assert!(observation(&f, &first).enabled);
        let held_position = shifted(first_end, 8.0);
        queue_motion(&mut f, first_end, held_position);
        let original = f.deferred.clone();
        assert!(!original.is_empty());
        f.drain();
        assert_original_tail(&f.deferred, &original);
        assert_eq!(observation(&f, &first).preview, Some(44.0));
        assert_eq!(f.settle(), [first_owner]);
        let retired = observation(&f, &first);
        assert!(!retired.enabled);
        assert!(!retired.tentative && retired.preview.is_none() && !retired.hovered);
        assert_eq!(retired.last_cancel_enabled, Some(true), "terminal precedes effective publication");
        assert_eq!(retired.cancelled, 1, "gesture and capture terminal cleanup is idempotent");
        assert_eq!(retired.value, 20.0);
        assert!(!f.domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE));
        assert!(!f.domains.primary_state().gesture_registry.has_candidate_for_widget(first_owner));
        assert_eq!(f.domains.primary_state().hovered_widget, None);
        assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(second_owner));
        assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
        assert!(f.frame().scene_built);
        assert_drag_paint(&f, &first);
        assert_eq!([f.tree.get_absolute_paint_rect(first_node), f.tree.get_absolute_paint_rect(second_node)], rects);
        assert_eq!([f.tree.node(first_node).unwrap().layout_epoch, f.tree.node(second_node).unwrap().layout_epoch], epochs);
        assert!(Arc::ptr_eq(&peer, &f.retained.local_fragment(f.owner(f.peer)).unwrap()));
        assert!(Arc::ptr_eq(&root, &f.retained.local_fragment(f.owner(f.root)).unwrap()));

        // Re-enable while the original press is still held; the deferred
        // old motion and subsequent raw Up cannot settle the retired value.
        f.tree.request_widget_enabled_handle(&first, true).unwrap();
        assert_eq!(f.settle(), [first_owner]);
        assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(second_owner));
        f.drain();
        primary_at(&mut f, held_position, RawButtonState::Released);
        assert_eq!(observation(&f, &first).value, 20.0);
        assert_eq!(observation(&f, &first).completed, 0);
        assert!(!f.domains.primary_state().gesture_registry.has_candidate_for_widget(first_owner));
        primary_at(&mut f, first_pos, RawButtonState::Pressed);
        motion(&mut f, first_pos, first_end);
        assert_eq!(f.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), Some(first_owner));
        primary_at(&mut f, first_end, RawButtonState::Released);
        assert_eq!(observation(&f, &first).value, 44.0);
        assert_eq!(observation(&f, &first).completed, 1);
        assert_eq!(observation(&f, &second).value, 60.0);

        // Retire a tentative candidate before it reaches its commit threshold.
        primary_at(&mut f, first_pos, RawButtonState::Pressed);
        assert!(observation(&f, &first).tentative);
        assert!(!f.domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE));
        f.tree.request_widget_enabled_handle(&first, false).unwrap();
        assert_eq!(f.settle(), [first_owner]);
        assert_eq!(observation(&f, &first).cancelled, 2);
        assert_eq!(observation(&f, &first).last_cancel_enabled, Some(true));
        assert!(!observation(&f, &first).tentative);
        assert!(!f.domains.primary_state().gesture_registry.has_candidate_for_widget(first_owner));
        f.tree.request_widget_enabled_handle(&first, true).unwrap();
        assert_eq!(f.settle(), [first_owner]);
        motion(&mut f, first_pos, first_end);
        primary_at(&mut f, first_end, RawButtonState::Released);
        assert_eq!(observation(&f, &first).completed, 1);
        assert_eq!(observation(&f, &first).value, 44.0);

        // The public self request runs in the genuine secondary-press callback.
        // Dispatch completes with the old effective state and holds the exact
        // remaining envelopes until the engine's next settlement.
        queue_button(&mut f, first_pos, PointerButton::Secondary, RawButtonState::Pressed);
        queue_button(&mut f, first_pos, PointerButton::Secondary, RawButtonState::Released);
        let original = f.deferred.clone();
        let down = original
            .iter()
            .position(|input| {
                matches!(
                    input.event(),
                    FusedInputEvent::PointerDown {
                        button: PointerButton::Secondary,
                        ..
                    }
                )
            })
            .unwrap();
        assert!(down + 1 < original.len());
        f.drain();
        let requested = observation(&f, &first);
        assert_eq!(requested.last_self_request, Some(Ok(())));
        assert_eq!(requested.self_request_enabled, Some(true));
        assert!(requested.enabled);
        assert_original_tail(&f.deferred, &original[down + 1..]);
        assert_eq!(f.settle(), [first_owner]);
        f.drain();
        assert!(!observation(&f, &first).enabled);
        assert_eq!(observation(&f, &first).value, 44.0);
        assert_eq!(observation(&f, &first).completed, 1);
        f.frame();
        assert_drag_paint(&f, &first);
        println!("HAL425A {policy:?}: enabled-only mounted external drag, cutoff, old-role cancellation, fresh settlement and retained peers");
    }
}

#[test]
fn hal425a_disabled_declarations_preserve_the_real_track_slider_peer() {
    let mut f = Fixture::new(UiInteractionPolicy::NavigationAndCapture, false);
    let parent = mount_drag(&mut f, 10.0, false);
    let parent_node = f.tree.resolve_widget(&parent).unwrap();
    let parent_owner = f.owner(parent_node);
    let slider = mount(&mut f.tree, parent_node, widget(Slider::new(0.0, 100.0).with_value(42.0).with_display_style(TrackDisplayStyle::Track)).capture())
        .expect("real ordinary Track Slider child");
    let slider_node = f.tree.resolve_widget(&slider).unwrap();
    let slider_owner = f.owner(slider_node);
    f.frame();
    let position = center(&f, slider_node);
    let end = shifted(position, 16.0);
    assert_eq!(f.tree.hit_test(position.x, position.y).unwrap().widget_id, slider_owner);

    primary_at(&mut f, position, RawButtonState::Pressed);
    assert!(!f.domains.primary_state().gesture_registry.has_candidate_for_widget(parent_owner));
    assert!(f.domains.primary_state().gesture_registry.has_candidate_for_widget(slider_owner));
    assert_eq!(f.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), Some(slider_owner));
    f.tree.request_widget_enabled_handle(&parent, true).unwrap();
    assert_eq!(f.settle(), [parent_owner]);
    assert!(!f.domains.primary_state().gesture_registry.has_candidate_for_widget(parent_owner));
    let before = f.tree.read_widget(&slider, Slider::value).unwrap();
    motion(&mut f, position, end);
    assert_ne!(f.tree.read_widget(&slider, Slider::value).unwrap(), before);
    primary_at(&mut f, end, RawButtonState::Released);

    // Both static candidates now enroll on the new Down. Disabling only the
    // losing ancestor must preserve the real Slider's capture and press.
    primary_at(&mut f, position, RawButtonState::Pressed);
    assert!(f.domains.primary_state().gesture_registry.has_candidate_for_widget(parent_owner));
    let press = f.domains.primary_state().gesture_registry.physical_press(PointerId::MOUSE).unwrap();
    f.tree.request_widget_enabled_handle(&parent, false).unwrap();
    assert_eq!(f.settle(), [parent_owner]);
    assert!(!f.domains.primary_state().gesture_registry.has_candidate_for_widget(parent_owner));
    assert!(Rc::ptr_eq(&press, &f.domains.primary_state().gesture_registry.physical_press(PointerId::MOUSE).unwrap()));
    assert_eq!(f.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), Some(slider_owner));
    motion(&mut f, position, end);
    primary_at(&mut f, end, RawButtonState::Released);

    // With the roles reversed, the existing built-in's static declaration
    // remains unchanged but cannot enroll. Its unhandled input reaches the
    // genuinely enabled external parent and that owner wins the drag.
    f.tree.request_widget_enabled_handle(&slider, false).unwrap();
    f.tree.request_widget_enabled_handle(&parent, true).unwrap();
    assert_eq!(f.settle().len(), 2);
    f.frame();
    let before = f.tree.read_widget(&slider, Slider::value).unwrap();
    primary_at(&mut f, position, RawButtonState::Pressed);
    assert!(!f.domains.primary_state().gesture_registry.has_candidate_for_widget(slider_owner));
    assert!(f.domains.primary_state().gesture_registry.has_candidate_for_widget(parent_owner));
    motion(&mut f, position, end);
    assert_eq!(f.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), Some(parent_owner));
    primary_at(&mut f, end, RawButtonState::Released);
    assert_eq!(observation(&f, &parent).value, 26.0);
    assert_eq!(f.tree.read_widget(&slider, Slider::value).unwrap(), before);
}

// Owner-local witness for the existing first-contact touch-scroll enrollment.
// It consumes real delivered motion under the shared scroll gesture contract.
// No new native touch profile is added to the separate mouse-drag consumer.
struct TouchScrollWitness {
    id:      WidgetInternalId,
    enabled: WidgetEnabledState,
    active:  Option<TouchPressIdentity>,
    offset:  f32,
}

impl WidgetDowncast for TouchScrollWitness {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for TouchScrollWitness {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn enabled_state(&self) -> Option<&WidgetEnabledState> {
        Some(&self.enabled)
    }
    fn layout(&mut self, _: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(constraints.constrain(Size::new(100.0, 64.0)))
    }
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        cx.scene.begin_clip(rect, None);
        cx.scene
            .push_rect(RectF::new(rect.x, rect.y - self.offset, rect.width, 128.0), crate::core::paint::Color::WHITE, 0, None);
        cx.scene.end_clip();
    }
    fn gesture_surface(&self) -> &'static [GestureKind] {
        &[GestureKind::Scroll]
    }
    fn accepts_touch_scroll_gesture(&self) -> bool {
        true
    }
    fn touch_scroll_intent(&self, _: QualifiedTouchMotion, axis: GestureAxis) -> bool {
        self.enabled.is_enabled() && axis == GestureAxis::Vertical
    }
    fn on_gesture_commit(&mut self, cx: &mut EventContext, kind: GestureKind) {
        if kind == GestureKind::Scroll {
            self.active = cx.touch_scroll_motion().map(|sample| sample.press);
            self.on_touch_scroll_motion(cx);
        }
    }
    fn on_touch_scroll_motion(&mut self, cx: &mut EventContext) {
        if let Some(sample) = cx.touch_scroll_motion()
            && self.active == Some(sample.press)
        {
            self.offset = (self.offset - sample.delta.y).clamp(0.0, 64.0);
            if sample.is_release {
                self.active = None;
            }
            cx.invalidate_paint();
        }
    }
    fn touch_scroll_is_live(&self, press: TouchPressIdentity) -> bool {
        self.enabled.is_enabled() && self.active == Some(press)
    }
    fn on_gesture_cancel(&mut self, _: &mut EventContext, kind: GestureKind) {
        if kind == GestureKind::Scroll {
            self.active = None;
        }
    }
}

fn contact(f: &mut Fixture, contact_id: u64, phase: TouchPhase, position: Point) -> PointerId {
    f.input_time += Duration::from_millis(16);
    f.raw(RawInputEvent::Touch {
        window_id: WindowId::PRIMARY,
        time: f.input_time,
        contact_id,
        phase,
        pos: position,
    });
    f.fusion.flush_with_gesture_sessions(&mut f.deferred);
    let pointer = f
        .deferred
        .iter()
        .find_map(|input| input.touch_motion().map(|motion| motion.press.pointer))
        .expect("actual qualified contact");
    f.drain();
    pointer
}

#[test]
fn hal425a_disabled_first_contact_touch_scroll_admission() {
    let mut f = Fixture::new(UiInteractionPolicy::PointerDriven, false);
    let touch = mount(
        &mut f.tree,
        f.root,
        widget(TouchScrollWitness {
            id:      WidgetInternalId::new(),
            enabled: WidgetEnabledState::new(false),
            active:  None,
            offset:  0.0,
        })
        .capture(),
    )
    .unwrap();
    let node = f.tree.resolve_widget(&touch).unwrap();
    let owner = f.owner(node);
    f.frame();
    let start = center(&f, node);
    let end = Point::new(start.x, start.y - 20.0);
    let pointer = contact(&mut f, 1, TouchPhase::Started, start);
    assert!(f.domains.primary_state().gesture_registry.touch_scroll_mounts(pointer).is_empty());
    f.tree.request_widget_enabled_handle(&touch, true).unwrap();
    assert_eq!(f.settle(), [owner]);
    contact(&mut f, 1, TouchPhase::Moved, end);
    assert!(f.domains.primary_state().gesture_registry.touch_scroll_mounts(pointer).is_empty());
    assert!(f.domains.primary_state().scroll_capture_owner.is_none());
    contact(&mut f, 1, TouchPhase::Ended, end);
    assert_eq!(f.tree.read_widget(&touch, |control| control.offset).unwrap(), 0.0);

    let pointer = contact(&mut f, 2, TouchPhase::Started, start);
    assert!(
        f.domains
            .primary_state()
            .gesture_registry
            .touch_scroll_mounts(pointer)
            .iter()
            .any(|(_, mount)| mount.owner() == owner)
    );
    contact(&mut f, 2, TouchPhase::Moved, end);
    assert_eq!(f.domains.primary_state().scroll_capture_owner, Some(owner));
    assert_eq!(f.tree.read_widget(&touch, |control| control.offset).unwrap(), 20.0);
    f.tree.request_widget_enabled_handle(&touch, false).unwrap();
    assert_eq!(f.settle(), [owner]);
    assert!(f.domains.primary_state().scroll_capture_owner.is_none());
    assert!(!f.domains.primary_state().pointer_capture_manager.is_captured(pointer));
    assert!(f.tree.read_widget(&touch, |control| control.active.is_none()).unwrap());
    contact(&mut f, 2, TouchPhase::Ended, end);
    assert_eq!(f.tree.read_widget(&touch, |control| control.offset).unwrap(), 20.0);
}

#[test]
fn hal425a_concrete_opt_in_mount_refusal_and_retirement() {
    let mut f = Fixture::new(UiInteractionPolicy::NavigationAndCapture, false);
    let mut foreign = Fixture::new(UiInteractionPolicy::NavigationAndCapture, false);
    let other = mount_drag(&mut foreign, 70.0, false);
    let old = mount_drag(&mut f, 20.0, true);
    let peer = mount_drag(&mut f, 60.0, true);
    let node = f.tree.resolve_widget(&old).unwrap();
    let peer_node = f.tree.resolve_widget(&peer).unwrap();
    let owner = f.owner(node);
    assert_eq!(f.tree.request_widget_enabled_handle(&other, true), Err(WidgetAvailabilityRequestError::Access(WidgetAccessError::WrongTree)));
    f.tree.request_widget_enabled_handle(&old, false).unwrap();
    f.tree.replace_widget_only(node, Box::new(AvailabilityDrag::new(30.0, true)));
    let successor = f.tree.widget_handle::<AvailabilityDrag>(node).unwrap();
    let result = apply_pending_widget_availability(&mut f.tree, &mut f.router, &mut f.fusion, f.domains.primary_state_mut(), &mut f.bindings, &mut f.text);
    assert!(result.changed.is_empty());
    assert_eq!(result.rejected, [(owner, WidgetAvailabilityError::ObsoleteMount)]);
    assert_eq!(f.tree.request_widget_enabled_handle(&old, false), Err(WidgetAvailabilityRequestError::Access(WidgetAccessError::RetiredMount)));
    assert!(observation(&f, &successor).enabled);
    assert_eq!(observation(&f, &successor).value, 30.0);
    f.tree.request_widget_enabled_handle(&peer, false).unwrap();
    f.tree.remove_node(peer_node);
    assert!(!f.tree.has_pending_widget_availability());
    assert!(f.tree.resolve_widget(&peer).is_err());
    assert!(observation(&f, &successor).enabled);
    assert!(!observation(&foreign, &other).enabled);
}
