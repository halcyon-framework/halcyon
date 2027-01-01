use super::*;
use crate::{
    core::{
        app::RetainedSceneTestHarness,
        event::{FusedInputEvent, InteractionDomains, Modifiers, PointerButtonsState, PointerDevice, WindowId},
        event_router::EventRouter,
        icons::builtin_registry,
        math::Point,
        theme::Theme,
        widget_tree::WidgetTree,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::binding_registry::BindingRegistry,
    widgets::flex::Flex,
};

struct Fixture {
    tree:     WidgetTree,
    root:     NodeId,
    node:     NodeId,
    text:     FontManagerTextEngine,
    router:   EventRouter,
    domains:  InteractionDomains,
    bindings: BindingRegistry,
}

impl Fixture {
    fn new(theme: &Theme, field: TextField) -> Self {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let node = tree.add_child(root, Box::new(field), None, 0);
        let mut text = FontManagerTextEngine::new();
        let mut frames = RetainedSceneTestHarness::new();
        frames.frame(&mut tree, root, Constraints::tight(Size::new(360.0, 60.0)), theme, &mut text, &builtin_registry());
        tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, 360.0, 60.0));

        Self {
            tree,
            root,
            node,
            text,
            router: EventRouter::new(),
            domains: InteractionDomains::new(),
            bindings: BindingRegistry::new(),
        }
    }

    fn field(&self) -> &TextField {
        self.tree.node(self.node).unwrap().widget().as_any().downcast_ref().unwrap()
    }

    fn point(&self) -> Point {
        let rect = self.tree.get_absolute_paint_rect(self.node).unwrap();

        Point::new(rect.x + 8.0, rect.center().y)
    }

    fn route(&mut self, event: FusedInputEvent) {
        self.router
            .route_input_event(&mut self.tree, event, Some(self.root), &mut self.text, None, self.domains.primary_state_mut(), &mut self.bindings);
    }

    fn key(&mut self, key_code: KeyCode, modifiers: Modifiers) {
        self.route(FusedInputEvent::KeyDown {
            window_id: WindowId::PRIMARY,
            time: web_time::Instant::now(),
            key_code,
            physical_key: crate::core::event::PhysicalKeyCode::Unknown,
            reservation: None,
            modifiers,
            repeat: false,
        });
    }

    fn action(&mut self, action: crate::runtime::actions::ActionId) {
        assert!(
            self.router
                .handle_engine_action(&mut self.tree, action, Some(self.root), self.domains.primary_state_mut(), &mut self.text, None)
        );
    }

    fn down(&mut self, pos: Point) {
        self.route(FusedInputEvent::PointerDown {
            window_id: WindowId::PRIMARY,
            time: web_time::Instant::now(),
            pos,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
            click_count: 1,
        });
    }

    fn motion(&mut self, pos: Point, pressed: bool) {
        self.route(FusedInputEvent::PointerMove {
            window_id: WindowId::PRIMARY,
            time: web_time::Instant::now(),
            pos,
            delta: (0.0, 0.0),
            device: PointerDevice::Mouse,
            buttons: PointerButtonsState {
                primary: pressed,
                ..Default::default()
            },
        });
    }

    fn up(&mut self, pos: Point) {
        self.route(FusedInputEvent::PointerUp {
            window_id: WindowId::PRIMARY,
            time: web_time::Instant::now(),
            pos,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
        });
    }
}

#[test]
fn text_input_usability_capture_selection_survives_same_hit_move_and_up() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut field = TextField::new().with_text("123.45");
        field.set_select_all_on_capture(true);
        let mut f = Fixture::new(&theme, field);
        let point = f.point();
        f.down(point);
        assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
        let entered = (f.field().state.cursor.clone(), f.field().state.selection.clone());
        assert_eq!((entered.1.anchor, entered.1.head), (0, 6));

        f.motion(point, true);
        assert_eq!((f.field().state.cursor.clone(), f.field().state.selection.clone()), entered, "entry selection survives the original same-hit Move");
        f.up(point);
        assert_eq!((f.field().state.cursor.clone(), f.field().state.selection.clone()), entered, "Up retains the entry result");
    }
}

#[test]
fn text_input_usability_right_aligned_pointer_entry_uses_terminal_caret() {
    for theme in [Theme::dark(), Theme::light()] {
        let field = TextField::new().with_text("123.45").with_text_align(TextAlign::Right);
        let mut f = Fixture::new(&theme, field);
        let point = f.point();
        f.down(point);
        assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
        assert_eq!(f.field().state.cursor.pos, 6, "ordinary right-aligned Capture entry starts at the text end");
        let entered = f.field().state.selection.clone();
        assert_eq!((entered.anchor, entered.head), (6, 6));

        f.motion(point, true);
        f.up(point);
        assert_eq!(f.field().state.cursor.pos, 6);
        assert_eq!(f.field().state.selection, entered);
    }
}

#[test]
fn text_input_usability_keyboard_entry_real_drag_and_capture_exit_retain_their_owners() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut f = Fixture::new(&theme, TextField::new().with_text("123.45").with_text_align(TextAlign::Right));
        let before = f.field().state.selection.clone();
        let owner = f.tree.widget_id_for_node(f.node).unwrap();
        f.router.request_focus_for_widget(&mut f.tree, owner, f.domains.primary_state_mut());
        assert_eq!(f.field().state.selection, before, "focus navigation does not edit selection");
        f.action(crate::runtime::actions::ActionId::ENTER_WIDGET);
        assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
        assert_eq!((f.field().state.selection.anchor, f.field().state.selection.head), (6, 6));

        f.action(crate::runtime::actions::ActionId::RELEASE_CAPTURE);
        let original = f.point();
        f.down(original);
        let rect = f.tree.get_absolute_paint_rect(f.node).unwrap();
        let terminal = Point::new(rect.right() - 10.0, rect.center().y);
        f.motion(terminal, true);
        assert_ne!(f.field().state.selection.anchor, f.field().state.selection.head, "crossing a text boundary still performs the original drag");
        f.up(terminal);
        let retained = (f.field().state.cursor.clone(), f.field().state.selection.clone());
        f.action(crate::runtime::actions::ActionId::RELEASE_CAPTURE);
        assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
        f.motion(original, false);
        assert_eq!((f.field().state.cursor.clone(), f.field().state.selection.clone()), retained, "an old field cannot select on hover after Capture exit");

        f.down(original);
        let entry = (f.field().state.cursor.clone(), f.field().state.selection.clone());
        f.action(crate::runtime::actions::ActionId::RELEASE_CAPTURE);
        f.motion(terminal, true);
        assert_eq!((f.field().state.cursor.clone(), f.field().state.selection.clone()), entry, "retired entry press cannot resume a stale drag");
        f.up(terminal);
    }
}

#[test]
fn text_input_usability_numeric_replacement_gate_is_shared_by_text_paste_and_ime() {
    use crate::core::event_router::browser_text::BrowserTextAction;
    use std::{cell::Cell, rc::Rc};

    fn retained(field: &TextField) -> (String, TextCursor, Selection, usize, usize) {
        (
            field.text().into(),
            field.state.cursor.clone(),
            field.state.selection.clone(),
            field.state.undo_history.undo_depth(),
            field.state.undo_history.redo_depth(),
        )
    }

    for theme in [Theme::dark(), Theme::light()] {
        let changes = Rc::new(Cell::new(0));
        let changed = changes.clone();
        let mut field = TextField::new().with_text("12.50").with_input_mode(TextInputMode::Decimal);
        field.set_on_change(move |_| changed.set(changed.get() + 1));
        let mut text = FontManagerTextEngine::new();
        let mut tree = WidgetTree::new();
        field.layout(&mut LayoutContext::new(&mut tree, &mut text, &theme), Constraints::tight(Size::new(360.0, 30.0)), &[]);
        let mut cx = EventContext::new(
            TreeWidgetId(1),
            std::ptr::null_mut(),
            1,
            std::ptr::null_mut(),
            Some(&mut text),
            None,
            false,
            false,
            KeyboardAuthorityMode::Capture,
        );

        field.state.selection = Selection { anchor: 0, head: 5 };
        field.state.cursor.pos = 5;
        let before = retained(&field);
        assert!(field.handle_event(
            &mut cx,
            &Event::Text(crate::core::event::TextInputEvent {
                text:      "word".into(),
                modifiers: Modifiers::default(),
            }),
            EventPhase::Target
        ));
        assert_eq!(retained(&field), before);
        assert!(!field.apply_clipboard_text(&mut cx, "12word".into(), None));
        assert_eq!(retained(&field), before);
        assert!(!field.handle_browser_text(
            &mut cx,
            BrowserTextAction::Replace {
                start: 0,
                end:   5,
                text:  "3bad".into(),
            }
        ));
        assert_eq!(retained(&field), before);

        for browser in [false, true] {
            let preedit = ImeEvent::PreEdit {
                text:   "word".into(),
                cursor: None,
            };
            let commit = ImeEvent::Commit { text: "word".into() };
            if browser {
                field.handle_browser_text(&mut cx, BrowserTextAction::Composition(preedit));
                field.handle_browser_text(&mut cx, BrowserTextAction::Composition(commit));
            } else {
                field.handle_event(&mut cx, &Event::Ime(preedit), EventPhase::Target);
                field.handle_event(&mut cx, &Event::Ime(commit), EventPhase::Target);
            }
            assert_eq!(retained(&field), before);
            assert!(!field.state.is_composing());
            assert!(!field.state.undo_history.is_suspended());
        }
        assert_eq!(changes.get(), 0, "every rejected replacement is silent and atomic");

        assert!(field.apply_clipboard_text(&mut cx, " -1.25e-3 ".into(), None));
        assert_eq!(field.text(), " -1.25e-3 ");
        assert_eq!(changes.get(), 1);
        let preserved = retained(&field);
        assert!(!field.set_text_if_changed(" -1.25e-3 "));
        assert_eq!(retained(&field), preserved);

        for prefix in ["", "-", ".", "1e-"] {
            let len = field.text().len();
            field.handle_browser_text(
                &mut cx,
                BrowserTextAction::Replace {
                    start: 0,
                    end:   len,
                    text:  prefix.into(),
                },
            );
            assert_eq!(field.text(), prefix);
        }

        field.set_text("authoritative invalid draft");
        field.state.selection = Selection {
            anchor: 0,
            head:   field.text().len(),
        };
        field.state.cursor.pos = field.text().len();
        field.handle_event(
            &mut cx,
            &Event::Key(crate::core::event::KeyEvent {
                key_code:     KeyCode::Backspace,
                physical_key: crate::core::event::PhysicalKeyCode::Backspace,
                is_down:      true,
                is_repeat:    false,
                modifiers:    Modifiers::default(),
                text:         None,
            }),
            EventPhase::Target,
        );
        assert!(field.text().is_empty(), "removal repairs an authoritative invalid draft");

        field.handle_event(
            &mut cx,
            &Event::Ime(ImeEvent::PreEdit {
                text:   "1".into(),
                cursor: Some(1),
            }),
            EventPhase::Target,
        );
        let selection = field.state.selection.clone();
        assert!(field.set_input_mode(TextInputMode::Integer));
        assert!(!field.set_input_mode(TextInputMode::Integer));
        assert!(field.state.is_composing());
        assert_eq!(field.state.selection, selection);
        field.handle_event(&mut cx, &Event::Ime(ImeEvent::Cancel), EventPhase::Target);
        assert!(!field.can_insert_text("1.2", None));
        assert!(field.can_insert_text("-12", None));
        field.set_input_mode(TextInputMode::Text);
        assert!(field.can_insert_text("free words", None));

        field.set_input_mode(TextInputMode::Decimal);
        for browser in [false, true] {
            field.state.selection = Selection {
                anchor: 0,
                head:   field.text().len(),
            };
            field.state.cursor.pos = field.text().len();
            let commit = ImeEvent::Commit { text: "2.5e3".into() };
            if browser {
                field.handle_browser_text(&mut cx, BrowserTextAction::Composition(commit));
            } else {
                field.handle_event(&mut cx, &Event::Ime(commit), EventPhase::Target);
            }
            assert_eq!(field.text(), "2.5e3");
        }
    }
}

#[test]
fn text_input_usability_explicit_shift_and_handoff_keep_their_exact_selection() {
    let theme = Theme::dark();
    let mut f = Fixture::new(&theme, TextField::new().with_text("123.45").with_text_align(TextAlign::Right));
    let handle = f.tree.widget_handle::<TextField>(f.node).unwrap();
    f.tree
        .update_widget(&handle, |field, _| {
            field.state.selection = Selection { anchor: 3, head: 3 };
            field.state.cursor.pos = 3;
        })
        .unwrap();
    f.key(
        KeyCode::Unknown,
        Modifiers {
            shift: true,
            ..Default::default()
        },
    );
    f.down(f.point());
    assert_eq!((f.field().state.selection.anchor, f.field().state.selection.head), (3, 0), "explicit Shift placement wins over terminal entry");
    assert_eq!(f.field().state.cursor.pos, 0);

    let mut target = TextField::new().with_input_mode(TextInputMode::Decimal);
    let mut handoff = TextFieldEditHandoff {
        text:      "word".into(),
        cursor:    TextCursor::new(),
        selection: Selection { anchor: 4, head: 1 },
    };
    handoff.cursor.pos = 1;
    assert_eq!(target.try_stage_edit_handoff(&handoff), Err(TextFieldHandoffError::InputRejected));
    assert_eq!(target.edit_handoff_status(), TextFieldHandoffStatus::NotRequested);
    assert!(target.text().is_empty());
    handoff.text = "1.25".into();
    assert_eq!(target.try_stage_edit_handoff(&handoff), Ok(()));
    assert_eq!(target.edit_handoff_status(), TextFieldHandoffStatus::Pending);
    assert_eq!((handoff.selection.anchor, handoff.selection.head, handoff.cursor.pos), (4, 1, 1));
}
