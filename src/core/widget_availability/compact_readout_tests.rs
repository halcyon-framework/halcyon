use crate::core::{
    app::RetainedSceneTestHarness,
    event::{
        FusedInputEvent, InteractionDomains, KeyboardAuthorityMode, PointerButton,
        PointerButtonsState, PointerDevice, WindowId,
    },
    event_router::EventRouter,
    input_fusion::InputFusion,
    layout::FlexParams,
    math::Point,
    widget_tree::WidgetTree,
};
use crate::core::{
    layout::{Alignment, Constraints},
    math::Size,
    theme::Theme,
    widget_tree::NodeId,
};
use crate::engines::cell_source::Severity;
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::runtime::binding_registry::BindingRegistry;
use crate::widgets::flex::Flex;
use crate::widgets::readout::{LabelValueReadout, StatusBadge};
use std::{cell::Cell, rc::Rc};
use web_time::Instant;

struct Mounted {
    tree: WidgetTree,
    root: NodeId,
    passive: NodeId,
    action: NodeId,
    calls: Rc<Cell<usize>>,
    router: EventRouter,
    domains: InteractionDomains,
    text: FontManagerTextEngine,
    frames: RetainedSceneTestHarness,
}
impl Mounted {
    fn new() -> Self {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(
                Flex::row()
                    .with_spacing(8.0)
                    .with_align_items(Alignment::Center),
            ),
            None,
            0,
        );
        let passive = tree.add_child(
            root,
            Box::new(LabelValueReadout::new("Total", "24")),
            None,
            0,
        );
        let calls = Rc::new(Cell::new(0));
        let count = calls.clone();
        let action = tree.add_child(
            root,
            Box::new(
                StatusBadge::new("Ready")
                    .with_severity(Severity::Success)
                    .on_click(move || count.set(count.get() + 1)),
            ),
            None,
            0,
        );
        // Finite ordinary allocations, with natural content-driven widths.
        tree.set_flex(passive, FlexParams::default());
        tree.set_flex(action, FlexParams::default());
        let mut result = Self {
            tree,
            root,
            passive,
            action,
            calls,
            router: EventRouter::new(),
            domains: InteractionDomains::new(),
            text: FontManagerTextEngine::new_with_system_ui(),
            frames: RetainedSceneTestHarness::new(),
        };
        result.frame();
        result
    }
    fn frame(&mut self) {
        super::apply_pending_widget_availability(
            &mut self.tree,
            &mut self.router,
            &mut InputFusion::new(),
            self.domains.primary_state_mut(),
            &mut BindingRegistry::new(),
            &mut self.text,
        );
        self.frames.frame_with_appearance(
            &mut self.tree,
            self.root,
            Constraints::tight(Size::new(300.0, 40.0)),
            &Theme::light(),
            &mut self.text,
            &crate::core::icons::builtin_registry(),
            &self.domains,
            WindowId::PRIMARY,
        );
    }
    fn point(&self, node: NodeId) -> Point {
        let rect = self.tree.get_absolute_paint_rect(node).unwrap();
        Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5)
    }
    fn route(&mut self, event: FusedInputEvent) {
        self.router.route_input_event(
            &mut self.tree,
            event,
            Some(self.root),
            &mut self.text,
            None,
            self.domains.primary_state_mut(),
            &mut BindingRegistry::new(),
        );
    }
    fn down(&mut self, pos: Point) {
        self.route(FusedInputEvent::PointerDown {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
            click_count: 1,
        });
    }
    fn up(&mut self, pos: Point) {
        self.route(FusedInputEvent::PointerUp {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
        });
    }
    fn movement(&mut self, pos: Point) {
        self.route(FusedInputEvent::PointerMove {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos,
            delta: (0.0, 0.0),
            device: PointerDevice::Mouse,
            buttons: PointerButtonsState {
                primary: !self
                    .domains
                    .primary_state()
                    .pointer_capture_manager
                    .active_pointers()
                    .is_empty(),
                ..Default::default()
            },
        });
    }
}

#[test]
fn compact_readout_actual_mount_passive_action_drag_out_and_disabled_custody() {
    let mut f = Mounted::new();
    let point = f.point(f.action);
    let passive = f.point(f.passive);
    assert!(!f.tree.node(f.passive).unwrap().widget.focusable());
    assert!(
        !f.tree
            .node(f.passive)
            .unwrap()
            .widget
            .accepts_keyboard_activation()
    );
    let passive_owner = f.tree.widget_id_for_node(f.passive).unwrap();
    f.down(passive);
    f.up(passive);
    assert_eq!(f.calls.get(), 0);
    assert_ne!(
        f.domains.primary_state().focus_manager.focused(),
        Some(passive_owner)
    );
    f.down(point);
    f.up(point);
    assert_eq!(f.calls.get(), 1);
    f.up(point);
    assert_eq!(
        f.calls.get(),
        1,
        "release without a surviving press cannot activate"
    );
    f.down(point);
    f.movement(Point::new(299.0, 39.0));
    f.movement(point);
    f.up(point);
    assert_eq!(
        f.calls.get(),
        1,
        "first exit disarms until the next physical press"
    );
    f.down(point);
    f.tree.request_widget_enabled(f.action, false).unwrap();
    f.frame();
    assert!(
        f.domains
            .primary_state()
            .pointer_capture_manager
            .active_pointers()
            .is_empty()
    );
    f.up(point);
    assert_eq!(f.calls.get(), 1);
    f.tree.request_widget_enabled(f.action, true).unwrap();
    f.frame();
    f.down(point);
    f.up(point);
    assert_eq!(f.calls.get(), 2);
    let before = f.tree.concrete_mount(passive_owner).unwrap();
    f.tree
        .node_mut(f.passive)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<LabelValueReadout>()
        .unwrap()
        .set_value("120");
    f.frame();
    assert_eq!(f.tree.concrete_mount(passive_owner).as_ref(), Some(&before));
    assert_eq!(
        f.tree
            .node(f.passive)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<LabelValueReadout>()
            .unwrap()
            .value(),
        "120"
    );
    assert_eq!(
        f.domains.primary_state().keyboard_mode,
        KeyboardAuthorityMode::Navigation
    );
}

#[test]
fn compact_readout_hover_press_geometry_is_stable() {
    let mut f = Mounted::new();
    let before = f.tree.get_rect(f.action).unwrap();
    f.movement(f.point(f.action));
    f.frame();
    assert_eq!(f.tree.get_rect(f.action), Some(before));
    f.down(f.point(f.action));
    f.frame();
    assert_eq!(f.tree.get_rect(f.action), Some(before));
}

#[test]
fn compact_readout_keyboard_semantic_repeat_release_and_blur_cancel() {
    use crate::core::event::{Event, EventPhase, KeyCode, KeyEvent, PhysicalKeyCode};
    use crate::core::widget::EventContext;

    let mut f = Mounted::new();
    let point = f.point(f.action);
    f.down(point);
    f.up(point);
    let owner = f.tree.widget_id_for_node(f.action).unwrap();
    assert_eq!(
        f.domains.primary_state().focus_manager.focused(),
        Some(owner)
    );
    let pointer = &mut f.tree as *mut WidgetTree;
    let mut cx = EventContext::new(
        owner,
        pointer,
        0,
        std::ptr::null_mut(),
        None,
        None,
        false,
        false,
        KeyboardAuthorityMode::Navigation,
    );
    let widget = &mut f.tree.node_mut(f.action).unwrap().widget;
    // The ordinary engine semantic hook may repeat while a physical key is held.
    widget.on_keyboard_activate(&mut cx);
    widget.on_keyboard_activate(&mut cx);
    assert_eq!(f.calls.get(), 1);
    let release = Event::Key(KeyEvent {
        key_code: KeyCode::Enter,
        physical_key: PhysicalKeyCode::Enter,
        is_down: false,
        is_repeat: false,
        modifiers: Default::default(),
        text: None,
    });
    assert!(widget.handle_event(&mut cx, &release, EventPhase::Target));
    assert_eq!(f.calls.get(), 2);
    assert!(!widget.handle_event(&mut cx, &release, EventPhase::Target));
    widget.on_keyboard_activate(&mut cx);
    widget.on_blur(&mut cx);
    assert!(!widget.handle_event(&mut cx, &release, EventPhase::Target));
    assert_eq!(
        f.calls.get(),
        2,
        "blur cannot release a retired keyboard press as an action"
    );
}
