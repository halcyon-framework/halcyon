//! Actual raw touch transport, retained host clipping and independent input owners.

use super::{
    tests::{Fixture, commands, offer},
    *,
};
use crate::{
    core::{
        app::{FrameReason, FrameTime, RetainedSceneTestHarness},
        composition::{mount, scroll_area, widget},
        event::{Modifiers, RawButtonState, RawInputEvent, TouchPhase, WindowId},
        input_fusion::InputFusion,
        theme::Theme,
    },
    widgets::{menu_list::MenuList, scroll_area::ScrollArea},
};
use std::{cell::RefCell, rc::Rc, time::Duration};

struct TouchFixture {
    f:        Fixture,
    retained: RetainedSceneTestHarness,
    fusion:   InputFusion,
    now:      web_time::Instant,
    last:     web_time::Instant,
    index:    u64,
}

impl TouchFixture {
    fn new(control: impl Widget + 'static, theme: Theme, size: Size, scroll: bool) -> Self {
        let mut tree = crate::core::widget_tree::WidgetTree::new();
        let (root, target) = if scroll {
            let root = tree.create_root(Box::new(crate::widgets::flex::Flex::column()), None, 0);
            let handle = mount(&mut tree, root, scroll_area(widget(control).capture()).with_flex(crate::core::layout::FlexParams::flexible(1.0))).unwrap();
            (root, tree.resolve_widget(&handle).unwrap())
        } else {
            let root = tree.create_root(Box::new(control), None, 0);
            (root, root)
        };
        let f = Fixture::from_tree(tree, root, target, theme, size);
        Self::from_fixture(f)
    }
    fn from_fixture(f: Fixture) -> Self {
        let now = web_time::Instant::now();
        let mut fixture = Self {
            f,
            retained: RetainedSceneTestHarness::new(),
            fusion: InputFusion::new(),
            now,
            last: now,
            index: 0,
        };
        fixture.frame();
        fixture
    }
    fn frame(&mut self) {
        crate::core::app::test_begin_frame_layout_tracking();
        self.now += Duration::from_millis(16);
        self.index += 1;
        let time = FrameTime {
            now:         self.now,
            dt:          self.now.duration_since(self.last),
            frame_index: self.index,
            reason:      FrameReason::Input,
        };
        self.last = self.now;
        self.retained.frame_with_gesture_sessions(
            &mut self.f.tree,
            self.f.root,
            Constraints::tight(self.f.size),
            &self.f.theme,
            &mut self.f.text,
            &crate::core::icons::builtin_registry(),
            &time,
            None,
            &mut self.f.domains,
            WindowId::PRIMARY,
            &mut self.f.router,
            &mut self.fusion,
        );
    }
    fn raw(&mut self, event: RawInputEvent) {
        let state = self.f.domains.primary_state_mut();
        let mut events = Vec::new();
        self.fusion.process_raw_with_gesture_sessions(
            event,
            state.focus_manager.interaction_domain_id(),
            &mut state.gesture_registry,
            &self.f.tree,
            None,
            &mut events,
        );
        self.fusion.flush_with_gesture_sessions(&mut events);
        for event in events {
            self.f.router.route_session_input_event(
                &mut self.f.tree,
                event,
                Some(self.f.root),
                &mut self.f.text,
                Some(self.retained.animation_context()),
                state,
                &mut self.f.bindings,
            );
        }
    }
    fn touch(&mut self, contact: u64, phase: TouchPhase, y: f32) {
        self.touch_at(contact, phase, 16.0, y);
    }
    fn touch_at(&mut self, contact: u64, phase: TouchPhase, x: f32, y: f32) {
        self.now += Duration::from_millis(30);
        self.raw(RawInputEvent::Touch {
            window_id: WindowId::PRIMARY,
            time: self.now,
            contact_id: contact,
            phase,
            pos: crate::core::math::Point::new(x, y),
        });
    }
    fn tap(&mut self, y: f32) {
        self.touch(7, TouchPhase::Started, y);
        self.touch(7, TouchPhase::Ended, y);
    }
    fn mouse(&mut self, state: RawButtonState, y: f32) {
        self.now += Duration::from_millis(30);
        self.raw(RawInputEvent::PointerButton {
            window_id: WindowId::PRIMARY,
            time: self.now,
            device: crate::core::event::PointerDevice::Mouse,
            button: PointerButton::Primary,
            state,
            position: crate::core::math::Point::new(16.0, y),
        });
    }
    fn replace(&mut self, menu: bool) {
        if menu {
            let handle = self.f.tree.widget_handle::<MenuList>(self.f.target).unwrap();
            self.f
                .tree
                .update_widget(&handle, |list, effects| {
                    list.set_items(&commands()).unwrap();
                    effects.invalidate_layout();
                })
                .unwrap();
        } else {
            let handle = self.f.tree.widget_handle::<ChoiceList>(self.f.target).unwrap();
            self.f
                .tree
                .update_widget(&handle, |list, effects| {
                    list.set_rows(&offer()).unwrap();
                    effects.invalidate_layout();
                })
                .unwrap();
        }
    }
}

fn control(menu: bool, requests: Rc<RefCell<Vec<u64>>>, theme: Theme, size: Size, scroll: bool) -> TouchFixture {
    if menu {
        TouchFixture::new(
            MenuList::new(&commands())
                .unwrap()
                .on_activate(move |id| requests.borrow_mut().push(u64::from(id))),
            theme,
            size,
            scroll,
        )
    } else {
        TouchFixture::new(ChoiceList::new(&offer()).unwrap().on_activate(move |id| requests.borrow_mut().push(id.raw())), theme, size, scroll)
    }
}

#[test]
fn choice_list_menu_list_routed_touch_tap_cancel_replacement_and_other_pointer() {
    for theme in [Theme::dark(), Theme::light()] {
        for menu in [false, true] {
            let requests = Rc::new(RefCell::new(Vec::new()));
            let mut f = control(menu, requests.clone(), theme.clone(), Size::new(230.0, 180.0), false);
            f.touch(7, TouchPhase::Started, 16.0);
            assert!(requests.borrow().is_empty(), "Down grants no activation");
            f.touch(7, TouchPhase::Ended, 16.0);
            assert_eq!(&*requests.borrow(), &[if menu { 101 } else { 11 }]);
            f.tap(46.0); // Unavailable in both offers.
            assert_eq!(requests.borrow().len(), 1);
            f.tap(29.0); // Divider after the first enabled row.
            f.tap(179.0); // Allocated empty space is not a row.
            assert_eq!(requests.borrow().len(), 1);
            f.touch(7, TouchPhase::Started, 16.0);
            f.touch(7, TouchPhase::Cancelled, 16.0);
            assert_eq!(requests.borrow().len(), 1);
            let revision = f.f.tree.node(f.f.target).unwrap().widget().touch_target_revision();
            f.touch(7, TouchPhase::Started, 16.0);
            f.replace(menu);
            f.frame();
            assert_ne!(f.f.tree.node(f.f.target).unwrap().widget().touch_target_revision(), revision, "same IDs in a replacement are a new offer");
            f.touch(7, TouchPhase::Ended, 16.0);
            assert_eq!(requests.borrow().len(), 1);
            f.tap(16.0);
            assert_eq!(requests.borrow().len(), 2);
            f.mouse(RawButtonState::Pressed, 16.0);
            let capture = f.f.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE);
            assert_eq!(capture, f.f.tree.widget_id_for_node(f.f.target));
            f.touch(9, TouchPhase::Started, 16.0);
            f.touch(9, TouchPhase::Cancelled, 16.0);
            assert_eq!(f.f.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), capture);
            f.mouse(RawButtonState::Released, 16.0);
            assert_eq!(requests.borrow().len(), 3, "another contact cannot disarm the mouse press");
        }
    }
}

#[test]
fn choice_list_menu_list_horizontal_clip_requalifies_captured_pointer_and_tap() {
    use crate::{
        core::layout::{Alignment, FlexParams},
        widgets::flex::Flex,
    };
    for theme in [Theme::dark(), Theme::light()] {
        for menu in [false, true] {
            let requests = Rc::new(RefCell::new(Vec::new()));
            let sink = requests.clone();
            let control: Box<dyn Widget> = if menu {
                Box::new(MenuList::new(&commands()).unwrap().on_activate(move |id| sink.borrow_mut().push(u64::from(id))))
            } else {
                Box::new(ChoiceList::new(&offer()).unwrap().on_activate(move |id| sink.borrow_mut().push(id.raw())))
            };
            let mut tree = crate::core::widget_tree::WidgetTree::new();
            let root = tree.create_root(Box::new(Flex::row().with_align_items(Alignment::Stretch)), None, 0);
            let target = tree.add_child(root, control, None, 0);
            tree.set_flex(target, FlexParams::fixed(230.0));
            let fixture = Fixture::from_tree(tree, root, target, theme.clone(), Size::new(130.0, 110.0));
            let mut f = TouchFixture::from_fixture(fixture);
            let owner = f.f.tree.widget_id_for_node(target).unwrap();
            assert_eq!(f.f.tree.get_absolute_paint_rect(target).unwrap().width, 230.0);
            assert_eq!(f.f.tree.local_input_region(owner).unwrap(), RectF::new(0.0, 0.0, 130.0, 110.0));

            // A captured Up still reaches the list, but the obscured part of
            // the same row cannot qualify the original press.
            f.f.pointer(80.0, 16.0, true);
            assert_eq!(f.f.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), Some(owner));
            f.f.pointer(180.0, 16.0, false);
            assert!(requests.borrow().is_empty());

            for outside in [130.0, 180.0] {
                f.f.pointer(80.0, 16.0, true);
                f.f.motion_at(outside, 16.0);
                assert_eq!(f.f.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), None);
                f.f.motion_at(80.0, 16.0);
                f.f.pointer(80.0, 16.0, false);
                assert!(requests.borrow().is_empty(), "returning after first exit never rearms; menu={menu}");
                f.f.pointer(80.0, 16.0, true);
                f.f.pointer(outside, 16.0, false);
                assert!(requests.borrow().is_empty(), "half-open terminal coordinate; menu={menu}");
            }

            f.f.pointer(129.5, 16.0, true);
            f.f.pointer(129.5, 16.0, false);
            assert_eq!(&*requests.borrow(), &[if menu { 101 } else { 11 }], "the painted horizontal portion remains usable");

            // Stay below the pan threshold while crossing the ancestor edge.
            // The real Tap transport must not activate a hidden terminal point.
            f.touch_at(31, TouchPhase::Started, 129.5, 16.0);
            f.touch_at(31, TouchPhase::Ended, 130.5, 16.0);
            assert_eq!(requests.borrow().len(), 1);
            f.touch_at(32, TouchPhase::Started, 80.0, 16.0);
            f.touch_at(32, TouchPhase::Ended, 80.0, 16.0);
            assert_eq!(requests.borrow().len(), 2);

            f.f.key(KeyCode::Down);
            f.f.key(KeyCode::Down);
            f.f.key(KeyCode::Enter);
            assert_eq!(requests.borrow().len(), 3, "keyboard retains eligibility for the painted part of a row");
            assert_eq!(requests.borrow().last(), Some(&if menu { 303 } else { 22 }));
        }
    }
}

#[test]
fn choice_list_menu_list_scroll_pan_and_clipped_keyboard_rows_stay_inert() {
    for theme in [Theme::dark(), Theme::light()] {
        for menu in [false, true] {
            let requests = Rc::new(RefCell::new(Vec::new()));
            let mut f = control(menu, requests.clone(), theme.clone(), Size::new(230.0, 60.0), true);
            f.tap(59.0);
            assert!(requests.borrow().is_empty(), "partially clipped row grants no request");
            f.tap(16.0);
            assert_eq!(
                requests.borrow().len(),
                1,
                "visible enabled row; menu={menu}, bounds={:?}, region={:?}",
                f.f.tree.get_absolute_paint_rect(f.f.target),
                f.f.tree.local_input_region(f.f.tree.widget_id_for_node(f.f.target).unwrap())
            );
            f.f.key(KeyCode::Down);
            f.f.key(KeyCode::Down);
            f.f.key(KeyCode::Enter);
            assert_eq!(requests.borrow().last(), Some(&if menu { 101 } else { 11 }), "keyboard skips rows outside the real ScrollArea");
            let count = requests.borrow().len();
            f.touch(7, TouchPhase::Started, 16.0);
            f.touch(7, TouchPhase::Moved, 5.0);
            f.touch(7, TouchPhase::Ended, 5.0);
            f.frame();
            assert_eq!(requests.borrow().len(), count, "a real pan never becomes a tap");
            let parent = f.f.tree.node(f.f.target).unwrap().parent.unwrap();
            let scroller = f.f.tree.node(parent).unwrap().widget().as_any().downcast_ref::<ScrollArea>().unwrap();
            assert!(scroller.scroll_offset().unwrap().1 > 0.0, "the ancestor owns actual scrolling");
            let requests = Rc::new(RefCell::new(Vec::new()));
            let mut bounded = control(menu, requests.clone(), theme.clone(), Size::new(230.0, 30.0), false);
            bounded.tap(29.0);
            assert!(requests.borrow().is_empty());
            bounded.tap(16.0);
            bounded.f.key(KeyCode::Down);
            bounded.f.key(KeyCode::Down);
            bounded.f.key(KeyCode::Enter);
            assert!(requests.borrow().iter().all(|id| *id == if menu { 101 } else { 11 }));
            assert_eq!(requests.borrow().len(), 2, "unpainted rows cannot activate through keyboard");
        }
    }
}

#[test]
fn choice_list_menu_list_keyboard_candidate_survives_hover_and_modified_activation_is_not_a_shortcut() {
    for menu in [false, true] {
        let requests = Rc::new(RefCell::new(Vec::new()));
        let mut f = control(menu, requests.clone(), Theme::dark(), Size::new(230.0, 180.0), false);
        f.tap(16.0);
        f.f.key(KeyCode::Down);
        let count = requests.borrow().len();
        f.f.motion(76.0);
        f.f.key(KeyCode::Enter);
        assert_eq!(requests.borrow().last(), Some(&if menu { 101 } else { 11 }), "hover cannot replace the keyboard candidate");
        f.f.motion(170.0);
        for modifiers in [
            Modifiers {
                ctrl: true,
                ..Default::default()
            },
            Modifiers {
                alt: true,
                ..Default::default()
            },
            Modifiers {
                meta: true,
                ..Default::default()
            },
            Modifiers {
                shift: true,
                ..Default::default()
            },
        ] {
            f.f.key_with(KeyCode::Enter, modifiers);
            f.f.key_with(KeyCode::Space, modifiers);
        }
        assert_eq!(requests.borrow().len(), count + 1);
        f.f.key(KeyCode::Space);
        assert_eq!(requests.borrow().len(), count + 2);
    }
}
