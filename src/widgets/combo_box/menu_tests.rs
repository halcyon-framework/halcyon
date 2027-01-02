use super::*;
use crate::{
    core::{
        app::{FrameReason, FrameTime, RetainedSceneTestHarness},
        composite_text_edit::CompositeEditorOwnerContext,
        event::{InteractionDomains, Modifiers, PointerDevice, RawButtonState, RawInputEvent, TouchPhase, WindowId},
        input_fusion::InputFusion,
        widget_tree::{WidgetHandle, WidgetTree},
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::binding_registry::BindingRegistry,
    widgets::{button::Button, fixed_spacer::FixedSpacer, flex::Flex},
};
use std::{cell::RefCell, rc::Rc, time::Duration};

fn paint_leaves<'a>(nodes: &'a [crate::core::scene::SceneNode], output: &mut Vec<&'a crate::core::scene::SceneNode>) {
    use crate::core::scene::SceneNode;
    for node in nodes {
        match node {
            SceneNode::Clip(node) => paint_leaves(&node.children, output),
            SceneNode::Layer(node) => paint_leaves(&node.children, output),
            SceneNode::Scroll(node) => paint_leaves(&node.children, output),
            SceneNode::RetainedFragment(node) => paint_leaves(&node.children, output),
            _ => output.push(node),
        }
    }
}

fn assert_shadow_excludes_trigger(nodes: &[crate::core::scene::SceneNode], trigger: RectF, clip: Option<RectF>) -> usize {
    use crate::core::scene::SceneNode;
    nodes
        .iter()
        .map(|node| match node {
            SceneNode::Clip(node) => {
                assert_shadow_excludes_trigger(&node.children, trigger, Some(clip.map_or(node.rect, |clip| clip.intersection(&node.rect).unwrap_or_default())))
            }
            SceneNode::Layer(node) => assert_shadow_excludes_trigger(&node.children, trigger, clip),
            SceneNode::Scroll(node) => assert_shadow_excludes_trigger(&node.children, trigger, clip),
            SceneNode::RetainedFragment(node) => assert_shadow_excludes_trigger(&node.children, trigger, clip),
            SceneNode::Shadow(_) => {
                let clip = clip.expect("the stock detached shadow has its own clip");
                assert!(!clip.intersection(&trigger).is_some_and(|r| r.width > 0.0 && r.height > 0.0), "menu shadow cannot cover the trigger");
                1
            }
            _ => 0,
        })
        .sum()
}

fn rows() -> [ChoiceMenuRow<'static>; 8] {
    [
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(0),
            label:    "Flow control",
            trailing: Some("FIC"),
        },
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(1),
            label:    "Pressure control",
            trailing: Some("PIC"),
        },
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(2),
            label:    "Level control",
            trailing: Some("LIC"),
        },
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(3),
            label:    "Temperature control",
            trailing: Some("TIC"),
        },
        ChoiceMenuRow::Separator,
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(4),
            label:    "Ratio control",
            trailing: None,
        },
        ChoiceMenuRow::Unavailable { label: "Override" },
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(5),
            label:    "Manual output",
            trailing: None,
        },
    ]
}

#[test]
fn choice_list_and_real_popup_share_measured_row_paint_in_both_palettes() {
    use crate::{core::scene::SceneNode, widgets::choice_list::ChoiceList};
    for theme in [Theme::dark(), Theme::light()] {
        let mut f = Fixture::with_root(theme, Flex::column().with_align_items(crate::core::layout::Alignment::Stretch));
        let mut list = ChoiceList::new(&rows()).unwrap();
        list.set_current(Some(OptionId::from_raw(1))).unwrap();
        let node = f.tree.add_child(f.root, Box::new(list), None, 0);
        f.size.height = 700.0;
        f.frame();
        f.open();
        let popup = f.popup().rows;
        let combo_nodes = f.retained.overlay_fragment(f.tree.node(f.combo).unwrap().id).unwrap();
        let list_nodes = f.retained.local_fragment(f.tree.node(node).unwrap().id).unwrap();
        let mut combo_leaves = Vec::new();
        let mut list_leaves = Vec::new();
        paint_leaves(&combo_nodes, &mut combo_leaves);
        paint_leaves(&list_nodes, &mut list_leaves);
        let text = |nodes: Vec<&SceneNode>, origin: (f32, f32)| {
            nodes
                .into_iter()
                .filter_map(|node| match node {
                    SceneNode::Text(text) if text.position.y >= origin.1 => {
                        Some((text.text.clone(), text.position.x - origin.0, text.position.y - origin.1, text.color))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let popup_text = text(combo_leaves, (popup.x, popup.y));
        let list_rect = f.tree.get_absolute_paint_rect(node).unwrap();
        let list_text = text(list_leaves, (list_rect.x, list_rect.y));
        let expected = [
            "Flow control",
            "FIC",
            "Pressure control",
            "PIC",
            "Level control",
            "LIC",
            "Temperature control",
            "TIC",
            "Ratio control",
            "Override",
            "Manual output",
        ];
        assert_eq!(popup_text.iter().map(|text| text.0.as_str()).collect::<Vec<_>>(), expected, "the real popup paints the complete fixture");
        assert_eq!(list_text.iter().map(|text| text.0.as_str()).collect::<Vec<_>>(), expected, "the retained list paints the complete fixture");
        assert_eq!(popup.width, list_rect.width, "compare the same allocated offer width");
        assert_eq!(popup_text.len(), list_text.len());
        for (popup, list) in popup_text.iter().zip(&list_text) {
            assert_eq!((&popup.0, popup.3), (&list.0, list.3));
            // Normalizing distinct absolute origins can lose a few f32 ULPs.
            assert!((popup.1 - list.1).abs() < 0.0001 && (popup.2 - list.2).abs() < 0.0001, "same actual glyph placement: {popup:?} {list:?}");
        }
        assert_eq!(f.tree.get_rect(node).unwrap().height, popup.height);
        assert!(f.tree.combo_popup_input_geometry(f.tree.node(node).unwrap().id).is_none());
    }
}

struct Fixture {
    tree:        WidgetTree,
    root:        NodeId,
    combo:       NodeId,
    handle:      WidgetHandle<ComboBox>,
    theme:       Theme,
    size:        Size,
    text:        FontManagerTextEngine,
    router:      crate::core::event_router::EventRouter,
    domains:     InteractionDomains,
    fusion:      InputFusion,
    bindings:    BindingRegistry,
    retained:    RetainedSceneTestHarness,
    start:       web_time::Instant,
    now:         web_time::Instant,
    last_frame:  web_time::Instant,
    frame_index: u64,
    commits:     Rc<RefCell<Vec<CommittedValue>>>,
    underlying:  Rc<Cell<usize>>,
}

impl Fixture {
    fn new(theme: Theme) -> Self {
        Self::with_root(theme, Flex::column())
    }
    fn with_root(theme: Theme, container: Flex) -> Self {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(container), None, 0);
        let mut combo = ComboBox::new(ResolverHandle::new(crate::model::default_selection_resolver::DefaultSelectionResolver::strict()));
        combo.set_text_input_enabled(false);
        combo.set_menu_projection(&rows(), 7).unwrap();
        combo.set_display_selection(Some(OptionId::from_raw(1)), "Pressure control".into()).unwrap();
        let commits = Rc::new(RefCell::new(Vec::new()));
        let sink = commits.clone();
        combo.set_on_committed(move |value| sink.borrow_mut().push(value.clone()));
        let combo = tree.add_child(root, Box::new(combo), None, 0);
        let handle = tree.widget_handle::<ComboBox>(combo).unwrap();
        tree.add_child(root, Box::new(FixedSpacer::vertical(132.0)), None, 0);
        let underlying = Rc::new(Cell::new(0));
        let sink = underlying.clone();
        tree.add_child(root, Box::new(Button::with_text("Under the unavailable row").on_click(move || sink.set(sink.get() + 1))), None, 0);
        let start = web_time::Instant::now();
        let mut f = Self {
            tree,
            root,
            combo,
            handle,
            theme,
            size: Size::new(230.0, 400.0),
            text: FontManagerTextEngine::new(),
            router: crate::core::event_router::EventRouter::new(),
            domains: InteractionDomains::new(),
            fusion: InputFusion::new(),
            bindings: BindingRegistry::new(),
            retained: RetainedSceneTestHarness::new(),
            start,
            now: start,
            last_frame: start,
            frame_index: 0,
            commits,
            underlying,
        };
        f.frame();
        f.frame();
        f
    }
    fn combo(&self) -> &ComboBox {
        self.tree.node(self.combo).unwrap().widget.as_any().downcast_ref().unwrap()
    }
    fn assert_trigger_ink(&self) -> Point {
        use crate::core::scene::SceneNode;
        let owner = self.tree.node(self.combo).unwrap().id;
        let fragment = self.retained.local_fragment(owner).unwrap();
        let mut nodes = Vec::new();
        paint_leaves(&fragment, &mut nodes);
        let captions: Vec<_> = nodes
            .iter()
            .filter_map(|node| match node {
                SceneNode::Text(text) if text.text == self.combo().input_text() => Some(text),
                _ => None,
            })
            .collect();
        assert_eq!(captions.len(), 1, "one actual accepted trigger caption");
        let caption = captions[0];
        let probe = Point::new(caption.position.x + 8.0, caption.position.y + 8.0);
        for node in &nodes {
            let face = match node {
                SceneNode::Rect(face) => Some((face.rect, face.z_index)),
                SceneNode::RoundedRect(face) => Some((face.rect, face.z_index)),
                SceneNode::GradientRect(face) => Some((face.rect, face.z_index)),
                _ => None,
            };
            if let Some((rect, layer)) = face.filter(|(rect, _)| rect.contains(probe)) {
                assert!(caption.z_index > layer, "trigger caption stays above its covering face {rect:?}");
            }
        }
        if self.combo().is_popup_visible() {
            let focus = self.theme.control_focus_color(false).into();
            assert!(
                nodes.iter().any(|node| match node {
                    SceneNode::BorderRect(node) => node.border_color == focus,
                    SceneNode::BorderRectCorners(node) => node.border_color == focus,
                    SceneNode::RoundedRect(node) => node.color == focus,
                    _ => false,
                }),
                "the real open trigger retains its cyan focus ink"
            );
        }
        caption.position
    }

    fn assert_current_cue(&self) {
        use crate::core::scene::SceneNode;

        let accepted = self.combo().selected_option().expect("the accepted identity remains qualified");
        let row = self.combo().snapshot.items.iter().position(|(id, _)| *id == accepted).unwrap();
        let popup = self.popup();
        let trigger = self.tree.get_absolute_paint_rect(self.combo).unwrap();
        let top = trigger.y + popup.rows.y + choice_rows::row_offset(&self.combo().snapshot, popup.first_row, row);
        let expected = RectF::new(trigger.x + popup.rows.x + 2.0, top + 4.0, 3.0, ROW_HEIGHT - 8.0);
        let overlay = self.retained.overlay_fragment(self.tree.node(self.combo).unwrap().id).unwrap();
        let mut nodes = Vec::new();
        paint_leaves(&overlay, &mut nodes);

        let cue = nodes
            .iter()
            .find_map(|node| match node {
                SceneNode::Rect(face) if face.rect == expected && face.color == self.theme.colors.typography.secondary.into() => Some(face),
                _ => None,
            })
            .expect("one current-value bar stays on the accepted row");

        for node in nodes {
            let face = match node {
                SceneNode::Rect(face) => Some((face.rect, face.color.a, face.z_index)),
                SceneNode::RoundedRect(face) => Some((face.rect, face.color.a, face.z_index)),
                _ => None,
            };

            if let Some((rect, _, layer)) = face.filter(|(rect, alpha, _)| *alpha > 0.0 && rect.width > cue.rect.width && rect.contains(cue.rect.center())) {
                assert!(cue.z_index > layer, "current cue {expected:?} at {} must stay above covering face {rect:?} at {layer}", cue.z_index);
            }
        }
    }

    fn frame(&mut self) {
        crate::core::app::test_begin_frame_layout_tracking();
        // Input and presentation advance one fixture clock. Account for the
        // intervening routed events instead of adding an unrelated fixed tick.
        self.now += Duration::from_millis(16);
        self.frame_index += 1;
        let time = FrameTime {
            now:         self.now,
            dt:          self.now.duration_since(self.last_frame),
            frame_index: self.frame_index,
            reason:      FrameReason::Input,
        };
        self.last_frame = self.now;
        self.retained.frame_with_gesture_sessions(
            &mut self.tree,
            self.root,
            Constraints::tight(self.size),
            &self.theme,
            &mut self.text,
            &crate::core::icons::builtin_registry(),
            &time,
            None,
            &mut self.domains,
            WindowId::PRIMARY,
            &mut self.router,
            &mut self.fusion,
        );
    }
    fn raw(&mut self, input: RawInputEvent) {
        let state = self.domains.primary_state_mut();
        let mut events = Vec::new();
        self.fusion.process_raw_with_gesture_sessions(
            input,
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
    fn pointer(&mut self, pos: Point, state: RawButtonState) {
        self.now += Duration::from_millis(30);
        self.raw(RawInputEvent::PointerButton {
            window_id: WindowId::PRIMARY,
            time: self.now,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
            state,
            position: pos,
        });
    }
    fn click(&mut self, pos: Point) {
        self.pointer(pos, RawButtonState::Pressed);
        self.pointer(pos, RawButtonState::Released);
    }
    fn key(&mut self, key_code: KeyCode) {
        for state in [crate::core::event::KeyState::Down, crate::core::event::KeyState::Up] {
            self.now += Duration::from_millis(30);
            self.raw(RawInputEvent::Key {
                window_id: WindowId::PRIMARY,
                time: self.now,
                key_code,
                physical_key: crate::core::event::PhysicalKeyCode::Unknown,
                reservation: None,
                state,
                repeat: false,
                modifiers: Modifiers::default(),
            });
        }
    }
    fn open(&mut self) {
        self.click(self.tree.get_absolute_paint_rect(self.combo).unwrap().center());
        self.frame();
        self.frame();
        self.frame();
    }
    fn popup(&self) -> ComboPopupInputGeometry {
        self.tree.combo_popup_input_geometry(self.tree.node(self.combo).unwrap().id).unwrap()
    }
    fn point(&self, row: usize) -> Point {
        let popup = self.popup();
        let trigger = self.tree.get_absolute_paint_rect(self.combo).unwrap();
        Point::new(trigger.x + popup.rows.x + 12.0, trigger.y + popup.rows.y + choice_rows::row_offset(&self.combo().snapshot, popup.first_row, row) + 12.0)
    }
    fn assert_highlight_visible(&self) {
        let item = self
            .combo()
            .snapshot
            .items
            .iter()
            .position(|(id, _)| Some(*id) == self.combo().highlighted_id)
            .unwrap();
        let row = self.combo().snapshot.display_row_for_item(item);
        let popup = self.popup();
        assert!(
            row >= popup.first_row && row < popup.first_row + popup.visible_rows,
            "highlighted row {row} must belong to the published window {}+{}",
            popup.first_row,
            popup.visible_rows
        );
        let top = choice_rows::row_offset(&self.combo().snapshot, popup.first_row, row);
        assert!(top + ROW_HEIGHT <= popup.rows.height - 1.0, "the complete highlighted row must be revealed");
        let point = self.point(row);
        assert_eq!(self.combo().popup_row_at(Some(popup), (point.x, point.y), (point.x, point.y)), Some(ChoiceDisplayRow::Item(item)));
    }
    fn sync(&mut self, id: OptionId) -> Result<CompositeEditReply, crate::core::widget_tree::WidgetAccessError> {
        CompositeEditorOwnerContext {
            tree:          &mut self.tree,
            router:        &mut self.router,
            domain:        self.domains.primary_state_mut(),
            text_engine:   &mut self.text,
            frame_time_ms: self.last_frame.duration_since(self.start).as_millis() as u64,
        }
        .sync_combo_box_selection_handle(&self.handle, id)
    }
}

#[test]
fn hal201_menu_authored_theme_keeps_its_previous_metadata_presentation() {
    for mut theme in [Theme::dark(), Theme::light()] {
        theme.colors.surfaces.level3 = Color::from_hex(0x456789);
        let mut f = Fixture::new(theme);
        f.open();
        assert!(!f.combo().desktop_menu_layout);
        let overlay = f.retained.overlay_fragment(f.tree.node(f.combo).unwrap().id).unwrap();
        let mut nodes = Vec::new();
        paint_leaves(&overlay, &mut nodes);
        assert_eq!(
            nodes
                .iter()
                .filter(|node| matches!(node, crate::core::scene::SceneNode::Path(path) if path.z_index == POPUP_MATCH_LAYER))
                .count(),
            1
        );
        let trigger = f.tree.get_absolute_paint_rect(f.combo).unwrap();
        let popup = f.popup();
        assert!(nodes.iter().any(|node| matches!(node, crate::core::scene::SceneNode::Text(text)
            if text.text == "Pressure control" && text.position.x == trigger.x + popup.rows.x + 35.0)));
        assert_eq!(f.combo().selected_option(), Some(OptionId::from_raw(1)));
        assert!(f.commits.borrow().is_empty());
    }
}

#[test]
fn hal201_menu_validation_is_atomic_and_metadata_never_becomes_an_option() {
    let mut f = Fixture::new(Theme::dark());
    let before = f.combo().popup_input_revision;
    let original = rows();
    for (input, capacity, error) in [
        (original.to_vec(), 0, ChoiceMenuError::ZeroCapacity),
        (vec![ChoiceMenuRow::Unavailable { label: "Absent" }], 7, ChoiceMenuError::NoItems),
        (vec![original[0], original[0]], 7, ChoiceMenuError::DuplicateOption(OptionId::from_raw(0))),
        (vec![original[0], ChoiceMenuRow::Unavailable { label: "" }], 7, ChoiceMenuError::EmptyUnavailable),
        (vec![ChoiceMenuRow::Separator, original[0]], 7, ChoiceMenuError::InvalidSeparator),
        (vec![original[0], ChoiceMenuRow::Separator], 7, ChoiceMenuError::InvalidSeparator),
        (vec![original[0], ChoiceMenuRow::Separator, ChoiceMenuRow::Separator, original[1]], 7, ChoiceMenuError::InvalidSeparator),
    ] {
        f.tree
            .update_widget(&f.handle, |combo, _| assert_eq!(combo.set_menu_projection(&input, capacity), Err(error)))
            .unwrap();
        assert_eq!(f.combo().popup_input_revision, before);
        assert_eq!(f.combo().snapshot.items.len(), 6);
    }
    assert_eq!(f.combo().snapshot.display_len(), 7);
    assert_eq!(f.combo().snapshot.display_row(5), None);
    assert_eq!(f.combo().snapshot.display_row_for_item(5), 6);
    assert_eq!(f.combo().menu_height(0, 7), 182.0);
    assert_eq!(f.combo().snapshot.entries().iter().map(|item| item.id).collect::<Vec<_>>(), (0..6).map(OptionId::from_raw).collect::<Vec<_>>());
    f.tree
        .update_widget(&f.handle, |combo, _| combo.set_options(&[(OptionId::from_raw(9), "Ordinary")]))
        .unwrap();
    assert!(f.combo().snapshot.menu.is_none());
}

#[test]
fn hal201_menu_routed_current_candidate_inert_press_touch_and_commit_share_rows() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut f = Fixture::new(theme);
        f.open();
        assert_eq!(f.tree.get_rect(f.combo).unwrap().size(), Size::new(230.0, 26.0));
        f.assert_current_cue();
        let popup = f.popup();
        assert_eq!(popup.rows, RectF::new(0.0, 29.0, 230.0, 182.0));
        let owner = f.tree.node(f.combo).unwrap().id;
        let caption_origin = f.assert_trigger_ink();
        let other = f.point(2);
        f.now += Duration::from_millis(30);
        f.raw(RawInputEvent::PointerMoved {
            window_id: WindowId::PRIMARY,
            time:      f.now,
            position:  other,
            device:    PointerDevice::Mouse,
            delta:     (0.0, 0.0),
        });
        f.frame();
        assert_eq!(f.combo().highlighted_id, Some(OptionId::from_raw(2)));
        assert_eq!(f.combo().selected_option(), Some(OptionId::from_raw(1)));
        assert_eq!(f.sync(OptionId::from_raw(1)).unwrap().outcome, CompositeEditOutcome::Unchanged);
        f.assert_current_cue();
        assert!(f.combo().is_popup_visible(), "equal model projection cannot dismiss pointer navigation");
        assert_eq!(f.assert_trigger_ink(), caption_origin, "browsing never moves the accepted caption");
        let overlay = f.retained.overlay_fragment(owner).unwrap();
        assert_eq!(assert_shadow_excludes_trigger(&overlay, f.tree.get_absolute_paint_rect(f.combo).unwrap(), None), 1);
        let mut rows = Vec::new();
        paint_leaves(&overlay, &mut rows);
        let expected = if f.theme.is_dark() { 0x4a5056 } else { 0xc5cdd1 };
        assert!(rows.iter().any(|node| matches!(node, crate::core::scene::SceneNode::RoundedRect(face)
            if face.color == Color::from_hex(expected).into() && face.z_index == POPUP_MATCH_LAYER)));
        for (caption, color) in [
            ("Flow control", f.theme.colors.typography.secondary),
            ("Level control", f.theme.colors.typography.primary),
            ("PIC", f.theme.colors.typography.primary),
        ] {
            assert!(
                rows.iter()
                    .any(|node| matches!(node, crate::core::scene::SceneNode::Text(text) if text.text == caption && text.color == color.into()))
            );
        }
        let trigger = f.tree.get_absolute_paint_rect(f.combo).unwrap();
        let label_x = trigger.x + popup.rows.x + f.theme.geometry.text_field.padding_x;
        assert!(!rows.iter().any(|node| matches!(node, crate::core::scene::SceneNode::Path(_))), "no current-value check path");
        for caption in [
            "Flow control",
            "Pressure control",
            "Level control",
            "Temperature control",
            "Ratio control",
            "Override",
            "Manual output",
        ] {
            assert!(
                rows.iter().any(|node| matches!(node, crate::core::scene::SceneNode::Text(text)
                if text.text == caption && text.position.x == label_x)),
                "popup label {caption} aligns with the trigger"
            );
        }

        let accepted_top = trigger.y + popup.rows.y + 4.0 + ROW_HEIGHT;
        assert!(
            rows.iter().any(|node| matches!(node, crate::core::scene::SceneNode::Rect(face)
            if face.rect == RectF::new(trigger.x + popup.rows.x + 2.0, accepted_top, popup.rows.width - 4.0, ROW_HEIGHT)
                && face.color == f.theme.colors.list.row_selected.into())),
            "accepted face survives independent pointer highlight"
        );

        for point in [f.point(1), trigger.center(), Point::new(220.0, 380.0), other] {
            f.now += Duration::from_millis(30);
            f.raw(RawInputEvent::PointerMoved {
                window_id: WindowId::PRIMARY,
                time:      f.now,
                position:  point,
                device:    PointerDevice::Mouse,
                delta:     (0.0, 0.0),
            });
            f.frame();

            assert!(f.combo().is_popup_visible());
            assert_eq!(f.combo().selected_option(), Some(OptionId::from_raw(1)));
            assert!(f.commits.borrow().is_empty());
            f.assert_current_cue();
        }

        for (caption, detail) in [
            ("Flow control", "FIC"),
            ("Pressure control", "PIC"),
            ("Level control", "LIC"),
            ("Temperature control", "TIC"),
        ] {
            let start = rows
                .iter()
                .find_map(|node| match node {
                    crate::core::scene::SceneNode::Text(text) if text.text == detail => Some(text.position.x),
                    _ => None,
                })
                .unwrap();
            let width = f
                .theme
                .ui_text(f.theme.typography.font_size, DesktopFont::Medium)
                .measure(&mut f.text, caption)
                .0;
            assert!(label_x + width + 8.0 <= start, "detail stays at least 8px beyond {caption}");
        }

        let focus = f.domains.primary_state().focus_manager.focused();
        for y in [1.0, 101.0, 138.0, 180.0] {
            let point = Point::new(12.0, 29.0 + y);
            assert!(f.combo().popup_inert_press_at(Some(f.popup()), (point.x, point.y), (point.x, point.y)));
            f.click(point);
            assert!(!f.combo().option_press_active);
            assert_eq!(f.domains.primary_state().focus_manager.focused(), focus);
        }
        let unavailable = f.point(5);
        for phase in [TouchPhase::Started, TouchPhase::Ended] {
            f.now += Duration::from_millis(30);
            f.raw(RawInputEvent::Touch {
                window_id: WindowId::PRIMARY,
                time: f.now,
                contact_id: 7,
                phase,
                pos: unavailable,
            });
        }
        assert_eq!(f.underlying.get(), 0);
        assert!(f.commits.borrow().is_empty());
        assert_eq!(f.combo().selected_option(), Some(OptionId::from_raw(1)));
        f.click(other);
        f.frame();
        assert_eq!(&*f.commits.borrow(), &[CommittedValue::ExistingOption(OptionId::from_raw(2))]);
        assert_eq!(f.combo().input_text(), "Level control");
        assert_eq!(f.combo().selected_option(), Some(OptionId::from_raw(2)));
        assert_eq!(f.assert_trigger_ink(), caption_origin, "commit/closing keeps the same trigger text origin");
        f.frame();
        f.frame();
        assert_eq!(f.assert_trigger_ink(), caption_origin, "the restored trigger keeps its measured text origin");
    }
}

#[test]
fn hal201_menu_navigation_stale_press_and_constrained_geometry_keep_real_identities() {
    let mut f = Fixture::new(Theme::light());
    f.open();
    f.key(KeyCode::Home);
    for _ in 0..5 {
        f.key(KeyCode::Down);
    }
    assert_eq!(f.combo().highlighted_id, Some(OptionId::from_raw(5)));
    assert_eq!(f.combo().selected_option(), Some(OptionId::from_raw(1)));
    f.key(KeyCode::Escape);
    f.frame();
    f.frame();
    f.frame();
    assert!(f.commits.borrow().is_empty());
    f.open();
    let row = f.point(2);
    f.pointer(row, RawButtonState::Pressed);
    let revision = f.combo().popup_input_revision;
    f.tree
        .update_widget(&f.handle, |combo, effects| {
            combo.set_menu_projection(&rows(), 7).unwrap();
            effects.invalidate_layout();
        })
        .unwrap();
    assert_ne!(f.combo().popup_input_revision, revision);
    f.pointer(row, RawButtonState::Released);
    f.frame();
    assert!(f.commits.borrow().is_empty());
    f.size = Size::new(70.0, 90.0);
    f.frame();
    let popup = f.popup();
    assert!(popup.rows.width <= 70.0 && popup.rows.bottom() <= 90.0);
    assert!(popup.visible_rows > 0 && popup.visible_rows < 7);
    assert!(popup.drawn_scrollbar().is_some());
    f.key(KeyCode::End);
    f.frame();
    assert_eq!(f.combo().highlighted_id, Some(OptionId::from_raw(5)));
    let popup = f.popup();
    let point = f.point(6);
    assert_eq!(f.combo().popup_row_at(Some(popup), (point.x, point.y), (point.x, point.y)), Some(ChoiceDisplayRow::Item(5)));

    for theme in [Theme::dark(), Theme::light()] {
        let mut f = Fixture::new(theme.clone());
        // Exactly 60px below the 26px trigger: the divider makes a
        // destination's capacity differ from the window before it.
        // Keep the actual natural trigger from sharing the outer Flex deficit.
        f.tree.set_flex(
            f.combo,
            crate::core::layout::FlexParams {
                shrink: 0.0,
                ..f.tree.get_flex(f.combo)
            },
        );
        f.size = Size::new(230.0, 86.0);
        f.frame();
        assert_eq!(f.tree.get_absolute_paint_rect(f.combo).unwrap().height, 26.0);
        assert_eq!(f.size.height - f.tree.get_absolute_paint_rect(f.combo).unwrap().bottom(), 60.0);
        f.open();
        f.key(KeyCode::Home);
        f.frame();
        assert_eq!(f.popup().visible_rows, 2);
        for id in 0..6 {
            if id > 0 {
                f.key(KeyCode::Down);
                f.frame();
            }
            assert_eq!(f.combo().highlighted_id, Some(OptionId::from_raw(id)));
            f.assert_highlight_visible();
            if id == 4 {
                assert_eq!(f.popup().first_row, 4, "62px across the divider cannot inherit the earlier two-row fit");
            }
        }
        f.key(KeyCode::Home);
        for _ in 0..4 {
            f.key(KeyCode::Down);
        }
        f.frame();
        assert_eq!(f.combo().highlighted_id, Some(OptionId::from_raw(4)));

        // A leading divider and the optional 3px anchor gap cannot strand
        // the one complete row that fits. Shrinking keeps this same ID visible.
        f.size.height = 58.0;
        f.frame();
        f.assert_highlight_visible();
        assert_eq!(f.popup().first_row, 4);
        assert_eq!(f.popup().visible_rows, 1);
        assert_eq!(f.popup().rows, RectF::new(0.0, 26.0, 230.0, 32.0));
        f.key(KeyCode::End);
        f.frame();
        f.assert_highlight_visible();
        assert_eq!(f.popup().first_row, 6);
        f.size.height = 61.0;
        f.frame();
        f.assert_highlight_visible();
        assert_eq!(f.popup().rows.y, 29.0, "restore the preferred gap when it fits");
        f.size.height = 57.0;
        f.frame();
        assert_eq!(f.combo().effective_visible_rows(), 0);
        f.size.height = 58.0;
        f.frame();
        f.assert_highlight_visible();

        // Wheel scrolling can leave an old keyboard highlight and still
        // reach the last displayed item using the destination's actual fit.
        f.key(KeyCode::Home);
        f.frame();
        for _ in 0..6 {
            f.now += Duration::from_millis(30);
            let point = f.point(f.popup().first_row);
            f.raw(RawInputEvent::PointerWheel {
                window_id: WindowId::PRIMARY,
                time:      f.now,
                device:    PointerDevice::Mouse,
                delta:     crate::core::event::WheelDelta::Pixels(0.0, -24.0),
                position:  point,
            });
            f.frame();
        }
        assert_eq!(f.popup().first_row, 6);
        assert_eq!(f.combo().highlighted_id, Some(OptionId::from_raw(0)), "manual scroll does not change the choice candidate");

        f.size = Size::new(230.0, 400.0);
        f.tree
            .update_widget(&f.handle, |combo, effects| {
                combo
                    .set_menu_projection(
                        &[
                            ChoiceMenuRow::Item {
                                id:       OptionId::from_raw(0),
                                label:    "Short",
                                trailing: None,
                            },
                            ChoiceMenuRow::Item {
                                id:       OptionId::from_raw(1),
                                label:    "A deliberately long choice caption",
                                trailing: Some("LONG"),
                            },
                        ],
                        7,
                    )
                    .unwrap();
                effects.invalidate_layout();
            })
            .unwrap();
        f.frame();
        let overlay = f.retained.overlay_fragment(f.tree.node(f.combo).unwrap().id).unwrap();
        let mut nodes = Vec::new();
        paint_leaves(&overlay, &mut nodes);
        let starts: Vec<_> = nodes
            .iter()
            .filter_map(|node| match node {
                crate::core::scene::SceneNode::Text(text) if text.text == "Short" || text.text == "A deliberately long choice caption" => Some(text.position.x),
                _ => None,
            })
            .collect();
        assert_eq!(starts.len(), 2);
        assert_eq!(starts[0], starts[1], "mixed lengths use one compact label axis for the whole offer");
        assert_eq!(starts[0], f.tree.get_absolute_paint_rect(f.combo).unwrap().x + f.theme.geometry.text_field.padding_x);

        // Ordinary legacy offers retain Theme::desktop_menu's eligibility.
        // Equal metrics do not excuse retaining the wrong stock/custom path.
        f.tree
            .update_widget(&f.handle, |combo, effects| {
                combo.set_options(&[
                    (OptionId::from_raw(0), "Short"),
                    (OptionId::from_raw(1), "Other"),
                    (OptionId::from_raw(2), "Third"),
                    (OptionId::from_raw(3), "Fourth"),
                    (OptionId::from_raw(4), "Fifth"),
                    (OptionId::from_raw(5), "Sixth"),
                ]);
                effects.invalidate_layout();
            })
            .unwrap();
        f.size.height = 86.0;
        f.frame();
        assert!(f.combo().desktop_menu_layout);
        assert_eq!(f.combo().effective_visible_rows(), 2);
        let mut authored = theme.clone();
        authored.colors.surfaces.level3 = Color::from_hex(0x456789);
        assert!(theme.same_control_metrics(&authored));
        assert!(f.combo().theme_change_requires_layout(&theme, &authored));
        f.tree.invalidate_theme(f.root, &theme, &authored);
        f.theme = authored.clone();
        f.frame();
        assert!(!f.combo().desktop_menu_layout && !f.combo().menu_active());
        assert_eq!(f.combo().effective_visible_rows(), 6, "the custom legacy path cannot inherit the former stock window");
        assert!(f.combo().theme_change_requires_layout(&authored, &theme));
        f.tree.invalidate_theme(f.root, &authored, &theme);
        f.theme = theme;
        f.frame();
        assert!(f.combo().desktop_menu_layout && f.combo().menu_active());
        assert_eq!(f.combo().effective_visible_rows(), 2);
    }
}

#[test]
fn hal201_menu_mounted_selection_sync_uses_identity_with_equal_captions_and_no_callback() {
    let mut f = Fixture::new(Theme::dark());
    let a = OptionId::from_raw(40);
    let b = OptionId::from_raw(41);
    f.tree
        .update_widget(&f.handle, |combo, effects| {
            combo
                .set_menu_projection(
                    &[
                        ChoiceMenuRow::Item {
                            id:       a,
                            label:    "Equal",
                            trailing: Some("A"),
                        },
                        ChoiceMenuRow::Item {
                            id:       b,
                            label:    "Equal",
                            trailing: Some("B"),
                        },
                    ],
                    2,
                )
                .unwrap();
            effects.invalidate_layout();
        })
        .unwrap();
    assert_eq!(f.sync(a).unwrap().outcome, CompositeEditOutcome::Applied);
    let revision = f.combo().text_field.snapshot.as_ref().unwrap().revision;
    assert_eq!(f.sync(b).unwrap().outcome, CompositeEditOutcome::Applied);
    assert_eq!(f.combo().selected_option(), Some(b));
    assert_eq!(f.combo().text_field.snapshot.as_ref().unwrap().revision, revision);
    assert_eq!(f.sync(b).unwrap().outcome, CompositeEditOutcome::Unchanged);
    assert_eq!(f.sync(OptionId::from_raw(99)).unwrap().outcome, CompositeEditOutcome::Unavailable);
    assert_eq!(f.combo().selected_option(), Some(b));
    assert_eq!(f.combo().snapshot.menu.as_ref().unwrap().slots[1].trailing.as_deref(), Some("B"));
    assert!(f.commits.borrow().is_empty());
    f.tree.update_widget(&f.handle, |combo, _| combo.set_text_input_enabled(true)).unwrap();
    assert_eq!(f.sync(a).unwrap().outcome, CompositeEditOutcome::Unavailable);
    f.tree
        .update_widget(&f.handle, |combo, _| {
            combo.set_text_input_enabled(false);
            combo.set_options(&[(a, "First"), (a, "Second")]);
        })
        .unwrap();
    let before = f.combo().input_text().to_owned();
    assert_eq!(f.sync(a).unwrap().outcome, CompositeEditOutcome::Unavailable);
    assert_eq!(f.combo().input_text(), before);
    assert!(matches!(f.combo().host_selected_option, Some(HostSelectedOption::Observed(id, _)) if id == b));
    f.tree.remove_node(f.combo);
    assert_eq!(f.sync(a).unwrap_err(), crate::core::widget_tree::WidgetAccessError::RetiredMount);
}
