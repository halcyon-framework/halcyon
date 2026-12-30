use super::*;
use crate::{
    core::{
        app::RetainedSceneTestHarness,
        event::{FusedInputEvent, InteractionDomains, KeyCode, Modifiers, PhysicalKeyCode, PointerButton, PointerButtonsState, PointerDevice, WindowId},
        event_router::EventRouter,
        math::Point,
        widget_tree::WidgetTree,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::binding_registry::BindingRegistry,
    widgets::flex::Flex,
};
use std::{cell::Cell, rc::Rc};

struct Fixture {
    tree:     WidgetTree,
    root:     NodeId,
    header:   NodeId,
    domains:  InteractionDomains,
    router:   EventRouter,
    bindings: BindingRegistry,
    text:     FontManagerTextEngine,
    retained: RetainedSceneTestHarness,
    fusion:   crate::core::input_fusion::InputFusion,
    theme:    Theme,
    now:      web_time::Instant,
    index:    u64,
}

impl Fixture {
    fn new(theme: &Theme, inline: bool, calls: Rc<Cell<usize>>) -> Self {
        let mut header = DisclosureSectionHeader::new("Details", false).on_toggle(move || calls.set(calls.get() + 1));
        if inline {
            header = header.with_inline_presentation();
        }

        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let content = crate::core::composition::mount(
            &mut tree,
            root,
            crate::core::composition::scroll_area(crate::core::composition::widget(Flex::column()).capture())
                .with_flex(crate::core::layout::FlexParams::flexible(1.0)),
        )
        .unwrap();
        let content = tree.resolve_widget(&content).unwrap();
        let header = tree.add_child(content, Box::new(header), None, 0);
        tree.add_child(content, Box::new(DisclosureSectionHeader::new("Another section", true).with_inline_presentation()), None, 0);
        tree.add_child(content, Box::new(crate::widgets::label::Label::new("Scrollable notes").with_size(100.0)), None, 0);
        let mut f = Self {
            tree,
            root,
            header,
            domains: InteractionDomains::new(),
            router: EventRouter::new(),
            bindings: BindingRegistry::new(),
            text: FontManagerTextEngine::new(),
            retained: RetainedSceneTestHarness::new(),
            fusion: crate::core::input_fusion::InputFusion::new(),
            theme: theme.clone(),
            now: web_time::Instant::now(),
            index: 0,
        };
        f.frame();

        f
    }

    fn frame(&mut self) {
        crate::core::app::test_begin_frame_layout_tracking();
        self.now += std::time::Duration::from_millis(16);
        self.index += 1;
        self.retained.frame_with_gesture_sessions(
            &mut self.tree,
            self.root,
            Constraints::tight(Size::new(300.0, 160.0)),
            &self.theme,
            &mut self.text,
            &crate::core::icons::builtin_registry(),
            &crate::core::app::FrameTime {
                now:         self.now,
                dt:          std::time::Duration::from_millis(16),
                frame_index: self.index,
                reason:      crate::core::app::FrameReason::Input,
            },
            None,
            &mut self.domains,
            WindowId::PRIMARY,
            &mut self.router,
            &mut self.fusion,
        );
    }

    fn touch(&mut self, phase: crate::core::event::TouchPhase, pos: Point) {
        self.now += std::time::Duration::from_millis(30);
        let state = self.domains.primary_state_mut();
        let mut events = Vec::new();
        self.fusion.process_raw_with_gesture_sessions(
            crate::core::event::RawInputEvent::Touch {
                window_id: WindowId::PRIMARY,
                time: self.now,
                contact_id: 27,
                phase,
                pos,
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
                Some(self.retained.animation_context()),
                state,
                &mut self.bindings,
            );
        }
    }

    fn route(&mut self, event: FusedInputEvent) {
        self.router
            .route_input_event(&mut self.tree, event, Some(self.root), &mut self.text, None, self.domains.primary_state_mut(), &mut self.bindings);
    }

    fn pointer(&mut self, down: bool) {
        let pos = self.tree.get_absolute_paint_rect(self.header).unwrap().center();
        let time = web_time::Instant::now();
        self.route(if down {
            FusedInputEvent::PointerDown {
                window_id: WindowId::PRIMARY,
                time,
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                click_count: 1,
            }
        } else {
            FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time,
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
            }
        });
    }

    fn key(&mut self, key_code: KeyCode, down: bool, repeat: bool) {
        let time = web_time::Instant::now();
        self.route(if down {
            FusedInputEvent::KeyDown {
                window_id: WindowId::PRIMARY,
                time,
                key_code,
                physical_key: PhysicalKeyCode::Unknown,
                reservation: None,
                modifiers: Modifiers::default(),
                repeat,
            }
        } else {
            FusedInputEvent::KeyUp {
                window_id: WindowId::PRIMARY,
                time,
                key_code,
                physical_key: PhysicalKeyCode::Unknown,
                reservation: None,
                modifiers: Modifiers::default(),
            }
        });
    }
}

#[test]
fn disclosure_section_qualifies_original_pointer_key_and_touch_without_toggling_projection() {
    for theme in [Theme::dark(), Theme::light()] {
        for inline in [false, true] {
            let calls = Rc::new(Cell::new(0));
            let mut f = Fixture::new(&theme, inline, calls.clone());
            let identity = f.tree.widget_id_for_node(f.header).unwrap();
            let rect = f.tree.get_absolute_paint_rect(f.header).unwrap();
            assert_eq!(rect.height, 24.0);
            f.pointer(false);
            assert_eq!(calls.get(), 0, "an unrelated release is inert");
            f.pointer(true);
            for pos in [Point::new(rect.right() + 20.0, rect.center().y), rect.center()] {
                f.route(FusedInputEvent::PointerMove {
                    window_id: WindowId::PRIMARY,
                    time: web_time::Instant::now(),
                    pos,
                    delta: (0.0, 0.0),
                    device: PointerDevice::Mouse,
                    buttons: PointerButtonsState {
                        primary: true,
                        ..Default::default()
                    },
                });
            }
            f.pointer(false);
            assert_eq!(calls.get(), 0, "first exit remains disarmed after returning");
            f.pointer(true);
            f.pointer(false);
            assert_eq!(calls.get(), 1);

            f.router.request_focus_for_widget(&mut f.tree, identity, f.domains.primary_state_mut());
            f.key(KeyCode::Space, false, false);
            assert_eq!(calls.get(), 1);
            f.key(KeyCode::Enter, true, false);
            f.key(KeyCode::Enter, true, true);
            f.key(KeyCode::Space, false, false);
            assert_eq!(calls.get(), 1, "another key cannot finish the press");
            f.key(KeyCode::Enter, false, false);
            f.key(KeyCode::Enter, false, false);
            assert_eq!(calls.get(), 2);

            use crate::core::event::TouchPhase;
            let pos = rect.center();
            f.touch(TouchPhase::Started, pos);
            f.touch(TouchPhase::Ended, pos);
            assert_eq!(calls.get(), 3);
            f.touch(TouchPhase::Started, pos);
            f.touch(TouchPhase::Cancelled, pos);
            f.touch(TouchPhase::Ended, pos);
            assert_eq!(calls.get(), 3);
            f.touch(TouchPhase::Started, pos);
            f.touch(TouchPhase::Moved, Point::new(pos.x, pos.y - 80.0));
            f.touch(TouchPhase::Ended, Point::new(pos.x, pos.y - 80.0));
            assert_eq!(calls.get(), 3, "a scroll transfer never requests a toggle");

            let handle = f.tree.widget_handle::<DisclosureSectionHeader>(f.header).unwrap();
            f.tree
                .update_widget(&handle, |header, effects| {
                    assert!(!header.expanded());
                    header.set_expanded(true);
                    effects.invalidate_paint();
                })
                .unwrap();
            assert_eq!(calls.get(), 3, "projection emits no request");
            assert_eq!(f.tree.widget_id_for_node(f.header), Some(identity));
            let geometry = f.tree.read_widget(&handle, |header| header.focus_indicator_geometry(rect)).unwrap();
            assert_eq!(geometry.rect == rect, inline);
        }
    }
}

#[test]
fn section_surfaces_inline_band_uses_registered_triangles_and_equal_palette_geometry() {
    let mut previous = None;
    for theme in [Theme::dark(), Theme::light()] {
        let calls = Rc::new(Cell::new(0));
        let mut f = Fixture::new(&theme, true, calls);
        let owner = f.tree.widget_id_for_node(f.header).unwrap();
        let icons = crate::core::icons::builtin_registry();
        f.tree.mark_paint_dirty(f.header);
        f.frame();
        fn path_bounds(nodes: &[crate::core::scene::SceneNode]) -> Option<RectF> {
            for node in nodes {
                match node {
                    crate::core::scene::SceneNode::Path(path) => return Some(path.path.bounds()),
                    crate::core::scene::SceneNode::Clip(clip) => {
                        if let Some(bounds) = path_bounds(&clip.children) {
                            return Some(bounds);
                        }
                    }
                    _ => {}
                }
            }
            None
        }
        let collapsed = path_bounds(&f.retained.local_fragment(owner).unwrap()).expect("actual passive triangle");
        assert!(collapsed.height > collapsed.width);
        let handle = f.tree.widget_handle::<DisclosureSectionHeader>(f.header).unwrap();
        f.tree
            .update_widget(&handle, |header, effects| {
                header.set_expanded(true);
                effects.invalidate_paint();
            })
            .unwrap();
        f.frame();
        let expanded = path_bounds(&f.retained.local_fragment(owner).unwrap()).unwrap();
        assert!(expanded.width > expanded.height);
        let geometry = (f.tree.get_rect(f.header).unwrap(), collapsed, expanded);
        if let Some(previous) = previous {
            assert_eq!(geometry, previous);
        }
        previous = Some(geometry);
        for id in [crate::core::icon::IconId::DISCLOSURE_COLLAPSED, crate::core::icon::IconId::DISCLOSURE_EXPANDED] {
            let icon = icons.get(id).unwrap();
            crate::core::icon::validate_icon(icon).unwrap();
            assert_eq!(icon.role, crate::core::icon::IconRole::Structural);
        }
    }
}
