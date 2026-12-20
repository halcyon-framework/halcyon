use super::*;
use crate::{
    core::{
        composition::{mount, widget},
        event::{InteractionDomains, KeyState, KeyboardKeyReservation, PhysicalKeyCode, RawButtonState, UiInteractionPolicy},
        widget_availability::apply_pending_widget_availability,
        widget_tree::WidgetHandle,
    },
    runtime::{
        actions::ActionId,
        binding_registry::{Binding, BindingLayer, BindingPriority, InputPattern},
    },
    widgets::readout::{LabelValueReadout, StatusBadge},
};

#[path = "../../../examples/availability_support/discrete_activation.rs"]
mod discrete_activation;
use discrete_activation::{ActivationCounter, CounterObservation};

struct KeyCounterMounts {
    first:   WidgetHandle<ActivationCounter>,
    second:  WidgetHandle<ActivationCounter>,
    compact: WidgetHandle<StatusBadge>,
    passive: WidgetHandle<LabelValueReadout>,
}

struct KeyCounterScreen {
    host:          ScreenHost,
    mounts:        Rc<RefCell<Option<KeyCounterMounts>>>,
    compact_calls: Rc<Cell<u32>>,
    consume_up:    Rc<Cell<bool>>,
}

impl Screen for KeyCounterScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let column = cx.mount_child(Box::new(crate::widgets::flex::Flex::column().with_spacing(8.0)));
        let first = mount(cx.tree, column, widget(ActivationCounter::new(0, true)).capture()).unwrap();
        let second = mount(cx.tree, column, widget(ActivationCounter::new(10, true)).capture()).unwrap();
        let calls = Rc::clone(&self.compact_calls);
        let compact = mount(cx.tree, column, widget(StatusBadge::new("Action").on_click(move || calls.set(calls.get() + 1))).capture()).unwrap();
        let passive = mount(cx.tree, column, widget(LabelValueReadout::new("Selection", "Ready")).capture()).unwrap();
        self.mounts.replace(Some(KeyCounterMounts {
            first,
            second,
            compact,
            passive,
        }));
        &mut self.host
    }

    fn handle_input(&mut self, event: &FusedInputEvent, _: &mut ScreenContext<'_>) -> bool {
        matches!(event, FusedInputEvent::KeyUp { .. }) && self.consume_up.get()
    }
}

#[test]
fn hal425b_public_discrete_raw_keys_and_retirement() {
    use KeyCode::{Character, Enter, Space};
    use PhysicalKeyCode as Physical;

    for policy in [UiInteractionPolicy::NavigationAndCapture, UiInteractionPolicy::PointerDriven] {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mounts = Rc::new(RefCell::new(None));
        let compact_calls = Rc::new(Cell::new(0));
        let consume_up = Rc::new(Cell::new(false));
        let theme = Theme::light();
        let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
        app.push_screen(Box::new(KeyCounterScreen {
            host:          ScreenHost::new(),
            mounts:        mounts.clone(),
            compact_calls: compact_calls.clone(),
            consume_up:    consume_up.clone(),
        }));
        app.rebuild_active_view(&mut tree);
        let KeyCounterMounts {
            first,
            second,
            compact,
            passive,
        } = mounts.borrow_mut().take().unwrap();
        let first_node = tree.resolve_widget(&first).unwrap();
        let second_node = tree.resolve_widget(&second).unwrap();
        let compact_node = tree.resolve_widget(&compact).unwrap();
        let first_owner = tree.widget_id_for_node(first_node).unwrap();
        let second_owner = tree.widget_id_for_node(second_node).unwrap();
        let compact_owner = tree.widget_id_for_node(compact_node).unwrap();
        assert!(tree.read_widget(&passive, |widget| widget.discrete_activation_state().is_none()).unwrap());
        assert!(tree.read_widget(&compact, |widget| widget.discrete_activation_state().is_some()).unwrap());
        let observe = |tree: &WidgetTree, handle: &WidgetHandle<ActivationCounter>| -> CounterObservation {
            tree.read_widget(handle, ActivationCounter::observation).unwrap()
        };
        let compact_armed = |tree: &WidgetTree| {
            tree.read_widget(&compact, |widget| widget.discrete_activation_state().unwrap().keyboard_armed())
                .unwrap()
        };
        let mut text = FontManagerTextEngine::new();
        let mut router = EventRouter::new();
        let mut domains = InteractionDomains::with_ui_interaction_policy(policy);
        let mut fusion = InputFusion::new();
        let mut retained = RetainedSceneTestHarness::new();
        let mut frame_index = 0;
        let time = Instant::now();
        let mut input_time = time;
        macro_rules! frame {
            () => {{
                test_begin_frame_layout_tracking();
                frame_index += 1;
                retained.frame_with_gesture_sessions(
                    &mut tree,
                    root,
                    Constraints::tight(Size::new(320.0, 240.0)),
                    &theme,
                    &mut text,
                    &crate::core::icons::builtin_registry(),
                    &FrameTime {
                        now: time + Duration::from_millis(frame_index * 16),
                        dt: Duration::from_millis(16),
                        frame_index,
                        reason: FrameReason::Input,
                    },
                    None,
                    &mut domains,
                    WindowId::PRIMARY,
                    &mut router,
                    &mut fusion,
                )
            }};
        }
        macro_rules! raw {
            ($event:expr) => {{
                dispatch_physical_raw(&mut app, &mut tree, &mut router, domains.primary_state_mut(), &mut fusion, &mut text, $event);
            }};
        }
        macro_rules! key {
            ($logical:expr, $physical:expr, $state:expr, $repeat:expr) => {
                key!($logical, $physical, $state, $repeat, None, Modifiers::default())
            };
            ($logical:expr, $physical:expr, $state:expr, $repeat:expr, $reservation:expr, $modifiers:expr) => {{
                input_time += Duration::from_millis(16);
                raw!(RawInputEvent::Key {
                    window_id:    WindowId::PRIMARY,
                    time:         input_time,
                    key_code:     $logical,
                    physical_key: $physical,
                    reservation:  $reservation,
                    state:        $state,
                    repeat:       $repeat,
                    modifiers:    $modifiers,
                });
            }};
        }
        macro_rules! down {
            ($logical:expr, $physical:expr) => {
                key!($logical, $physical, KeyState::Down, false)
            };
        }
        macro_rules! up {
            ($logical:expr, $physical:expr) => {
                key!($logical, $physical, KeyState::Up, false)
            };
        }
        macro_rules! settle {
            ($owner:expr) => {{
                let result = apply_pending_widget_availability(
                    &mut tree,
                    &mut router,
                    &mut fusion,
                    domains.primary_state_mut(),
                    &mut app.context.registry.binding_registry,
                    &mut text,
                );
                assert!(result.rejected.is_empty());
                assert_eq!(result.changed, vec![$owner]);
            }};
        }
        frame!();
        router.request_focus_for_widget(&mut tree, first_owner, domains.primary_state_mut());
        frame!();
        let keyboard_allowed = policy == UiInteractionPolicy::NavigationAndCapture;

        if keyboard_allowed {
            down!(Enter, Physical::Enter);
            assert_eq!(domains.primary_state().swallow_text_at, Some(input_time));
            assert_eq!(observe(&tree, &first).last_activation_key, Some((Enter, Physical::Enter)));
            assert!(observe(&tree, &first).keyboard_armed);
            // Neither another Down nor a repeat changes the original arm.
            down!(Space, Physical::Space);
            key!(Enter, Physical::Enter, KeyState::Down, true);
            up!(Enter, Physical::Space);
            up!(Space, Physical::Space);
            assert!(observe(&tree, &first).keyboard_armed);
            assert_eq!(observe(&tree, &first).count, 0);
            up!(Character('x'), Physical::Enter);
            up!(Enter, Physical::Enter);
            assert_eq!(observe(&tree, &first).count, 1);
            assert!(!observe(&tree, &first).keyboard_armed);

            down!(Space, Physical::Unknown);
            up!(Enter, Physical::Unknown);
            assert!(observe(&tree, &first).keyboard_armed);
            up!(Space, Physical::Unknown);
            assert_eq!(observe(&tree, &first).count, 2);
            down!(Enter, Physical::Enter);
            up!(Enter, Physical::Unknown);
            assert!(!observe(&tree, &first).keyboard_armed);
            assert_eq!(observe(&tree, &first).count, 2);
            down!(Space, Physical::Unknown);
            up!(Space, Physical::Space);
            assert!(!observe(&tree, &first).keyboard_armed);
            assert_eq!(observe(&tree, &first).count, 2);

            // An ordinary authored binding outside the legacy release class
            // receives and pairs the actual admitted raw identity.
            app.context.registry.binding_registry.add(Binding {
                pattern:   InputPattern::from_physical_key_modifiers(Physical::KeyC, Modifiers::default()).unwrap(),
                action_id: ActionId::ACTIVATE,
                layer:     BindingLayer::Runtime,
                priority:  BindingPriority::Normal,
                tag:       None,
            });
            down!(Character('c'), Physical::KeyC);
            assert_eq!(observe(&tree, &first).last_activation_key, Some((Character('c'), Physical::KeyC)));
            up!(Character('c'), Physical::KeyC);
            assert_eq!(observe(&tree, &first).count, 3);

            down!(Character('c'), Physical::KeyC);
            key!(
                Character('c'),
                Physical::KeyC,
                KeyState::Up,
                false,
                Some(KeyboardKeyReservation::Clipboard),
                Modifiers {
                    meta: true,
                    ..Modifiers::default()
                }
            );
            assert!(!observe(&tree, &first).keyboard_armed);
            up!(Character('c'), Physical::KeyC);
            assert_eq!(observe(&tree, &first).count, 3);

            down!(Space, Physical::Space);
            consume_up.set(true);
            up!(Space, Physical::Space);
            consume_up.set(false);
            assert!(!observe(&tree, &first).keyboard_armed);
            up!(Space, Physical::Space);
            assert_eq!(observe(&tree, &first).count, 3);
        } else {
            down!(Enter, Physical::Enter);
            key!(Enter, Physical::Enter, KeyState::Down, true);
            up!(Enter, Physical::Enter);
            assert!(!observe(&tree, &first).keyboard_armed);
            assert_eq!(observe(&tree, &first).last_activation_key, None);
            assert_eq!(observe(&tree, &first).count, 0);
        }

        let count = observe(&tree, &first).count;
        let second_mount = tree.concrete_mount(second_owner).unwrap();
        down!(Space, Physical::Space);
        assert_eq!(observe(&tree, &first).keyboard_armed, keyboard_allowed);
        tree.request_widget_enabled_handle(&first, false).unwrap();
        assert_eq!(observe(&tree, &first).keyboard_armed, keyboard_allowed);
        assert!(observe(&tree, &first).enabled);
        settle!(first_owner);
        assert!(!observe(&tree, &first).enabled && !observe(&tree, &first).keyboard_armed);
        if keyboard_allowed {
            assert_eq!(observe(&tree, &first).last_retired_enabled, Some(true));
        }
        assert_eq!(domains.primary_state().focus_manager.focused(), Some(second_owner));
        key!(Space, Physical::Space, KeyState::Down, true);
        up!(Space, Physical::Space);
        assert!(!observe(&tree, &second).keyboard_armed);
        assert_eq!(observe(&tree, &second).count, 10);
        tree.request_widget_enabled_handle(&first, true).unwrap();
        settle!(first_owner);
        assert_eq!(tree.concrete_mount(second_owner).unwrap(), second_mount);

        down!(Space, Physical::Space);
        up!(Space, Physical::Space);
        assert_eq!(observe(&tree, &second).count, 10 + u64::from(keyboard_allowed));
        router.request_focus_for_widget(&mut tree, first_owner, domains.primary_state_mut());
        up!(Space, Physical::Space);
        assert_eq!(observe(&tree, &first).count, count);
        down!(Space, Physical::Space);
        up!(Space, Physical::Space);
        assert_eq!(observe(&tree, &first).count, count + u64::from(keyboard_allowed));

        // A compact readout is the same admitted repeat/retirement role.
        down!(Enter, Physical::Enter);
        router.request_focus_for_widget(&mut tree, compact_owner, domains.primary_state_mut());
        key!(Enter, Physical::Enter, KeyState::Down, true);
        assert!(!compact_armed(&tree));
        up!(Enter, Physical::Enter);
        assert_eq!(compact_calls.get(), 0);
        down!(Enter, Physical::Enter);
        assert_eq!(compact_armed(&tree), keyboard_allowed);
        up!(Enter, Physical::Space);
        assert_eq!(compact_armed(&tree), keyboard_allowed);
        up!(Enter, Physical::Enter);
        assert_eq!(compact_calls.get(), u32::from(keyboard_allowed));
        assert!(!observe(&tree, &first).keyboard_armed && !compact_armed(&tree));

        // The pointer-driven policy still permits the identical public
        // control's actual ordinary pointer activation.
        if !keyboard_allowed {
            let position = tree.get_absolute_paint_rect(second_node).unwrap().center();
            for state in [RawButtonState::Pressed, RawButtonState::Released] {
                input_time += Duration::from_millis(16);
                raw!(RawInputEvent::PointerButton {
                    window_id: WindowId::PRIMARY,
                    time: input_time,
                    device: PointerDevice::Mouse,
                    button: PointerButton::Primary,
                    state,
                    position
                });
            }
            assert_eq!(observe(&tree, &second).count, 11);
        }
        frame!();
        println!("HAL425B {policy:?}: raw identity, suppression, retirement, successor and fresh activation");
    }
}
