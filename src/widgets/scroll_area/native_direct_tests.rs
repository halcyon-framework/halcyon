use super::*;
use crate::core::{
    app::RetainedSceneTestHarness,
    event::{
        FusedInputEvent, InteractionDomainState, PointerButton, PointerButtonsState, PointerDevice,
        PointerId, ScrollSource, WindowId,
    },
    event_router::EventRouter,
    theme::Theme,
    widget_tree::WidgetTree,
};
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::runtime::binding_registry::BindingRegistry;

struct Content {
    id: WidgetInternalId,
}
impl WidgetDowncast for Content {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
impl Widget for Content {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn layout(&mut self, _: &mut LayoutContext, c: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::new(
            Size::new(
                900.0_f32.max(c.min_width).min(c.max_width),
                1200.0_f32.max(c.min_height).min(c.max_height),
            ),
            Size::new(900.0, 1200.0),
        )
    }
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        cx.scene.push_rect(
            RectF::new(rect.x, rect.y + 150.0, 900.0, 10.0),
            Color::from_hex(0x226699),
            1,
            None,
        );
    }
    fn handle_event(&mut self, _: &mut EventContext, _: &Event, _: EventPhase) -> bool {
        false
    }
}

struct Mounted {
    tree: WidgetTree,
    root: NodeId,
    router: EventRouter,
    state: InteractionDomainState,
    text: FontManagerTextEngine,
    frames: RetainedSceneTestHarness,
    link: HorizontalScrollLink,
    freeze: Rc<Cell<bool>>,
}
impl Mounted {
    fn new() -> Self {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(crate::widgets::label::Label::new("")), None, 0);
        let content = tree.add_child(
            root,
            Box::new(Content {
                id: WidgetInternalId::new(),
            }),
            None,
            0,
        );
        let link = HorizontalScrollLink::new();
        let freeze = Rc::new(Cell::new(false));
        tree.replace_widget_only(
            root,
            Box::new(
                ScrollArea::new(content)
                    .enable_horizontal_scrollbar(true)
                    .enable_vertical_scrollbar(true)
                    .with_horizontal_scroll_link(link.clone())
                    .with_horizontal_freeze(freeze.clone()),
            ),
        );
        tree.node_mut(root)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .seal();
        let mut result = Self {
            tree,
            root,
            router: EventRouter::new(),
            state: InteractionDomainState::new(),
            text: FontManagerTextEngine::new_with_system_ui(),
            frames: RetainedSceneTestHarness::new(),
            link,
            freeze,
        };
        result.frame();
        result
    }
    fn frame(&mut self) {
        self.frames.frame(
            &mut self.tree,
            self.root,
            Constraints::tight(Size::new(300.0, 180.0)),
            &Theme::light(),
            &mut self.text,
            &crate::core::icons::builtin_registry(),
        );
    }
    fn area(&self) -> &ScrollArea {
        self.tree
            .node(self.root)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref()
            .unwrap()
    }
    fn route(&mut self, event: FusedInputEvent) {
        self.router.route_input_event(
            &mut self.tree,
            event,
            Some(self.root),
            &mut self.text,
            None,
            &mut self.state,
            &mut BindingRegistry::new(),
        );
    }
    fn wheel(&mut self, source: ScrollSource, delta: (f32, f32)) {
        // The same existing capture requirement is retained by the owner.
        self.state
            .pointer_capture_manager
            .request_capture(
                PointerId::MOUSE,
                self.tree.widget_id_for_node(self.root).unwrap(),
            )
            .unwrap();
        self.route(FusedInputEvent::Scroll {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos: Point::new(100.0, 80.0),
            delta,
            source,
        });
    }
    fn point(&mut self, kind: PointerEventKind, pos: Point) {
        let event = match kind {
            PointerEventKind::Down => FusedInputEvent::PointerDown {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                click_count: 1,
            },
            PointerEventKind::Up => FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
            },
            _ => FusedInputEvent::PointerMove {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                pos,
                delta: (0.0, 0.0),
                device: PointerDevice::Mouse,
                buttons: PointerButtonsState {
                    primary: true,
                    ..Default::default()
                },
            },
        };
        self.route(event);
    }
    fn assert_settled(&self) {
        let area = self.area();
        let offset = area.state.logical_offset;
        assert_eq!(area.smooth.visual_offset(), (offset.x, offset.y));
        assert_eq!(area.smooth.target_offset(), (offset.x, offset.y));
    }
}

#[test]
fn native_scrollarea_direct_wheel_reversal_clamp_links_and_no_tail() {
    let mut f = Mounted::new();
    for (source, delta) in [
        (ScrollSource::Wheel, (-65.0, -90.0)),
        (ScrollSource::Touchpad, (10.0, 15.0)),
        (ScrollSource::Touchpad, (-2.0, -3.0)),
    ] {
        let before = f.area().state.logical_offset;
        f.wheel(source, delta);
        f.assert_settled();
        assert_eq!(
            f.area().state.logical_offset,
            Point::new(before.x - delta.0, before.y - delta.1)
        );
        let accepted = f.area().smooth.visual_offset();
        f.frame();
        assert_eq!(f.link.get(), accepted.0);
        for _ in 0..3 {
            f.frame();
            assert_eq!(
                f.area().smooth.visual_offset(),
                accepted,
                "no continuation after last native user sample"
            );
        }
    }
    f.freeze.set(true);
    let x = f.area().state.logical_offset.x;
    f.wheel(ScrollSource::Wheel, (-50.0, -30.0));
    f.assert_settled();
    assert_eq!(f.area().state.logical_offset.x, x);
    f.freeze.set(false);
    f.wheel(ScrollSource::Wheel, (-10000.0, -10000.0));
    f.assert_settled();
    assert_eq!(
        f.area().smooth.visual_offset(),
        f.area().smooth.max_scroll()
    );
    f.wheel(ScrollSource::Wheel, (10000.0, 10000.0));
    f.assert_settled();
    assert_eq!(f.area().smooth.visual_offset(), (0.0, 0.0));
}

#[test]
fn native_scrollarea_direct_thumb_and_track_release_has_no_pending_tail() {
    let mut f = Mounted::new();
    let (v, h) = f.area().scrollbar_layouts(f.area().container_size);
    let v = v.unwrap();
    let h = h.unwrap();
    let thumb = Point::new(
        v.thumb.x + v.thumb.width * 0.5,
        v.thumb.y + v.thumb.height * 0.5,
    );
    f.point(PointerEventKind::Down, thumb);
    assert!(f.area().scrollbar_v.dragging);
    let moved = Point::new(thumb.x, thumb.y + 35.0);
    f.point(PointerEventKind::Move, moved);
    f.assert_settled();
    assert!(f.area().state.logical_offset.y > 0.0);
    f.point(PointerEventKind::Up, moved);
    f.assert_settled();
    assert!(!f.area().scrollbar_v.dragging);
    let accepted = f.area().smooth.visual_offset();
    for _ in 0..3 {
        f.frame();
        assert_eq!(f.area().smooth.visual_offset(), accepted);
    }
    let track = Point::new(
        h.track.x + h.track.width * 0.8,
        h.thumb.y + h.thumb.height * 0.5,
    );
    f.point(PointerEventKind::Down, track);
    f.assert_settled();
    assert!(f.area().scrollbar_h.dragging);
    f.point(PointerEventKind::Up, track);
    f.assert_settled();
    let accepted = f.area().smooth.visual_offset();
    assert!(accepted.0 > 0.0);
    for _ in 0..3 {
        f.frame();
        assert_eq!(f.area().smooth.visual_offset(), accepted);
        assert_eq!(f.link.get(), accepted.0);
    }
}
