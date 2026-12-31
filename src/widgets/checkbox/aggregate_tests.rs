//! Projected group requests through ordinary routing, touch transport and paint.

use super::{control::ControlValue, *};
use crate::{
    core::{
        app::{FrameReason, FrameTime, RetainedSceneTestHarness, test_begin_frame_layout_tracking},
        composition::{mount, scroll_area, widget},
        event::{FusedInputEvent, InteractionDomains, Modifiers, PhysicalKeyCode, PointerDevice, RawInputEvent, TouchPhase, WindowId},
        event_router::EventRouter,
        icons::builtin_registry,
        input_fusion::InputFusion,
        layout::FlexParams,
        scene::SceneNode,
        theme::Theme,
        widget_tree::WidgetTree,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::binding_registry::BindingRegistry,
    widgets::flex::Flex,
};
use std::{cell::RefCell, rc::Rc, time::Duration};

struct Fixture {
    tree:     WidgetTree,
    root:     NodeId,
    node:     NodeId,
    router:   EventRouter,
    domains:  InteractionDomains,
    bindings: BindingRegistry,
    text:     FontManagerTextEngine,
    harness:  RetainedSceneTestHarness,
    fusion:   InputFusion,
    theme:    Theme,
    size:     Size,
    now:      web_time::Instant,
    frame:    u64,
    requests: Rc<RefCell<Vec<bool>>>,
}

impl Fixture {
    fn new(theme: Theme, scroll: bool) -> Self {
        Self::with_inputs(theme, scroll, AggregateSummary::new(1, 3).unwrap(), true)
    }
    fn with_inputs(theme: Theme, scroll: bool, summary: AggregateSummary, enabled: bool) -> Self {
        let requests = Rc::new(RefCell::new(Vec::new()));
        let sink = requests.clone();
        let control = AggregateCheckbox::new(summary)
            .with_disabled(!enabled)
            .with_label("Include destinations")
            .on_request(move |target| sink.borrow_mut().push(target));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let node = if scroll {
            let handle = mount(&mut tree, root, scroll_area(widget(control).capture()).with_flex(FlexParams::flexible(1.0))).unwrap();
            tree.resolve_widget(&handle).unwrap()
        } else {
            tree.add_child(root, Box::new(control), None, 0)
        };
        let mut registry = crate::runtime::actions::ActionRegistry::new();
        crate::runtime::builtins::register_builtin_actions(&mut registry);
        let mut result = Self {
            tree,
            root,
            node,
            router: EventRouter::new(),
            domains: InteractionDomains::new(),
            bindings: registry.binding_registry,
            text: FontManagerTextEngine::new(),
            harness: RetainedSceneTestHarness::new(),
            fusion: InputFusion::new(),
            theme,
            size: Size::new(260.0, if scroll { 16.0 } else { 60.0 }),
            now: web_time::Instant::now(),
            frame: 0,
            requests,
        };
        result.frame();
        result
    }
    fn control(&self) -> &AggregateCheckbox {
        self.tree.node(self.node).unwrap().widget().as_any().downcast_ref().unwrap()
    }
    fn project(&mut self, selected: usize, total: usize) -> bool {
        let handle = self.tree.widget_handle::<AggregateCheckbox>(self.node).unwrap();
        let summary = AggregateSummary::new(selected, total).unwrap();
        let changed = self.control().summary() != summary;
        self.tree.request_aggregate_summary(&handle, summary).unwrap();
        changed
    }
    fn settle(&mut self) -> (Vec<crate::utils::id::TreeWidgetId>, Vec<(crate::utils::id::TreeWidgetId, crate::core::widget_tree::WidgetAvailabilityError)>) {
        let result = crate::core::app::settle_test_widget_availability(
            &mut self.tree,
            &mut self.router,
            &mut self.fusion,
            self.domains.primary_state_mut(),
            &mut self.bindings,
            &mut self.text,
        );
        (result.changed, result.rejected)
    }
    fn frame(&mut self) {
        assert!(self.settle().1.is_empty());
        test_begin_frame_layout_tracking();
        self.now += Duration::from_millis(16);
        self.frame += 1;
        let time = FrameTime {
            now:         self.now,
            dt:          Duration::from_millis(16),
            frame_index: self.frame,
            reason:      FrameReason::Input,
        };
        self.harness.frame_with_gesture_sessions(
            &mut self.tree,
            self.root,
            Constraints::tight(self.size),
            &self.theme,
            &mut self.text,
            &builtin_registry(),
            &time,
            None,
            &mut self.domains,
            WindowId::PRIMARY,
            &mut self.router,
            &mut self.fusion,
        );
    }
    fn route(&mut self, event: FusedInputEvent) {
        // Use the ordinary built-in binding and actual engine router ingress;
        // the fixture has no local i-to-Enter mapping or widget key dispatch.
        if let FusedInputEvent::KeyDown {
            key_code,
            physical_key,
            modifiers,
            repeat,
            ..
        } = &event
            && let Some(action) = self.bindings.lookup_key(*key_code, *physical_key, *modifiers)
        {
            let activation_key = event.key_event().filter(|_| !*repeat);
            if self.router.handle_engine_action_with_key(
                &mut self.tree,
                action,
                Some(self.root),
                self.domains.primary_state_mut(),
                &mut self.text,
                Some(self.harness.animation_context()),
                activation_key.as_ref(),
            ) {
                return;
            }
        }
        self.router.route_input_event(
            &mut self.tree,
            event,
            Some(self.root),
            &mut self.text,
            Some(self.harness.animation_context()),
            self.domains.primary_state_mut(),
            &mut self.bindings,
        );
    }
    fn pointer(&mut self, down: bool, button: PointerButton, point: Point) {
        self.now += Duration::from_millis(20);
        self.route(if down {
            FusedInputEvent::PointerDown {
                window_id: WindowId::PRIMARY,
                time: self.now,
                pos: point,
                device: PointerDevice::Mouse,
                button,
                click_count: 1,
            }
        } else {
            FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time: self.now,
                pos: point,
                device: PointerDevice::Mouse,
                button,
            }
        });
    }
    fn key(&mut self, down: bool, repeat: bool) {
        self.key_code(KeyCode::Space, down, repeat);
    }
    fn key_code(&mut self, key_code: KeyCode, down: bool, repeat: bool) {
        self.now += Duration::from_millis(20);
        self.route(if down {
            FusedInputEvent::KeyDown {
                window_id: WindowId::PRIMARY,
                time: self.now,
                key_code,
                physical_key: PhysicalKeyCode::Unknown,
                reservation: None,
                modifiers: Modifiers::default(),
                repeat,
            }
        } else {
            FusedInputEvent::KeyUp {
                window_id: WindowId::PRIMARY,
                time: self.now,
                key_code,
                physical_key: PhysicalKeyCode::Unknown,
                reservation: None,
                modifiers: Modifiers::default(),
            }
        });
    }
    fn touch(&mut self, id: u64, phase: TouchPhase, point: Point) {
        self.now += Duration::from_millis(30);
        let state = self.domains.primary_state_mut();
        let mut events = Vec::new();
        self.fusion.process_raw_with_gesture_sessions(
            RawInputEvent::Touch {
                window_id: WindowId::PRIMARY,
                time: self.now,
                contact_id: id,
                phase,
                pos: point,
            },
            state.focus_manager.interaction_domain_id(),
            &mut state.gesture_registry,
            &self.tree,
            None,
            &mut events,
        );
        self.fusion.flush_with_gesture_sessions(&mut events);
        for event in events {
            self.router.route_session_input_event(
                &mut self.tree,
                event,
                Some(self.root),
                &mut self.text,
                Some(self.harness.animation_context()),
                state,
                &mut self.bindings,
            );
        }
    }
}

#[test]
fn checkbox_binary_unmanaged_compatibility_keeps_its_original_public_adapter() {
    let requests = Rc::new(RefCell::new(Vec::new()));
    let sink = requests.clone();
    let mut binary = Checkbox::new().on_toggle_changed(move |checked| sink.borrow_mut().push(checked));
    let adapter: fn(&mut Checkbox, &Event, RectF) -> bool = Checkbox::handle_event;
    let event = |down, repeat| {
        Event::Key(KeyEvent {
            key_code:     KeyCode::Space,
            physical_key: PhysicalKeyCode::Space,
            is_down:      down,
            is_repeat:    repeat,
            modifiers:    Modifiers::default(),
            text:         None,
        })
    };
    let rect = RectF::new(11.0, 7.0, 24.0, 24.0);
    assert!(!adapter(&mut binary, &event(true, false), rect));
    binary.on_semantic_event(CheckboxEvent::FocusGain);
    assert!(adapter(&mut binary, &event(true, false), rect));
    assert!(binary.is_checked());
    // This historical unmanaged API deliberately has no routed repeat admission.
    assert!(adapter(&mut binary, &event(true, true), rect));
    assert!(!binary.is_checked());
    assert!(!adapter(&mut binary, &event(false, false), rect));
    assert_eq!(&*requests.borrow(), &[true, false]);
    binary.set_disabled(true);
    assert!(!adapter(&mut binary, &event(true, false), rect));
    assert_eq!(&*requests.borrow(), &[true, false]);
    assert!(!binary.state().focused && !binary.state().active);
}

#[test]
fn aggregate_checkbox_routed_key_identity_retires_each_held_press() {
    for theme in [Theme::dark(), Theme::light()] {
        for key in [KeyCode::Character('i'), KeyCode::Space, KeyCode::Enter] {
            let mut f = Fixture::new(theme.clone(), false);
            let owner = f.tree.widget_id_for_node(f.node).unwrap();
            let mount = f.control().id();
            f.router.request_focus_for_widget(&mut f.tree, owner, f.domains.primary_state_mut());
            assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(owner));
            f.key_code(key, true, false);
            assert_eq!(&*f.requests.borrow(), &[true]);
            assert!(f.control().control.value.keyboard_press_active());
            assert_eq!(f.control().control.press_t.get(), 1.0);
            for _ in 0..3 {
                f.key_code(key, true, true);
            }
            f.key_code(KeyCode::Character('x'), false, false);
            assert_eq!(&*f.requests.borrow(), &[true]);
            assert!(f.control().control.value.keyboard_press_active(), "an unrelated release cannot retire this press");
            f.key_code(key, false, false);
            assert!(!f.control().control.value.keyboard_press_active());
            assert_eq!(f.control().control.press_t.get(), 0.0, "the mapped i release retires the same visual as Space/Enter");
            f.key_code(key, false, false);
            assert_eq!(f.requests.borrow().len(), 1);
            f.key_code(key, true, false);
            assert_eq!(f.requests.borrow().len(), 2);
            f.router.clear_focus(&mut f.tree, f.domains.primary_state_mut());
            assert_eq!(f.domains.primary_state().focus_manager.focused(), None);
            assert!(!f.control().control.value.keyboard_press_active());
            assert_eq!(f.control().control.press_t.get(), 0.0);
            f.key_code(key, false, false);
            assert_eq!(f.requests.borrow().len(), 2, "cancellation and release issue no request");
            f.router.request_focus_for_widget(&mut f.tree, owner, f.domains.primary_state_mut());
            f.key_code(key, true, false);
            f.key_code(key, false, false);
            assert_eq!(f.requests.borrow().len(), 3);
            assert_eq!(f.control().summary(), AggregateSummary::new(1, 3).unwrap());
            assert_eq!(f.control().id(), mount);
            assert_ne!(f.domains.primary_state().keyboard_mode, crate::core::event::KeyboardAuthorityMode::Capture);
        }
    }
}

#[test]
fn aggregate_checkbox_emptying_a_mounted_press_retires_actual_focus() {
    check_emptying_a_mounted_press(true);
}

#[test]
fn aggregate_checkbox_emptying_a_mounted_pointer_press_retires_actual_focus() {
    check_emptying_a_mounted_press(false);
}

fn check_emptying_a_mounted_press(keyboard: bool) {
    for theme in [Theme::dark(), Theme::light()] {
        let mut f = Fixture::new(theme.clone(), false);
        let owner = f.tree.widget_id_for_node(f.node).unwrap();
        let mount = f.control().id();
        let inside = Point::new(8.0, 12.0);
        f.router.request_focus_for_widget(&mut f.tree, owner, f.domains.primary_state_mut());
        assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(owner));
        if keyboard {
            f.key_code(KeyCode::Character('i'), true, false);
            assert!(f.control().control.value.keyboard_press_active());
        } else {
            f.pointer(true, PointerButton::Primary, inside);
            assert!(f.control().control.value.active());
        }
        assert_eq!(&*f.requests.borrow(), &[true]);
        assert!(f.project(0, 0));
        assert_eq!(f.control().summary(), AggregateSummary::new(1, 3).unwrap(), "enqueue preserves the old summary");
        assert!(!f.control().is_disabled());
        assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(owner));
        if !keyboard {
            assert!(!f.domains.primary_state().pointer_capture_manager.active_pointers().is_empty());
        }
        f.frame();
        assert!(f.domains.primary_state().pointer_capture_manager.active_pointers().is_empty());
        assert!(f.control().is_disabled() && !f.control().focusable());
        assert!(!f.control().control.value.active() && !f.control().control.value.keyboard_press_active());
        assert_eq!(f.control().control.press_t.get(), 0.0);
        assert_ne!(f.domains.primary_state().focus_manager.focused(), Some(owner), "empty membership cannot retain real framework focus");
        if keyboard {
            f.key_code(KeyCode::Character('i'), true, true);
            f.key_code(KeyCode::Character('i'), false, false);
        } else {
            f.pointer(false, PointerButton::Primary, inside);
        }
        assert_eq!(&*f.requests.borrow(), &[true]);
        f.project(1, 3);
        f.frame();
        assert_ne!(f.domains.primary_state().focus_manager.focused(), Some(owner), "restoring membership cannot steal focus");
        assert_eq!(f.control().id(), mount);
        f.router.request_focus_for_widget(&mut f.tree, owner, f.domains.primary_state_mut());
        if keyboard {
            f.key_code(KeyCode::Character('i'), true, true);
            assert_eq!(&*f.requests.borrow(), &[true], "held input cannot rearm after restoration");
            f.key_code(KeyCode::Character('i'), false, false);
        } else {
            f.pointer(false, PointerButton::Primary, inside);
        }
        assert_eq!(&*f.requests.borrow(), &[true], "late terminals cannot request after restoration");
        f.key(true, false);
        f.key(false, false);
        assert_eq!(&*f.requests.borrow(), &[true, true]);
    }
}

#[test]
fn aggregate_checkbox_validated_summary_equal_projection_and_independent_availability() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut f = Fixture::with_inputs(theme, false, AggregateSummary::new(1, 4).unwrap(), true);
        let handle = f.tree.widget_handle::<AggregateCheckbox>(f.node).unwrap();
        let id = f.control().id();
        assert!(!f.control().needs_update());
        f.tree.request_aggregate_summary(&handle, f.control().summary()).unwrap();
        assert!(!f.tree.has_pending_widget_availability());
        assert!(!f.control().needs_update());
        assert!(AggregateSummary::new(5, 4).is_err());
        assert_eq!(f.control().summary(), AggregateSummary::new(1, 4).unwrap());
        f.tree.request_widget_enabled_handle(&handle, false).unwrap();
        f.project(4, 4);
        assert!(!f.control().is_disabled());
        assert_eq!(f.control().summary().selected(), 1);
        f.frame();
        assert!(f.control().is_disabled() && !f.control().focusable());
        f.tree.request_widget_enabled_handle(&handle, true).unwrap();
        f.frame();
        assert!(f.control().focusable());
        f.project(0, 0);
        f.frame();
        assert!(f.control().is_disabled() && !f.control().accepts_keyboard_activation());
        f.tree.request_widget_enabled_handle(&handle, false).unwrap();
        f.project(0, 6);
        f.frame();
        assert!(f.control().is_disabled(), "data never clears the explicit gate");
        f.tree.request_widget_enabled_handle(&handle, true).unwrap();
        f.frame();
        assert!(!f.control().is_disabled());
        assert_eq!(f.control().id(), id);
        assert!(!f.control().capture_eligible());
    }
}

#[test]
fn aggregate_checkbox_availability_coalesces_complete_inputs_in_both_orders() {
    for theme in [Theme::dark(), Theme::light()] {
        for summary_first in [true, false] {
            let initial = AggregateSummary::new(1, 3).unwrap();
            let mut f = Fixture::with_inputs(theme.clone(), false, initial, true);
            let handle = f.tree.widget_handle::<AggregateCheckbox>(f.node).unwrap();
            let summary = AggregateSummary::default();
            if summary_first {
                f.tree.request_aggregate_summary(&handle, summary).unwrap();
                f.tree.request_widget_enabled_handle(&handle, false).unwrap();
            } else {
                f.tree.request_widget_enabled_handle(&handle, false).unwrap();
                f.tree.request_aggregate_summary(&handle, summary).unwrap();
            }
            assert_eq!(f.control().summary(), initial);
            assert!(f.control().explicit_enabled());
            f.frame();
            assert_eq!(f.control().summary(), summary);
            assert!(!f.control().explicit_enabled() && f.control().is_disabled());
            f.project(4, 4);
            f.frame();
            assert_eq!(f.control().summary(), AggregateSummary::new(4, 4).unwrap());
            assert!(f.control().is_disabled(), "membership cannot undo an explicit disable");
            f.project(0, 0);
            f.tree.request_widget_enabled_handle(&handle, true).unwrap();
            f.frame();
            assert!(f.control().explicit_enabled() && f.control().is_disabled());
            f.tree.request_widget_enabled_handle(&handle, false).unwrap();
            f.frame();
            assert!(!f.control().explicit_enabled());
            f.project(2, 5);
            f.frame();
            assert!(f.control().is_disabled());
            f.tree.request_widget_enabled_handle(&handle, true).unwrap();
            f.frame();
            assert!(!f.control().is_disabled());
            assert!(f.requests.borrow().is_empty());

            let owner = f.tree.widget_id_for_node(f.node).unwrap();
            f.pointer(true, PointerButton::Primary, Point::new(8.0, 12.0));
            let accepted = f.control().summary();
            let epoch = f.tree.node(f.node).unwrap().layout_epoch;
            if summary_first {
                f.project(0, 0);
                f.tree.request_widget_enabled_handle(&handle, false).unwrap();
                f.tree.request_aggregate_summary(&handle, accepted).unwrap();
                f.tree.request_widget_enabled_handle(&handle, true).unwrap();
            } else {
                f.tree.request_widget_enabled_handle(&handle, false).unwrap();
                f.project(0, 0);
                f.tree.request_widget_enabled_handle(&handle, true).unwrap();
                f.tree.request_aggregate_summary(&handle, accepted).unwrap();
            }
            let result = f.settle();
            assert!(result.0.is_empty() && result.1.is_empty(), "final equal inputs are inert");
            assert_eq!(f.control().summary(), accepted);
            assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(owner));
            assert!(!f.domains.primary_state().pointer_capture_manager.active_pointers().is_empty());
            assert!(f.control().control.value.active());
            assert_eq!(f.tree.node(f.node).unwrap().layout_epoch, epoch);
            f.pointer(false, PointerButton::Primary, Point::new(8.0, 12.0));
            assert_eq!(f.requests.borrow().len(), 1);
        }
    }
}

#[test]
fn aggregate_checkbox_cutoff_publishes_values_without_retiring_an_unchanged_gate() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut f = Fixture::new(theme, false);
        let owner = f.tree.widget_id_for_node(f.node).unwrap();
        let handle = f.tree.widget_handle::<AggregateCheckbox>(f.node).unwrap();
        let epoch = f.tree.node(f.node).unwrap().layout_epoch;
        let fragment = f.harness.local_fragment(owner).unwrap();
        f.tree.request_aggregate_summary(&handle, f.control().summary()).unwrap();
        assert!(!f.tree.has_pending_widget_availability());
        f.frame();
        assert!(std::sync::Arc::ptr_eq(&fragment, &f.harness.local_fragment(owner).unwrap()));
        assert_eq!(f.tree.node(f.node).unwrap().layout_epoch, epoch);
        f.pointer(true, PointerButton::Primary, Point::new(8.0, 12.0));
        f.project(2, 6);
        assert_eq!(f.control().summary(), AggregateSummary::new(1, 3).unwrap());
        f.frame();
        assert_eq!(f.control().summary(), AggregateSummary::new(2, 6).unwrap());
        assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(owner));
        assert!(!f.domains.primary_state().pointer_capture_manager.active_pointers().is_empty());
        assert!(f.control().control.value.active());
        assert_eq!(f.tree.node(f.node).unwrap().layout_epoch, epoch);
        f.pointer(false, PointerButton::Primary, Point::new(8.0, 12.0));
        assert_eq!(f.requests.borrow().len(), 1);
        f.project(0, 0);
        f.frame();
        let fragment = f.harness.local_fragment(owner).unwrap();
        f.tree.request_widget_enabled_handle(&handle, false).unwrap();
        f.frame();
        assert!(!f.control().explicit_enabled());
        assert!(std::sync::Arc::ptr_eq(&fragment, &f.harness.local_fragment(owner).unwrap()), "closed explicit policy changes have no visible work");
        assert_eq!(f.tree.node(f.node).unwrap().layout_epoch, epoch);
        assert_eq!(f.requests.borrow().len(), 1);
    }
}

#[test]
fn aggregate_checkbox_emptying_uses_the_existing_next_focus_owner() {
    let mut f = Fixture::new(Theme::dark(), false);
    let peer = f
        .tree
        .add_child(f.root, Box::new(crate::widgets::button::Button::with_text("Continue")), None, 1);
    f.frame();
    let peer_owner = f.tree.widget_id_for_node(peer).unwrap();
    f.pointer(true, PointerButton::Primary, Point::new(8.0, 12.0));
    f.project(0, 0);
    f.frame();
    assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(peer_owner));
    assert!(f.domains.primary_state().pointer_capture_manager.active_pointers().is_empty());
    assert_eq!(f.domains.primary_state().keyboard_mode, crate::core::event::KeyboardAuthorityMode::Navigation);
    f.project(1, 3);
    f.frame();
    assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(peer_owner));
    f.pointer(false, PointerButton::Primary, Point::new(8.0, 12.0));
    assert_eq!(f.requests.borrow().len(), 1);
}

#[test]
fn aggregate_checkbox_summary_request_qualifies_phase_type_and_concrete_lifetime() {
    use crate::core::{
        rect_authority::{LayoutAuthorityGuard, PaintAuthorityGuard},
        widget_tree::{WidgetAccessError, WidgetAvailabilityError, WidgetAvailabilityRequestError},
    };
    let mut f = Fixture::new(Theme::dark(), false);
    let handle = f.tree.widget_handle::<AggregateCheckbox>(f.node).unwrap();
    let initial = f.control().summary();
    assert_eq!(f.tree.request_widget_read_only(f.node, true), Err(WidgetAvailabilityError::ReadOnlyUnsupported));
    assert!(!f.tree.has_pending_widget_availability());
    {
        let _phase = PaintAuthorityGuard::enter();
        assert_eq!(f.tree.request_aggregate_summary(&handle, initial), Err(WidgetAvailabilityRequestError::Access(WidgetAccessError::WrongPhase)));
    }
    {
        let _phase = LayoutAuthorityGuard::enter();
        assert_eq!(f.tree.request_aggregate_summary(&handle, initial), Err(WidgetAvailabilityRequestError::Access(WidgetAccessError::WrongPhase)));
    }
    let mut other = Fixture::new(Theme::light(), false);
    assert_eq!(other.tree.request_aggregate_summary(&handle, initial), Err(WidgetAvailabilityRequestError::Access(WidgetAccessError::WrongTree)));
    f.project(0, 0);
    let logical = f.tree.widget_id_for_node(f.node).unwrap();
    let old_mount = f.tree.concrete_mount(logical).unwrap();
    f.tree
        .replace_widget_only(f.node, Box::new(AggregateCheckbox::new(AggregateSummary::new(4, 4).unwrap()).with_disabled(true)));
    let successor = f.tree.widget_handle::<AggregateCheckbox>(f.node).unwrap();
    assert_eq!(f.tree.widget_id_for_node(f.node), Some(logical));
    assert_ne!(f.tree.concrete_mount(logical).unwrap(), old_mount);
    let dirty = {
        let node = f.tree.node(f.node).unwrap();
        (node.dirty_layout, node.dirty_paint)
    };
    assert_eq!(f.tree.request_aggregate_summary(&handle, initial), Err(WidgetAvailabilityRequestError::Access(WidgetAccessError::RetiredMount)));
    let result = f.settle();
    assert!(result.0.is_empty());
    assert_eq!(result.1, vec![(logical, WidgetAvailabilityError::ObsoleteMount)]);
    assert_eq!(
        f.tree
            .read_widget(&successor, |control| (control.summary(), control.explicit_enabled()))
            .unwrap(),
        (AggregateSummary::new(4, 4).unwrap(), false)
    );
    let node = f.tree.node(f.node).unwrap();
    assert_eq!((node.dirty_layout, node.dirty_paint), dirty);
    assert_eq!(f.domains.primary_state().focus_manager.focused(), None);
    assert!(f.domains.primary_state().pointer_capture_manager.active_pointers().is_empty());
    assert!(f.requests.borrow().is_empty());
}

#[test]
fn aggregate_checkbox_root_cutoff_keeps_explicit_empty_policy_independent() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut f = Fixture::with_inputs(theme, false, AggregateSummary::default(), false);
        let handle = f.tree.widget_handle::<AggregateCheckbox>(f.node).unwrap();
        assert!(f.control().is_disabled() && !f.control().explicit_enabled());
        // Independent settlement roots remain subtrees of one lawful tree root.
        let other_root = f.tree.add_child(f.root, Box::new(Flex::column()), None, 1);
        let other_node = f
            .tree
            .add_child(other_root, Box::new(AggregateCheckbox::new(AggregateSummary::new(1, 2).unwrap())), None, 0);
        let other = f.tree.widget_handle::<AggregateCheckbox>(other_node).unwrap();
        f.project(2, 4);
        f.tree.request_aggregate_summary(&other, AggregateSummary::default()).unwrap();
        let result = crate::core::app::settle_test_widget_availability_in_root(
            &mut f.tree,
            &mut f.router,
            &mut f.fusion,
            f.domains.primary_state_mut(),
            &mut f.text,
            f.node,
            true,
        );
        assert!(result.rejected.is_empty());
        assert_eq!(result.changed, vec![f.tree.widget_id_for_node(f.node).unwrap()]);
        assert_eq!(f.control().summary(), AggregateSummary::new(2, 4).unwrap());
        assert!(f.control().is_disabled(), "publishing nonempty data keeps the construction policy");
        assert_eq!(f.tree.read_widget(&other, |control| control.summary()).unwrap(), AggregateSummary::new(1, 2).unwrap());
        assert!(f.tree.has_pending_widget_availability_in_root(other_root));
        f.tree.request_widget_enabled_handle(&handle, true).unwrap();
        let result = crate::core::app::settle_test_widget_availability_in_root(
            &mut f.tree,
            &mut f.router,
            &mut f.fusion,
            f.domains.primary_state_mut(),
            &mut f.text,
            other_root,
            false,
        );
        assert!(result.rejected.is_empty());
        assert!(f.control().is_disabled(), "another root cannot publish this explicit input");
        assert!(
            f.tree
                .read_widget(&other, |control| control.is_disabled() && control.summary().total() == 0)
                .unwrap()
        );
        assert!(f.settle().1.is_empty());
        assert!(!f.control().is_disabled());
        assert!(f.requests.borrow().is_empty());
    }
}

#[test]
fn aggregate_checkbox_primary_down_keyboard_requests_do_not_speculate_or_repeat() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut f = Fixture::new(theme, false);
        let owner = f.tree.widget_id_for_node(f.node).unwrap();
        let rect = f.tree.get_absolute_paint_rect(f.node).unwrap();
        let inside = Point::new(rect.right() - 3.0, rect.center().y);
        assert_eq!(f.tree.hit_test(inside.x, inside.y).unwrap().widget_id, owner, "the integrated caption is the same target");
        f.pointer(true, PointerButton::Secondary, inside);
        f.pointer(false, PointerButton::Secondary, inside);
        assert!(f.requests.borrow().is_empty());
        f.pointer(true, PointerButton::Primary, inside);
        assert_eq!(&*f.requests.borrow(), &[true]);
        assert_eq!(f.control().summary().selected(), 1, "a refused/unpublished request leaves the partial value intact");
        f.pointer(false, PointerButton::Primary, inside);
        assert_eq!(f.requests.borrow().len(), 1);
        f.project(3, 3);
        f.frame();
        assert_eq!(f.requests.borrow().len(), 1, "acceptance is silent");
        f.pointer(true, PointerButton::Primary, inside);
        f.pointer(false, PointerButton::Primary, Point::new(rect.right() + 20.0, inside.y));
        assert_eq!(&*f.requests.borrow(), &[true, false]);
        assert_eq!(f.control().summary().selected(), 3, "outside release cannot invent accepted data");
        f.router.request_focus_for_widget(&mut f.tree, owner, f.domains.primary_state_mut());
        f.key(true, false);
        f.key(true, true);
        f.key(false, false);
        assert_eq!(&*f.requests.borrow(), &[true, false, false]);
        assert_ne!(f.domains.primary_state().keyboard_mode, crate::core::event::KeyboardAuthorityMode::Capture);
        f.project(0, 0);
        f.frame();
        f.key(true, false);
        f.key(false, false);
        assert_eq!(f.requests.borrow().len(), 3);
        assert!(!f.control().control.value.active() && !f.control().control.value.focused);
    }
}

#[test]
fn aggregate_checkbox_touch_tap_cancel_pan_and_availability_are_qualified() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut f = Fixture::new(theme.clone(), false);
        let point = Point::new(8.0, 12.0);
        f.touch(1, TouchPhase::Started, point);
        assert!(f.requests.borrow().is_empty());
        f.touch(1, TouchPhase::Ended, point);
        assert_eq!(&*f.requests.borrow(), &[true]);
        f.touch(2, TouchPhase::Started, point);
        f.touch(2, TouchPhase::Cancelled, point);
        assert_eq!(f.requests.borrow().len(), 1);
        f.touch(3, TouchPhase::Started, point);
        f.project(0, 0);
        f.frame();
        f.touch(3, TouchPhase::Ended, point);
        assert_eq!(f.requests.borrow().len(), 1);
        f.project(3, 3);
        f.frame();
        f.touch(4, TouchPhase::Started, point);
        f.touch(4, TouchPhase::Ended, point);
        assert_eq!(&*f.requests.borrow(), &[true, false]);
        let mut pan = Fixture::new(theme, true);
        pan.touch(7, TouchPhase::Started, Point::new(8.0, 8.0));
        pan.touch(7, TouchPhase::Moved, Point::new(8.0, -50.0));
        pan.touch(7, TouchPhase::Ended, Point::new(8.0, -50.0));
        assert!(pan.requests.borrow().is_empty(), "the ordinary ScrollArea owns the pan");
    }
}

#[test]
fn aggregate_checkbox_mark_and_label_share_stock_geometry_in_both_palettes() {
    fn leaves(nodes: &[SceneNode]) -> Vec<&SceneNode> {
        nodes
            .iter()
            .flat_map(|node| match node {
                SceneNode::Clip(group) => leaves(&group.children),
                SceneNode::Layer(group) => leaves(&group.children),
                SceneNode::RetainedFragment(group) => leaves(&group.children),
                _ => vec![node],
            })
            .collect()
    }
    for theme in [Theme::dark(), Theme::light()] {
        let mut f = Fixture::new(theme.clone(), false);
        let owner = f.tree.widget_id_for_node(f.node).unwrap();
        let original_id = f.control().id();
        let rect = f.tree.get_absolute_paint_rect(f.node).unwrap();
        let (size, width) = visual::measure(&theme, &mut f.text, Some("Include destinations"), Constraints::tight(f.size));
        assert_eq!(rect.width, size.width);
        assert_eq!(f.control().control.cached_content_width, width);
        let fragment = f.harness.local_fragment(owner).unwrap();
        let nodes = leaves(&fragment);
        let line = nodes
            .iter()
            .find_map(|node| if let SceneNode::Line(line) = node { Some(line) } else { None })
            .unwrap();
        let geom = &theme.geometry.checkbox;
        assert_eq!(line.a.y, line.b.y);
        assert_eq!(line.a.y, rect.center().y);
        assert_eq!(line.a.x, rect.x + geom.checkmark_inset);
        assert_eq!(line.b.x, rect.x + geom.size - geom.checkmark_inset);
        assert_eq!(line.width, geom.checkmark_thickness);
        assert!(
            nodes
                .iter()
                .any(|node| matches!(node, SceneNode::Text(text) if text.text == "Include destinations"))
        );
        f.project(3, 3);
        f.frame();
        let full = f.harness.local_fragment(owner).unwrap();
        assert!(!leaves(&full).iter().any(|node| matches!(node, SceneNode::Line(line) if line.a.y == line.b.y)));
        assert!(leaves(&full).iter().any(|node| matches!(node, SceneNode::LuminousContour(_))), "full uses the actual stock check");
        f.project(0, 3);
        f.frame();
        let empty = f.harness.local_fragment(owner).unwrap();
        assert!(
            !leaves(&empty)
                .iter()
                .any(|node| matches!(node, SceneNode::Line(_) | SceneNode::LuminousContour(_)))
        );
        f.frame();
        assert!(std::sync::Arc::ptr_eq(&empty, &f.harness.local_fragment(owner).unwrap()));
        assert!(!f.control().needs_update() && !f.control().needs_animation());
        assert_eq!(f.control().id(), original_id);
        assert_eq!(f.tree.get_absolute_paint_rect(f.node).unwrap(), rect);
    }
}
