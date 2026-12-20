use super::*;
use crate::{
    core::{
        app::{
            FrameReason, FrameTime, RetainedSceneTestFrame, RetainedSceneTestHarness, app_root_overlay_input_tests::dispatch_physical_raw,
            test_begin_frame_layout_tracking,
        },
        composition::{mount, widget},
        event::{
            EventPhase, InteractionDomains, KeyCode, KeyEvent, KeyState, Modifiers, PhysicalKeyCode, PointerButton, PointerDevice, RawButtonState,
            RawInputEvent,
        },
        event_router::EventRouter,
        icon::IconId,
        input_fusion::InputFusion,
        math::Point,
        rect_authority::{LayoutAuthorityGuard, PaintAuthorityGuard},
        scene::SceneNode,
        widget_availability::apply_pending_widget_availability,
    },
    model::form_binder::FormBinder,
    platform::font_manager_text_engine::FontManagerTextEngine,
    utils::id::TreeWidgetId,
    widgets::{combo_box::ComboBox, label::Label, readout::StatusBadge, text_field::TextField},
};
use std::{sync::Arc, time::Duration};
use web_time::Instant;

#[path = "../../../../examples/availability_support/managed_action.rs"]
mod managed_action;
use managed_action::{ADD_CREDIT, CreditCommand, CreditHost, CreditMounts, CreditRecord, CreditScreen, ManagedActionControl, Offer};

struct Fixture {
    app:             AppRoot,
    tree:            WidgetTree,
    root:            NodeId,
    host:            CreditHost,
    mounts:          CreditMounts,
    router:          EventRouter,
    domains:         InteractionDomains,
    fusion:          InputFusion,
    text:            FontManagerTextEngine,
    retained:        RetainedSceneTestHarness,
    time:            Instant,
    frame_index:     u64,
    published_theme: Theme,
}

impl Fixture {
    fn new() -> Self {
        let host = CreditHost::default();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut app = AppRoot::new(AppContext::new(Theme::light()), root);
        app.push_screen(Box::new(CreditScreen::new(host.clone())));
        app.rebuild_active_view(&mut tree);
        let mounts = host.mounts().expect("public host mounted its real controls");
        let router = EventRouter::new();
        let mut f = Self {
            app,
            tree,
            root,
            host,
            mounts,
            router,
            domains: InteractionDomains::new(),
            fusion: InputFusion::new(),
            text: FontManagerTextEngine::new(),
            retained: RetainedSceneTestHarness::new(),
            time: Instant::now(),
            frame_index: 0,
            published_theme: Theme::light(),
        };
        f.settle();
        f.frame();
        f.frame();
        f
    }

    fn availability(&mut self) -> Vec<TreeWidgetId> {
        let result = apply_pending_widget_availability(
            &mut self.tree,
            &mut self.router,
            &mut self.fusion,
            self.domains.primary_state_mut(),
            &mut self.app.context.registry.binding_registry,
            &mut self.text,
        );
        assert!(result.rejected.is_empty());
        result.changed
    }

    fn settle(&mut self) {
        self.app
            .flush_pending_actions_with_composite_editors(&mut self.tree, &mut self.router, self.domains.primary_state_mut(), &mut self.text);
        self.app
            .process_nav_queue_with_actions(&mut self.tree, &mut self.router, self.domains.primary_state_mut(), &mut self.text);
        self.availability();
        self.app.observe_action_route(&self.tree, self.domains.primary_state());
        self.app.publish_action_exposures(&mut self.tree);
        self.availability();
        self.app.context.publish_pending_theme(&mut self.published_theme, &mut self.tree, self.root);
    }

    fn frame(&mut self) -> RetainedSceneTestFrame {
        test_begin_frame_layout_tracking();
        self.frame_index += 1;
        self.time += Duration::from_secs(1);
        self.retained.frame_with_gesture_sessions(
            &mut self.tree,
            self.root,
            Constraints::tight(Size::new(780.0, 420.0)),
            &self.published_theme,
            &mut self.text,
            &crate::core::icons::builtin_registry(),
            &FrameTime {
                now:         self.time,
                dt:          Duration::from_secs(1),
                frame_index: self.frame_index,
                reason:      FrameReason::Input,
            },
            None,
            &mut self.domains,
            WindowId::PRIMARY,
            &mut self.router,
            &mut self.fusion,
        )
    }

    fn node<W: Widget>(&self, handle: &WidgetHandle<W>) -> NodeId {
        self.tree.resolve_widget(handle).unwrap()
    }

    fn owner<W: Widget>(&self, handle: &WidgetHandle<W>) -> TreeWidgetId {
        self.tree.widget_id_for_node(self.node(handle)).unwrap()
    }

    fn center<W: Widget>(&self, handle: &WidgetHandle<W>) -> Point {
        self.tree.get_absolute_paint_rect(self.node(handle)).unwrap().center()
    }

    fn projection<W: Widget>(&self, handle: &WidgetHandle<W>) -> Option<ActionProjection> {
        self.tree
            .read_widget(handle, |widget| widget.discrete_activation_state().unwrap().action_projection().cloned())
            .unwrap()
    }

    fn armed<W: Widget>(&self, handle: &WidgetHandle<W>) -> (bool, bool) {
        self.tree
            .read_widget(handle, |widget| {
                let activation = widget.discrete_activation_state().unwrap();
                (activation.pointer_eligible(), activation.keyboard_armed())
            })
            .unwrap()
    }

    fn enabled<W: Widget>(&self, handle: &WidgetHandle<W>) -> bool {
        self.tree.admitted_widget_enabled(self.node(handle)).unwrap()
    }

    fn credits(&self) -> [u32; 2] {
        self.host.snapshot().credits
    }

    fn raw(&mut self, raw: RawInputEvent) {
        assert!(!self.tree.has_pending_widget_availability(), "settle the existing input cutoff before another original");
        dispatch_physical_raw(&mut self.app, &mut self.tree, &mut self.router, self.domains.primary_state_mut(), &mut self.fusion, &mut self.text, raw);
    }

    fn mouse(&mut self, position: Point, state: RawButtonState) {
        self.time += Duration::from_millis(32);
        self.raw(RawInputEvent::PointerButton {
            window_id: WindowId::PRIMARY,
            time: self.time,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
            state,
            position,
        });
    }

    fn click_pending<W: Widget>(&mut self, handle: &WidgetHandle<W>) {
        let position = self.center(handle);
        self.mouse(position, RawButtonState::Pressed);
        self.mouse(position, RawButtonState::Released);
    }

    fn click<W: Widget>(&mut self, handle: &WidgetHandle<W>) {
        self.click_pending(handle);
        self.settle();
        self.frame();
    }

    fn key(&mut self, state: KeyState) {
        self.time += Duration::from_millis(32);
        self.raw(RawInputEvent::Key {
            window_id: WindowId::PRIMARY,
            time: self.time,
            key_code: KeyCode::Space,
            physical_key: PhysicalKeyCode::Space,
            reservation: None,
            state,
            repeat: false,
            modifiers: Modifiers::default(),
        });
    }

    fn command(&mut self, command: CreditCommand) {
        self.host.request(command);
        self.settle();
        self.frame();
    }

    fn exposure(&self, amount: u32) -> ActionExposure {
        ActionExposure::new(ADD_CREDIT.request(amount), ActionTarget::current_subject(self.host.provider().unwrap()))
    }

    fn projection_pair(&self) -> (ActionProjection, ActionProjection) {
        let custom = self.projection(&self.mounts.managed).unwrap();
        let button = self.projection(&self.mounts.button).unwrap();
        assert_eq!((custom.action, &custom.facts, &custom.label, custom.icon), (button.action, &button.facts, &button.label, button.icon));
        assert_ne!(custom.activation, button.activation, "the two exact presentation mounts have independent delivery identities");
        (custom, button)
    }

    fn custom_scene(&self, label: &str) -> usize {
        let local = self.retained.local_fragment(self.owner(&self.mounts.managed)).unwrap();
        fn inspect(nodes: &[SceneNode], label: &str, found: &mut bool, paths: &mut usize) {
            for node in nodes {
                match node {
                    SceneNode::Text(text) => *found |= text.text == label,
                    SceneNode::Path(_) => *paths += 1,
                    SceneNode::Clip(clip) => inspect(&clip.children, label, found, paths),
                    SceneNode::Layer(layer) => inspect(&layer.children, label, found, paths),
                    SceneNode::RetainedFragment(fragment) => inspect(&fragment.children, label, found, paths),
                    _ => {}
                }
            }
        }
        let mut found = false;
        let mut paths = 0;
        inspect(&local, label, &mut found, &mut paths);
        assert!(found, "the current projected label is ordinary retained text");
        paths
    }
}

#[test]
fn hal425d_component_replacement_uses_real_update_layout_paint_and_action() {
    use crate::core::{appearance::*, layout::Padding};
    use managed_action::{ControlSkin, ManagedActionAppearance};
    let mut f = Fixture::new();
    let custom = f.mounts.managed.clone();
    let owner = f.owner(&custom);
    let peer = f.owner(&f.mounts.peer);
    let mount = f.tree.concrete_mount(owner).unwrap();
    let inspect = |f: &Fixture| f.tree.read_widget(&custom, |widget| widget.appearance_snapshot().unwrap().clone()).unwrap();
    let first = inspect(&f);
    assert_eq!(
        first
            .marks()
            .iter()
            .map(|mark| mark.request().input.selection().unwrap().selected)
            .collect::<Vec<_>>(),
        [false, true]
    );
    assert_eq!(first.marks()[0].request().selector, first.marks()[1].request().selector);
    assert!(matches!(first.body().request().selector.address().component, ComponentAddress::Product { .. }));
    assert!(
        first
            .marks()
            .iter()
            .all(|mark| !mark.composition().iter().any(|layer| layer.role == AppearanceRole::FocusCue))
    );

    let position = f.center(&custom);
    f.time += Duration::from_millis(32);
    f.raw(RawInputEvent::PointerMoved {
        window_id: WindowId::PRIMARY,
        time: f.time,
        device: PointerDevice::Mouse,
        position,
        delta: (0.0, 0.0),
    });
    f.frame();
    assert!(inspect(&f).body().request().input.component().hovered);
    f.mouse(position, RawButtonState::Pressed);
    f.frame();
    let armed = inspect(&f);
    assert!(armed.body().request().input.component().pressed);
    assert!(armed.body().request().input.framework().focused());
    assert_eq!(
        f.domains
            .primary_state()
            .pointer_capture_manager
            .current_capture(crate::core::event::PointerId::MOUSE),
        Some(owner)
    );
    let allocation = f.tree.get_absolute_paint_rect(f.node(&custom)).unwrap();
    let epoch = f.tree.node(f.node(&custom)).unwrap().layout_epoch;
    let token = f.projection(&custom).unwrap().activation;
    let peer_fragment = f.retained.local_fragment(peer).unwrap();
    let outline = ManagedActionAppearance::from_theme(&f.app.context.theme, ControlSkin::Outline, Padding::symmetric(12.0, 10.0), 10).unwrap();
    f.tree.update_widget(&custom, |widget, _| widget.set_appearance(outline)).unwrap().unwrap();
    assert_eq!(inspect(&f), armed, "requested styles publish only in ordinary Update");
    f.frame();
    let outlined = inspect(&f);
    assert_eq!(outlined.body().request().configuration.generation, 10);
    assert!(outlined.body().request().input.component().pressed);
    assert_ne!(outlined.body().paint_values(), armed.body().paint_values());
    assert_eq!(f.tree.get_absolute_paint_rect(f.node(&custom)).unwrap(), allocation);
    assert_eq!(f.tree.node(f.node(&custom)).unwrap().layout_epoch, epoch);
    assert!(Arc::ptr_eq(&peer_fragment, &f.retained.local_fragment(peer).unwrap()));
    assert_eq!(
        f.domains
            .primary_state()
            .pointer_capture_manager
            .current_capture(crate::core::event::PointerId::MOUSE),
        Some(owner)
    );

    fn leaves(nodes: &[SceneNode], output: &mut Vec<SceneNode>) {
        for node in nodes {
            match node {
                SceneNode::Clip(clip) => leaves(&clip.children, output),
                SceneNode::Layer(layer) => leaves(&layer.children, output),
                SceneNode::RetainedFragment(fragment) => leaves(&fragment.children, output),
                node => output.push(node.clone()),
            }
        }
    }
    let mut actual = Vec::new();
    leaves(&f.retained.local_fragment(owner).unwrap(), &mut actual);
    let focus: Vec<_> = actual
        .iter()
        .filter_map(|node| match node {
            SceneNode::BorderRect(value) if value.z_index == 9 => Some(value),
            _ => None,
        })
        .collect();
    assert_eq!(focus.len(), 1, "one body cue encloses the complete actual control");
    assert_eq!(focus[0].rect.width, allocation.width);
    assert_eq!(focus[0].rect.height, allocation.height);
    for z in [0, 1, 2, 3, 4, 5, 7, 8, 9] {
        assert!(
            actual.iter().any(|node| match node {
                SceneNode::RoundedRect(value) => value.z_index == z,
                SceneNode::BorderRect(value) => value.z_index == z,
                _ => false,
            }),
            "resolved layer {z} is actually drawn"
        );
    }
    f.mouse(position, RawButtonState::Released);
    f.settle();
    f.frame();
    assert_eq!(f.credits(), [1, 0]);
    assert_eq!(f.projection(&custom).unwrap().activation, token);
    let before_padding = f.tree.get_absolute_paint_rect(f.node(&custom)).unwrap();
    let roomy = ManagedActionAppearance::from_theme(&f.app.context.theme, ControlSkin::Outline, Padding::symmetric(22.0, 14.0), 11).unwrap();
    f.tree.update_widget(&custom, |widget, _| widget.set_appearance(roomy)).unwrap().unwrap();
    assert_eq!(f.tree.get_absolute_paint_rect(f.node(&custom)).unwrap(), before_padding);
    f.frame();
    let after_padding = f.tree.get_absolute_paint_rect(f.node(&custom)).unwrap();
    assert_eq!(after_padding.width, before_padding.width + 20.0);
    assert_eq!(after_padding.height, before_padding.height + 8.0);
    assert!(f.tree.node(f.node(&custom)).unwrap().layout_epoch > epoch);
    assert_eq!(inspect(&f).body().metrics().padding, Padding::symmetric(22.0, 14.0));
    assert_eq!(f.tree.concrete_mount(owner), Some(mount));

    let local = f.retained.local_fragment(owner).unwrap();
    let settled_epoch = f.tree.node(f.node(&custom)).unwrap().layout_epoch;
    let equal = ManagedActionAppearance::from_theme(&f.app.context.theme, ControlSkin::Outline, Padding::symmetric(22.0, 14.0), 12).unwrap();
    f.tree.update_widget(&custom, |widget, _| widget.set_appearance(equal)).unwrap().unwrap();
    assert!(!f.frame().scene_built);
    assert_eq!(inspect(&f).body().request().configuration.generation, 12);
    assert_eq!(f.tree.node(f.node(&custom)).unwrap().layout_epoch, settled_epoch);
    assert!(Arc::ptr_eq(&local, &f.retained.local_fragment(owner).unwrap()));
    f.click(&custom);
    assert_eq!(f.credits(), [2, 0]);
}

#[test]
fn hal425e_published_theme_preserves_actual_managed_press_focus_and_peers() {
    let mut f = Fixture::new();
    let custom = f.mounts.managed.clone();
    let owner = f.owner(&custom);
    let mount = f.tree.concrete_mount(owner).unwrap();
    let peer = f.tree.concrete_mount(f.owner(&f.mounts.peer)).unwrap();
    let token = f.projection(&custom).unwrap().activation;
    let position = f.center(&custom);
    f.mouse(position, RawButtonState::Pressed);
    f.frame();
    f.command(CreditCommand::TintTheme);
    assert!(f.armed(&custom).0);
    assert_eq!(f.projection(&custom).unwrap().activation, token);
    assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(owner));
    assert_eq!(
        f.domains
            .primary_state()
            .pointer_capture_manager
            .current_capture(crate::core::event::PointerId::MOUSE),
        Some(owner)
    );
    assert_eq!(f.tree.concrete_mount(owner), Some(mount));
    assert_eq!(f.tree.concrete_mount(f.owner(&f.mounts.peer)), Some(peer));
    let style = f.tree.read_widget(&custom, |widget| widget.appearance_snapshot().unwrap().clone()).unwrap();
    assert!(style.body().request().input.component().pressed, "the selected pressed case remains truthful");
    assert_eq!(style.body().request().configuration.generation, 2, "the explicitly regenerated snapshot published during the press");
    f.mouse(position, RawButtonState::Released);
    f.settle();
    f.frame();
    assert_eq!(f.credits(), [1, 0]);
}

#[test]
fn hal425d_failed_solid_profile_replacement_preserves_live_press_and_complete_selection() {
    use crate::core::{appearance::*, layout::Padding};
    use managed_action::{ControlAppearanceError, ControlSkin, ManagedActionAppearance};
    let mut f = Fixture::new();
    let custom = f.mounts.managed.clone();
    let owner = f.owner(&custom);
    let position = f.center(&custom);
    f.mouse(position, RawButtonState::Pressed);
    f.frame();
    let before = f.tree.read_widget(&custom, |widget| widget.appearance_snapshot().unwrap().clone()).unwrap();
    let local = f.retained.local_fragment(owner).unwrap();
    let body_selector = before.body().request().selector.clone();
    let mark_selector = before.marks()[0].request().selector.clone();
    let selection_owner = before.marks()[0].request().input.selection().unwrap().owner;
    let contract = ComponentAppearanceContract::new(
        body_selector.address().component,
        vec![
            ComponentAppearancePart {
                part:            body_selector.address().part,
                selectors:       vec![body_selector.clone()],
                selection_owner: None,
            },
            ComponentAppearancePart {
                part:            mark_selector.address().part,
                selectors:       vec![mark_selector.clone()],
                selection_owner: Some(selection_owner),
            },
        ],
    )
    .unwrap();
    let body = f.app.context.theme.button_appearance_values(&ButtonAppearanceContract::standard());
    let mut marks = body.clone();
    marks.focus = None;
    marks.selected = marks.resting.clone();
    let configuration = ComponentAppearanceConfiguration::new(
        before.body().request().configuration,
        contract,
        vec![
            ComponentAppearanceDefinition {
                selector: body_selector.clone(),
                values:   body,
            },
            ComponentAppearanceDefinition {
                selector: mark_selector.clone(),
                values:   marks,
            },
        ],
        vec![],
    )
    .unwrap();
    let unsupported = ManagedActionAppearance {
        body:  configuration.prepare_style(body_selector, AppearanceFallbackPolicy::Reject).unwrap(),
        marks: configuration.prepare_style(mark_selector, AppearanceFallbackPolicy::Reject).unwrap(),
    };
    assert_eq!(f.tree.update_widget(&custom, |widget, _| widget.set_appearance(unsupported)).unwrap(), Err(ControlAppearanceError::UnsupportedSurface));
    let valid = ManagedActionAppearance::from_theme(&f.app.context.theme, ControlSkin::Outline, Padding::symmetric(12.0, 10.0), 2).unwrap();
    let wrong = ManagedActionAppearance {
        body:  valid.marks.clone(),
        marks: valid.body.clone(),
    };
    assert_eq!(f.tree.update_widget(&custom, |widget, _| widget.set_appearance(wrong)).unwrap(), Err(ControlAppearanceError::WrongPart));
    assert!(!f.frame().scene_built);
    assert_eq!(f.tree.read_widget(&custom, |widget| widget.appearance_snapshot().unwrap().clone()).unwrap(), before);
    assert!(Arc::ptr_eq(&local, &f.retained.local_fragment(owner).unwrap()));
    assert!(f.armed(&custom).0);
    assert_eq!(
        f.domains
            .primary_state()
            .pointer_capture_manager
            .current_capture(crate::core::event::PointerId::MOUSE),
        Some(owner)
    );
    f.mouse(position, RawButtonState::Released);
    f.settle();
    f.frame();
    assert_eq!(f.credits(), [1, 0]);
    f.command(CreditCommand::Skin(ControlSkin::Outline));
    f.click(&custom);
    assert_eq!(f.credits(), [2, 0]);
    f.command(CreditCommand::Theme(true));
    assert!(f.app.context.theme.is_dark());
    let dark = f.tree.read_widget(&custom, |widget| widget.appearance_snapshot().unwrap().clone()).unwrap();
    assert_eq!(dark.body().content_color(), f.app.context.theme.colors.typography.primary);
    f.click(&custom);
    assert_eq!(f.credits(), [3, 0]);
}

#[test]
fn hal425c_public_managed_control_and_button_share_current_owner() {
    let mut f = Fixture::new();
    let custom = f.mounts.managed.clone();
    let button = f.mounts.button.clone();
    let custom_off = f.mounts.custom_off.clone();
    let custom_on = f.mounts.custom_on.clone();
    let peer = f.mounts.peer.clone();
    let peer_owner = f.owner(&peer);
    let peer_mount = f.tree.concrete_mount(peer_owner).unwrap();
    let peer_geometry = f.tree.get_absolute_paint_rect(f.node(&peer)).unwrap();
    let (initial, _) = f.projection_pair();
    assert_eq!(initial.label, "Add 1 to A");
    assert_eq!(initial.icon, Some(IconId::PLUS));
    assert_eq!(initial.facts.mark, ActionMark::Off);
    let off_paths = f.custom_scene("Add 1 to A");
    assert!(off_paths > 0, "projected action icon is rendered");
    let width_a = f.tree.get_absolute_paint_rect(f.node(&custom)).unwrap().width;

    let position = f.center(&custom);
    assert_eq!(f.tree.hit_test(position.x, position.y).unwrap().widget_id, f.owner(&custom));
    f.mouse(position, RawButtonState::Pressed);
    assert!(f.armed(&custom).0);
    assert_eq!(f.credits(), [0, 0]);
    f.mouse(position, RawButtonState::Released);
    assert_eq!(f.credits(), [0, 0], "release queues the original action; the control has no competing effect");
    f.settle();
    f.frame();
    assert_eq!(f.credits(), [1, 0]);
    let (marked, _) = f.projection_pair();
    assert_eq!(marked.facts.mark, ActionMark::On);
    assert_eq!(marked.activation, initial.activation);
    assert!(f.custom_scene("Add 1 to A") > off_paths, "the owner's actual mark adds icon geometry");

    assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(f.owner(&custom)));
    f.key(KeyState::Down);
    assert!(f.armed(&custom).1);
    assert_eq!(f.credits(), [1, 0]);
    f.key(KeyState::Up);
    f.settle();
    f.frame();
    assert_eq!(f.credits(), [2, 0], "distinct legitimate presses reuse the same projection identity");
    assert_eq!(f.projection(&custom).unwrap().activation, initial.activation);

    f.click(&button);
    assert_eq!(f.credits(), [3, 0]);
    assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(f.owner(&button)));
    f.key(KeyState::Down);
    assert!(f.armed(&button).1);
    f.key(KeyState::Up);
    f.settle();
    f.frame();
    assert_eq!(f.credits(), [4, 0]);

    // The gate changes availability but no content measurement. Observe the
    // retained fragments at this paint-only boundary, before later layout work.
    let peer_fragment = f.retained.local_fragment(peer_owner).unwrap();
    let custom_fragment = f.retained.local_fragment(f.owner(&custom)).unwrap();
    let custom_epoch = f.tree.node(f.node(&custom)).unwrap().layout_epoch;
    f.click(&custom_off);
    assert!(!f.enabled(&custom) && f.enabled(&button));
    assert!(matches!(f.projection(&custom).unwrap().facts.availability, ActionAvailability::Disabled(_)));
    assert_eq!(f.tree.node(f.node(&custom)).unwrap().layout_epoch, custom_epoch);
    assert!(!Arc::ptr_eq(&custom_fragment, &f.retained.local_fragment(f.owner(&custom)).unwrap()));
    assert!(Arc::ptr_eq(&peer_fragment, &f.retained.local_fragment(peer_owner).unwrap()));
    f.click(&custom);
    assert_eq!(f.credits(), [4, 0]);
    f.click(&button);
    assert_eq!(f.credits(), [5, 0]);
    f.click(&custom_on);
    assert!(f.enabled(&custom) && f.enabled(&button));
    f.click(&custom);
    assert_eq!(f.credits(), [6, 0]);
    f.settle();
    f.frame();
    let stable = f.projection(&custom).unwrap().activation;
    let epoch = f.tree.node(f.node(&custom)).unwrap().layout_epoch;
    let local = f.retained.local_fragment(f.owner(&custom)).unwrap();
    let exposure = f.exposure(1);
    f.app.context.bind_action_widget_handle(&mut f.tree, &custom, exposure).unwrap();
    f.app.context.set_action_widget_gate_handle(&f.tree, &custom, true).unwrap();
    f.settle();
    assert!(!f.frame().scene_built);
    assert_eq!(f.projection(&custom).unwrap().activation, stable);
    assert_eq!(f.tree.node(f.node(&custom)).unwrap().layout_epoch, epoch);
    assert!(Arc::ptr_eq(&local, &f.retained.local_fragment(f.owner(&custom)).unwrap()));

    f.host.request(CreditCommand::Current(CreditRecord::B));
    f.settle();
    assert!(f.tree.node(f.node(&custom)).unwrap().dirty_layout);
    let peer_node = f.tree.node(f.node(&peer)).unwrap();
    assert!(!peer_node.dirty_layout && !peer_node.dirty_paint);
    f.frame();
    let (next, _) = f.projection_pair();
    assert_eq!(next.label, "Add 1 to reserve record B");
    assert_ne!(next.activation, stable);
    assert_eq!(next.facts.mark, ActionMark::Off);
    assert!(f.tree.get_absolute_paint_rect(f.node(&custom)).unwrap().width > width_a);
    f.custom_scene("Add 1 to reserve record B");
    assert_eq!(f.credits(), [6, 0]);
    assert_eq!(f.tree.concrete_mount(peer_owner), Some(peer_mount));
    // Parent layout may remeasure unchanged siblings (HAL-407). Their actual
    // mount and geometry stay fixed; the paint-only boundary above proves reuse.
    assert_eq!(f.tree.get_absolute_paint_rect(f.node(&peer)).unwrap(), peer_geometry);
}

#[test]
fn hal425c_original_managed_arms_and_queued_gate_retirement() {
    let mut f = Fixture::new();
    let custom = f.mounts.managed.clone();
    let button = f.mounts.button.clone();
    let old = f.projection(&custom).unwrap().activation;
    let position = f.center(&custom);
    f.mouse(position, RawButtonState::Pressed);
    assert!(f.armed(&custom).0);
    f.command(CreditCommand::Current(CreditRecord::B));
    assert_ne!(f.projection(&custom).unwrap().activation, old);
    assert!(f.armed(&custom).0, "the visual press may finish, but its original payload is retired");
    f.mouse(position, RawButtonState::Released);
    f.settle();
    assert_eq!(f.credits(), [0, 0]);
    f.click(&custom);
    assert_eq!(f.credits(), [0, 1]);

    f.click(&button);
    assert_eq!(f.credits(), [0, 2]);
    f.key(KeyState::Down);
    assert!(f.armed(&button).1);
    let old = f.projection(&button).unwrap().activation;
    let exposure = f.exposure(2);
    f.app.context.bind_action_widget_handle(&mut f.tree, &button, exposure).unwrap();
    f.settle();
    f.frame();
    assert_ne!(f.projection(&button).unwrap().activation, old);
    f.key(KeyState::Up);
    f.settle();
    assert_eq!(f.credits(), [0, 2]);
    f.key(KeyState::Down);
    f.key(KeyState::Up);
    f.settle();
    assert_eq!(f.credits(), [0, 4], "only a fresh key arms the new request");

    // Change the provider while the external control owns an actual key arm.
    // Reuse the existing real App theme operation as a different owner.
    f.click(&custom);
    assert_eq!(f.credits(), [0, 5]);
    f.key(KeyState::Down);
    assert!(f.armed(&custom).1);
    register_app(&mut f.app);
    let replacement = ActionExposure::new(KEY.request(true), ActionTarget::current_subject(f.app.context.app_action_provider()));
    f.app.context.bind_action_widget_handle(&mut f.tree, &custom, replacement).unwrap();
    f.settle();
    f.frame();
    f.key(KeyState::Up);
    f.settle();
    assert_eq!(f.credits(), [0, 5]);
    assert!(!f.app.context.theme.is_dark());
    f.key(KeyState::Down);
    f.key(KeyState::Up);
    f.settle();
    assert!(f.app.context.theme.is_dark(), "the fresh press invokes the actual new App owner");
    let exposure = f.exposure(1);
    f.app.context.bind_action_widget_handle(&mut f.tree, &custom, exposure).unwrap();
    f.settle();
    f.frame();

    let position = f.center(&custom);
    f.mouse(position, RawButtonState::Pressed);
    assert!(f.armed(&custom).0);
    f.command(CreditCommand::Offer(Offer::Disabled));
    assert!(!f.enabled(&custom) && !f.armed(&custom).0);
    assert!(matches!(f.projection(&custom).unwrap().facts.availability, ActionAvailability::Disabled(_)));
    f.mouse(position, RawButtonState::Released);
    f.settle();
    assert_eq!(f.credits(), [0, 5]);
    f.command(CreditCommand::Offer(Offer::Enabled));
    f.click(&custom);
    assert_eq!(f.credits(), [0, 6]);
    f.key(KeyState::Down);
    assert!(f.armed(&custom).1);
    let mount = f.tree.concrete_mount(f.owner(&custom)).unwrap();
    f.command(CreditCommand::Offer(Offer::Hidden));
    assert!(!f.enabled(&custom) && !f.armed(&custom).1 && f.projection(&custom).is_none());
    assert_eq!(f.tree.concrete_mount(f.owner(&custom)), Some(mount));
    f.custom_scene("Unavailable");
    f.key(KeyState::Up);
    f.settle();
    assert_eq!(f.credits(), [0, 6]);
    f.command(CreditCommand::Offer(Offer::Enabled));

    // Changing the authored gate twice before publication retires the old
    // token even if the final effective boolean remains true.
    let p = f.center(&custom);
    f.mouse(p, RawButtonState::Pressed);
    let old = f.projection(&custom).unwrap().activation;
    f.host.request(CreditCommand::CustomGate(false));
    f.host.request(CreditCommand::CustomGate(true));
    f.settle();
    f.frame();
    assert!(f.enabled(&custom));
    assert_ne!(f.projection(&custom).unwrap().activation, old);
    f.mouse(p, RawButtonState::Released);
    f.settle();
    assert_eq!(f.credits(), [0, 6]);

    // Actual pointer release queues a delivery before the real availability
    // executor publishes a disable and a restore in two separate batches.
    f.click_pending(&custom);
    assert_eq!(f.credits(), [0, 6]);
    assert!(f.tree.has_pending_semantic_actions());
    let token = f.projection(&custom).unwrap().activation;
    let revision = |tree: &WidgetTree| {
        tree.read_widget(&custom, |widget| widget.discrete_activation_state().unwrap().managed_gate_revision().unwrap())
            .unwrap()
    };
    let start = revision(&f.tree);
    let owner = f.owner(&custom);
    f.tree.request_widget_enabled_handle(&custom, false).unwrap();
    assert_eq!(f.availability(), [owner]);
    assert!(!f.enabled(&custom));
    f.tree.request_widget_enabled_handle(&custom, true).unwrap();
    assert_eq!(f.availability(), [owner]);
    assert!(f.enabled(&custom));
    f.tree.request_widget_enabled_handle(&custom, true).unwrap();
    assert!(f.availability().is_empty());
    assert_eq!(revision(&f.tree), start + 2);
    assert_eq!(f.projection(&custom).unwrap().activation, token);
    f.settle();
    assert_eq!(f.credits(), [0, 6], "the surviving projection cannot revive a queued pre-disable release");
    f.click(&custom);
    assert_eq!(f.credits(), [0, 7]);

    // Direct legacy compatibility terminal: it consumes the real armed
    // managed lifetime, with no context and no local or managed permission.
    f.key(KeyState::Down);
    assert!(f.armed(&custom).1);
    f.tree
        .update_widget(&custom, |widget, effects| {
            let key = KeyEvent {
                key_code:     KeyCode::Space,
                physical_key: PhysicalKeyCode::Space,
                is_down:      false,
                is_repeat:    false,
                modifiers:    Modifiers::default(),
                text:         None,
            };
            assert_eq!(widget.discrete_activation_state_mut().unwrap().release_keyboard(&key, EventPhase::Target, true), Some(false));
            effects.invalidate_paint();
        })
        .unwrap();
    f.key(KeyState::Up);
    f.settle();
    assert_eq!(f.credits(), [0, 7]);

    // A changed binding retires the exposure qualification before publication.
    // Even when the new request resolves to no presentation, the installed
    // snapshot must clear and its original held press must remain retired.
    let mount = f.tree.concrete_mount(owner).unwrap();
    let position = f.center(&custom);
    f.mouse(position, RawButtonState::Pressed);
    assert!(f.armed(&custom).0);
    let refused = f.exposure(0);
    f.app.context.bind_action_widget_handle(&mut f.tree, &custom, refused).unwrap();
    f.settle();
    f.frame();
    assert!(f.projection(&custom).is_none());
    assert!(!f.enabled(&custom));
    assert!(!f.armed(&custom).0);
    assert_eq!(f.custom_scene("Unavailable"), 0);
    f.mouse(position, RawButtonState::Released);
    f.settle();
    assert_eq!(f.credits(), [0, 7]);
    let valid = f.exposure(1);
    f.app.context.bind_action_widget_handle(&mut f.tree, &custom, valid).unwrap();
    f.settle();
    f.frame();
    assert!(f.enabled(&custom));
    assert_eq!(f.tree.concrete_mount(owner), Some(mount));
    f.click(&custom);
    assert_eq!(f.credits(), [0, 8]);
}

#[test]
fn hal425c_checked_enrollment_and_concrete_source_retirement() {
    let mut f = Fixture::new();
    let custom = f.mounts.managed.clone();
    let peer = f.mounts.peer.clone();
    let exposure = f.exposure(1);
    let count = f.app.context.semantic_actions.discrete_presentations.len();
    let mut foreign = WidgetTree::new();
    let foreign_node = foreign.create_root(Box::new(ManagedActionControl::new(true)), None, 0);
    let foreign_handle = foreign.widget_handle::<ManagedActionControl>(foreign_node).unwrap();
    {
        let _phase = PaintAuthorityGuard::enter();
        assert_eq!(
            f.app.context.bind_action_widget_handle(&mut f.tree, &foreign_handle, exposure.clone()),
            Err(ActionBindingError::Access(WidgetAccessError::WrongPhase))
        );
        assert_eq!(f.app.context.set_action_widget_gate_handle(&f.tree, &custom, false), Err(ActionBindingError::Access(WidgetAccessError::WrongPhase)));
    }
    assert_eq!(
        f.app.context.bind_action_widget_handle(&mut f.tree, &foreign_handle, exposure.clone()),
        Err(ActionBindingError::Access(WidgetAccessError::WrongTree))
    );
    assert_eq!(f.app.context.set_action_widget_gate_handle(&f.tree, &foreign_handle, false), Err(ActionBindingError::Access(WidgetAccessError::WrongTree)));
    assert!(matches!(f.tree.typed_widget_handle::<ManagedActionControl>(&peer.erase()), Err(WidgetAccessError::TypeMismatch { .. })));
    assert_eq!(f.app.context.bind_action_widget_handle(&mut f.tree, &peer, exposure.clone()), Err(ActionBindingError::Refused(ActionRefusal::InvalidRequest)));
    assert_eq!(f.app.context.set_action_widget_gate_handle(&f.tree, &peer, false), Err(ActionBindingError::Refused(ActionRefusal::InvalidRequest)));
    let custom_node = f.node(&custom);
    assert_eq!(f.app.context.bind_action_button(&mut f.tree, custom_node, exposure.clone()), Err(ActionRefusal::InvalidRequest));

    let parent = f.tree.parent(custom_node).unwrap();
    let competing = mount(&mut f.tree, parent, widget(Button::with_text("Callback").on_click(|| {})).capture()).unwrap();
    let binder = FormBinder::new();
    let form = mount(&mut f.tree, parent, widget(Button::with_text("Form").with_binding("submit", binder.writer())).capture()).unwrap();
    let discrete = mount(&mut f.tree, parent, widget(StatusBadge::new("Local").on_click(|| {})).capture()).unwrap();
    for handle in [&competing, &form] {
        assert_eq!(
            f.app.context.bind_action_widget_handle(&mut f.tree, handle, exposure.clone()),
            Err(ActionBindingError::Refused(ActionRefusal::InvalidRequest))
        );
    }
    assert_eq!(
        f.app.context.bind_action_widget_handle(&mut f.tree, &discrete, exposure.clone()),
        Err(ActionBindingError::Refused(ActionRefusal::InvalidRequest))
    );

    let combo = mount(&mut f.tree, parent, widget(ComboBox::simple_with_values(vec![("Alpha".into(), "alpha".into())])).capture()).unwrap();
    let combo_node = f.node(&combo);
    let composite = f.tree.composite_editor_id(f.owner(&combo)).unwrap();
    let child = f.tree.composite_child(&composite).unwrap();
    assert_eq!(f.tree.parent(child), Some(combo_node));
    let protected = f.tree.widget_handle::<TextField>(child).unwrap();
    assert_eq!(
        f.app.context.bind_action_widget_handle(&mut f.tree, &protected, exposure.clone()),
        Err(ActionBindingError::Access(WidgetAccessError::OwnerContextRequired))
    );
    assert_eq!(
        f.app.context.set_action_widget_gate_handle(&f.tree, &protected, false),
        Err(ActionBindingError::Access(WidgetAccessError::OwnerContextRequired))
    );

    let (leased, _, rect) = f.tree.take_widget(custom_node).unwrap();
    assert_eq!(
        f.app.context.bind_action_widget_handle(&mut f.tree, &custom, exposure.clone()),
        Err(ActionBindingError::Access(WidgetAccessError::TemporarilyUnavailable))
    );
    {
        let _phase = LayoutAuthorityGuard::enter();
        f.tree.restore_widget(custom_node, leased, rect);
    }
    assert_eq!(f.app.context.semantic_actions.discrete_presentations.len(), count);
    for node in [f.node(&competing), f.node(&form), f.node(&discrete), combo_node] {
        f.tree.remove_node(node);
    }

    // Actual enrollment while independent local pointer and key arms are held.
    let local = mount(&mut f.tree, parent, widget(ManagedActionControl::new(true)).capture()).unwrap();
    f.frame();
    let position = f.center(&local);
    f.mouse(position, RawButtonState::Pressed);
    assert!(f.armed(&local).0);
    f.key(KeyState::Down);
    assert_eq!(f.armed(&local), (true, true));
    f.app.context.bind_action_widget_handle(&mut f.tree, &local, exposure.clone()).unwrap();
    assert_eq!(f.armed(&local), (false, false));
    assert!(
        f.tree
            .read_widget(&local, |widget| widget.discrete_activation_state().unwrap().unfinished_pointer().is_some())
            .unwrap()
    );
    f.settle();
    f.frame();
    f.mouse(position, RawButtonState::Released);
    f.key(KeyState::Up);
    f.settle();
    assert_eq!(f.credits(), [0, 0]);
    f.click(&local);
    assert_eq!(f.credits(), [1, 0]);

    // A real queued delivery cannot follow a same-slot, same-type successor.
    f.click_pending(&custom);
    let original = f.tree.concrete_mount(f.owner(&custom)).unwrap();
    f.tree.replace_widget_only(custom_node, Box::new(ManagedActionControl::new(true)));
    let successor = f.tree.widget_handle::<ManagedActionControl>(custom_node).unwrap();
    assert_ne!(f.tree.concrete_mount(f.owner(&successor)).unwrap(), original);
    assert_eq!(
        f.app.context.bind_action_widget_handle(&mut f.tree, &custom, exposure.clone()),
        Err(ActionBindingError::Access(WidgetAccessError::RetiredMount))
    );
    assert_eq!(f.app.context.set_action_widget_gate_handle(&f.tree, &custom, false), Err(ActionBindingError::Access(WidgetAccessError::RetiredMount)));
    f.settle();
    assert_eq!(f.credits(), [1, 0]);
    assert!(f.projection(&successor).is_none());
    f.app.context.bind_action_widget_handle(&mut f.tree, &successor, exposure).unwrap();
    f.settle();
    f.frame();
    f.click(&successor);
    assert_eq!(f.credits(), [2, 0]);
    f.click_pending(&successor);
    f.tree.remove_node(custom_node);
    f.settle();
    assert_eq!(f.credits(), [2, 0]);
    assert_eq!(f.app.context.set_action_widget_gate_handle(&f.tree, &successor, true), Err(ActionBindingError::Access(WidgetAccessError::RetiredMount)));
}

struct BlockingModal;
impl Screen for BlockingModal {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        cx.mount(widget(Label::new("Blocking context"))).unwrap();
    }
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

#[test]
fn hal425c_collapsed_and_blocking_scope_delivery_refusal() {
    let mut f = Fixture::new();
    let custom = f.mounts.managed.clone();
    let node = f.node(&custom);
    let original = f.tree.concrete_mount(f.owner(&custom)).unwrap();
    let original_token = f.projection(&custom).unwrap().activation;
    let position = f.center(&custom);
    f.mouse(position, RawButtonState::Pressed);
    assert!(f.armed(&custom).0);
    f.command(CreditCommand::CollapseCustom(true));
    assert!(!f.tree.participates_in_frame(node));
    assert!(f.projection(&custom).is_none());
    assert!(!f.armed(&custom).0);
    f.command(CreditCommand::CollapseCustom(false));
    assert!(f.tree.participates_in_frame(node));
    assert_eq!(f.tree.concrete_mount(f.owner(&custom)).as_ref(), Some(&original));
    assert_ne!(f.projection(&custom).unwrap().activation, original_token);
    f.mouse(position, RawButtonState::Released);
    f.settle();
    assert_eq!(f.credits(), [0, 0]);
    f.click(&custom);
    assert_eq!(f.credits(), [1, 0]);

    // Retire actual queued source input by the existing SplitPane owner
    // before ordinary action delivery, then restore the same physical mount.
    f.click_pending(&custom);
    let mut placement = f.tree.read_widget(&f.mounts.split, crate::widgets::split_pane::SplitPane::placement).unwrap();
    placement.collapsed = true;
    f.tree.request_split_pane_placement(&f.mounts.split, placement).unwrap();
    f.availability();
    assert!(!f.tree.participates_in_frame(node));
    placement.collapsed = false;
    f.tree.request_split_pane_placement(&f.mounts.split, placement).unwrap();
    f.availability();
    f.settle();
    f.frame();
    assert_eq!(f.credits(), [1, 0]);

    // A queued presentation from the underlying Screen cannot enter a
    // different blocking scope, even when its original mount remains alive.
    f.click_pending(&custom);
    f.app.open_modal(Box::new(BlockingModal));
    f.app.rebuild_active_view(&mut f.tree);
    f.settle();
    assert!(f.projection(&custom).is_none());
    assert_eq!(f.credits(), [1, 0]);
    assert!(f.app.close_modal());
    f.app.rebuild_active_view(&mut f.tree);
    f.settle();
    f.frame();
    assert_eq!(f.tree.concrete_mount(f.owner(&custom)).as_ref(), Some(&original));
    f.click(&custom);
    assert_eq!(f.credits(), [2, 0]);
}
