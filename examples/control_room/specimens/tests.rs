use super::*;
use halcyon::{
    core::{
        animation::Timeline,
        app::{EngineTicker, layout_tree},
        event::KeyboardAuthorityMode,
        icons::builtin_registry,
        layout::Constraints,
        math::Size,
        rect_authority::LayoutAuthorityGuard,
        scene::{SceneBuilder, SceneNode},
        theme::Theme,
        widget::PaintContext,
        widget_tree::{NodeId, WidgetTree},
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
};

pub(crate) fn paint_node(tree: &WidgetTree, node: NodeId, theme: &Theme, text: &mut FontManagerTextEngine) -> Vec<SceneNode> {
    let icons = builtin_registry();
    let timeline = Timeline::default();
    let interpolated = Default::default();
    let mut scene = SceneBuilder::new();
    let mut hits = Vec::new();
    let mut tips = Vec::new();
    let mut cx = PaintContext::new(
        tree,
        &mut scene,
        theme,
        text,
        &icons,
        0,
        &timeline,
        &interpolated,
        &mut hits,
        &mut tips,
        1.0,
        None,
        KeyboardAuthorityMode::Navigation,
    );
    let rect = tree.get_rect(node).unwrap();
    tree.node(node).unwrap().widget().paint(&mut cx, rect, &[]);
    assert!(hits.is_empty(), "a preview publishes no overlay input");

    scene.build().root
}

pub(crate) fn leaves<'a>(nodes: &'a [SceneNode], out: &mut Vec<&'a SceneNode>) {
    for node in nodes {
        match node {
            SceneNode::RetainedFragment(group) => leaves(&group.children, out),
            SceneNode::Clip(group) => leaves(&group.children, out),
            SceneNode::Layer(group) => leaves(&group.children, out),
            SceneNode::Scroll(group) => leaves(&group.children, out),
            _ => out.push(node),
        }
    }
}

fn paint(content: PreviewContent, state: PreviewState, theme: &Theme) -> Vec<SceneNode> {
    let mut ticker = EngineTicker::new(web_time::Instant::now());
    ticker.begin_frame();
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(ControlPreview::new(content, state).unwrap()), None, 0);
    let mut text = FontManagerTextEngine::new();
    {
        let _layout = LayoutAuthorityGuard::enter();
        layout_tree(&mut tree, root, Constraints::tight(Size::new(230.0, 26.0)), theme, &mut text, None);
    }
    assert!(tree.children(root).is_empty());
    assert!(!tree.node(root).unwrap().widget().focusable());
    assert!(!tree.node(root).unwrap().widget().hit_testable());

    paint_node(&tree, root, theme, &mut text)
}

#[test]
fn control_room_window_dropdown_has_the_selector_face_in_each_palette() {
    for theme in [Theme::dark(), Theme::light()] {
        for state in [PreviewState::Hover, PreviewState::Focus, PreviewState::Pressed, PreviewState::Disabled] {
            let nodes = paint(PreviewContent::Selector(selector(&["Manual", "Auto", "Cascade"], 2)), state, &theme);
            let mut output = Vec::new();
            leaves(&nodes, &mut output);
            let ink = output
                .iter()
                .find_map(|node| if let SceneNode::Text(run) = node { (run.text == "Cascade").then_some(run.color) } else { None })
                .unwrap();
            let primary: halcyon::core::scene::Color = theme.colors.typography.primary.into();
            if state == PreviewState::Disabled {
                assert_ne!(ink, primary);
            } else {
                assert_eq!(ink, primary);
            }
            assert!(
                output
                    .iter()
                    .any(|node| matches!(node, SceneNode::RoundedRect(fill) if fill.color.a == 1.0 && fill.rect.width >= 220.0))
            );
            assert!(
                output
                    .iter()
                    .any(|node| matches!(node, SceneNode::Path(path) if path.is_stroke && path.path.bounds().width >= 6.0))
            );
        }
    }
}

#[test]
fn control_room_comparative_tones_have_distinct_faces_and_readable_state_ink() {
    for theme in [Theme::dark(), Theme::light()] {
        for state in [PreviewState::Hover, PreviewState::Focus, PreviewState::Pressed, PreviewState::Disabled] {
            let mut outputs = Vec::new();
            for tone in [ButtonTone::Primary, ButtonTone::Destructive] {
                let mut content = ButtonPreview::new("Perform action");
                content.tone = Some(tone);
                let nodes = paint(PreviewContent::Button(content), state, &theme);
                let mut output = Vec::new();
                leaves(&nodes, &mut output);
                let text = output
                    .iter()
                    .find_map(|node| if let SceneNode::Text(run) = node { (run.text == "Perform action").then_some(run) } else { None })
                    .unwrap();
                assert!(text.color.a > 0.9);
                let surfaces: Vec<_> = output
                    .iter()
                    .filter_map(|node| match node {
                        SceneNode::RoundedRect(fill) if fill.rect.width > 100.0 => Some(fill.color),
                        _ => None,
                    })
                    .collect();
                assert!(!surfaces.is_empty());
                outputs.push((surfaces, text.color));
            }
            if state == PreviewState::Disabled {
                let primary: halcyon::core::scene::Color = theme.colors.typography.primary.into();
                assert_ne!(outputs[0].1, primary);
                assert_eq!(outputs[0], outputs[1]);
            } else {
                assert_ne!(outputs[0], outputs[1], "the genuine tone owners remain distinct");
            }
        }
    }
}

#[test]
fn control_room_comparative_numeric_marks_are_filled_seven_by_four_triangles() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut content = SpinBoxPreview::new(1450);
        content.min = Some(0);
        content.max = Some(3000);
        content.unit = Some("rpm".into());
        content.active_part = Some(SpinPart::Increment);
        let nodes = paint(PreviewContent::SpinBox(content), PreviewState::Focus, &theme);
        let mut output = Vec::new();
        leaves(&nodes, &mut output);
        assert!(output.iter().any(|node| matches!(node, SceneNode::Text(run) if run.text == "rpm")));
        let arrows: Vec<_> = output
            .iter()
            .filter_map(|node| {
                if let SceneNode::Path(path) = node {
                    (!path.is_stroke).then_some(path.path.bounds())
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(arrows.len(), 2);
        for arrow in arrows {
            assert!((arrow.width - 7.0).abs() < 0.01 && (arrow.height - 4.0).abs() < 0.01, "{arrow:?}");
        }
    }
}

#[test]
fn control_room_preview_consumer_sources_keep_document_text_and_three_live_sliders() {
    use super::super::{
        commands::Actions,
        model::{Page, Value},
        sheets,
    };
    use halcyon::widgets::{flex::Flex, slider::Slider};
    use std::rc::Rc;

    for (page, keys) in [
        (Page::Anatomy, vec![FieldKey("anatomy.tag"), FieldKey("anatomy.search")]),
        (Page::Density, vec![FieldKey("density.patient")]),
    ] {
        let shared = Model::shared(page);
        let actions: Actions = Rc::new(|_| {});
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let mut ui = sheets::mount(&mut tree, root, &shared, &actions);
        for (index, key) in keys.into_iter().enumerate() {
            let raw = format!("A{index}\tcafé e\u{301}");
            let snapshot = {
                let mut model = shared.lock().unwrap();
                model.edit_text(key, raw.clone()).unwrap();
                assert_eq!(model.fields[&key].value, Value::Text(raw.clone()));
                model.clone()
            };
            ui.project(&mut tree, &snapshot);
            let matching = tree
                .iter_nodes()
                .filter_map(|(_, node)| node.widget().as_any().downcast_ref::<ControlPreview>())
                .filter(|preview| matches!(preview.content(), PreviewContent::Text(content) if content.text == raw))
                .count();
            assert_eq!(matching, if page == Page::Anatomy { 4 } else { 3 });
        }
        if page == Page::Density {
            assert_eq!(tree.iter_nodes().filter(|(_, node)| node.widget().as_any().is::<Slider>()).count(), 3);
            assert!(!tree.iter_nodes().any(|(_, node)| {
                node.widget()
                    .as_any()
                    .downcast_ref::<ControlPreview>()
                    .is_some_and(|preview| matches!(preview.content(), PreviewContent::Slider(_)))
            }));
        }
    }
}

pub(crate) fn assert_preview_consumer_inputs(
    mut frame: impl FnMut(
        &mut WidgetTree,
        NodeId,
        &Theme,
        &mut halcyon::core::event_router::EventRouter,
        &mut halcyon::core::event::InteractionDomains,
        &mut FontManagerTextEngine,
    ) -> Vec<SceneNode>,
    mut paste: impl FnMut(
        &mut WidgetTree,
        NodeId,
        &mut halcyon::core::event_router::EventRouter,
        &mut halcyon::core::event::InteractionDomains,
        &mut FontManagerTextEngine,
        &str,
    ),
) {
    use super::super::{
        commands::{Actions, Command},
        model::{Page, Shared, Value},
        sheets,
        ui::Ui,
    };
    use halcyon::{
        core::{
            event::{FusedInputEvent, InteractionDomains, KeyCode, Modifiers, PhysicalKeyCode, PointerButton, PointerDevice, WindowId},
            event_router::EventRouter,
            math::Point,
        },
        runtime::{actions::ActionId, binding_registry::BindingRegistry},
        widgets::{flex::Flex, slider::Slider, text_field::TextField},
    };
    use std::{cell::RefCell, rc::Rc};

    struct Fixture {
        tree:     WidgetTree,
        root:     NodeId,
        ui:       Ui,
        shared:   Shared,
        requests: Rc<RefCell<Vec<Command>>>,
        router:   EventRouter,
        domains:  InteractionDomains,
        text:     FontManagerTextEngine,
        time:     web_time::Instant,
    }
    impl Fixture {
        fn new(page: Page) -> Self {
            let shared = Model::shared(page);
            let requests = Rc::new(RefCell::new(Vec::new()));
            let output = requests.clone();
            let actions: Actions = Rc::new(move |command| output.borrow_mut().push(command));
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(Flex::column()), None, 0);
            let ui = sheets::mount(&mut tree, root, &shared, &actions);

            Self {
                tree,
                root,
                ui,
                shared,
                requests,
                router: EventRouter::new(),
                domains: InteractionDomains::new(),
                text: FontManagerTextEngine::new(),
                time: web_time::Instant::now(),
            }
        }
        fn project(&mut self, theme: &Theme) {
            let requests = std::mem::take(&mut *self.requests.borrow_mut());
            let snapshot = {
                let mut model = self.shared.lock().unwrap();
                for request in requests {
                    match request {
                        Command::Text(key, text) => {
                            model.edit_text(key, text).unwrap();
                        }
                        Command::Value(key, value) => {
                            model.set_value(key, value).unwrap();
                        }
                        other => panic!("unexpected consumer request: {other:?}"),
                    }
                }
                model.clone()
            };
            self.ui.project(&mut self.tree, &snapshot);
            self.ui.project_theme(&mut self.tree, theme, &snapshot);
            assert!(self.requests.borrow().is_empty(), "a projected value never feeds another input request");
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
            self.time += std::time::Duration::from_nanos(1);
        }
        fn key(&mut self, key_code: KeyCode, modifiers: Modifiers) {
            self.route(FusedInputEvent::KeyDown {
                window_id: WindowId::PRIMARY,
                time: self.time,
                key_code,
                physical_key: PhysicalKeyCode::Unknown,
                reservation: None,
                modifiers,
                repeat: false,
            });
        }
        fn history(&mut self, redo: bool) {
            self.route(FusedInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time:      self.time,
                text:      "z".into(),
                modifiers: Modifiers {
                    meta: cfg!(target_os = "macos"),
                    ctrl: !cfg!(target_os = "macos"),
                    shift: redo,
                    ..Default::default()
                },
            });
        }
    }

    for mut theme in [Theme::dark(), Theme::light()] {
        let mut density = Fixture::new(Page::Density);
        for chosen in [DensityMode::Regular, DensityMode::Compact, DensityMode::Comfortable] {
            if theme.density != chosen {
                theme.set_density(chosen);
            }
            density.project(&theme);
            frame(&mut density.tree, density.root, &theme, &mut density.router, &mut density.domains, &mut density.text);
            let mut sliders: Vec<_> = density
                .tree
                .iter_nodes()
                .filter_map(|(id, node)| node.widget().as_any().is::<Slider>().then_some(id))
                .collect();
            sliders.sort_by(|a, b| {
                density
                    .tree
                    .get_absolute_paint_rect(*a)
                    .unwrap()
                    .x
                    .total_cmp(&density.tree.get_absolute_paint_rect(*b).unwrap().x)
            });
            assert_eq!(sliders.len(), 3);
            for (index, node) in sliders.iter().copied().enumerate() {
                let rect = density.tree.get_absolute_paint_rect(node).unwrap();
                assert!(rect.width > 100.0 && rect.height > 0.0, "all three presets remain visible in {chosen:?}");
                let position = Point::new(rect.x + rect.width * [0.2, 0.7, 0.4][index], rect.center().y);
                density.route(FusedInputEvent::PointerDown {
                    window_id:   WindowId::PRIMARY,
                    time:        density.time,
                    pos:         position,
                    device:      PointerDevice::Mouse,
                    button:      PointerButton::Primary,
                    click_count: 1,
                });
                density.route(FusedInputEvent::PointerUp {
                    window_id: WindowId::PRIMARY,
                    time:      density.time,
                    pos:       position,
                    device:    PointerDevice::Mouse,
                    button:    PointerButton::Primary,
                });
                let value = density.tree.node(node).unwrap().widget().as_any().downcast_ref::<Slider>().unwrap().value();
                assert!(value >= 0.0 && value <= 10.0 && value.fract() == 0.0);
                let requests = density.requests.borrow();
                assert!(
                    matches!(requests.as_slice(), [Command::Value(FieldKey("density.volume"), Value::Number(number))] if *number == value as f64),
                    "one request from preset {index} while {chosen:?} is selected: {requests:?}"
                );
                drop(requests);
                density.project(&theme);
                frame(&mut density.tree, density.root, &theme, &mut density.router, &mut density.domains, &mut density.text);
                for slider in &sliders {
                    assert_eq!(density.tree.node(*slider).unwrap().widget().as_any().downcast_ref::<Slider>().unwrap().value(), value);
                }
                assert_eq!(density.shared.lock().unwrap().fields[&FieldKey("density.volume")].value, Value::Number(value as f64));
            }
        }

        for (page, keys) in [
            (Page::Anatomy, vec![FieldKey("anatomy.tag"), FieldKey("anatomy.search")]),
            (Page::Density, vec![FieldKey("density.patient")]),
        ] {
            let mut f = Fixture::new(page);
            f.project(&theme);
            frame(&mut f.tree, f.root, &theme, &mut f.router, &mut f.domains, &mut f.text);
            for key in keys {
                let original = f.shared.lock().unwrap().fields[&key].raw.clone();
                let fields: Vec<_> = f
                    .tree
                    .iter_nodes()
                    .filter_map(|(id, node)| {
                        node.widget()
                            .as_any()
                            .downcast_ref::<TextField>()
                            .filter(|field| field.text() == original)
                            .and_then(|_| {
                                f.tree
                                    .get_absolute_paint_rect(id)
                                    .filter(|rect| rect.width > 0.0 && rect.height > 0.0)
                                    .map(|_| id)
                            })
                    })
                    .collect();
                assert_eq!(fields.len(), 1, "one visible actual field for {key:?}");
                let node = fields[0];
                let owner = f.tree.widget_id_for_node(node).unwrap();
                let previews: Vec<_> = f
                    .tree
                    .iter_nodes()
                    .filter_map(|(id, node)| {
                        node.widget()
                            .as_any()
                            .downcast_ref::<ControlPreview>()
                            .filter(|preview| matches!(preview.content(), PreviewContent::Text(content) if content.text == original))
                            .map(|_| id)
                    })
                    .collect();
                assert_eq!(previews.len(), if page == Page::Anatomy { 4 } else { 3 });
                f.router.request_focus_for_widget(&mut f.tree, owner, f.domains.primary_state_mut());
                assert!(
                    f.router
                        .handle_engine_action(&mut f.tree, ActionId::ENTER_WIDGET, Some(f.root), f.domains.primary_state_mut(), &mut f.text, None)
                );
                f.key(KeyCode::Home, Modifiers::default());
                f.key(
                    KeyCode::End,
                    Modifiers {
                        shift: true,
                        ..Default::default()
                    },
                );
                let content = format!("{original}\tcafé e\u{301}");
                paste(&mut f.tree, f.root, &mut f.router, &mut f.domains, &mut f.text, &content);
                assert_eq!(f.requests.borrow().len(), 1);
                for (step, expected) in [&content, &original, &content].into_iter().enumerate() {
                    if step == 1 {
                        f.history(false);
                    } else if step == 2 {
                        f.history(true);
                    }
                    f.project(&theme);
                    let scene = frame(&mut f.tree, f.root, &theme, &mut f.router, &mut f.domains, &mut f.text);
                    assert_eq!(&f.shared.lock().unwrap().fields[&key].raw, expected);
                    let field = f.tree.node(node).unwrap().widget().as_any().downcast_ref::<TextField>().unwrap();
                    assert_eq!(field.text(), expected.as_str());
                    assert!(field.capture_edit_handoff().is_ok(), "a current lawful selection survives projection");
                    for preview in &previews {
                        let preview = f.tree.node(*preview).unwrap().widget().as_any().downcast_ref::<ControlPreview>().unwrap();
                        let PreviewContent::Text(preview) = preview.content() else {
                            panic!("the same retained text illustration");
                        };
                        assert_eq!(&preview.text, expected, "the actual bound illustration must update");
                        assert!(preview.selection.as_ref().is_none_or(|range| range == &(0..expected.len())));
                        assert!(preview.caret.is_none_or(|caret| caret == expected.len()));
                    }
                    let mut output = Vec::new();
                    leaves(&scene, &mut output);
                    assert!(
                        output.iter().any(|node| matches!(node, SceneNode::Text(run) if &run.text == expected)),
                        "the admitted document is actually emitted, {key:?}: {expected:?}"
                    );
                    assert!(f.requests.borrow().is_empty());
                }
            }
        }
    }
}
