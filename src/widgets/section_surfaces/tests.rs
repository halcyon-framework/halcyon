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

fn text_nodes(nodes: &[crate::core::scene::SceneNode]) -> Vec<crate::core::scene::TextNode> {
    use crate::core::scene::SceneNode;

    nodes
        .iter()
        .flat_map(|node| match node {
            SceneNode::Text(text) => vec![text.clone()],
            SceneNode::Clip(clip) => text_nodes(&clip.children),
            SceneNode::Layer(layer) => text_nodes(&layer.children),
            SceneNode::RetainedFragment(fragment) => text_nodes(&fragment.children),
            _ => Vec::new(),
        })
        .collect()
}

#[test]
fn section_surfaces_center_actual_metrics_and_refresh_retained_typography() {
    use crate::core::{
        layout::{EdgeInsets, FlexParams},
        text_engine::TextEngine,
        theme::DensityMode,
    };

    for dark in [true, false] {
        for height in [24.0, 17.5] {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(Flex::column().with_padding(EdgeInsets {
                    left:   13.25,
                    top:    7.75,
                    right:  2.5,
                    bottom: 1.0,
                })),
                None,
                0,
            );
            let headers = [
                tree.add_child(root, Box::new(SectionBandHeader::new("Control")), None, 0),
                tree.add_child(root, Box::new(SectionMetaHeader::new("Limits", "12 ready")), None, 0),
                tree.add_child(root, Box::new(DisclosureSectionHeader::new("Details", false)), None, 0),
                tree.add_child(root, Box::new(DisclosureSectionHeader::new("Inline", true).with_inline_presentation()), None, 0),
            ];
            for id in headers {
                tree.set_flex(id, FlexParams::fixed(height));
            }

            let identities = headers.map(|id| tree.widget_id_for_node(id).unwrap());
            let mut frames = RetainedSceneTestHarness::new();
            let mut engine = FontManagerTextEngine::new();
            let mut previous = None;
            let mut first = None;
            for density in [
                DensityMode::Compact,
                DensityMode::Regular,
                DensityMode::Comfortable,
                DensityMode::Intermediate30,
                DensityMode::Compact,
            ] {
                let theme = if dark { Theme::dark_with_density(density) } else { Theme::light_with_density(density) };
                if let Some(previous) = &previous {
                    tree.invalidate_theme(root, previous, &theme);
                }

                frames.frame(&mut tree, root, Constraints::tight(Size::new(260.5, 160.75)), &theme, &mut engine, &crate::core::icons::builtin_registry());
                let typography = SectionSurfaceTypography::for_theme(&theme);
                let mut geometry = Vec::new();
                for (index, id) in headers.into_iter().enumerate() {
                    assert_eq!(tree.widget_id_for_node(id), Some(identities[index]));
                    let rect = tree.get_absolute_paint_rect(id).unwrap();
                    assert_eq!(rect.height, height);
                    assert!((rect.x - 13.25).abs() < 0.001 && rect.y >= 7.75);
                    let texts = text_nodes(&frames.local_fragment(identities[index]).unwrap());
                    assert_eq!(texts.len(), if index == 1 { 2 } else { 1 });
                    let runs: Vec<_> = texts
                        .iter()
                        .map(|text| engine.shape_bound_text(&text.text, text.font_size, text.binding.as_ref().unwrap()).unwrap())
                        .collect();
                    let ascent = runs.iter().map(|run| run.ascent).fold(0.0, f32::max);
                    let descent = runs.iter().map(|run| run.descent).fold(0.0, f32::max);
                    // Retained local fragments store the owner's absolute paint geometry.
                    let baseline = rect.y + (height - ascent - descent) * 0.5 + ascent;
                    for (text, run) in texts.iter().zip(&runs) {
                        assert_eq!(text.font_size, typography.label.size);
                        assert!(
                            (text.position.y + run.ascent - baseline).abs() < 0.001,
                            "{density:?} {}: origin {:?}, ascent {}, expected baseline {baseline}",
                            text.text,
                            text.position,
                            run.ascent
                        );
                        geometry.push((text.font_size, text.position, run.ascent, run.descent, text.binding.as_ref().map(|binding| binding.face().font_id())));
                    }
                    if index == 1 {
                        assert!((texts[1].position.x + runs[1].width - (rect.right() - H_PADDING)).abs() < 0.001);
                    }
                }

                if density == DensityMode::Compact {
                    if let Some(first) = &first {
                        assert_eq!(&geometry, first, "retained return matches the cold Compact frame");
                    } else {
                        first = Some(geometry);
                    }
                }
                previous = Some(theme);
            }
        }
    }
}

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
