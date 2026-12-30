use super::*;
use crate::{
    core::{
        event::{KeyState, PhysicalKeyCode, RawButtonState},
        widget_availability::apply_pending_widget_availability,
    },
    runtime::actions::ActionId,
    widgets::text_field::{TextField, TextFieldCancelCause},
};

fn observe(f: &mut BrowserInputOrderFixture) -> Rc<RefCell<Vec<TextFieldCancelCause>>> {
    let output = Rc::new(RefCell::new(Vec::new()));
    let sink = output.clone();
    let handle = f.tree.widget_handle::<TextField>(f.nodes[0]).unwrap();
    f.tree
        .update_widget(&handle, |field, _| field.set_on_cancel_with_cause(move |cause| sink.borrow_mut().push(cause)))
        .unwrap();

    output
}

fn key(f: &mut BrowserInputOrderFixture, key: KeyCode, physical: PhysicalKeyCode) {
    let raw = physical_raw_key(key, physical, Modifiers::default(), false, None);
    let mut up = raw.clone();
    if let RawInputEvent::Key { state, .. } = &mut up {
        *state = KeyState::Up;
    }

    for raw in [raw, up] {
        dispatch_physical_raw(&mut f.app, &mut f.tree, &mut f.router, f.domains.primary_state_mut(), &mut f.fusion, &mut f.text, raw);
    }
}

#[test]
fn text_field_cancel_cause_structural_escape_is_once_and_ordinary_exits_stay_distinct() {
    for exit in ["escape", "tab", "pointer", "availability", "release", "enter"] {
        let mut f = BrowserInputOrderFixture::new();
        let output = observe(&mut f);
        let original = f.field(0).text().to_owned();
        let owner = f.tree.widget_id_for_node(f.nodes[0]).unwrap();

        match exit {
            "escape" => {
                key(&mut f, KeyCode::Escape, PhysicalKeyCode::Escape);
                key(&mut f, KeyCode::Escape, PhysicalKeyCode::Escape);
            }
            "tab" => key(&mut f, KeyCode::Tab, PhysicalKeyCode::Tab),
            "pointer" => {
                let position = f.tree.get_absolute_paint_rect(f.nodes[1]).unwrap().center();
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
                            position,
                            device: PointerDevice::Mouse,
                            button: PointerButton::Primary,
                            state,
                        },
                    );
                }
            }
            "availability" => {
                f.tree.request_widget_enabled(f.nodes[0], false).unwrap();
                apply_pending_widget_availability(
                    &mut f.tree,
                    &mut f.router,
                    &mut f.fusion,
                    f.domains.primary_state_mut(),
                    &mut f.app.context.registry.binding_registry,
                    &mut f.text,
                );
            }
            "release" => {
                assert!(
                    f.router
                        .handle_engine_action(&mut f.tree, ActionId::RELEASE_CAPTURE, Some(f.root), f.domains.primary_state_mut(), &mut f.text, None)
                );
            }
            "enter" => key(&mut f, KeyCode::Enter, PhysicalKeyCode::Enter),
            _ => unreachable!(),
        }

        let expected = match exit {
            "enter" => Vec::new(),
            "escape" => vec![TextFieldCancelCause::Escape],
            _ => vec![TextFieldCancelCause::CaptureLeave],
        };
        assert_eq!(*output.borrow(), expected, "actual {exit} route");
        assert_eq!(f.field(0).text(), original, "notification never replaces the document");
        assert_eq!(f.tree.widget_id_for_node(f.nodes[0]), Some(owner));
    }
}

#[test]
fn text_field_cancel_cause_setters_share_one_slot_and_do_not_leak_to_next_capture() {
    let mut f = BrowserInputOrderFixture::new();
    let replaced = observe(&mut f);
    let legacy = Rc::new(Cell::new(0));
    let sink = legacy.clone();
    let handle = f.tree.widget_handle::<TextField>(f.nodes[0]).unwrap();
    f.tree
        .update_widget(&handle, |field, _| field.set_on_cancel(move || sink.set(sink.get() + 1)))
        .unwrap();
    key(&mut f, KeyCode::Escape, PhysicalKeyCode::Escape);
    assert_eq!(legacy.get(), 1);
    assert!(replaced.borrow().is_empty());

    f.capture(0);
    let typed = observe(&mut f);
    assert!(
        f.router
            .handle_engine_action(&mut f.tree, ActionId::RELEASE_CAPTURE, Some(f.root), f.domains.primary_state_mut(), &mut f.text, None)
    );
    assert_eq!(*typed.borrow(), [TextFieldCancelCause::CaptureLeave]);
    assert_eq!(legacy.get(), 1);
}
