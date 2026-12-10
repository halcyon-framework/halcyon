use crate::{
    core::{
        app::{layout_tree, test_begin_frame_layout_tracking},
        event::{
            CursorIcon, Event, EventPhase, FusedInputEvent, InteractionDomainState, KeyboardAuthorityMode, Modifiers, PointerButton, PointerButtonsState,
            PointerDevice, PointerEvent, PointerEventKind, PointerId, PointerType, WindowId,
        },
        event_router::EventRouter,
        icons::builtin_registry,
        layout::{Axis, Constraints, LayoutResult},
        layout_transition::InterpolatedVisualRects,
        math::{Point, RectF, Size},
        rect_authority::{LayoutAuthorityGuard, PaintAuthorityGuard},
        scene::{SceneGraph, SceneNode},
        theme::Theme,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, WidgetTree},
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::binding_registry::BindingRegistry,
    utils::id::WidgetInternalId,
    widgets::{
        scroll_area::ScrollArea,
        split_pane::{SplitPane, SplitPaneDividerVisibility, SplitPaneInteractionPolicy, SplitPaneRatios},
    },
};
use std::{collections::HashMap, time::Instant};

mod retained_placement {
    use super::*;
    use crate::{
        core::{
            app::{RetainedSceneTestFrame, RetainedSceneTestHarness, settle_test_widget_availability_in_root},
            event::{InteractionDomains, KeyCode, PhysicalKeyCode, ScrollSource},
            input_fusion::InputFusion,
            widget_tree::{WidgetAccessError, WidgetHandle},
        },
        model::{
            default_selection_resolver::DefaultSelectionResolver,
            selection_resolver::{OptionId, ResolverHandle},
        },
        widgets::{
            ComboBox,
            button::Button,
            fixed_spacer::FixedSpacer,
            flex::Flex,
            label::Label,
            split_pane::{SplitPanePlacement, SplitPanePlacementError, SplitPaneSide},
            text_field::TextField,
        },
    };
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };

    const SIZE: Size = Size::new(640.0, 480.0);
    const CAPTION: &str = "Mounted inspector";

    fn find_scene<T>(nodes: &[SceneNode], find: &impl Fn(&SceneNode) -> Option<T>) -> Option<T> {
        nodes.iter().find_map(|node| {
            find(node).or_else(|| {
                let children = match node {
                    SceneNode::Clip(clip) => &clip.children[..],
                    SceneNode::Scroll(scroll) => &scroll.children[..],
                    SceneNode::Layer(layer) => &layer.children[..],
                    SceneNode::RetainedFragment(fragment) => &fragment.children[..],
                    _ => return None,
                };
                find_scene(children, find)
            })
        })
    }

    fn contains_caption(nodes: &[SceneNode]) -> bool {
        find_scene(nodes, &|node| matches!(node, SceneNode::Text(text) if text.text == CAPTION).then_some(())).is_some()
    }

    struct MountedSplit {
        tree:      WidgetTree,
        root:      NodeId,
        main:      NodeId,
        auxiliary: NodeId,
        editor:    NodeId,
        combo:     NodeId,
        button:    NodeId,
        clicks:    Rc<Cell<usize>>,
        split:     WidgetHandle<SplitPane>,
        router:    EventRouter,
        domains:   InteractionDomains,
        fusion:    InputFusion,
        bindings:  BindingRegistry,
        text:      FontManagerTextEngine,
        retained:  RetainedSceneTestHarness,
    }

    impl MountedSplit {
        fn new() -> Self {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(
                    SplitPane::horizontal(NodeId(0), NodeId(0))
                        .initial_ratio(0.6)
                        .leading_min(120.0)
                        .trailing_min(180.0),
                ),
                None,
                0,
            );
            let main = tree.add_child(root, Box::new(HitTargetPane::new()), None, 0);
            let auxiliary = tree.add_child(root, Box::new(ScrollArea::new_unwired()), None, 0);
            let body = tree.add_child(auxiliary, Box::new(Flex::column().with_spacing(8.0)), None, 0);
            let area = tree.widget_handle::<ScrollArea>(auxiliary).unwrap();
            tree.update_widget(&area, |area, _| area.wire_content(body)).unwrap();

            tree.add_child(body, Box::new(Label::new(CAPTION)), None, 0);
            let editor = tree.add_child(body, Box::new(TextField::new().with_text("draft")), None, 0);
            let mut selector = ComboBox::new(ResolverHandle::new(DefaultSelectionResolver::strict()));
            selector.set_text_input_enabled(false);
            selector.set_options(&[(OptionId::from_raw(1), "First"), (OptionId::from_raw(2), "Second")]);
            let combo = tree.add_child(body, Box::new(selector), None, 0);
            let clicks = Rc::new(Cell::new(0));
            let observed = Rc::clone(&clicks);
            let button = tree.add_child(body, Box::new(Button::with_text("Apply").on_click(move || observed.set(observed.get() + 1))), None, 0);
            tree.add_child(body, Box::new(FixedSpacer::vertical(900.0)), None, 0);
            let split = tree.widget_handle(root).unwrap();
            tree.update_widget(&split, |pane: &mut SplitPane, _| {
                pane.leading = main;
                pane.trailing = auxiliary;
            })
            .unwrap();
            Self {
                tree,
                root,
                main,
                auxiliary,
                editor,
                combo,
                button,
                clicks,
                split,
                router: EventRouter::new(),
                domains: InteractionDomains::new(),
                fusion: InputFusion::new(),
                bindings: BindingRegistry::new(),
                text: FontManagerTextEngine::new(),
                retained: RetainedSceneTestHarness::new(),
            }
        }

        fn frame(&mut self) -> RetainedSceneTestFrame {
            self.retained.frame_with_appearance(
                &mut self.tree,
                self.root,
                Constraints::tight(SIZE),
                &Theme::light(),
                &mut self.text,
                &builtin_registry(),
                &self.domains,
                WindowId::PRIMARY,
            )
        }

        fn route(&mut self, event: FusedInputEvent) {
            self.router
                .route_input_event(&mut self.tree, event, Some(self.root), &mut self.text, None, self.domains.primary_state_mut(), &mut self.bindings);
        }

        fn pointer(&mut self, pos: Point, down: bool) {
            self.pointer_button(pos, PointerButton::Primary, down);
        }

        fn pointer_button(&mut self, pos: Point, button: PointerButton, down: bool) {
            self.route(if down {
                FusedInputEvent::PointerDown {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    pos,
                    device: PointerDevice::Mouse,
                    button,
                    click_count: 1,
                }
            } else {
                FusedInputEvent::PointerUp {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    pos,
                    device: PointerDevice::Mouse,
                    button,
                }
            });
        }

        fn key(&mut self, key_code: KeyCode, modifiers: Modifiers) {
            self.route(FusedInputEvent::KeyDown {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                key_code,
                physical_key: PhysicalKeyCode::Unknown,
                reservation: None,
                modifiers,
                repeat: false,
            });
            self.route(FusedInputEvent::KeyUp {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                key_code,
                physical_key: PhysicalKeyCode::Unknown,
                reservation: None,
                modifiers: Modifiers::default(),
            });
        }

        fn text(&mut self, text: &str) {
            self.route(FusedInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time:      Instant::now(),
                text:      text.into(),
                modifiers: Modifiers::default(),
            });
        }

        fn center(&self, node: NodeId) -> Point {
            let r = self.tree.get_absolute_paint_rect(node).unwrap();
            let (x, y) = self.tree.cumulative_scroll_offset(node);
            Point::new(r.x + r.width * 0.5 - x, r.y + r.height * 0.5 - y)
        }

        fn click(&mut self, node: NodeId) {
            let p = self.center(node);
            self.pointer(p, true);
            self.pointer(p, false);
        }

        fn current(&self) -> SplitPanePlacement {
            self.tree.read_widget(&self.split, SplitPane::placement).unwrap()
        }

        fn settle(&mut self, root: NodeId, active: bool) {
            settle_test_widget_availability_in_root(
                &mut self.tree,
                &mut self.router,
                &mut self.fusion,
                self.domains.primary_state_mut(),
                &mut self.text,
                root,
                active,
            );
        }

        fn place(&mut self, side: SplitPaneSide, collapsed: bool) -> RetainedSceneTestFrame {
            let before = self.current();
            self.tree
                .request_split_pane_placement(&self.split, SplitPanePlacement { side, collapsed })
                .unwrap();
            assert_eq!(self.current(), before, "submission is not publication");
            self.settle(self.root, true);
            assert_eq!(self.current(), SplitPanePlacement { side, collapsed });
            self.frame()
        }

        fn rects(&self) -> (RectF, RectF) {
            (self.tree.get_rect(self.main).unwrap(), self.tree.get_rect(self.auxiliary).unwrap())
        }

        fn drag(&mut self, origin: Point, delta: (f32, f32), release: bool) -> Point {
            let current = Point::new(origin.x + delta.0, origin.y + delta.1);
            self.pointer(origin, true);
            assert_eq!(self.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), self.tree.widget_id_for_node(self.root));
            self.route(FusedInputEvent::DragUpdate {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                origin,
                current,
                delta,
                button: PointerButton::Primary,
            });
            if release {
                self.pointer(current, false);
            }
            self.frame();
            current
        }
    }

    fn preferred(f: &MountedSplit) -> SplitPaneRatios {
        f.tree.read_widget(&f.split, SplitPane::preferred_ratios).unwrap().unwrap()
    }

    fn frame_at(f: &mut MountedSplit, size: Size) {
        f.retained.frame_with_appearance(
            &mut f.tree,
            f.root,
            Constraints::tight(size),
            &Theme::light(),
            &mut f.text,
            &builtin_registry(),
            &f.domains,
            WindowId::PRIMARY,
        );
    }

    fn observe_ratios(f: &mut MountedSplit) -> Rc<RefCell<Vec<f32>>> {
        let values = Rc::new(RefCell::new(Vec::new()));
        let observed = values.clone();
        f.tree
            .update_widget(&f.split, |split, _| {
                split.on_ratio_changed = Some(Box::new(move |ratio| observed.borrow_mut().push(ratio)));
            })
            .unwrap();
        values
    }

    fn continue_drag(f: &mut MountedSplit, origin: Point, delta: (f32, f32)) -> Point {
        let current = Point::new(origin.x + delta.0, origin.y + delta.1);
        f.route(FusedInputEvent::DragUpdate {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            origin,
            current,
            delta,
            button: PointerButton::Primary,
        });
        current
    }

    #[test]
    fn split_pane_cancel_after_narrow_layout_restores_original_geometry() {
        let mut f = MountedSplit::new();
        f.frame();
        let original = f.rects();
        f.drag(Point::new(original.0.right() + 1.0, 160.0), (40.0, 0.0), false);
        assert_ne!(f.rects(), original);
        f.retained.frame_with_appearance(
            &mut f.tree,
            f.root,
            Constraints::tight(Size::new(400.0, SIZE.height)),
            &Theme::light(),
            &mut f.text,
            &builtin_registry(),
            &f.domains,
            WindowId::PRIMARY,
        );
        assert_eq!(f.rects().0.width, 217.0, "the smaller allocation constrains the actual primary panel");
        f.key(KeyCode::Escape, Modifiers::default());
        f.frame();
        assert_eq!(f.rects(), original, "cancelling must preserve the original preference after growing again");
    }

    #[test]
    fn split_pane_drag_preferences_settle_only_the_qualified_release() {
        let mut f = MountedSplit::new();
        f.frame();
        let original = preferred(&f);
        let children = f.tree.children(f.root);
        let callback = observe_ratios(&mut f);
        let start = Point::new(f.rects().0.right() + 1.0, 160.0);
        let end = f.drag(start, (40.0, 0.0), false);
        let proposal = callback.borrow()[0];
        assert_eq!(f.rects().0.width, 422.0);
        assert_eq!(preferred(&f), original, "a preview is not a settled preference");
        frame_at(&mut f, Size::new(400.0, SIZE.height));
        assert_eq!(f.rects().0.width, 217.0);
        assert_eq!(preferred(&f), original);
        assert_eq!(callback.borrow().len(), 1, "layout and capture reads do not notify");
        f.pointer(end, false);
        f.frame();
        assert_eq!(preferred(&f), SplitPaneRatios::new(proposal, original.vertical()).unwrap());
        assert_eq!(f.rects().0.width, 422.0, "release must not re-clamp the admitted preview against the smaller extent");
        assert_eq!(callback.borrow().as_slice(), [proposal], "release adds no callback");
        assert_eq!(f.tree.children(f.root), children);
        assert_eq!(f.tree.widget_handle::<SplitPane>(f.root).unwrap(), f.split);
        assert!(!f.domains.primary_state().pointer_capture_manager.is_any_captured());
    }

    #[test]
    fn split_pane_no_motion_and_current_baseline_moves_do_not_save_clamps() {
        for scenario in ["no motion", "clamped move", "return to baseline"] {
            let mut f = MountedSplit::new();
            f.frame();
            let original_geometry = f.rects();
            let original = preferred(&f);
            let callbacks = observe_ratios(&mut f);
            let end = match scenario {
                "clamped move" => {
                    frame_at(&mut f, Size::new(400.0, SIZE.height));
                    let start = Point::new(f.rects().0.right() + 1.0, 160.0);
                    f.pointer(start, true);
                    continue_drag(&mut f, start, (40.0, 0.0))
                }
                "return to baseline" => {
                    let start = Point::new(f.rects().0.right() + 1.0, 160.0);
                    f.drag(start, (40.0, 0.0), false);
                    frame_at(&mut f, Size::new(400.0, SIZE.height));
                    continue_drag(&mut f, start, (0.0, 0.0))
                }
                _ => {
                    let start = Point::new(f.rects().0.right() + 1.0, 160.0);
                    f.pointer(start, true);
                    start
                }
            };
            frame_at(&mut f, Size::new(400.0, SIZE.height));
            assert_eq!(f.rects().0.width, 217.0);
            assert_eq!(preferred(&f), original);
            let count = callbacks.borrow().len();
            assert_eq!(
                count,
                match scenario {
                    "no motion" => 0,
                    "clamped move" => 1,
                    _ => 2,
                }
            );
            if count > 0 {
                assert_approx_eq(*callbacks.borrow().last().unwrap(), 217.0 / 397.0);
            }
            f.pointer(end, false);
            f.frame();
            assert_eq!(preferred(&f), original, "{scenario}");
            assert_eq!(f.rects(), original_geometry, "{scenario}");
            assert_eq!(callbacks.borrow().len(), count);
        }
    }

    #[test]
    fn split_pane_capture_cancel_and_pending_side_change_keep_preferences() {
        for change_side in [false, true] {
            let mut f = MountedSplit::new();
            f.frame();
            let original = preferred(&f);
            let original_geometry = f.rects();
            let callbacks = observe_ratios(&mut f);
            let end = f.drag(Point::new(original_geometry.0.right() + 1.0, 160.0), (40.0, 0.0), false);
            frame_at(&mut f, Size::new(400.0, SIZE.height));
            if change_side {
                f.tree
                    .request_split_pane_placement(
                        &f.split,
                        SplitPanePlacement {
                            side:      SplitPaneSide::Bottom,
                            collapsed: false,
                        },
                    )
                    .unwrap();
                assert_eq!(f.current().side, SplitPaneSide::Right, "the side change is still pending");
                assert_eq!(preferred(&f), original);
                f.settle(f.root, true);
            } else {
                f.route(FusedInputEvent::FocusChanged {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    focused:   false,
                });
            }
            assert!(!f.domains.primary_state().pointer_capture_manager.is_any_captured());
            assert_eq!(preferred(&f), original);
            assert_eq!(callbacks.borrow().len(), 2, "one preview and one cancellation advisory");
            assert_approx_eq(callbacks.borrow()[1], 217.0 / 397.0);
            f.pointer(end, false);
            f.place(SplitPaneSide::Right, false);
            assert_eq!(f.rects(), original_geometry);
            assert_eq!(preferred(&f), original);
            assert_eq!(callbacks.borrow().len(), 2, "late release and placement do not notify again");
        }
    }

    #[test]
    fn split_pane_axis_preferences_and_standalone_keyboard_reset_stay_independent() {
        let mut f = MountedSplit::new();
        f.frame();
        let callbacks = observe_ratios(&mut f);
        f.drag(Point::new(f.rects().0.right() + 1.0, 160.0), (40.0, 0.0), true);
        let horizontal = preferred(&f).horizontal();
        assert_eq!(f.rects().0.width, 422.0);
        f.place(SplitPaneSide::Bottom, false);
        f.drag(Point::new(500.0, f.rects().0.bottom() + 1.0), (0.0, -28.0), true);
        let vertical = preferred(&f).vertical();
        assert_eq!(f.rects().0.height, 258.0);
        assert_eq!(preferred(&f).horizontal(), horizontal);
        f.place(SplitPaneSide::Left, false);
        assert_eq!(f.rects().0.width, 422.0);
        let seam = Point::new(f.rects().1.right() + 1.0, 160.0);
        f.pointer(seam, true);
        f.pointer(seam, false);
        f.key(KeyCode::Right, Modifiers::default());
        f.frame();
        assert_eq!(f.rects().0.width, 414.0);
        assert_eq!(preferred(&f).vertical(), vertical);
        let before_reset = callbacks.borrow().len();
        let seam = f.rects().1.right() + 1.0;
        assert!(route_split_pointer_event(&mut f.tree, f.root, pointer_event(PointerEventKind::DoubleClick, (seam, 160.0))));
        f.frame();
        assert_eq!(f.rects().0.width, 382.0);
        assert_eq!(preferred(&f), SplitPaneRatios::new(0.6, vertical).unwrap());
        assert_eq!(callbacks.borrow().len(), before_reset + 1);
    }

    #[test]
    fn split_pane_keyboard_and_reset_during_drag_remain_provisional() {
        let mut f = MountedSplit::new();
        f.frame();
        f.drag(Point::new(f.rects().0.right() + 1.0, 160.0), (40.0, 0.0), true);
        let original = preferred(&f);
        let original_geometry = f.rects();
        let callbacks = observe_ratios(&mut f);
        let cancelled_end = f.drag(Point::new(original_geometry.0.right() + 1.0, 160.0), (20.0, 0.0), false);
        f.key(KeyCode::Home, Modifiers::default());
        f.frame();
        assert_eq!(f.rects().0.width, 120.0);
        assert_eq!(preferred(&f), original);
        f.key(KeyCode::Escape, Modifiers::default());
        f.frame();
        assert_eq!(f.rects(), original_geometry);
        assert_eq!(preferred(&f), original);
        assert_eq!(callbacks.borrow().len(), 3, "preview, keyboard adjustment and cancellation");
        f.pointer(cancelled_end, false);
        assert_eq!(callbacks.borrow().len(), 3);
        let end = f.drag(Point::new(original_geometry.0.right() + 1.0, 160.0), (20.0, 0.0), false);
        let seam = f.rects().0.right() + 1.0;
        assert!(route_split_pointer_event(&mut f.tree, f.root, pointer_event(PointerEventKind::DoubleClick, (seam, 160.0))));
        f.frame();
        assert_eq!(f.rects().0.width, 382.0);
        assert_eq!(preferred(&f), original, "reset is also provisional during a drag");
        let count = callbacks.borrow().len();
        assert_eq!(count, 5);
        f.pointer(end, false);
        assert_eq!(preferred(&f), SplitPaneRatios::new(0.6, original.vertical()).unwrap());
        assert_eq!(callbacks.borrow().len(), count);
    }

    #[test]
    fn split_pane_moves_resizes_and_collapses_the_same_live_editor_and_scroll_area() {
        use SplitPaneSide::{Bottom, Left, Right};

        let mut f = MountedSplit::new();
        let initial = f.frame();
        assert!(contains_caption(&initial.scene_root));
        let (original_primary, original_auxiliary) = f.rects();
        assert_eq!(original_primary.width, 382.0);
        assert_eq!(original_auxiliary.x, original_primary.right() + HANDLE_THICKNESS);
        let children = f.tree.children(f.root);
        let main = f.tree.widget_handle::<HitTargetPane>(f.main).unwrap();
        let scroll = f.tree.widget_handle::<ScrollArea>(f.auxiliary).unwrap();
        let editor = f.tree.widget_handle::<TextField>(f.editor).unwrap();
        let combo = f.tree.widget_handle::<ComboBox>(f.combo).unwrap();

        f.click(f.editor);
        assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
        let shift = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        f.key(KeyCode::Home, Modifiers::default());
        f.key(KeyCode::End, shift);
        f.text("kept text");
        f.key(KeyCode::Home, shift);
        let draft = |tree: &WidgetTree| {
            tree.read_widget(&editor, |editor| {
                let selection = editor.selection();
                (editor.text().to_owned(), (selection.start(), selection.end()))
            })
            .unwrap()
        };
        assert_eq!(draft(&f.tree), (String::from("kept text"), (0, 9)));
        let scroll_input = FusedInputEvent::Scroll {
            window_id: WindowId::PRIMARY,
            time:      Instant::now(),
            pos:       Point::new(original_auxiliary.x + 80.0, 170.0),
            delta:     (0.0, -12.0),
            source:    ScrollSource::Wheel,
        };
        f.route(scroll_input);
        f.frame();
        let offset = f.tree.read_widget(&scroll, ScrollArea::logical_offset).unwrap();
        assert!(offset.y > 0.0);

        f.place(Left, false);
        let (primary, auxiliary) = f.rects();
        assert_eq!((primary.width, auxiliary.width), (original_primary.width, original_auxiliary.width));
        assert_eq!((auxiliary.x, primary.x, primary.right()), (0.0, auxiliary.right() + HANDLE_THICKNESS, SIZE.width));
        assert_eq!(f.domains.primary_state().focus_manager.focused(), f.tree.widget_id_for_node(f.editor));
        f.drag(Point::new(auxiliary.right() + 1.0, 160.0), (32.0, 0.0), true);
        assert_eq!(f.rects().0.width, original_primary.width - 32.0);

        f.place(Bottom, false);
        let (primary, auxiliary) = f.rects();
        assert_eq!((primary.height, auxiliary.y, auxiliary.bottom()), (286.0, primary.bottom() + HANDLE_THICKNESS, SIZE.height));
        f.drag(Point::new(500.0, primary.bottom() + 1.0), (0.0, -28.0), true);
        assert_eq!(f.rects().0.height, 258.0);

        f.place(Right, false);
        assert_eq!(f.rects().0.width, 350.0);
        let before_drag = f.rects();
        let release = f.drag(Point::new(before_drag.0.right() + 1.0, 160.0), (40.0, 0.0), false);
        f.place(Bottom, false);
        assert_eq!(f.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), None);
        f.pointer(release, false);
        assert_eq!(f.rects().0.height, 258.0);
        f.place(Right, false);
        assert_eq!(f.rects(), before_drag, "the cancelled drag restored X without touching Y");

        f.click(f.combo);
        f.frame();
        let combo_owner = f.tree.widget_id_for_node(f.combo).unwrap();
        assert!(f.tree.read_widget(&combo, |combo| combo.popup_input_revision().is_some()).unwrap());
        assert!(f.tree.combo_popup_input_geometry(combo_owner).is_some());
        let old_aux_rect = f.rects().1;
        let old_aux_epoch = f.tree.node(f.auxiliary).unwrap().layout_epoch;
        let hidden = f.place(Right, true);
        assert!(!contains_caption(&hidden.scene_root));
        let (fresh, hits) = crate::core::app::paint_tree(
            &f.tree,
            f.root,
            &Theme::light(),
            &mut f.text,
            &builtin_registry(),
            0,
            &crate::core::animation::Timeline::new(),
            &InterpolatedVisualRects::default(),
            1.0,
            None,
            &mut Vec::new(),
            None,
            None,
            KeyboardAuthorityMode::Navigation,
        );
        assert!(!contains_caption(&fresh.root));
        assert!(hits.is_empty());
        assert_eq!(f.rects(), (RectF::new(0.0, 0.0, SIZE.width, SIZE.height), old_aux_rect));
        assert_eq!(f.tree.node(f.auxiliary).unwrap().layout_epoch, old_aux_epoch);
        let old_field_point = f.center(f.editor);
        assert!(f.tree.hit_test_candidate(f.editor, old_field_point).is_none());
        assert_eq!(f.domains.primary_state().focus_manager.focused(), None);
        assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
        assert!(f.tree.read_widget(&combo, |combo| combo.popup_input_revision().is_none()).unwrap());
        assert!(f.tree.combo_popup_input_geometry(combo_owner).is_none());
        f.domains.primary_state_mut().focus_manager.rebuild_focus_chain(&f.tree, f.root);
        assert!(f.domains.primary_state().focus_manager.focus_chain().is_empty());
        f.router.request_focus_for_widget(&mut f.tree, combo_owner, f.domains.primary_state_mut());
        assert_eq!(f.domains.primary_state().focus_manager.focused(), None);
        f.text("discarded input");
        assert_eq!(draft(&f.tree), (String::from("kept text"), (0, 9)));

        f.place(Left, true);
        assert_eq!(f.rects().1, old_aux_rect);
        assert_eq!(f.tree.read_widget(&scroll, ScrollArea::logical_offset).unwrap(), offset);
        assert!(contains_caption(&f.place(Left, false).scene_root));
        assert_eq!(f.rects().0.width, 350.0);
        assert_eq!(f.tree.read_widget(&scroll, ScrollArea::logical_offset).unwrap(), offset);
        assert_eq!(f.tree.children(f.root), children);
        assert_eq!(f.tree.widget_handle(f.main).unwrap(), main);
        assert_eq!(f.tree.widget_handle(f.auxiliary).unwrap(), scroll);
        assert_eq!(f.tree.widget_handle(f.editor).unwrap(), editor);
        assert_eq!(f.tree.widget_handle(f.combo).unwrap(), combo);
        assert_eq!(f.domains.primary_state().focus_manager.focused(), None);

        // A release from the old presentation must not become a fresh click.
        let old_press = f.center(f.button);
        f.pointer(old_press, true);
        assert_eq!(f.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), f.tree.widget_id_for_node(f.button));
        for collapsed in [true, false] {
            f.tree
                .request_split_pane_placement(&f.split, SplitPanePlacement { side: Left, collapsed })
                .unwrap();
        }
        f.settle(f.root, true);
        f.frame();
        f.pointer(old_press, false);
        assert_eq!(f.clicks.get(), 0);
        f.click(f.button);
        assert_eq!(f.clicks.get(), 1);

        let seam = f.rects().1.right() + 1.0;
        f.pointer(Point::new(seam, 160.0), true);
        f.pointer(Point::new(seam, 160.0), false);
        f.key(KeyCode::Home, Modifiers::default());
        f.frame();
        assert_eq!((f.rects().0.width, f.rects().1.width), (457.0, 180.0));
        f.key(KeyCode::End, Modifiers::default());
        f.frame();
        assert_eq!((f.rects().0.width, f.rects().1.width), (120.0, 517.0));
    }

    #[test]
    fn split_pane_collapse_retires_scrollbar_and_proximity_capture() {
        use SplitPaneSide::Right;
        let mut f = MountedSplit::new();
        let scroll = f.tree.widget_handle::<ScrollArea>(f.auxiliary).unwrap();
        let offset = |f: &MountedSplit| f.tree.read_widget(&scroll, ScrollArea::logical_offset).unwrap();
        let owner = f.tree.widget_id_for_node(f.auxiliary);
        let capture = |f: &MountedSplit| f.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE);

        let thumb_center = |frame: &RetainedSceneTestFrame| {
            let thumb = find_scene(&frame.scene_root, &|node| match node {
                SceneNode::Rect(rect) if rect.z_index == crate::core::scene::LAYER_SCROLLBAR && rect.rect.height > 2.0 => Some(rect.rect),
                _ => None,
            })
            .expect("actual scrollbar thumb");
            Point::new(thumb.x + thumb.width / 2.0, thumb.y + thumb.height / 2.0)
        };
        let down = thumb_center(&f.frame());
        assert_eq!(f.tree.hit_test(down.x, down.y).map(|hit| hit.widget_id), owner);
        f.pointer(down, true);
        assert_eq!(capture(&f), owner);
        let moved = Point::new(down.x, down.y + 32.0);
        f.route(pointer_move_input(moved.x, moved.y));
        let after_drag = offset(&f);
        assert!(after_drag.y > 0.0);
        f.place(Right, true);
        assert_eq!(capture(&f), None);
        let reopened = f.place(Right, false);
        f.route(pointer_move_input(moved.x, moved.y + 40.0));
        assert_eq!(offset(&f), after_drag);
        f.pointer(moved, false);
        assert_eq!(offset(&f), after_drag);

        let down = thumb_center(&reopened);
        f.pointer(down, true);
        assert_eq!(capture(&f), owner);
        f.route(pointer_move_input(down.x, down.y + 24.0));
        assert!(offset(&f).y > after_drag.y);
        f.pointer(Point::new(down.x, down.y + 24.0), false);
        assert_eq!(capture(&f), None);

        // Put a real descendant under the pointer. The ScrollArea admits the
        // middle-button scroll in Capture while the editor owns hover.
        let r = f.rects().1;
        for delta_y in [1000.0, -12.0] {
            f.route(FusedInputEvent::Scroll {
                window_id: WindowId::PRIMARY,
                time:      Instant::now(),
                pos:       Point::new(r.x + 40.0, r.y + r.height / 2.0),
                delta:     (0.0, delta_y),
                source:    ScrollSource::Wheel,
            });
        }
        f.frame();
        let point = f.center(f.editor);
        f.route(pointer_move_input(point.x, point.y));
        assert_eq!(f.router.hovered(f.domains.primary_state()), f.tree.widget_id_for_node(f.editor));
        f.pointer_button(point, PointerButton::Auxiliary, true);
        assert_eq!(capture(&f), owner);
        assert_eq!(f.router.hovered(f.domains.primary_state()), f.tree.widget_id_for_node(f.editor));
        let during_scroll = offset(&f);
        assert!(during_scroll.y > 0.0);
        let animating = |f: &MountedSplit| f.tree.read_widget(&scroll, |area| area.scroll_container().unwrap().needs_animation()).unwrap();
        assert!(animating(&f));
        f.place(Right, true);
        f.place(Right, false);
        f.route(pointer_move_input(point.x, point.y + 28.0));
        assert_eq!(capture(&f), None);
        assert_eq!(offset(&f), during_scroll);
        assert!(!animating(&f));
        f.pointer_button(point, PointerButton::Auxiliary, false);

        f.pointer_button(point, PointerButton::Auxiliary, true);
        assert_eq!(capture(&f), owner);
        f.pointer_button(point, PointerButton::Auxiliary, false);
        assert_eq!(capture(&f), None);
    }

    #[test]
    fn split_pane_placement_stays_with_its_root_and_exact_installed_roles() {
        use SplitPaneSide::{Bottom, Left, Right};
        let mut f = MountedSplit::new();
        f.frame();
        let request = SplitPanePlacement {
            side:      Left,
            collapsed: true,
        };
        let mut foreign = WidgetTree::new();
        assert_eq!(foreign.request_split_pane_placement(&f.split, request), Err(SplitPanePlacementError::Access(WidgetAccessError::WrongTree)));
        {
            let _paint = PaintAuthorityGuard::enter();
            assert_eq!(f.tree.request_split_pane_placement(&f.split, request), Err(SplitPanePlacementError::Access(WidgetAccessError::WrongPhase)));
        }
        f.tree.request_split_pane_placement(&f.split, request).unwrap();
        f.settle(f.main, false);
        assert_eq!(
            f.current(),
            SplitPanePlacement {
                side:      Right,
                collapsed: false,
            }
        );
        assert!(f.tree.has_pending_widget_availability_in_root(f.root));
        f.settle(f.root, false);
        assert_eq!(f.current(), request);
        assert!(!f.tree.has_pending_widget_availability());

        f.tree
            .request_split_pane_placement(
                &f.split,
                SplitPanePlacement {
                    side:      Bottom,
                    collapsed: false,
                },
            )
            .unwrap();
        f.tree.replace_widget_only(f.main, Box::new(HitTargetPane::new()));
        f.settle(f.root, false);
        assert_eq!(f.current(), request, "the original request must not follow a replaced child");
        f.tree.replace_widget_only(f.root, Box::new(SplitPane::horizontal(f.main, f.auxiliary)));
        assert_eq!(f.tree.request_split_pane_placement(&f.split, request), Err(SplitPanePlacementError::Access(WidgetAccessError::RetiredMount)));
        let replacement = f.tree.widget_handle::<SplitPane>(f.root).unwrap();
        assert_eq!(
            f.tree.read_widget(&replacement, SplitPane::placement).unwrap(),
            SplitPanePlacement {
                side:      Right,
                collapsed: false,
            }
        );
        f.tree.update_widget(&replacement, |pane, _| pane.trailing = f.main).unwrap();
        assert_eq!(f.tree.request_split_pane_placement(&replacement, request), Err(SplitPanePlacementError::InvalidChildren));
        assert!(!f.tree.has_pending_widget_availability());
    }
}

const HANDLE_THICKNESS: f32 = 3.0;
const HANDLE_HIT_THICKNESS: f32 = 9.0;
const WORKBENCH_REPRO_WIDTH: f32 = 591.0;
const LEADING_MIN: f32 = 420.0;
const TRAILING_MIN: f32 = 220.0;

struct HitTargetPane {
    id: WidgetInternalId,
}

struct ViewportBoundedContent {
    id: WidgetInternalId,
}

impl ViewportBoundedContent {
    fn new() -> Self {
        Self { id: WidgetInternalId::new() }
    }
}

impl WidgetDowncast for ViewportBoundedContent {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ViewportBoundedContent {
    fn layout(&mut self, _cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        assert!(constraints.max_width.is_finite());
        assert!(constraints.max_height.is_finite());
        LayoutResult::new(Size::new(constraints.max_width, constraints.max_height), Size::new(constraints.max_width, 1_200.0))
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn needs_viewport_constraint(&self) -> bool {
        true
    }
}

impl HitTargetPane {
    fn new() -> Self {
        Self { id: WidgetInternalId::new() }
    }
}

impl WidgetDowncast for HitTargetPane {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for HitTargetPane {
    fn layout(&mut self, _cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(Size::new(constraints.max_width, constraints.max_height))
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        true
    }
}

fn assert_approx_eq(actual: f32, expected: f32) {
    assert!((actual - expected).abs() <= 0.1, "expected {actual} to approximately equal {expected}");
}

#[test]
fn split_pane_ratios_validate_each_axis_and_keep_raw_constructor_semantics() {
    for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.01, 1.01] {
        assert!(SplitPaneRatios::new(invalid, 0.5).is_none());
        assert!(SplitPaneRatios::new(0.5, invalid).is_none());
    }
    let endpoints = SplitPaneRatios::new(0.0, 1.0).unwrap();
    let copy = endpoints;
    assert_eq!(copy, endpoints);
    assert_eq!((copy.horizontal(), copy.vertical()), (0.0, 1.0));
    let (_tree, _root, leading, trailing) = build_workbench_repro_split();
    for split in [SplitPane::horizontal(leading, trailing), SplitPane::vertical(leading, trailing)] {
        assert_eq!(split.preferred_ratios(), SplitPaneRatios::new(0.5, 0.5));
    }
    for (raw, expected) in [(-0.2, 0.0), (1.2, 1.0), (f32::NEG_INFINITY, 0.0), (f32::INFINITY, 1.0)] {
        assert_eq!(SplitPane::horizontal(leading, trailing).initial_ratio(raw).preferred_ratios(), SplitPaneRatios::new(expected, expected));
    }
    assert_eq!(SplitPane::horizontal(leading, trailing).initial_ratio(f32::NAN).preferred_ratios(), None);
    let seed = SplitPaneRatios::new(0.7, 0.3).unwrap();
    let calls = std::rc::Rc::new(std::cell::Cell::new(0));
    let observed = calls.clone();
    let split = SplitPane::vertical(leading, trailing)
        .initial_ratio(0.25)
        .on_ratio_changed(move |_| observed.set(observed.get() + 1))
        .with_preferred_ratios(seed);
    assert_eq!(split.preferred_ratios(), Some(seed));
    assert_eq!(calls.get(), 0, "seeding and reading do not notify an installed callback");
}

fn pointer_event(kind: PointerEventKind, local_pos: (f32, f32)) -> Event {
    Event::Pointer(PointerEvent {
        id: PointerId::MOUSE,
        global_pos: local_pos,
        local_pos,
        kind,
        button: Some(PointerButton::Primary),
        modifiers: Modifiers::default(),
        pointer_type: PointerType::Mouse,
    })
}

fn pointer_move_input(x: f32, y: f32) -> FusedInputEvent {
    FusedInputEvent::PointerMove {
        window_id: WindowId::PRIMARY,
        time:      Instant::now(),
        pos:       Point::new(x, y),
        delta:     (0.0, 0.0),
        device:    PointerDevice::Mouse,
        buttons:   PointerButtonsState::new(),
    }
}

fn build_workbench_repro_split() -> (WidgetTree, NodeId, NodeId, NodeId) {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(
        Box::new(
            SplitPane::horizontal(NodeId(0), NodeId(0))
                .initial_ratio(0.74)
                .leading_min(LEADING_MIN)
                .trailing_min(TRAILING_MIN),
        ),
        None,
        0,
    );
    let leading = tree.add_child(root, Box::new(HitTargetPane::new()), None, 0);
    let trailing = tree.add_child(root, Box::new(HitTargetPane::new()), None, 1);

    let split = tree.node_mut(root).unwrap().widget.as_any_mut().downcast_mut::<SplitPane>().unwrap();
    split.leading = leading;
    split.trailing = trailing;

    (tree, root, leading, trailing)
}

fn layout_split(tree: &mut WidgetTree, root: NodeId) {
    test_begin_frame_layout_tracking();
    let _guard = LayoutAuthorityGuard::enter();
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();
    layout_tree(tree, root, Constraints::tight(Size::new(WORKBENCH_REPRO_WIDTH, 240.0)), &theme, &mut text_engine, None);
}

fn assert_finite_rect(rect: RectF) {
    assert!(rect.x.is_finite());
    assert!(rect.y.is_finite());
    assert!(rect.width.is_finite());
    assert!(rect.height.is_finite());
}

fn build_wired_scroll_split() -> (WidgetTree, NodeId, [NodeId; 2], [NodeId; 2]) {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(SplitPane::vertical(NodeId(0), NodeId(0))), None, 0);
    let leading = tree.add_child(root, Box::new(ScrollArea::new_unwired()), None, 0);
    let leading_body = tree.add_child(leading, Box::new(ViewportBoundedContent::new()), None, 0);
    tree.node_mut(leading)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .wire_content(leading_body);

    let trailing = tree.add_child(root, Box::new(ScrollArea::new_unwired()), None, 1);
    let trailing_body = tree.add_child(trailing, Box::new(ViewportBoundedContent::new()), None, 0);
    tree.node_mut(trailing)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .wire_content(trailing_body);

    let split = tree.node_mut(root).unwrap().widget.as_any_mut().downcast_mut::<SplitPane>().unwrap();
    split.leading = leading;
    split.trailing = trailing;
    (tree, root, [leading, trailing], [leading_body, trailing_body])
}

fn paint_split_root(tree: &mut WidgetTree, root: NodeId) -> SceneGraph {
    let root_rect = RectF::new(0.0, 0.0, WORKBENCH_REPRO_WIDTH, 240.0);
    let owner = tree.widget_id_for_node(root).unwrap();
    let (widget, children, stored_rect) = tree.take_widget(root).unwrap();

    let mut scene = crate::core::scene::SceneBuilder::new();
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();
    let icon_registry = builtin_registry();
    let timeline = crate::core::animation::Timeline::new();
    let interpolated_rects: InterpolatedVisualRects = HashMap::new();
    let mut overlay_regions = Vec::new();
    let mut tooltip_triggers = Vec::new();

    {
        let mut cx = PaintContext::new(
            tree,
            &mut scene,
            &theme,
            &mut text_engine,
            &icon_registry,
            0,
            &timeline,
            &interpolated_rects,
            &mut overlay_regions,
            &mut tooltip_triggers,
            1.0,
            None,
            KeyboardAuthorityMode::Navigation,
        );
        let _paint = PaintAuthorityGuard::enter();
        widget.paint(&mut cx, root_rect, &children);
        widget.paint_overlay(&mut cx, root_rect, owner);
    }

    let graph = scene.build();
    {
        let _guard = LayoutAuthorityGuard::enter();
        tree.restore_widget(root, widget, stored_rect);
    }
    graph
}

fn route_split_pointer_event(tree: &mut WidgetTree, root: NodeId, event: Event) -> bool {
    let root_widget_id = tree.node(root).unwrap().id;
    let tree_ptr = tree as *mut WidgetTree;
    let (mut widget, _children, rect) = tree.take_widget(root).unwrap();
    let mut cx = EventContext::new(root_widget_id, tree_ptr, 0, std::ptr::null_mut(), None, None, false, false, KeyboardAuthorityMode::Navigation);
    let handled = widget.handle_event(&mut cx, &event, EventPhase::Target);
    {
        let _guard = LayoutAuthorityGuard::enter();
        tree.restore_widget(root, widget, rect);
    }
    handled
}

#[test]
fn split_pane_proportionally_clamps_when_minimums_exceed_available() {
    let (mut tree, root, leading, trailing) = build_workbench_repro_split();

    layout_split(&mut tree, root);

    let leading_rect = tree.get_rect(leading).unwrap();
    let trailing_rect = tree.get_rect(trailing).unwrap();
    let available = WORKBENCH_REPRO_WIDTH - HANDLE_THICKNESS;
    let expected_leading = (available * LEADING_MIN / (LEADING_MIN + TRAILING_MIN)).round();

    assert!(leading_rect.width.is_finite());
    assert!(trailing_rect.width.is_finite());
    assert!(leading_rect.width >= 0.0);
    assert!(trailing_rect.width >= 0.0);
    assert_approx_eq(leading_rect.width, expected_leading);
    assert_approx_eq(trailing_rect.width, available - expected_leading);
    assert_approx_eq(trailing_rect.x, leading_rect.width + HANDLE_THICKNESS);
}

#[test]
fn split_pane_wired_scroll_areas_keep_measurement_and_final_clips_finite() {
    let (mut tree, root, scroll_areas, bodies) = build_wired_scroll_split();
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();

    test_begin_frame_layout_tracking();
    {
        let _guard = LayoutAuthorityGuard::enter();
        layout_tree(&mut tree, root, Constraints::new(345.0, 345.0, 0.0, f32::INFINITY), &theme, &mut text_engine, None);
    }

    for child in scroll_areas {
        let rect = tree.get_rect(child).expect("measured ScrollArea rect");
        assert_finite_rect(rect);
        let clip = tree.node(child).and_then(|node| node.widget.clip_bounds()).expect("measured ScrollArea clip");
        assert_finite_rect(clip);
    }
    for body in bodies {
        let constraints = tree
            .node(body)
            .and_then(|node| node.last_constraints)
            .expect("measured viewport-bound content constraints");
        assert_eq!(constraints.max_height, 0.0);
    }

    test_begin_frame_layout_tracking();
    {
        let _guard = LayoutAuthorityGuard::enter();
        layout_tree(&mut tree, root, Constraints::tight(Size::new(345.0, 600.0)), &theme, &mut text_engine, None);
    }

    for child in scroll_areas {
        let rect = tree.get_rect(child).expect("final ScrollArea rect");
        assert_finite_rect(rect);
        assert!(rect.width > 0.0);
        assert!(rect.height > 0.0);
        let clip = tree.node(child).and_then(|node| node.widget.clip_bounds()).expect("final ScrollArea clip");
        assert_finite_rect(clip);
        assert_approx_eq(clip.width, rect.width);
        assert_approx_eq(clip.height, rect.height);
    }
}

#[test]
fn split_pane_drag_does_not_panic_when_minimums_exceed_available() {
    let (mut tree, root, leading, trailing) = build_workbench_repro_split();

    layout_split(&mut tree, root);

    let leading_rect = tree.get_rect(leading).unwrap();
    let root_widget_id = tree.node(root).unwrap().id;
    let tree_ptr = &mut tree as *mut WidgetTree;
    let (mut widget, _children, rect) = tree.take_widget(root).unwrap();

    let down = pointer_event(PointerEventKind::Down, (leading_rect.width + 1.0, leading_rect.y + 12.0));
    let mut cx = EventContext::new(root_widget_id, tree_ptr, 0, std::ptr::null_mut(), None, None, false, false, KeyboardAuthorityMode::Navigation);
    assert!(widget.handle_event(&mut cx, &down, EventPhase::Target));

    let drag = pointer_event(PointerEventKind::Move, (leading_rect.width + 64.0, leading_rect.y + 12.0));
    let mut cx = EventContext::new(root_widget_id, tree_ptr, 0, std::ptr::null_mut(), None, None, true, false, KeyboardAuthorityMode::Navigation);
    assert!(widget.handle_event(&mut cx, &drag, EventPhase::Target));

    {
        let _guard = LayoutAuthorityGuard::enter();
        tree.restore_widget(root, widget, rect);
    }

    layout_split(&mut tree, root);

    let leading_rect = tree.get_rect(leading).unwrap();
    let trailing_rect = tree.get_rect(trailing).unwrap();
    assert!(leading_rect.width.is_finite());
    assert!(trailing_rect.width.is_finite());
    assert!(leading_rect.width >= 0.0);
    assert!(trailing_rect.width >= 0.0);
}

#[test]
fn split_pane_hover_cursor_covers_expanded_hit_zone() {
    let (mut tree, root, leading, _trailing) = build_workbench_repro_split();

    layout_split(&mut tree, root);

    let leading_rect = tree.get_rect(leading).unwrap();
    let hit_expansion = (HANDLE_HIT_THICKNESS - HANDLE_THICKNESS) / 2.0;
    let hover_x = leading_rect.width - hit_expansion + 1.0;
    assert!(hover_x < leading_rect.width);

    let mut router = EventRouter::new();
    let mut domain_state = InteractionDomainState::new();
    let mut text_engine = FontManagerTextEngine::new();
    let mut bindings = BindingRegistry::new();

    router.route_input_event(
        &mut tree,
        pointer_move_input(hover_x, leading_rect.y + 12.0),
        Some(root),
        &mut text_engine,
        None,
        &mut domain_state,
        &mut bindings,
    );

    assert_eq!(router.take_requested_cursor(), Some(CursorIcon::ColResize));
    assert!(!paint_split_root(&mut tree, root).root.is_empty());
    router.route_input_event(
        &mut tree,
        pointer_move_input(leading_rect.width + 30.0, leading_rect.y + 12.0),
        Some(root),
        &mut text_engine,
        None,
        &mut domain_state,
        &mut bindings,
    );
    assert!(paint_split_root(&mut tree, root).root.is_empty());
    router.route_input_event(
        &mut tree,
        pointer_move_input(leading_rect.width + 1.5, leading_rect.y + 12.0),
        Some(root),
        &mut text_engine,
        None,
        &mut domain_state,
        &mut bindings,
    );
    assert_eq!(domain_state.hovered_widget, tree.widget_id_for_node(root));
    assert!(!paint_split_root(&mut tree, root).root.is_empty());
    router.update_hover(&mut tree, None, None, &mut domain_state);
    assert!(paint_split_root(&mut tree, root).root.is_empty());
}

#[test]
fn split_pane_idle_separator_is_hidden_until_hover_or_active_state() {
    let (mut tree, root, leading, _trailing) = build_workbench_repro_split();

    layout_split(&mut tree, root);

    let idle_graph = paint_split_root(&mut tree, root);
    assert_eq!(idle_graph.root.len(), 0, "idle SplitPane must not add a seam line over child-owned borders");

    let leading_rect = tree.get_rect(leading).unwrap();
    let hover = pointer_event(PointerEventKind::Move, (leading_rect.width + 1.0, leading_rect.y + 12.0));
    assert!(route_split_pointer_event(&mut tree, root, hover));

    let hover_graph = paint_split_root(&mut tree, root);
    assert_eq!(hover_graph.root.len(), 1, "hovered SplitPane must still expose a visible handle affordance");
    match &hover_graph.root[0] {
        SceneNode::RoundedRect(rect) => {
            assert_approx_eq(rect.rect.width, 1.0);
            assert_approx_eq(rect.rect.height, 240.0);
        }
        other => panic!("expected hovered SplitPane handle to be a rounded rect, got {other:?}"),
    }
}

#[test]
fn split_pane_divider_visibility_changes_only_paint_admission() {
    use SplitPaneDividerVisibility::{Always, OnInteraction};

    let theme = Theme::default();
    for (compact, gutter) in [(false, HANDLE_THICKNESS), (true, 0.0)] {
        for axis in [Axis::Horizontal, Axis::Vertical] {
            let mut allocations = None;
            for divider_visibility in [OnInteraction, Always] {
                let mut tree = WidgetTree::new();
                let split = match axis {
                    Axis::Horizontal => SplitPane::horizontal(NodeId(0), NodeId(0)),
                    Axis::Vertical => SplitPane::vertical(NodeId(0), NodeId(0)),
                };
                let root = tree.create_root(
                    Box::new(
                        split
                            .with_compact_gutter(compact)
                            .with_interaction_policy(SplitPaneInteractionPolicy { divider_visibility }),
                    ),
                    None,
                    0,
                );
                let leading = tree.add_child(root, Box::new(HitTargetPane::new()), None, 0);
                let trailing = tree.add_child(root, Box::new(HitTargetPane::new()), None, 1);
                let split = tree.node_mut(root).unwrap().widget.as_any_mut().downcast_mut::<SplitPane>().unwrap();
                split.leading = leading;
                split.trailing = trailing;
                layout_split(&mut tree, root);

                let front = tree.get_rect(leading).unwrap();
                let back = tree.get_rect(trailing).unwrap();
                if let Some(expected) = allocations {
                    assert_eq!((front, back), expected);
                }
                allocations = Some((front, back));
                let (gutter, line, center) = match axis {
                    Axis::Horizontal => {
                        (back.x - front.right(), RectF::new((front.right() + (gutter - 1.0) * 0.5).round(), 0.0, 1.0, 240.0), front.right() + gutter * 0.5)
                    }
                    Axis::Vertical => (
                        back.y - front.bottom(),
                        RectF::new(0.0, (front.bottom() + (gutter - 1.0) * 0.5).round(), WORKBENCH_REPRO_WIDTH, 1.0),
                        front.bottom() + gutter * 0.5,
                    ),
                };
                assert_eq!(gutter, if compact { 0.0 } else { HANDLE_THICKNESS });
                let at = |offset, kind| {
                    let along = center + offset;
                    let pos = match axis {
                        Axis::Horizontal => (along, 12.0),
                        Axis::Vertical => (12.0, along),
                    };
                    pointer_event(kind, pos)
                };
                let assert_paint = |tree: &mut WidgetTree, color: Option<crate::core::paint::Color>| {
                    let graph = paint_split_root(tree, root);
                    let nodes = if compact && !graph.root.is_empty() {
                        let SceneNode::Clip(clip) = &graph.root[0] else {
                            panic!("compact divider must be clipped to its owner")
                        };
                        clip.children.as_slice()
                    } else {
                        graph.root.as_slice()
                    };
                    match (color, nodes) {
                        (Some(color), [SceneNode::RoundedRect(bar)]) => {
                            assert_eq!(bar.rect, line);
                            assert_eq!(bar.color, color.into());
                        }
                        (None, []) => {}
                        _ => panic!("unexpected divider paint: {:?}", graph.root),
                    }
                };
                let idle = (divider_visibility == Always).then_some(theme.colors.borders.default);
                assert_paint(&mut tree, idle);
                let edge = HANDLE_HIT_THICKNESS / 2.0;
                assert!(!route_split_pointer_event(&mut tree, root, at(edge + 0.25, PointerEventKind::Down)));
                assert!(route_split_pointer_event(&mut tree, root, at(edge - 0.25, PointerEventKind::Move)));
                assert_paint(&mut tree, Some(theme.colors.borders.strong));
                route_split_pointer_event(&mut tree, root, at(30.0, PointerEventKind::Move));
                assert_paint(&mut tree, idle);
                assert!(route_split_pointer_event(&mut tree, root, at(edge - 0.25, PointerEventKind::Down)));
                assert_paint(&mut tree, Some(theme.colors.accents.primary));
                assert!(route_split_pointer_event(&mut tree, root, at(30.0, PointerEventKind::Move)));
                assert!(route_split_pointer_event(&mut tree, root, at(30.0, PointerEventKind::Up)));
                layout_split(&mut tree, root);
                let moved = tree.get_rect(leading).unwrap();
                match axis {
                    Axis::Horizontal => assert!(moved.width > front.width),
                    Axis::Vertical => assert!(moved.height > front.height),
                }
            }
        }
    }
}

#[test]
fn split_pane_compact_gutter_preserves_minimum_partition_and_measurement() {
    for axis in [Axis::Horizontal, Axis::Vertical] {
        for (compact, gutter) in [(false, HANDLE_THICKNESS), (true, 0.0)] {
            let mut tree = WidgetTree::new();
            let split = match axis {
                Axis::Horizontal => SplitPane::horizontal(NodeId(0), NodeId(0)),
                Axis::Vertical => SplitPane::vertical(NodeId(0), NodeId(0)),
            }
            .with_compact_gutter(compact)
            .initial_ratio(0.74)
            .leading_min(LEADING_MIN)
            .trailing_min(TRAILING_MIN);
            let root = tree.create_root(Box::new(split), None, 0);
            let leading = tree.add_child(root, Box::new(HitTargetPane::new()), None, 0);
            let trailing = tree.add_child(root, Box::new(HitTargetPane::new()), None, 1);
            let split = tree.node_mut(root).unwrap().widget.as_any_mut().downcast_mut::<SplitPane>().unwrap();
            split.leading = leading;
            split.trailing = trailing;
            layout_split(&mut tree, root);
            let front = tree.get_rect(leading).unwrap();
            let back = tree.get_rect(trailing).unwrap();
            let (first, second, start, total) = match axis {
                Axis::Horizontal => (front.width, back.width, back.x, WORKBENCH_REPRO_WIDTH),
                Axis::Vertical => (front.height, back.height, back.y, 240.0),
            };
            let available = total - gutter;
            let expected = (available * LEADING_MIN / (LEADING_MIN + TRAILING_MIN)).round();
            assert_eq!(first, expected);
            assert_eq!(second, available - expected);
            assert_eq!(start, first + gutter);
            assert_eq!(first + gutter + second, total);

            for child in [leading, trailing] {
                tree.replace_widget_only(child, Box::new(crate::widgets::fixed_spacer::FixedSpacer::new(8.0, 12.0)));
            }
            test_begin_frame_layout_tracking();
            let _guard = LayoutAuthorityGuard::enter();
            let mut text = FontManagerTextEngine::new();
            let constraints = match axis {
                Axis::Horizontal => Constraints::new(0.0, f32::INFINITY, 240.0, 240.0),
                Axis::Vertical => Constraints::new(240.0, 240.0, 0.0, f32::INFINITY),
            };
            layout_tree(&mut tree, root, constraints, &Theme::default(), &mut text, None);
            let measured = tree.get_rect(root).unwrap();
            let preferred = match axis {
                Axis::Horizontal => measured.width,
                Axis::Vertical => measured.height,
            };
            assert_eq!(preferred, LEADING_MIN + gutter + TRAILING_MIN);
        }
    }
}

mod explicit_focus {
    use super::*;
    use crate::{
        core::{
            app::{
                AppContext, AppRoot, RetainedSceneTestHarness,
                app_root_overlay_input_tests::{RecordingInputScreen, dispatch_physical_raw},
            },
            event::{InteractionDomains, KeyCode, KeyState, PhysicalKeyCode, RawButtonState, RawInputEvent},
            icon::IconRegistry,
            input_fusion::InputFusion,
            layout::FlexParams,
        },
        utils::id::TreeWidgetId,
        widgets::{flex::Flex, screen_host::ScreenHost, text_field::TextField},
    };
    use std::{cell::RefCell, rc::Rc, time::Duration};

    struct Fixture {
        tree:     WidgetTree,
        root:     NodeId,
        split:    NodeId,
        leading:  NodeId,
        field:    NodeId,
        domains:  InteractionDomains,
        app:      AppRoot,
        router:   EventRouter,
        fusion:   InputFusion,
        text:     FontManagerTextEngine,
        retained: RetainedSceneTestHarness,
        time:     Instant,
    }

    impl Fixture {
        fn new() -> Self {
            Self::with_compact_gutter(false)
        }

        fn with_compact_gutter(compact: bool) -> Self {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(Flex::column()), None, 0);
            let split = tree.add_child(root, Box::new(SplitPane::horizontal(NodeId(0), NodeId(0)).with_compact_gutter(compact)), None, 0);
            tree.set_flex(split, FlexParams::fixed(200.0));
            let leading = tree.add_child(split, Box::new(HitTargetPane::new()), None, 0);
            let trailing = tree.add_child(split, Box::new(HitTargetPane::new()), None, 1);
            let pane = tree.node_mut(split).unwrap().widget.as_any_mut().downcast_mut::<SplitPane>().unwrap();
            pane.leading = leading;
            pane.trailing = trailing;
            let field = tree.add_child(root, Box::new(TextField::new().with_text("kept")), None, 1);
            let mut app = AppRoot::new(AppContext::new(Theme::dark()), root);
            app.push_screen(Box::new(RecordingInputScreen {
                host:   ScreenHost::new(),
                events: Rc::new(RefCell::new(Vec::new())),
            }));
            let mut f = Self {
                tree,
                root,
                split,
                leading,
                field,
                domains: InteractionDomains::new(),
                app,
                router: EventRouter::new(),
                fusion: InputFusion::new(),
                text: FontManagerTextEngine::new(),
                retained: RetainedSceneTestHarness::new(),
                time: Instant::now(),
            };
            f.frame();
            f
        }

        fn frame(&mut self) {
            self.retained.frame_with_appearance(
                &mut self.tree,
                self.root,
                Constraints::tight(Size::new(627.0, 280.0)),
                &Theme::dark(),
                &mut self.text,
                &IconRegistry::new(&[]),
                &self.domains,
                WindowId::PRIMARY,
            );
        }

        fn owner(&self, node: NodeId) -> TreeWidgetId {
            self.tree.widget_id_for_node(node).unwrap()
        }

        fn width(&self) -> f32 {
            self.tree.get_rect(self.leading).unwrap().width
        }

        fn center(&self, node: NodeId) -> Point {
            let r = self.tree.get_absolute_paint_rect(node).unwrap();
            Point::new(r.x + r.width * 0.5, r.y + r.height * 0.5)
        }

        fn divider(&self) -> Point {
            let r = self.tree.get_absolute_paint_rect(self.leading).unwrap();
            Point::new(r.x + r.width + HANDLE_THICKNESS * 0.5, r.y + 50.0)
        }

        fn next_time(&mut self) -> Instant {
            // Distinct fresh clicks, without sleeping or exercising multi-click policy.
            self.time += Duration::from_secs(1);
            self.time
        }

        fn raw(&mut self, event: RawInputEvent) {
            dispatch_physical_raw(&mut self.app, &mut self.tree, &mut self.router, self.domains.primary_state_mut(), &mut self.fusion, &mut self.text, event);
        }

        fn button(&mut self, p: Point, down: bool) {
            let time = self.next_time();
            self.raw(RawInputEvent::PointerButton {
                window_id: WindowId::PRIMARY,
                time,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                state: if down { RawButtonState::Pressed } else { RawButtonState::Released },
                position: p,
            });
        }

        fn click(&mut self, p: Point) {
            self.button(p, true);
            self.button(p, false);
        }

        fn key(&mut self, key: KeyCode) {
            for state in [KeyState::Down, KeyState::Up] {
                let time = self.next_time();
                self.raw(RawInputEvent::Key {
                    window_id: WindowId::PRIMARY,
                    time,
                    key_code: key.clone(),
                    physical_key: PhysicalKeyCode::Unknown,
                    reservation: None,
                    state,
                    repeat: false,
                    modifiers: Modifiers::default(),
                });
            }
        }

        fn field_text(&self) -> &str {
            self.tree.node(self.field).unwrap().widget.as_any().downcast_ref::<TextField>().unwrap().text()
        }

        fn drag_divider(&mut self) {
            let p = self.divider();
            self.button(p, true);
            assert_eq!(self.domains.primary_state().focus_manager.focused(), Some(self.owner(self.split)));
            assert_eq!(self.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), Some(self.owner(self.split)));
            assert_eq!(self.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
            let moved = Point::new(p.x + 32.0, p.y);
            let time = self.next_time();
            self.raw(RawInputEvent::PointerMoved {
                window_id: WindowId::PRIMARY,
                time,
                device: PointerDevice::Mouse,
                position: moved,
                delta: (32.0, 0.0),
            });
            self.button(moved, false);
            assert_eq!(self.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), None);
            self.frame();
        }
    }

    #[test]
    fn split_pane_compact_hover_retires_from_actual_child_targets() {
        let mut f = Fixture::with_compact_gutter(true);
        let boundary = f.tree.get_absolute_paint_rect(f.leading).unwrap().right();
        let move_to = |f: &mut Fixture, p: Point| {
            let time = f.next_time();
            f.raw(RawInputEvent::PointerMoved {
                window_id: WindowId::PRIMARY,
                time,
                device: PointerDevice::Mouse,
                position: p,
                delta: (0.0, 0.0),
            });
            f.frame();
        };
        for outside in [f.center(f.field), f.center(f.leading)] {
            move_to(&mut f, Point::new(boundary - 2.0, 50.0));
            assert_eq!(f.domains.primary_state().hovered_widget, Some(f.owner(f.leading)));
            assert!(!paint_split_root(&mut f.tree, f.split).root.is_empty());
            move_to(&mut f, outside);
            assert!(paint_split_root(&mut f.tree, f.split).root.is_empty());
        }
        move_to(&mut f, Point::new(boundary + 2.0, 50.0));
        assert!(!paint_split_root(&mut f.tree, f.split).root.is_empty());
        f.router.update_hover(&mut f.tree, None, None, f.domains.primary_state_mut());
        f.frame();
        assert!(paint_split_root(&mut f.tree, f.split).root.is_empty());
    }

    #[test]
    fn hal_explicit_focus_request_splitpane_keyboard_lifecycle() {
        let mut f = Fixture::new();
        assert_eq!(f.width(), 312.0);
        f.click(f.center(f.leading));
        assert_eq!(f.domains.primary_state().focus_manager.focused(), None);
        f.key(KeyCode::Right);
        f.frame();
        assert_eq!(f.width(), 312.0, "panel content must not focus its SplitPane");

        f.drag_divider();
        assert_eq!(f.width(), 344.0);
        f.key(KeyCode::Right);
        f.frame();
        assert_eq!(f.width(), 352.0, "routed Right requires real on_focus");

        // The same-owner request is a lifecycle no-op and does not reset the ratio.
        f.click(f.divider());
        f.frame();
        assert_eq!(f.width(), 352.0);
        f.key(KeyCode::Right);
        f.frame();
        assert_eq!(f.width(), 360.0);
    }

    #[test]
    fn hal_explicit_focus_request_capture_release() {
        let mut f = Fixture::new();
        f.click(f.center(f.field));
        assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(f.owner(f.field)));
        assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
        f.key(KeyCode::End);
        f.key(KeyCode::Backspace);
        assert_eq!(f.field_text(), "kep");

        f.drag_divider();
        assert_eq!(f.width(), 344.0);
        f.key(KeyCode::Right);
        f.frame();
        assert_eq!(f.width(), 352.0);
        assert_eq!(f.field_text(), "kep", "old editor must no longer own keys");

        f.click(f.center(f.field));
        assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
        f.key(KeyCode::End);
        f.key(KeyCode::Backspace);
        assert_eq!(f.field_text(), "ke", "ordinary TextField Capture still edits");
        let width = f.width();
        f.key(KeyCode::Right);
        f.frame();
        assert_eq!(f.width(), width, "blurred SplitPane must not receive editor keys");
    }

    #[test]
    fn hal_explicit_focus_request_capture_release_lifecycle_order() {
        type Lifecycle = (&'static str, &'static str, KeyboardAuthorityMode);
        struct Probe {
            id:         WidgetInternalId,
            name:       &'static str,
            capturable: bool,
            events:     Rc<RefCell<Vec<Lifecycle>>>,
        }
        impl WidgetDowncast for Probe {
            fn as_any(&self) -> &dyn std::any::Any {
                self
            }
            fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
                self
            }
        }
        impl Widget for Probe {
            fn id(&self) -> WidgetInternalId {
                self.id
            }
            fn layout(&mut self, _cx: &mut LayoutContext, _constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
                LayoutResult::fit(Size::new(100.0, 50.0))
            }
            fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}
            fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
                if phase == EventPhase::Target && matches!(event, Event::Pointer(p) if p.kind == PointerEventKind::Down) {
                    cx.request_focus();
                    if self.capturable {
                        cx.request_keyboard_capture();
                    }
                    return true;
                }
                false
            }
            fn capture_eligible(&self) -> bool {
                self.capturable
            }
            fn on_focus(&mut self, cx: &mut EventContext) {
                self.events.borrow_mut().push((self.name, "focus", cx.keyboard_mode));
            }
            fn on_blur(&mut self, cx: &mut EventContext) {
                self.events.borrow_mut().push((self.name, "blur", cx.keyboard_mode));
            }
            fn on_capture_enter(&mut self, cx: &mut EventContext) {
                self.events.borrow_mut().push((self.name, "enter", cx.keyboard_mode));
            }
            fn on_capture_leave(&mut self, cx: &mut EventContext) {
                self.events.borrow_mut().push((self.name, "leave", cx.keyboard_mode));
            }
        }
        let events = Rc::new(RefCell::new(Vec::new()));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::row()), None, 0);
        let mut nodes = Vec::new();
        for (name, capturable) in [("old", true), ("new", false)] {
            nodes.push(tree.add_child(
                root,
                Box::new(Probe {
                    id: WidgetInternalId::new(),
                    name,
                    capturable,
                    events: Rc::clone(&events),
                }),
                None,
                0,
            ));
        }
        let mut domains = InteractionDomains::new();
        let mut text = FontManagerTextEngine::new();
        RetainedSceneTestHarness::new().frame_with_appearance(
            &mut tree,
            root,
            Constraints::tight(Size::new(200.0, 50.0)),
            &Theme::dark(),
            &mut text,
            &IconRegistry::new(&[]),
            &domains,
            WindowId::PRIMARY,
        );
        let mut router = EventRouter::new();
        let mut bindings = BindingRegistry::new();
        let time = Instant::now();
        for (step, node) in [nodes[0], nodes[1], nodes[1]].into_iter().enumerate() {
            let r = tree.get_absolute_paint_rect(node).unwrap();
            router.route_input_event(
                &mut tree,
                FusedInputEvent::PointerDown {
                    window_id:   WindowId::PRIMARY,
                    time:        time + Duration::from_secs(step as u64),
                    pos:         Point::new(r.x + r.width * 0.5, r.y + r.height * 0.5),
                    device:      PointerDevice::Mouse,
                    button:      PointerButton::Primary,
                    click_count: 1,
                },
                Some(root),
                &mut text,
                None,
                domains.primary_state_mut(),
                &mut bindings,
            );
            let state = domains.primary_state();
            assert_eq!(state.focus_manager.focused(), tree.widget_id_for_node(node));
            if step == 0 {
                assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Capture);
                assert_eq!(
                    &*events.borrow(),
                    &[
                        ("old", "focus", KeyboardAuthorityMode::Navigation),
                        ("old", "enter", KeyboardAuthorityMode::Capture),
                    ]
                );
                events.borrow_mut().clear();
            } else {
                assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Navigation);
                assert_eq!(
                    &*events.borrow(),
                    &[
                        ("old", "leave", KeyboardAuthorityMode::Navigation),
                        ("old", "blur", KeyboardAuthorityMode::Navigation),
                        ("new", "focus", KeyboardAuthorityMode::Navigation),
                    ],
                    "the repeated explicit request must not deliver another lifecycle"
                );
            }
        }
    }
}
