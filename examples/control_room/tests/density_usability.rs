use super::*;
use halcyon::{
    core::{
        app::{AppContext, EngineTicker, FrameReason, FrameTime, RetainedSceneTestHarness},
        event::{FusedInputEvent, InteractionDomains, KeyCode, Modifiers, PhysicalKeyCode, PointerButton, PointerDevice, WindowId},
        event_router::EventRouter,
        icons::builtin_registry,
        input_fusion::InputFusion,
        math::Point,
        scene::{SceneNode, TextNode},
        text_engine::TextEngine,
        theme::{DensityMode, Theme},
        widget::Widget,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    widgets::{groupbox::GroupBox, label::Label, text_field::TextField},
};
use std::{cell::RefCell, rc::Rc};

struct DensitySheet {
    tree:     WidgetTree,
    root:     NodeId,
    ui:       ui::Ui,
    app:      AppContext,
    model:    model::Shared,
    calls:    Rc<RefCell<Vec<Command>>>,
    frames:   RetainedSceneTestHarness,
    text:     FontManagerTextEngine,
    router:   EventRouter,
    domains:  InteractionDomains,
    fusion:   InputFusion,
    ticker:   EngineTicker,
    previous: Theme,
    index:    u64,
}

impl DensitySheet {
    fn new(theme: Theme) -> Self {
        let model = Model::shared(Page::Density);
        let calls = Rc::new(RefCell::new(Vec::new()));
        let capture = calls.clone();
        let actions: Actions = Rc::new(move |command| capture.borrow_mut().push(command));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(heading::workspace_column()), None, 0);
        let ui = sheets::mount(&mut tree, root, &model, &actions);
        let mut sheet = Self {
            tree,
            root,
            ui,
            model,
            calls,
            previous: theme.clone(),
            app: AppContext::new(theme),
            frames: RetainedSceneTestHarness::new(),
            text: FontManagerTextEngine::new(),
            router: EventRouter::new(),
            domains: InteractionDomains::new(),
            fusion: InputFusion::new(),
            ticker: EngineTicker::new(web_time::Instant::now()),
            index: 0,
        };
        sheet.frame();

        sheet
    }

    fn frame(&mut self) {
        let theme = self.app.theme.clone();
        if theme != self.previous {
            self.tree.invalidate_theme(self.root, &self.previous, &theme);
            self.previous = theme.clone();
        }

        let model = self.model.lock().unwrap();
        self.ui.project(&mut self.tree, &model);
        self.ui.project_theme(&mut self.tree, &theme, &model);
        drop(model);
        self.ticker.begin_frame();
        let settlement = halcyon::core::app::settle_test_widget_availability(
            &mut self.tree,
            &mut self.router,
            &mut self.fusion,
            self.domains.primary_state_mut(),
            &mut self.app.registry.binding_registry,
            &mut self.text,
        );
        assert!(settlement.rejected.is_empty());
        self.tree
            .process_composite_choice_work(&mut self.router, self.domains.primary_state_mut(), &mut self.text, self.index * 16);
        self.index += 1;
        self.frames.frame_with_gesture_sessions(
            &mut self.tree,
            self.root,
            Constraints::tight(Size::new(1920.0, 1016.0)),
            &theme,
            &mut self.text,
            &builtin_registry(),
            &FrameTime {
                now:         web_time::Instant::now(),
                dt:          std::time::Duration::from_millis(16),
                frame_index: self.index,
                reason:      FrameReason::Input,
            },
            None,
            &mut self.domains,
            WindowId::PRIMARY,
            &mut self.router,
            &mut self.fusion,
        );
        self.tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, 1920.0, 1016.0));
        halcyon::core::app::post_layout_populate_input_projections(&mut self.tree);
    }

    fn route(&mut self, event: FusedInputEvent) {
        self.router.route_input_event(
            &mut self.tree,
            event,
            Some(self.root),
            &mut self.text,
            None,
            self.domains.primary_state_mut(),
            &mut self.app.registry.binding_registry,
        );
    }

    fn button(&self, caption: &str) -> NodeId {
        self.tree
            .iter_nodes()
            .find_map(|(id, node)| {
                node.widget()
                    .as_any()
                    .downcast_ref::<Button>()
                    .filter(|button| button.text.as_deref() == Some(caption))
                    .map(|_| id)
            })
            .unwrap()
    }

    fn activate(&mut self, id: NodeId, keyboard: bool) {
        if keyboard {
            let identity = self.tree.widget_id_for_node(id).unwrap();
            self.router.request_focus_for_widget(&mut self.tree, identity, self.domains.primary_state_mut());
            self.route(FusedInputEvent::KeyDown {
                window_id:    WindowId::PRIMARY,
                time:         web_time::Instant::now(),
                key_code:     KeyCode::Space,
                physical_key: PhysicalKeyCode::Space,
                reservation:  None,
                modifiers:    Modifiers::default(),
                repeat:       false,
            });
            self.route(FusedInputEvent::KeyUp {
                window_id:    WindowId::PRIMARY,
                time:         web_time::Instant::now(),
                key_code:     KeyCode::Space,
                physical_key: PhysicalKeyCode::Space,
                reservation:  None,
                modifiers:    Modifiers::default(),
            });
        } else {
            let pos = self.tree.get_absolute_paint_rect(id).unwrap().center();
            self.route(FusedInputEvent::PointerDown {
                window_id: WindowId::PRIMARY,
                time: web_time::Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                click_count: 1,
            });
            self.route(FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time: web_time::Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
            });
        }
    }
}

fn texts(nodes: &[SceneNode]) -> Vec<TextNode> {
    nodes
        .iter()
        .flat_map(|node| match node {
            SceneNode::Text(text) => vec![text.clone()],
            SceneNode::Clip(clip) => texts(&clip.children),
            SceneNode::Layer(layer) => texts(&layer.children),
            SceneNode::RetainedFragment(fragment) => texts(&fragment.children),
            _ => Vec::new(),
        })
        .collect()
}

fn face_and_border(nodes: &[SceneNode]) -> (bool, bool) {
    let mut result = (false, false);
    for node in nodes {
        let found = match node {
            SceneNode::Rect(rect) => (rect.color.a > 0.0, false),
            SceneNode::RoundedRect(rect) => (rect.color.a > 0.0, false),
            SceneNode::BorderRect(rect) => (rect.fill_color.a > 0.0, rect.border_width > 0.0 && rect.border_color.a > 0.0),
            SceneNode::BorderRectCorners(rect) => (rect.fill_color.a > 0.0, rect.border_width > 0.0 && rect.border_color.a > 0.0),
            SceneNode::GradientRect(_) => (true, false),
            SceneNode::Clip(clip) => face_and_border(&clip.children),
            SceneNode::Layer(layer) => face_and_border(&layer.children),
            _ => (false, false),
        };
        result.0 |= found.0;
        result.1 |= found.1;
    }

    result
}

#[test]
fn control_room_density_usability_buttons_publish_current_mode_and_real_actions() {
    for dark in [true, false] {
        let theme = if dark {
            Theme::dark_with_density(DensityMode::Compact)
        } else {
            Theme::light_with_density(DensityMode::Compact)
        };
        let mut f = DensitySheet::new(theme);
        f.model
            .lock()
            .unwrap()
            .edit_text(model::FieldKey("density.patient"), "retained-density-draft".into())
            .unwrap();
        f.frame();
        let fields: Vec<_> = f
            .tree
            .iter_nodes()
            .filter_map(|(id, node)| {
                node.widget()
                    .as_any()
                    .downcast_ref::<TextField>()
                    .filter(|field| field.text() == "retained-density-draft")
                    .map(|_| (id, f.tree.widget_id_for_node(id)))
            })
            .collect();
        assert!(!fields.is_empty());
        let controls = [f.button("Compact"), f.button("Standard"), f.button("Relaxed")];
        let identities = controls.map(|id| f.tree.widget_id_for_node(id));

        for (index, density) in [DensityMode::Compact, DensityMode::Regular, DensityMode::Comfortable, DensityMode::Compact]
            .into_iter()
            .enumerate()
        {
            let target = controls[match density {
                DensityMode::Compact => 0,
                DensityMode::Regular => 1,
                _ => 2,
            }];
            f.activate(target, index % 2 == 1);
            let commands = f.calls.take();
            assert!(
                matches!(commands.as_slice(), [Command::Density(value)] if *value == density),
                "one real callback emits one original command: {commands:?}"
            );
            f.app.theme.set_density(density);
            f.frame();

            let mut heights = Vec::new();
            for (column, id) in controls.into_iter().enumerate() {
                assert_eq!(f.tree.widget_id_for_node(id), identities[column]);
                let rect = f.tree.get_absolute_paint_rect(id).unwrap();
                let row = f.tree.parent(id).unwrap();
                let bounds = f.tree.get_absolute_paint_rect(row).unwrap();
                let children = f.tree.children(row);
                let current = f.tree.node(children[1]).unwrap().widget().as_any().downcast_ref::<Label>().unwrap();
                assert_eq!(current.text, if id == target { "Current" } else { "" });
                assert!(!current.hit_testable());
                assert!(rect.width > 0.0 && rect.width < bounds.width * 0.5 && rect.height > 0.0);
                assert!(bounds.height >= 30.0 && rect.intersection(&bounds) == Some(rect));
                let cue = f.tree.node(id).unwrap().widget().focus_indicator_geometry(rect).rect;
                assert_eq!(cue.intersection(&bounds), Some(cue));
                assert_eq!(f.tree.hit_test(rect.center().x, rect.center().y).map(|hit| hit.widget_id), identities[column]);
                let chrome = face_and_border(&f.frames.local_fragment(identities[column].unwrap()).unwrap());
                assert_eq!(chrome, (true, true), "the actual stock button has resting fill and border");
                heights.push(bounds.height);
            }
            assert!(heights.windows(2).all(|pair| pair[0] == pair[1]));
            for &(id, identity) in &fields {
                assert_eq!(f.tree.widget_id_for_node(id), identity);
                assert_eq!(f.tree.node(id).unwrap().widget().as_any().downcast_ref::<TextField>().unwrap().text(), "retained-density-draft");
            }
            assert_eq!(f.model.lock().unwrap().page, Page::Density);

            f.frame();
            assert!(f.calls.borrow().is_empty(), "projection emits no additional selection command");
        }
        f.app.theme.set_density(DensityMode::Intermediate30);
        f.frame();
        for id in controls {
            let row = f.tree.parent(id).unwrap();
            let current = f.tree.children(row)[1];
            assert!(f.tree.node(current).unwrap().widget().as_any().downcast_ref::<Label>().unwrap().text.is_empty());
        }
    }
}

fn header_measurements(f: &mut DensitySheet) -> Vec<(String, RectF, RectF, f32, f32, f32)> {
    let mut measured = Vec::new();
    for caption in [
        "Grouping",
        "Spacing scale",
        "Nesting",
        "Depth",
        "Pressure controller",
        "Density",
        "Pump P-2150A",
        "Ventilation",
    ] {
        let id = f
            .tree
            .iter_nodes()
            .find_map(|(id, node)| node.widget().as_any().downcast_ref::<Label>().filter(|label| label.text == caption).map(|_| id))
            .unwrap();
        let row = f.tree.parent(id).unwrap();
        let allocated = f.tree.get_absolute_paint_rect(row).unwrap();
        let rect = f.tree.get_absolute_paint_rect(id).unwrap();
        let identity = f.tree.widget_id_for_node(id).unwrap();
        let text = texts(&f.frames.local_fragment(identity).unwrap())
            .into_iter()
            .find(|text| text.text == caption)
            .unwrap();
        let run = f.text.shape_bound_text(&text.text, text.font_size, text.binding.as_ref().unwrap()).unwrap();
        assert!((rect.center().y - allocated.center().y).abs() < 0.02, "{caption}: {rect:?} in {allocated:?}");
        assert!((text.position.y - rect.y).abs() < 0.001, "the ordinary Label paints at its measured absolute origin");
        assert!((rect.height - run.height).abs() < 0.02, "{caption}: measured text extent");
        assert_eq!(rect.intersection(&allocated), Some(rect));
        for child in f.tree.children(row) {
            let Some(label) = f.tree.node(child).unwrap().widget().as_any().downcast_ref::<Label>() else {
                continue;
            };
            if label.text.is_empty() {
                continue;
            }
            let child = f.tree.get_absolute_paint_rect(child).unwrap();
            assert!((child.center().y - allocated.center().y).abs() < 0.02, "{caption}: descriptor remains centered");
        }
        if caption == "Ventilation" {
            let content = f.tree.parent(row).unwrap();
            let group = f.tree.parent(content).unwrap();
            let frame = f
                .tree
                .node(group)
                .unwrap()
                .widget()
                .as_any()
                .downcast_ref::<GroupBox>()
                .expect("flat Ventilation retains its real frame");
            assert!(frame.label.is_empty());
            let outer = f.tree.get_absolute_paint_rect(group).unwrap();
            assert!(allocated.y > outer.y, "the empty legend still reserves its existing space");
        }
        measured.push((caption.into(), allocated, rect, text.font_size, run.ascent, run.descent));
    }

    measured
}

#[test]
fn control_room_density_usability_headers_use_measured_vertical_positions() {
    for dark in [true, false] {
        let theme = if dark {
            Theme::dark_with_density(DensityMode::Compact)
        } else {
            Theme::light_with_density(DensityMode::Compact)
        };
        let mut f = DensitySheet::new(theme);
        let identities: Vec<_> = f.tree.iter_nodes().map(|(id, _)| (id, f.tree.widget_id_for_node(id))).collect();
        for density in [DensityMode::Compact, DensityMode::Regular, DensityMode::Comfortable, DensityMode::Compact] {
            f.app.theme.set_density(density);
            f.frame();
            let retained = header_measurements(&mut f);
            let mut cold = DensitySheet::new(f.app.theme.clone());
            assert_eq!(retained, header_measurements(&mut cold), "cold and retained {density:?} agree");
            for &(id, identity) in &identities {
                assert_eq!(f.tree.widget_id_for_node(id), identity);
            }
            assert!(f.tree.iter_nodes().any(|(_, node)| {
                node.widget()
                    .as_any()
                    .downcast_ref::<Label>()
                    .is_some_and(|label| label.text == "× Nested cards")
            }));
            println!("DENSITY_HEADER_MEASUREMENTS {} {density:?} {retained:?}", if dark { "Dark" } else { "Light" });
        }
    }
}
