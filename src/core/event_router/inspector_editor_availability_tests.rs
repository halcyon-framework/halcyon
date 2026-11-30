use super::*;
use crate::core::event::{PointerButtonsState, TouchPhase};
use crate::core::paint::{Color, LAYER_OVERLAY};
use crate::core::scene::SceneNode;
use crate::core::widget::Widget;
use crate::widgets::{
    color_picker_field::ColorPickerField,
    spin_box::SpinBox,
    tag_input::{TagEntry, TagInput, TagInputPolicy, TagItem},
};

const POLICIES: [UiInteractionPolicy; 2] = [
    UiInteractionPolicy::NavigationAndCapture,
    UiInteractionPolicy::PointerDriven,
];

fn mounted<W: Widget + 'static>(f: &Fixture, node: NodeId) -> &W {
    f.tree
        .node(node)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref()
        .unwrap()
}

fn pointer_at(f: &mut Fixture, position: Point, state: RawButtonState) {
    f.input_time += Duration::from_secs(1);
    f.raw(RawInputEvent::PointerButton {
        window_id: WindowId::PRIMARY,
        time: f.input_time,
        device: PointerDevice::Mouse,
        button: PointerButton::Primary,
        state,
        position,
    });
    f.drain();
}

fn contact(f: &mut Fixture, pos: Point, contact_id: u64, phase: TouchPhase) {
    f.input_time += Duration::from_millis(16);
    f.raw(RawInputEvent::Touch {
        window_id: WindowId::PRIMARY,
        time: f.input_time,
        contact_id,
        phase,
        pos,
    });
    f.drain();
}

fn availability(f: &mut Fixture, node: NodeId, enabled: bool) {
    let owner = f.owner(node);
    let mount = f.tree.concrete_mount(owner).unwrap();
    let rect = f.tree.get_absolute_paint_rect(node).unwrap();
    let peer_rect = f.tree.get_absolute_paint_rect(f.peer);
    f.tree.request_widget_enabled(node, enabled).unwrap();
    assert_eq!(f.settle(), [owner]);
    f.frame();
    let widget = f.tree.node(node).unwrap().widget.as_ref();
    assert_eq!(effective(widget).unwrap().enabled, enabled);
    assert_eq!(f.tree.concrete_mount(owner).as_ref(), Some(&mount));
    assert_eq!(f.tree.get_absolute_paint_rect(node), Some(rect));
    assert_eq!(f.tree.get_absolute_paint_rect(f.peer), peer_rect);
    assert_ne!(
        f.domains.primary_state().focus_manager.focused(),
        Some(owner)
    );
    assert_eq!(
        f.domains.primary_state().keyboard_mode,
        KeyboardAuthorityMode::Navigation
    );
    assert!(
        f.domains
            .primary_state()
            .pointer_capture_manager
            .active_pointers()
            .is_empty()
    );
    assert!(f.tree.active_composite_text_session(owner).is_none());
    let local = f.retained.local_fragment(owner).unwrap();
    let peer = f.retained.local_fragment(f.owner(f.peer)).unwrap();
    f.tree.request_widget_enabled(node, enabled).unwrap();
    assert!(f.settle().is_empty());
    f.frame();
    assert!(Arc::ptr_eq(
        &local,
        &f.retained.local_fragment(owner).unwrap()
    ));
    assert!(Arc::ptr_eq(
        &peer,
        &f.retained.local_fragment(f.owner(f.peer)).unwrap()
    ));
}

#[test]
fn inspector_spin_box_availability_retires_delegation_and_touch() {
    for policy in POLICIES {
        let mut f = Fixture::new(policy, false);
        let emissions = Rc::new(Cell::new(0));
        let sink = Rc::clone(&emissions);
        let spin = SpinBox::new()
            .with_value(30)
            .with_step(15)
            .on_value_changed(move |_| sink.set(sink.get() + 1));
        let node = f.tree.add_child(f.root, Box::new(spin), None, 0);
        f.frame();
        let owner = f.owner(node);
        let rect = f.tree.get_absolute_paint_rect(node).unwrap();
        let center = Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5);
        let increment = Point::new(rect.right() - 4.0, center.y);
        f.route(FusedInputEvent::PointerDown {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos: center,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
            click_count: 2,
        });
        f.route(FusedInputEvent::PointerUp {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos: center,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
        });
        f.text("145");
        let (editor, _) = f.tree.active_composite_text_session(owner).unwrap();
        assert_eq!(
            f.tree.composite_editor_snapshot(&editor).unwrap().text,
            "145"
        );
        f.tree
            .node_mut(node)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<SpinBox>()
            .unwrap()
            .set_value(60);
        let sessions = f
            .domains
            .primary_state()
            .gesture_registry
            .active_pointers()
            .len();
        contact(&mut f, increment, 1, TouchPhase::Started);
        assert_eq!(
            f.domains
                .primary_state()
                .gesture_registry
                .active_pointers()
                .len(),
            sessions + 1
        );
        availability(&mut f, node, false);
        assert_eq!(mounted::<SpinBox>(&f, node).value(), 60);
        assert!(!mounted::<SpinBox>(&f, node).focusable());
        assert!(!mounted::<SpinBox>(&f, node).capture_eligible());
        pointer_at(&mut f, increment, RawButtonState::Pressed);
        pointer_at(&mut f, increment, RawButtonState::Released);
        f.wheel(node);
        f.text("denied");
        f.key(KeyCode::Enter, KeyState::Down, false);
        f.key(KeyCode::Enter, KeyState::Up, false);
        assert_eq!(emissions.get(), 0);
        availability(&mut f, node, true);
        contact(&mut f, increment, 1, TouchPhase::Ended);
        assert_eq!(mounted::<SpinBox>(&f, node).value(), 60);
        assert_eq!(emissions.get(), 0);
        contact(&mut f, increment, 2, TouchPhase::Started);
        contact(&mut f, increment, 2, TouchPhase::Ended);
        assert_eq!(mounted::<SpinBox>(&f, node).value(), 75);
        assert_eq!(emissions.get(), 1);
    }
}

#[test]
fn inspector_tag_input_availability_retires_popup_scrollbar_and_preserves_entries() {
    use crate::core::theme::Theme;

    for policy in POLICIES {
        let mut f = Fixture::new(policy, false);
        let changes = Rc::new(Cell::new(0));
        let sink = Rc::clone(&changes);
        let tags = TagInput::new()
            .with_items(
                (1..=24)
                    .map(|id| TagItem {
                        id,
                        label: format!("Tag {id}"),
                        group: None,
                        enabled: true,
                    })
                    .collect(),
            )
            .with_selection(&[2])
            .with_policy(TagInputPolicy::ToggleOnly)
            .on_change(move |_| sink.set(sink.get() + 1));
        let node = f.tree.add_child(f.root, Box::new(tags), None, 0);
        f.frame();
        f.click(node);
        f.frame();
        let owner = f.owner(node);
        assert!(mounted::<TagInput>(&f, node).wants_scroll());
        assert!(f.tree.active_composite_text_session(owner).is_some());
        let mut thumb = None;
        visit(&f.retained.overlay_fragment(owner).unwrap(), &mut |node| {
            if let SceneNode::Rect(node) = node
                && node.z_index == LAYER_OVERLAY + 4
                && node.color == Theme::light().colors.scrollbars.thumb.into()
            {
                thumb = Some(node.rect);
            }
        });
        let thumb = thumb.expect("live TagInput scrollbar thumb");
        let press = Point::new(thumb.x + thumb.width * 0.5, thumb.y + thumb.height * 0.5);
        pointer_at(&mut f, press, RawButtonState::Pressed);
        assert_eq!(
            f.domains
                .primary_state()
                .pointer_capture_manager
                .current_capture(PointerId::MOUSE),
            Some(owner)
        );
        availability(&mut f, node, false);
        assert!(f.retained.overlay_fragment(owner).unwrap().is_empty());
        assert!(!mounted::<TagInput>(&f, node).focusable());
        assert!(!mounted::<TagInput>(&f, node).capture_eligible());
        f.click(node);
        f.wheel(node);
        f.text("denied");
        assert_eq!(
            mounted::<TagInput>(&f, node).committed_entries(),
            [TagEntry::Item(2)]
        );
        assert_eq!(changes.get(), 0);
        availability(&mut f, node, true);
        pointer_at(&mut f, press, RawButtonState::Released);
        assert!(f.retained.overlay_fragment(owner).unwrap().is_empty());
        f.click(node);
        f.frame();
        assert!(mounted::<TagInput>(&f, node).wants_scroll());
        let rect = f.tree.get_absolute_paint_rect(node).unwrap();
        // ToggleOnly still uses the single dropdown affordance after re-enable.
        let content = Point::new(rect.right() - 30.0, rect.y + rect.height * 0.5);
        pointer_at(&mut f, content, RawButtonState::Pressed);
        pointer_at(&mut f, content, RawButtonState::Released);
        assert_eq!(
            mounted::<TagInput>(&f, node).committed_entries(),
            [TagEntry::Item(2)]
        );
        assert_eq!(changes.get(), 0);
    }
}

#[test]
fn inspector_color_picker_field_availability_cancels_drag_to_latest_projection() {
    for policy in POLICIES {
        let mut f = Fixture::new(policy, false);
        let commits = Rc::new(Cell::new(0));
        let sink = Rc::clone(&commits);
        let mut color = ColorPickerField::new().with_color(Color::from_hex(0x527BA6));
        color.set_on_committed(move |_| sink.set(sink.get() + 1));
        let node = f.tree.add_child(f.root, Box::new(color), None, 0);
        f.frame();
        f.click(node);
        f.frame();
        let owner = f.owner(node);
        assert_eq!(
            f.domains.primary_state().keyboard_mode,
            KeyboardAuthorityMode::Capture
        );
        let mut popup = None;
        visit(&f.retained.overlay_fragment(owner).unwrap(), &mut |node| {
            if let SceneNode::BorderRect(node) = node
                && node.z_index == LAYER_OVERLAY
            {
                popup = Some(node.rect);
            }
        });
        let popup = popup.expect("mounted color popup");
        let press = Point::new(popup.x + 24.0, popup.y + 24.0);
        pointer_at(&mut f, press, RawButtonState::Pressed);
        assert_eq!(
            f.domains
                .primary_state()
                .pointer_capture_manager
                .current_capture(PointerId::MOUSE),
            Some(owner)
        );
        let projected = Color::from_hex(0x719E52);
        f.tree
            .node_mut(node)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ColorPickerField>()
            .unwrap()
            .set_color(projected);
        let projected_hex = mounted::<ColorPickerField>(&f, node).hex_string();
        f.route(FusedInputEvent::PointerMove {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos: Point::new(press.x + 20.0, press.y + 20.0),
            delta: (20.0, 20.0),
            device: PointerDevice::Mouse,
            buttons: PointerButtonsState {
                primary: true,
                ..Default::default()
            },
        });
        assert_ne!(
            mounted::<ColorPickerField>(&f, node).hex_string(),
            projected_hex
        );
        availability(&mut f, node, false);
        assert!(f.retained.overlay_fragment(owner).unwrap().is_empty());
        assert!(!mounted::<ColorPickerField>(&f, node).focusable());
        assert!(!mounted::<ColorPickerField>(&f, node).capture_eligible());
        pointer_at(&mut f, press, RawButtonState::Released);
        f.click(node);
        f.wheel(node);
        f.text("denied");
        assert_eq!(
            mounted::<ColorPickerField>(&f, node).hex_string(),
            projected_hex
        );
        assert_eq!(commits.get(), 0);
        availability(&mut f, node, true);
        f.frame();
        assert!(f.retained.overlay_fragment(owner).unwrap().is_empty());
        f.click(node);
        f.frame();
        assert!(!f.retained.overlay_fragment(owner).unwrap().is_empty());
        assert_eq!(
            mounted::<ColorPickerField>(&f, node).hex_string(),
            projected_hex
        );
        assert_eq!(commits.get(), 0);
    }
}
